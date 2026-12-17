//! Experimental, bounded GeneRally 2 revision-8 reader. See docs/FORMATS.md.
use super::{
    Reader,
    track::{MAX_OBJECTS, MAX_SIZE, Object, Track},
};
use anyhow::{Result, bail, ensure};
use std::io::{Cursor, Write};
pub mod conditions;

#[derive(Clone, Debug)]
pub struct Native {
    pub defaults: conditions::Defaults,
    pub properties_extension: std::ops::Range<usize>,
    pub grid_slots: usize,
    /// X, Z, RR heading in radians; the leading grid_slots entries are starts.
    pub objects: Vec<[f32; 3]>,
    pub pits: Vec<[f32; 3]>,
    pub gates: Vec<[f64; 4]>,
    pub racing: Vec<[f32; 2]>,
    pub pit_line: Vec<[f32; 2]>,
    /// Authored heading degrees and signed left/right offsets, parallel to positions.
    pub racing_guidance: Vec<[f32; 3]>,
    pub pit_guidance: Vec<[f32; 3]>,
    pub limiter_polygons: Vec<crate::pit_limits::Polygon>,
    pub course_end: usize,
}

fn float(r: &mut Reader<'_>) -> Result<f32> {
    let f = f32::from_le_bytes(r.take(4)?.try_into().unwrap());
    ensure!(f.is_finite(), "Nonfinite GR2 coordinate");
    Ok(f)
}
fn row<const N: usize>(r: &mut Reader<'_>) -> Result<[f32; N]> {
    let mut result = [0.; N];
    for v in &mut result {
        *v = float(r)?;
    }
    Ok(result)
}
fn count(r: &mut Reader<'_>, max: usize) -> Result<usize> {
    let n = r.u32()? as usize;
    ensure!(n <= max, "GR2 record count exceeds {max}");
    Ok(n)
}
fn string(r: &mut Reader<'_>) -> Result<String> {
    let mut n = 0usize;
    for shift in (0..35).step_by(7) {
        let b = r.u8()?;
        n |= usize::from(b & 127) << shift;
        ensure!(n <= 65536, "GR2 string too long");
        if b & 128 == 0 {
            return Ok(std::str::from_utf8(r.take(n)?)?
                .trim_end_matches('\0')
                .to_owned());
        }
    }
    bail!("Invalid GR2 string length")
}

struct Limited {
    data: Vec<u8>,
    limit: usize,
}
impl Write for Limited {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        if bytes.len() > self.limit - self.data.len() {
            return Err(std::io::Error::other(
                "GR2 decompression exceeds output limit",
            ));
        }
        self.data.extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
pub fn unpack(bytes: &[u8], expected: usize) -> Result<Vec<u8>> {
    ensure!(
        bytes.len() >= 13 && bytes[0] == 0x5d,
        "Invalid GR2 LZMA header"
    );
    let dictionary = u32::from_le_bytes(bytes[1..5].try_into().unwrap());
    ensure!(
        dictionary <= 4 * 1024 * 1024,
        "GR2 dictionary exceeds 4 MiB"
    );
    ensure!(
        u64::from_le_bytes(bytes[5..13].try_into().unwrap()) == expected as u64,
        "GR2 unpacked size mismatch"
    );
    let mut input = Cursor::new(bytes);
    let mut output = Limited {
        data: Vec::with_capacity(expected),
        limit: expected,
    };
    lzma_rs::lzma_decompress_with_options(
        &mut input,
        &mut output,
        &lzma_rs::decompress::Options {
            memlimit: Some(8 * 1024 * 1024),
            ..Default::default()
        },
    )?;
    ensure!(
        output.data.len() == expected && input.position() == bytes.len() as u64,
        "Incomplete or trailing GR2 compressed data"
    );
    Ok(output.data)
}

pub fn mapping(kind: u8, variant: u8) -> Result<(u8, f32)> {
    if let Some(spec) = crate::gr2_objects::source(kind) {
        ensure!(
            (variant as usize) < spec.styles.len(),
            "Unsupported GR2 scenery style {variant} for type {kind}"
        );
        return Ok((spec.kind(), 90.));
    }
    ensure!(
        variant == 0,
        "Unsupported GR2 scenery style {variant} for type {kind}"
    );
    Ok(match kind {
        2 => (31, 90.),
        14 => (23, 270.),
        16 => (3, 90.),
        17 => (34, 90.),
        41 => (8, 90.),
        42 => (26, 180.),
        43 => (9, 90.),
        45 => (24, 90.),
        102 => (32, 90.),
        _ => bail!("Unsupported GR2 scenery type {kind}"),
    })
}

/// Validate the authored GR2 pair before choosing its runtime representation.
pub fn object_mapping(kind: u8, variant: u8, gr1: bool) -> Result<(u8, f32)> {
    let native = mapping(kind, variant)?;
    Ok(if gr1 {
        crate::gr1_objects::counterpart(kind, variant).unwrap_or(native)
    } else {
        native
    })
}

pub fn decode(data: &[u8]) -> Result<Track> {
    decode_with_object_style(data, crate::settings::ForceObjectStyle::Off)
}
pub(crate) fn decode_with_object_style(
    data: &[u8],
    style: crate::settings::ForceObjectStyle,
) -> Result<Track> {
    decode_container(data, style, None)
}

/// Decode a container whose surface and height sections are supplied already
/// unpacked, as authoring documents hold them. Sections 7 to 9 of `data` may
/// be empty; nothing is compressed or decompressed.
pub fn decode_unpacked(data: &[u8], land: Vec<u8>, heights: Vec<u8>) -> Result<Track> {
    ensure!(
        land.len() == 2048 * 2048 && heights.len() == 256 * 256 * 4,
        "Invalid unpacked GR2 map sizes"
    );
    decode_container(
        data,
        crate::settings::ForceObjectStyle::Off,
        Some((land, heights)),
    )
}

fn decode_container(
    data: &[u8],
    style: crate::settings::ForceObjectStyle,
    unpacked: Option<(Vec<u8>, Vec<u8>)>,
) -> Result<Track> {
    ensure!(
        (95..=MAX_SIZE).contains(&data.len()),
        "Invalid GR2 file size"
    );
    ensure!(
        &data[..6] == b"GR2TRK" && data[6] == 8,
        "Unsupported GR2 revision (requires 8)"
    );
    ensure!(
        u64::from_le_bytes(data[7..15].try_into().unwrap()) == 80,
        "Invalid GR2 section table"
    );
    let mut spans = Vec::new();
    let mut start = 95usize;
    for bytes in data[15..95].as_chunks::<8>().0.iter() {
        let n = usize::try_from(u64::from_le_bytes(*bytes))?;
        let end = start
            .checked_add(n)
            .ok_or_else(|| anyhow::anyhow!("GR2 section overflow"))?;
        ensure!(end <= data.len(), "Truncated GR2 section");
        spans.push(start..end);
        start = end;
    }
    ensure!(start == data.len(), "Trailing GR2 data");
    let reader = |i: usize| Reader::new(data, spans[i].start, spans[i].end);
    let done = |r: &Reader<'_>, i: usize| -> Result<()> {
        ensure!(r.pos == spans[i].end, "Unexpected GR2 section {i} length");
        Ok(())
    };
    let mut r = reader(0)?;
    let water = r.u8()?;
    let view_angle = i16::from(r.u8()?);
    let rotation = r.u16()?;
    ensure!(rotation <= 360, "Invalid GR2 camera rotation");
    let zoom = r.u8()?;
    let camera_height = r.u8()?;
    let size = r.u8()?;
    ensure!(size > 0, "Invalid GR2 world size");
    let _name = string(&mut r)?;
    let author = string(&mut r)?;
    let description = string(&mut r)?;
    r.take(14)?;
    let properties_extension = r.pos..spans[0].end;
    let mut defaults = conditions::Defaults::decode(r.take(spans[0].end - r.pos)?)?;
    defaults.use_gr1_objects = style.use_gr1(defaults.use_gr1_objects);
    done(&r, 0)?;
    // Legacy integer fields remain for GR1-only metadata consumers. Simulation,
    // scenery and scoring use Native's original floating-point coordinates.
    let raw_coord =
        |v: f32| -> u16 { (v * 1024. / f32::from(size)).round().clamp(0., 65535.) as u16 };
    // Editor imports can put edge objects a few float ulps beyond zero (Ohful).
    // Retain those authored coordinates; the height sampler clamps at the boundary.
    let pose = |p: [f32; 3], offset: f32| -> Result<[f32; 3]> {
        ensure!(
            (-0.001..=f32::from(size) + 0.001).contains(&p[0])
                && (-0.001..=f32::from(size) + 0.001).contains(&p[1])
                && p[2].abs() <= 3600.,
            "GR2 placement outside supported bounds"
        );
        Ok([p[0], p[1], (p[2] - offset).rem_euclid(360.).to_radians()])
    };
    let object = |kind, p: [f32; 3]| Object {
        kind,
        auxiliary: 0,
        x: raw_coord(p[0]),
        z: raw_coord(p[1]),
        angle: ((p[2] * 10000.).round() as u32 % 62832) as u16,
    };
    let mut native = Native {
        defaults,
        properties_extension,
        grid_slots: 0,
        objects: vec![],
        pits: vec![],
        gates: vec![],
        racing: vec![],
        pit_line: vec![],
        racing_guidance: vec![],
        pit_guidance: vec![],
        limiter_polygons: Vec::new(),
        course_end: spans[9].start,
    };
    let mut objects = Vec::new();
    r = reader(1)?;
    let n = count(&mut r, 8)?;
    native.grid_slots = n;
    ensure!(n >= 6, "GR2 requires at least six starting slots");
    for _ in 0..n {
        let p = pose(row(&mut r)?, 90.)?;
        objects.push(object(0, p));
        native.objects.push(p);
    }
    done(&r, 1)?;
    let mut pits = Vec::new();
    r = reader(2)?;
    for _ in 0..count(&mut r, MAX_OBJECTS - n)? {
        let kind = r.u8()?;
        let p = row(&mut r)?;
        let variant = r.u8()?;
        if kind == 1 {
            ensure!(
                variant == 0 && pits.len() < 8,
                "Unsupported GR2 pit style or more than eight crews"
            );
            let p = pose(p, 90.)?;
            let o = object(0, p);
            pits.push([o.x, o.z, o.angle]);
            native.pits.push(p);
        } else {
            let (kind, offset) = object_mapping(kind, variant, defaults.use_gr1_objects)?;
            let p = pose(p, offset)?;
            let mut placement = object(kind, p);
            if crate::gr2_objects::get(kind).is_some() || defaults.use_gr1_objects {
                placement.auxiliary = variant;
            }
            objects.push(placement);
            native.objects.push(p);
        }
    }
    done(&r, 2)?;
    let mut checkpoints = Vec::new();
    r = reader(3)?;
    for _ in 0..count(&mut r, 255)? {
        let [x, z, angle, length] = row(&mut r)?;
        ensure!(
            length > 0. && length <= f32::from(size) * 2. && angle.abs() <= 3600.,
            "Invalid GR2 gate"
        );
        // Native GR2 courses extend checkpoint endpoints beyond the terrain.
        // Validate the authored centre and bounded length, preserving the full
        // scoring segment instead of clipping it to the terrain rectangle.
        pose([x, z, angle], 0.)?;
        let a = f64::from(angle).to_radians();
        let dx = a.sin() * f64::from(length) * 0.5;
        let dz = a.cos() * f64::from(length) * 0.5;
        let gate = [
            f64::from(x) - dx,
            f64::from(z) - dz,
            f64::from(x) + dx,
            f64::from(z) + dz,
        ];
        checkpoints.push(gate.map(|v| raw_coord(v as f32)));
        native.gates.push(gate);
    }
    done(&r, 3)?;
    r = reader(4)?;
    for _ in 0..count(&mut r, 255)? {
        let n = r.u8()?;
        ensure!(n >= 3, "Invalid GR2 limiter polygon");
        let mut vertices = Vec::with_capacity(n as usize);
        for _ in 0..n {
            vertices.push(row(&mut r)?);
        }
        native
            .limiter_polygons
            .push(crate::pit_limits::Polygon::new(vertices)?);
    }
    done(&r, 4)?;
    for (section, destination, guidance) in [
        (5, &mut native.racing, &mut native.racing_guidance),
        (6, &mut native.pit_line, &mut native.pit_guidance),
    ] {
        r = reader(section)?;
        for _ in 0..count(&mut r, 255)? {
            let p: [f32; 5] = row(&mut r)?;
            pose([p[0], p[1], p[2]], 90.)?;
            destination.push([p[0], p[1]]);
            guidance.push([p[2], p[3], p[4]]);
        }
        done(&r, section)?;
    }
    let ai_line = native.racing.iter().map(|p| p.map(raw_coord)).collect();
    let pit_line = native.pit_line.iter().map(|p| p.map(raw_coord)).collect();
    let (mut land, heights) = match unpacked {
        Some(maps) => maps,
        None => (
            unpack(&data[spans[7].clone()], 2048 * 2048)?,
            unpack(&data[spans[8].clone()], 256 * 256 * 4)?,
        ),
    };
    use crate::terrain_data::GR2_SURFACES as SURFACES;
    for v in &mut land {
        ensure!((*v as usize) < SURFACES.len(), "Unknown GR2 surface ID {v}");
        *v = SURFACES[*v as usize];
    }
    crate::terrain_data::validate_heights(&heights)?;
    // The embedded preview is not executed or decompressed; RR generates its own.
    Ok(Track {
        gr2: Some(native),
        reversed: false,
        raw: data.to_vec(),
        version: 8,
        size,
        water,
        view_angle,
        rotation: -(rotation as i16),
        zoom,
        camera_height,
        finish_line: 1,
        land,
        heights,
        objects,
        pits,
        checkpoints,
        limiters: vec![],
        ai_line,
        pit_line,
        author,
        description,
        reserved: [0; 8],
        main_end: data.len(),
    })
}

#[cfg(test)]
mod budget_tests {
    use super::*;
    use crate::physics::{
        persistence,
        world::{Participant, World},
    };
    #[test]
    fn gr2_twenty_four_car_race_keeps_budget_after_all_waves_release() {
        assert_gr2_race_work_budget(24, 650);
    }

    /// The first eight cars race from a standing start while later waves wait,
    /// then every car races once all waves have released.
    fn assert_gr2_race_work_budget(count: usize, ticks: u64) {
        use crate::physics::{
            ai_module::{self, AiModule},
            step,
        };
        let track =
            Track::decode(include_bytes!("../../../../assets/tracks/RR/Aragon.track")).unwrap();
        let car = crate::assets::car::decode_pack(include_bytes!(
            "../../../../assets/cars/RR/ReverseRally.car"
        ))
        .unwrap()
        .remove(0);
        let participants: Vec<_> = crate::physics::world::IDS[..count]
            .iter()
            .map(|id| Participant {
                id: (*id).into(),
                car: car.clone(),
                skill: Some(100),
            })
            .collect();
        let mut world = World::construct(
            &track,
            &participants,
            0,
            Default::default(),
            0,
            None,
            count > 8,
        )
        .unwrap();
        ai_module::select(&mut world, &track, AiModule::Gr2).unwrap();
        crate::physics::gr2_ai::assert_planner_isolated(&world, 0);
        let starts: Vec<_> = world.cars.iter().map(|c| c.state.vec(0x58)).collect();
        let keys = vec![[false; 4]; count];
        // Cover departure waves and enough fully released ticks to plan every car.
        let steps = step::count_steps(|| {
            for _ in 0..ticks {
                crate::physics::gr2_ai::assert_tick_prediction_budget(|| {
                    step::advance(&mut world, &keys).unwrap();
                });
            }
        });
        assert_eq!(
            steps, ticks as usize,
            "AI must not integrate additional complete worlds inside a race tick"
        );
        assert_eq!(world.tick, ticks);
        assert!((0..count).all(|slot| !world.waiting(slot)));
        crate::physics::gr2_ai::assert_planner_isolated(&world, count - 1);
        for (slot, start) in starts.iter().enumerate() {
            let position = world.cars[slot].state.vec(0x58);
            assert!(
                (position[0] - start[0]).hypot(position[2] - start[2]) > 1.,
                "car {slot} did not drive"
            );
            world.gr2_ai.as_ref().unwrap().drivers[slot]
                .validate(world.gr2_ai.as_ref().unwrap().route_for(slot))
                .unwrap();
        }
        let mut restored = persistence::restore_binary(&world, world.fields()).unwrap();
        let events = step::advance_observed(&mut world, &keys, None).unwrap();
        step::advance_observed(&mut restored, &keys, Some(&events.decisions)).unwrap();
        crate::assert_same_fields!(world, restored);
    }

    #[test]
    fn rr_roads_keep_circulating_with_bounded_road_forecasts() {
        use crate::physics::{
            ai_module::{self, AiModule},
            step,
        };
        for name in ["Aragon", "Sokol", "Cadwell_Park"] {
            let path = std::path::Path::new(env!("GAME_ROOT"))
                .join(format!("assets/tracks/RR/{name}.track"));
            let bytes = std::fs::read(path).unwrap();
            let track = Track::decode(&bytes).unwrap();
            let car = crate::assets::car::decode_pack(include_bytes!(
                "../../../../assets/cars/RR/ReverseRally.car"
            ))
            .unwrap()
            .remove(0);
            let p = Participant {
                id: "Player".into(),
                car,
                skill: Some(100),
            };
            let mut world =
                World::construct(&track, &[p], 0, Default::default(), 0, None, false).unwrap();
            ai_module::select(&mut world, &track, AiModule::Gr2).unwrap();
            world.observe_scenery = true;
            let length = world.gr2_ai.as_ref().unwrap().route.length;
            let mut previous: Option<f32> = None;
            let mut distance = 0.;
            let mut contacts = 0;
            for _ in 0..6000 {
                step::advance(&mut world, &[[false; 4]]).unwrap();
                contacts += usize::from(!world.scenery_contacts.is_empty());
                if world.tick > 250 {
                    let ai = world.gr2_ai.as_ref().unwrap();
                    let clearance = ai.clearance(
                        0,
                        &crate::physics::gr2_ai::corridor::footprint(&world.cars[0]),
                    );
                    // V76 permits shallow inside-edge overlap while the centre
                    // stays on the road; raw whole-body clearance stays diagnostic.
                    let overlap = (world.cars[0].param(0x10) * 0.75).min(0.75);
                    assert!(
                        clearance >= -overlap - 0.02,
                        "{name}: clearance {clearance} at {}",
                        world.tick
                    );
                    let p = world.cars[0].state.vec(0x58);
                    assert!(
                        ai.route
                            .corridor
                            .point_clearance([p[0], p[2]], ai.drivers[0].segment)
                            >= 0.,
                        "{name}: centre left the road at {}",
                        world.tick
                    );
                }
                if [240, 725, 1512].contains(&world.tick) {
                    crate::physics::gr2_ai::assert_planner_isolated(&world, 0);
                }
                let d = &world.gr2_ai.as_ref().unwrap().drivers[0];
                if d.initialized {
                    if let Some(p) = previous {
                        distance +=
                            (d.progress - p + length * 0.5).rem_euclid(length) - length * 0.5;
                    }
                    previous = Some(d.progress);
                }
            }
            assert!(
                distance > length * 1.5,
                "{name}: only {distance} m along a {length} m route"
            );
            assert_eq!(contacts, 0, "{name}: scenery contact ticks");
        }
    }
}
