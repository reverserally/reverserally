//! GR1 import is a conversion, not a lossless round trip. See TRACK_EDITOR.md.
use super::{Gr2, HEIGHT_SIDE, Layer, NewTrack, Record, SURFACE_SIDE};
use crate::assets::{car::Car, track::Track};
use crate::terrain_materials::{self as terrain, Control};
use anyhow::{Context, Result, ensure};
use std::{collections::BTreeMap, path::Path, sync::Arc};
pub(super) mod ai_line;
pub(super) mod ai_search;
mod boundaries;
pub use ai_search::{
    CalibrationCar, MAX_CARS, calibration_cars, default_calibration, load_calibration,
};

pub struct Imported {
    pub document: Gr2,
    pub notes: Vec<String>,
}

// Reserved GR1 paints have no GR2 equivalent.
const SURFACES: [u8; 16] = [0, 1, 2, 3, 5, 3, 4, 6, 7, 9, 11, 10, 8, 3, 3, 3];

// (GR2 type, style, heading offset, approximate correspondence).
fn object(kind: u8) -> Option<(u8, u8, f32, bool)> {
    let source = crate::gr1_objects::source(kind)?;
    let style = if kind == 36 { 3 } else { 0 };
    let (_, offset) = crate::gr1_objects::counterpart(source, style)?;
    Some((source, style, offset, matches!(kind, 2 | 15..=18 | 21 | 35)))
}

/// Convert with nearest-neighbour terrain. Given `cars`, the racing corridor
/// is then chosen by their simulated laps, reporting to and cancelled by
/// `control`.
pub fn import(bytes: &[u8], name: &str, cars: &[Car], control: &Control) -> Result<Imported> {
    ensure!(
        !bytes.starts_with(b"GR2TRK"),
        "Choose a GR1 .trk file to import"
    );
    let track = Track::decode(bytes)?;
    let mut imported = convert(&track, name)?;
    imported
        .notes
        .push("Surface pixels enlarged 4× with nearest-neighbour scaling.".into());
    if !cars.is_empty() {
        fit_routes(&track, &mut imported, cars, control)?;
        imported.document = Gr2::decode(&imported.document.encode()?)?;
    }
    Ok(imported)
}

/// Bake the existing anime material reconstruction into native GR2 surface IDs.
/// Run on a worker: uncached preparation invokes the bundled Vulkan runner.
pub fn import_with_anime(
    bytes: &[u8],
    name: &str,
    source: &Path,
    data: &Path,
    control: &Control,
    cars: &[Car],
) -> Result<Imported> {
    control.phase("Validating GR1 import…")?;
    let track = Track::decode(bytes)?;
    terrain::require_gr1(&track)?;
    // Reject unrepresentable objects/gates before starting expensive inference.
    let mut imported = convert(&track, name)?;
    control.phase("Checking prepared anime terrain…")?;
    let prepared = match terrain::load_available(data, &track.land) {
        Ok(prepared) => prepared,
        Err(_) => {
            ensure_source(source, bytes)?;
            let (runner, models) = terrain::managed_tools(data)?;
            terrain::prepare_controlled(
                source,
                &runner,
                &models,
                &terrain::directory(data),
                &data
                    .join("cache/terrain-work")
                    .join(crate::profiles::new_id()),
                control,
            )?;
            terrain::load_available(data, &track.land)?
        }
    };
    control.phase("Converting anime terrain to GR2 materials…")?;
    let mut surface = reconstructed_surface(&prepared.coverage, &track.land, control)?;
    bake_texture(&mut surface, &track.land)?;
    imported.document.sections[7] = Arc::new(surface);
    boundaries::place(&mut imported.document, &mut imported.notes)?;
    if !cars.is_empty() {
        fit_routes(&track, &mut imported, cars, control)?;
    }
    ensure_source(source, bytes)?;
    control.check()?;
    imported.document = Gr2::decode(&imported.document.encode()?)?;
    imported.notes.push("Terrain upscaled 4× with the anime model. Reconstructed coverage is combined by GR2 material, then the strongest material is stored per pixel (ties favour the original surface). This changes saved surface boundaries and may affect driving; review narrow markings and road edges. Heights are unchanged by anime upscaling.".into());
    Ok(imported)
}

/// Refit the pit corridor from the GR1 pit line, then replace the racing
/// route with the corridor that drove fastest in simulated GR2 AI laps on
/// the finished terrain. Each keeps its road-edge fit when its refit fails.
/// See TRACK_EDITOR.md.
fn fit_routes(
    track: &Track,
    imported: &mut Imported,
    cars: &[Car],
    control: &Control,
) -> Result<()> {
    control.phase("Fitting the AI routes…")?;
    let [line, pit] = routes(track);
    let started = std::time::Instant::now();
    let survey = match ai_line::Survey::new(&imported.document, &line, &pit) {
        Ok(survey) => survey,
        Err(error) => {
            imported.notes.push(format!(
                "The AI routes were not fitted ({error:#}); their boundaries follow the road edges."
            ));
            return Ok(());
        }
    };
    let pits_admitted = pit.len() < 2 || fit_pits(&survey, imported, cars);
    let budget = (ai_search::BUDGET * 9 / 10).saturating_sub(started.elapsed());
    let mut search = ai_search::Search::new(
        &imported.document,
        survey,
        cars,
        Some(budget),
        Some(control),
    )?;
    search.run()?;
    let fitted = search.result()?.map(|r| (r, search.evaluated.len()));
    let Some(((document, best), tried)) = fitted else {
        imported.notes.push("No simulated racing corridor completed a lap with every test car; the racing boundaries follow the road edges. Review the racing route before racing.".into());
        return Ok(());
    };
    // A fit that breaks working pit stops is discarded; a pit route broken
    // either way was reported with the pit fit.
    if pits_admitted && let Err(error) = ai_search::admit_pits(&document, cars) {
        imported.notes.push(format!("The simulated racing corridor was discarded because GR2 AI pit stops could not use it ({error:#}); the racing boundaries follow the road edges."));
        return Ok(());
    }
    imported.document = document;
    let laps = cars
        .iter()
        .zip(&best.laps)
        .map(|(car, lap)| format!("{} {:.2} s", car.name, lap.seconds))
        .collect::<Vec<_>>()
        .join(", ");
    let p = best.params;
    let reach = if p.extension >= 0. {
        format!(
            "lets its boundaries reach {:.1} units beyond them",
            p.extension
        )
    } else {
        format!("keeps its boundaries {:.1} units inside them", -p.extension)
    };
    imported.notes.push(format!(
        "Racing route refitted from the GR1 AI line by simulation: {tried} corridors driven by GR2 AI in {:.0} s. The best, by lap time plus penalties for leaving the road and touching scenery, has {} nodes, keeps its centre {:.1} units inside the road edges and {reach}. Flying laps: {laps}.",
        started.elapsed().as_secs_f32(),
        best.nodes,
        p.center_margin,
    ));
    let contacts: u32 = best.laps.iter().map(|l| l.contacts).sum();
    let off: f64 = best.laps.iter().map(|l| l.wheels_off).sum();
    if contacts > 0 || off >= 0.5 {
        imported.notes.push(format!("The fitted racing route still has {contacts} scenery contacts and {off:.1} s of wheels off the road across the test laps; review those places."));
    }
    Ok(())
}

/// The GR1 AI and pit lines in world units.
fn routes(track: &Track) -> [Vec<[f32; 2]>; 2] {
    let size = f32::from(track.size);
    [&track.ai_line, &track.pit_line].map(|line| {
        line.iter()
            .map(|p| p.map(|v| f32::from(v) * size / 1024.))
            .collect()
    })
}

/// Replace the pit route with the corridor fitted to the GR1 pit line, sized
/// for the widest car, when GR2 AI admits it for every car, or when it admits
/// neither. Returns whether the kept route is admitted.
fn fit_pits(survey: &ai_line::Survey, imported: &mut Imported, cars: &[Car]) -> bool {
    let half: Vec<_> = cars
        .iter()
        .map(|car| [car.definition.get(0x10), car.definition.get(0x18)])
        .collect();
    let min_width = ai_line::pit_width(half.iter().map(|h| h[0]).fold(0., f32::max));
    let fitted = survey.pit_corridor(&half).and_then(|dense| {
        let records = ai_line::nodes(&dense, Layer::PitRoute.limit());
        let mut document = imported.document.clone();
        ai_line::write(&mut document, Layer::PitRoute, &records)?;
        Ok((document, records.len()))
    });
    let (document, nodes) = match fitted {
        Ok(fitted) => fitted,
        Err(error) => {
            imported.notes.push(format!(
                "The pit route was not refitted ({error:#}); its boundaries follow the road edges."
            ));
            return ai_search::admit_pits(&imported.document, cars).is_ok();
        }
    };
    let error = match ai_search::admit_pits(&document, cars) {
        Ok(()) => {
            imported.document = document;
            imported.notes.push(format!("Pit route refitted from the GR1 pit line: {nodes} nodes, boundaries at the edges of the course and pit-lane surfaces and up to {:.0} unit past them over open ground, at least {min_width:.1} units wide. GR2 AI builds pit routes on it for every test car.", ai_line::PIT_EXTENSION));
            return true;
        }
        Err(error) => error,
    };
    if ai_search::admit_pits(&imported.document, cars).is_ok() {
        imported.notes.push(format!("The refitted pit route was discarded because GR2 AI could not use it ({error:#}); the pit boundaries follow the road edges."));
        return true;
    }
    imported.document = document;
    imported.notes.push(format!("GR2 AI cannot use the converted pit route ({error:#}). Races with fuel use, damage, tyre wear or rain need it; widen its boundaries or move the line."));
    false
}

fn ensure_source(source: &Path, bytes: &[u8]) -> Result<()> {
    ensure!(
        crate::assets::records::read_bounded(source, crate::assets::track::MAX_SIZE)? == bytes,
        "The GR1 source changed during import; select it again"
    );
    Ok(())
}

fn reconstructed_surface(coverage: &[u8], land: &[u8], control: &Control) -> Result<Vec<u8>> {
    ensure!(
        coverage.len() == SURFACE_SIDE * SURFACE_SIDE * 16,
        "Invalid reconstructed terrain dimensions"
    );
    ensure!(
        land.len() == 512 * 512 && land.iter().all(|&v| v < 16),
        "Invalid GR1 surface map"
    );
    let mut surface = Vec::with_capacity(SURFACE_SIDE * SURFACE_SIDE);
    for (i, pixel) in coverage.as_chunks::<16>().0.iter().enumerate() {
        if i % SURFACE_SIDE == 0 {
            control.check()?;
        }
        let mut weights = [0u16; 13];
        for (&weight, &mapped) in pixel.iter().zip(&SURFACES) {
            weights[mapped as usize] += u16::from(weight);
        }
        ensure!(
            weights.iter().sum::<u16>() == 255,
            "Invalid reconstructed material coverage"
        );
        let original = land[i / SURFACE_SIDE / 4 * 512 + i % SURFACE_SIDE / 4];
        let mut selected = SURFACES[original as usize] as usize;
        for (id, &weight) in weights.iter().enumerate() {
            if weight > weights[selected] {
                selected = id;
            }
        }
        surface.push(selected as u8);
    }
    Ok(surface)
}

/// Bake the default-seed GR1 pattern at its original scale. Anime pixels whose
/// selected material changed retain that reconstructed edge instead of having
/// the nearest-neighbour surface stamped back over it.
fn bake_texture(surface: &mut [u8], land: &[u8]) -> Result<()> {
    ensure!(
        surface.len() == SURFACE_SIDE * SURFACE_SIDE && land.len() == 512 * 512,
        "Invalid GR1 import surface dimensions"
    );
    let (_, state) = crate::physics::rng::RandomState::from_seed(0);
    let (material, _) = crate::physics::land::generate(land, state)?;
    for (i, pixel) in surface.iter_mut().enumerate() {
        let source = i / SURFACE_SIDE / 4 * 512 + i % SURFACE_SIDE / 4;
        if *pixel != SURFACES[land[source] as usize] {
            continue;
        }
        // GR2 stores named surfaces, not GR1 runtime shades/loose overlays.
        *pixel = match material[source] {
            0 | 40 => 8,
            1 => 1,
            2..=7 => 0,
            8..=11 | 42 => 2,
            12..=15 => 5,
            16..=19 | 43 => 3,
            20..=23 | 44 => 4,
            24..=25 => 6,
            26..=27 => 7,
            28..=31 | 45 => 9,
            32..=35 | 46 => 11,
            36..=39 | 47 => 10,
            41 => u8::from(land[source] == 1),
            _ => unreachable!("GR1 generator returned an invalid material"),
        };
    }
    Ok(())
}

fn convert(track: &Track, name: &str) -> Result<Imported> {
    track.validate_handling()?;
    let mut document = Gr2::create(&NewTrack {
        name: name.into(),
        author: track.author.clone(),
        size: track.size,
        ..Default::default()
    })?;
    document.set_defaults(super::Defaults {
        use_gr1_objects: true,
        ..Default::default()
    })?;
    document.set_text(2, &track.description)?;
    let mut notes = vec![
        "Imported as an unsaved GR2 track. The original .trk is unchanged; use Save As to write a .track file.".into(),
        "Heights bilinearly resampled from 64×64 to 256×256 using GR1 height / 360. Use GR1 objects is enabled, retaining matching GR1 models and collisions. Terrain and driving still use GR2 rules.".into(),
        "Starting slots 1–6 preserved. Slots 7–8 extrapolated from the last two rows and bounded to the terrain; review their placement.".into(),
        "Route centers thinned to every other node (short routes and pit endpoints retained). Headings follow neighbouring retained points. Boundaries follow the first surface change, object footprint or map edge on each side, treating Tarmac and Tarmac 2 as the same surface; review markings, crossings and narrow corridors before racing.".into(),
        "Camera values converted; additional GR2 camera/metadata defaults and original-game compatibility remain unverified.".into(),
        "GR1 surface texturing baked with seed 0 at 512×512, then enlarged 4×. Grass gaps and surface scatter become editable, saved GR2 pixels and affect driving. GR2 surface types cannot retain every GR1 shade or loose-gravel handling distinction.".into(),
    ];
    let props = Arc::make_mut(&mut document.sections[0]);
    props[0] = (f32::from(track.water) * (255. / 360.)).round() as u8;
    props[1] = track.view_angle.clamp(0, 255) as u8;
    props[2..4]
        .copy_from_slice(&((-i32::from(track.rotation)).rem_euclid(360) as u16).to_le_bytes());
    props[4] = track.zoom;
    if !(0..=255).contains(&track.view_angle) {
        notes.push(format!(
            "Camera angle {} clamped to the GR2 byte range.",
            track.view_angle
        ));
    }
    document.sections[7] = Arc::new(
        (0..SURFACE_SIDE * SURFACE_SIDE)
            .map(|i| {
                SURFACES[track.land[(i / SURFACE_SIDE / 4) * 512 + (i % SURFACE_SIDE / 4)] as usize]
            })
            .collect(),
    );
    bake_texture(
        Arc::make_mut(&mut document.sections[7]).as_mut_slice(),
        &track.land,
    )?;
    let merged = track.land.iter().filter(|&&id| id == 5).count();
    let reserved = track.land.iter().filter(|&&id| id >= 13).count();
    if merged > 0 {
        notes.push(format!(
            "{merged} GR1 loose-gravel pixels converted using the generated underlying surfaces; GR2 has no separate loose-gravel overlay."
        ));
    }
    if reserved > 0 {
        notes.push(format!(
            "{reserved} reserved GR1 paint-13/14/15 pixels use GR1's dirt base and neighbouring scatter."
        ));
    }
    let mut heights = Vec::with_capacity(HEIGHT_SIDE * HEIGHT_SIDE * 4);
    for z in 0..HEIGHT_SIDE {
        for x in 0..HEIGHT_SIDE {
            let gx = x as f32 * 63. / 255.;
            let gz = z as f32 * 63. / 255.;
            let ix = (gx as usize).min(62);
            let iz = (gz as usize).min(62);
            let (tx, tz) = (gx - ix as f32, gz - iz as f32);
            let h = |dx, dz| f32::from(track.heights[(iz + dz) * 64 + ix + dx]);
            let a = h(0, 0) * (1. - tx) + h(1, 0) * tx;
            let b = h(0, 1) * (1. - tx) + h(1, 1) * tx;
            heights.extend(((a * (1. - tz) + b * tz) / 360.).to_le_bytes());
        }
    }
    document.sections[8] = Arc::new(heights);
    let size = f32::from(track.size);
    let point = |x: u16, z: u16| [f32::from(x) * size / 1024., f32::from(z) * size / 1024.];
    let heading = |angle: u16, offset: f32| {
        (f32::from(angle).to_degrees() / 10000. + offset).rem_euclid(360.)
    };
    for (i, start) in track.objects[..6].iter().enumerate() {
        let [x, z] = point(start.x, start.z);
        document.put_record(
            Layer::Starts,
            i,
            &Record {
                kind: 0,
                style: 0,
                values: vec![x, z, heading(start.angle, 90.)],
            },
        )?;
    }
    for i in 6..8 {
        let last = document.record(Layer::Starts, i - 2);
        let previous = document.record(Layer::Starts, i - 4);
        document.put_record(
            Layer::Starts,
            i,
            &Record {
                values: vec![
                    (2. * last.values[0] - previous.values[0]).clamp(0., size),
                    (2. * last.values[1] - previous.values[1]).clamp(0., size),
                    last.values[2],
                ],
                ..last
            },
        )?;
    }
    let mut approximate = BTreeMap::<u8, usize>::new();
    for (i, scenery) in track.objects[6..].iter().enumerate() {
        let (kind, style, offset, approx) = object(scenery.kind).with_context(|| {
            format!(
                "Unsupported GR1 object type {} at scenery #{}",
                scenery.kind,
                i + 1
            )
        })?;
        if approx {
            *approximate.entry(scenery.kind).or_default() += 1;
        }
        let [x, z] = point(scenery.x, scenery.z);
        document.put_record(Layer::Objects, i, &Record { kind, style, values: vec![x, z, heading(scenery.angle, offset)] })
            .with_context(|| format!("Cannot convert scenery #{} (GR1 type {}); GR2 requires origins within the track", i + 1, scenery.kind))?;
    }
    for (kind, count) in approximate {
        notes.push(format!("{count} GR1 type-{kind} objects have approximate GR2 counterparts when Use GR1 objects is disabled; review dimensions and rotation after changing that option."));
    }
    for &[x, z, angle] in &track.pits {
        let [x, z] = point(x, z);
        document.put_record(
            Layer::Objects,
            document.count(Layer::Objects),
            &Record {
                kind: 1,
                style: 0,
                values: vec![x, z, heading(angle, 90.)],
            },
        )?;
    }
    for (i, &[x0, z0, x1, z1]) in track.checkpoints.iter().enumerate() {
        let [x0, z0] = point(x0, z0);
        let [x1, z1] = point(x1, z1);
        let (dx, dz) = (x1 - x0, z1 - z0);
        document
            .put_record(
                Layer::Checkpoints,
                i,
                &Record {
                    kind: 0,
                    style: 0,
                    values: vec![
                        (x0 + x1) * 0.5,
                        (z0 + z1) * 0.5,
                        dx.atan2(dz).to_degrees().rem_euclid(360.),
                        dx.hypot(dz),
                    ],
                },
            )
            .with_context(|| format!("Cannot convert checkpoint #{}", i + 1))?;
    }
    for (layer, source, closed, width, label) in [
        (Layer::Racing, &track.ai_line, true, 5., "Racing"),
        (Layer::PitRoute, &track.pit_line, false, 3., "Pit"),
    ] {
        let positions: Vec<_> = source.iter().map(|p| point(p[0], p[1])).collect();
        ensure!(
            positions.iter().flatten().all(|v| (0.0..=size).contains(v)),
            "{label} route lies outside the track bounds"
        );
        let positions = thin(&positions, closed);
        let positions = if positions.len() > layer.limit() {
            notes.push(format!(
                "{label} route resampled from {} to {} nodes to fit GR2's limit.",
                positions.len(),
                layer.limit()
            ));
            resample(&positions, layer.limit(), closed)
        } else {
            positions
        };
        for (i, &[x, z]) in positions.iter().enumerate() {
            let before = positions[if i > 0 {
                i - 1
            } else if closed {
                positions.len() - 1
            } else {
                0
            }];
            let after = positions[if i + 1 < positions.len() {
                i + 1
            } else if closed {
                0
            } else {
                i
            }];
            // Route tangents are [sin(heading), cos(heading)] in native X/Z.
            // Object headings use their own measured GR1-to-GR2 offsets.
            let angle = (after[0] - before[0])
                .atan2(after[1] - before[1])
                .to_degrees()
                .rem_euclid(360.);
            document.put_record(
                layer,
                i,
                &Record {
                    kind: 0,
                    style: 0,
                    values: vec![x, z, angle, -width, width],
                },
            )?;
        }
    }
    boundaries::place(&mut document, &mut notes)?;
    if !track.limiters.is_empty() {
        notes.push(format!(
            "{} GR1 pit-limiter lines omitted: GR2 uses polygons with different semantics.",
            track.limiters.len()
        ));
    }
    let auxiliary = track.objects.iter().filter(|o| o.auxiliary != 0).count();
    if auxiliary > 0 {
        notes.push(format!("Auxiliary bytes on {auxiliary} GR1 object/grid records have no GR2 field and were omitted."));
    }
    if track.raw.len() > track.main_end {
        notes.push(
            "Saved lap records, embedded cars and other GR1 trailer data are not imported.".into(),
        );
    }
    notes.push("GR1 reserved metadata and finish-line display flag are not transferred; checkpoint order and the final finish gate are retained.".into());
    // Validate the full, compressed revision-8 representation before publishing it.
    let document = Gr2::decode(&document.encode()?)?;
    Ok(Imported { document, notes })
}

fn thin(points: &[[f32; 2]], closed: bool) -> Vec<[f32; 2]> {
    // Keep small loops usable and preserve both ends of an open pit route.
    if points.len() <= if closed { 4 } else { 2 } {
        return points.to_vec();
    }
    let mut retained: Vec<_> = points.iter().step_by(2).copied().collect();
    if !closed && points.len().is_multiple_of(2) {
        retained.push(*points.last().unwrap());
    }
    retained
}

fn resample(points: &[[f32; 2]], count: usize, closed: bool) -> Vec<[f32; 2]> {
    let mut path = points.to_vec();
    if closed {
        path.push(points[0]);
    }
    let mut distances = vec![0.];
    for segment in path.windows(2) {
        distances.push(
            distances.last().unwrap()
                + (segment[1][0] - segment[0][0]).hypot(segment[1][1] - segment[0][1]),
        );
    }
    let length = *distances.last().unwrap();
    if length == 0. {
        return vec![points[0]; count];
    }
    let mut segment = 0;
    (0..count)
        .map(|i| {
            let distance = length * i as f32 / (count - usize::from(!closed)) as f32;
            while segment + 2 < path.len() && distances[segment + 1] < distance {
                segment += 1;
            }
            let span = distances[segment + 1] - distances[segment];
            let t = if span > 0. {
                (distance - distances[segment]) / span
            } else {
                0.
            };
            std::array::from_fn(|axis| {
                path[segment][axis] + (path[segment + 1][axis] - path[segment][axis]) * t
            })
        })
        .collect()
}

#[cfg(test)]
pub(super) mod tests;
