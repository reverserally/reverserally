//! Playback observations. These records never contain restorable simulation or AI state.
//! Field order and enum values are a replay contract, independent of native structs.
use super::*;
use crate::session::observation::{Consumables, Frame, MAX_PLAYERS, State};
use serde::{Deserialize, Serialize};

mod bursts;
pub use bursts::ImpactFrame;
mod marks;
pub(super) use marks::TyreMarks;

/// Ordinary replay playback supports every format from [`crate::release::BASELINE`]
/// onward. Add a step keyed by the release under development for any change
/// other than an optional field with a default. Steps upgrade the header
/// in memory before it is decoded.
pub const FORMAT: crate::data_migration::Format = crate::data_migration::Format {
    name: "replay",
    field: "view_schema",
    // Tick inputs now admit tagged percentages. Earlier binary endpoints
    // retain their meaning, so no header or observation needs rewriting.
    steps: &[(crate::release::Release::new(1, 0, 1), |_| Ok(()))],
};
/// The release that last changed the playback contract.
pub const VERSION: crate::release::Release = FORMAT.current();
const FIELDS: [&str; 4] = ["/view/frame", "/view/wheels", "/view/scene", "/view/ai"];
const TYRE_CHOICES: &str = "/view/optional/tyre_choices";
/// Blue flag pairs; replays without it had none.
const BLUE_FLAGS: &str = "/view/optional/blue_flags";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Driver {
    pub target: [f32; 2],
    pub target_height: f32,
    pub clearance: f32,
    pub target_speed: f32,
    pub free_speed: f32,
    pub progress: f32,
    pub lateral_error: f32,
    pub traffic_offset: f32,
    pub traffic_lane: f32,
    pub traffic_target: Option<usize>,
    pub boundary_active: bool,
    pub defending: bool,
    pub recovering: bool,
    pub pit_phase: u8,
    pub consistency: u8,
    pub mistake: u8,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Guidance {
    /// Left, right and reference line, already projected onto the admitted terrain.
    pub sections: Vec<[[f32; 3]; 3]>,
}

fn drivers(world: &World) -> Vec<Option<Driver>> {
    use crate::physics::gr2_ai::{consistency::Mistake, pit::Phase};
    (0..world.cars.len())
        .map(|slot| {
            let d = world.gr2_ai.as_ref()?.drivers.get(slot)?;
            world.skills[slot]?;
            Some(Driver {
                target: d.target,
                target_height: world.heightmap.height([d.target[0], 0., d.target[1]], true) + 0.16,
                clearance: world.gr2_ai.as_ref().unwrap().clearance(
                    slot,
                    &crate::physics::gr2_ai::corridor::footprint(&world.cars[slot]),
                ),
                target_speed: d.target_speed,
                free_speed: d.free_speed,
                progress: d.progress,
                lateral_error: d.lateral_error,
                traffic_offset: d.traffic_offset,
                traffic_lane: d.traffic_lane,
                traffic_target: d.traffic_target,
                boundary_active: d.boundary_active,
                defending: d.defending,
                recovering: d.rejoin.active(),
                pit_phase: match d.pit.phase {
                    Phase::Racing => 0,
                    Phase::Entry => 1,
                    Phase::Lane => 2,
                    Phase::Approach => 3,
                    Phase::Service => 4,
                    Phase::Exit => 5,
                    Phase::Rejoin => 6,
                },
                consistency: d.consistency.rating,
                mistake: match d.consistency.active(world.tick) {
                    Mistake::None => 0,
                    Mistake::LateBraking => 1,
                    Mistake::LateTurnIn => 2,
                    Mistake::CornerSpeed => 3,
                },
            })
        })
        .collect()
}

#[derive(Default)]
struct Out(Vec<u8>);
impl Out {
    fn byte(&mut self, x: u8) {
        self.0.push(x);
    }
    fn flag(&mut self, x: bool) {
        self.byte(u8::from(x));
    }
    fn u64(&mut self, x: u64) {
        self.0.extend(x.to_le_bytes());
    }
    fn u16(&mut self, x: u16) {
        self.0.extend(x.to_le_bytes());
    }
    fn f32(&mut self, x: f32) {
        self.0.extend(x.to_le_bytes());
    }
    fn f64(&mut self, x: f64) {
        self.0.extend(x.to_le_bytes());
    }
}
struct In<'a>(Cursor<&'a [u8]>);
#[derive(Clone, Copy, Default)]
struct Contact {
    point: [f32; 3],
    flag: u8,
    surface: u8,
}
impl Contact {
    fn index(&self, size: f32, side: usize) -> usize {
        let pixel = |v: f32| (v / size * side as f32).clamp(0., (side - 1) as f32) as usize;
        pixel(self.point[2]) * side + pixel(self.point[0])
    }
}
impl<'a> In<'a> {
    fn wheels(&mut self) -> Result<([Contact; 4], [f32; 2])> {
        let mut contacts = [Contact::default(); 4];
        for contact in &mut contacts {
            contact.point = [self.f32()?, self.f32()?, self.f32()?];
            contact.flag = self.byte()?;
            contact.surface = self.byte()?;
            ensure!(contact.surface < 48, "Invalid replay contact material");
        }
        Ok((contacts, [self.f32()?, self.f32()?]))
    }
    fn byte(&mut self) -> Result<u8> {
        Ok(number::<1>(&mut self.0)?[0])
    }
    fn flag(&mut self) -> Result<bool> {
        let b = self.byte()?;
        ensure!(b <= 1, "Invalid replay flag");
        Ok(b != 0)
    }
    fn u64(&mut self) -> Result<u64> {
        Ok(u64::from_le_bytes(number(&mut self.0)?))
    }
    fn u16(&mut self) -> Result<u16> {
        Ok(u16::from_le_bytes(number(&mut self.0)?))
    }
    fn f32(&mut self) -> Result<f32> {
        let x = f32::from_le_bytes(number(&mut self.0)?);
        ensure!(x.is_finite(), "Nonfinite replay sample");
        Ok(x)
    }
    fn f64(&mut self) -> Result<f64> {
        let x = f64::from_le_bytes(number(&mut self.0)?);
        ensure!(x.is_finite(), "Nonfinite replay sample");
        Ok(x)
    }
    fn finish(self) -> Result<()> {
        ensure!(
            self.0.position() == self.0.get_ref().len() as u64,
            "Trailing replay observation"
        );
        Ok(())
    }
}

fn encode_frame(f: &Frame) -> Result<Vec<u8>> {
    ensure!(
        (1..=MAX_PLAYERS).contains(&f.count),
        "Invalid replay roster"
    );
    let mut o = Out::default();
    o.byte(f.count as u8);
    o.u64(f.source_tick);
    for x in [
        f.weather.cloud,
        f.weather.fog,
        f.weather.rain,
        f.weather.wetness,
    ] {
        o.f32(x);
    }
    o.flag(f.wave_countdown.is_some());
    o.u64(f.wave_countdown.map_or(0, |w| w.started_at_tick));
    o.byte(f.wave_countdown.map_or(0, |w| w.wave as u8));
    for i in 0..f.count {
        for (j, &x) in f.cars[i].values.iter().enumerate() {
            if j == 19 {
                continue;
            }
            if j == 24 {
                o.f64(x);
            } else {
                ensure!(
                    f64::from(x as f32).to_bits() == x.to_bits(),
                    "Replay sample lost native precision"
                );
                o.f32(x as f32);
            }
        }
        o.flag(f.braking[i]);
        o.byte(f.ai_skills[i].unwrap_or(255));
        o.byte(f.controllers[i]);
        o.flag(f.controller_ghosts[i]);
        let c = f.consumables[i];
        for x in [
            c.waiting,
            c.ghost,
            c.pit_ghost,
            c.wet_tyres,
            c.pit_limiter,
            f.servicing[i],
        ] {
            o.flag(x);
        }
        o.u16(c.pit_crew.map_or(u16::MAX, |x| x as u16));
        o.u64(c.pit_allocated_at_tick.unwrap_or(u64::MAX));
        o.u64(f.released_at[i].unwrap_or(u64::MAX));
        for x in [c.tyre_condition_raw, c.fuel_raw, c.damage_raw] {
            o.u16(x);
        }
        o.f64(c.runtime_mass);
        for x in f.wheel_water[i].wetness {
            o.f32(x);
        }
        for x in f.wheel_water[i].paved {
            o.flag(x);
        }
    }
    Ok(o.0)
}

fn frame_header(r: &mut In<'_>) -> Result<(usize, u64, crate::weather::Sample)> {
    let count = usize::from(r.byte()?);
    ensure!((1..=MAX_PLAYERS).contains(&count), "Invalid replay roster");
    let source_tick = r.u64()?;
    let weather = crate::weather::Sample {
        cloud: r.f32()?,
        fog: r.f32()?,
        rain: r.f32()?,
        wetness: r.f32()?,
    };
    weather.validate()?;
    Ok((count, source_tick, weather))
}

fn decode_frame(bytes: &[u8]) -> Result<Frame> {
    let mut r = In(Cursor::new(bytes));
    let (count, source_tick, weather) = frame_header(&mut r)?;
    let wave_present = r.flag()?;
    let started_at_tick = r.u64()?;
    let wave = usize::from(r.byte()?);
    ensure!(
        wave_present || started_at_tick == 0 && wave == 0,
        "Invalid absent countdown"
    );
    // The next wave counts from 1 up to the number of waves, which reaches
    // the car count when each car starts alone, as in a rally stage.
    ensure!(
        !wave_present || wave <= count && started_at_tick <= source_tick,
        "Invalid replay countdown"
    );
    let mut f = Frame {
        count,
        source_tick,
        weather,
        wave_countdown: wave_present.then_some(crate::physics::start_grid::WaveCountdown {
            started_at_tick,
            wave,
        }),
        cars: [State { values: [0.; 25] }; MAX_PLAYERS],
        braking: [false; MAX_PLAYERS],
        ai_skills: [None; MAX_PLAYERS],
        controllers: [0; MAX_PLAYERS],
        controller_ghosts: [false; MAX_PLAYERS],
        lapping: [0; MAX_PLAYERS],
        consumables: [Consumables::default(); MAX_PLAYERS],
        servicing: [false; MAX_PLAYERS],
        released_at: [None; MAX_PLAYERS],
        wheel_water: [Default::default(); MAX_PLAYERS],
    };
    for i in 0..count {
        for (j, x) in f.cars[i].values.iter_mut().enumerate() {
            *x = if j == 19 {
                source_tick as f64 / 100.
            } else if j == 24 {
                r.f64()?
            } else {
                f64::from(r.f32()?)
            };
        }
        ensure!(
            f.cars[i].values[20..24].iter().all(|&v| v >= 0.),
            "Negative replay wheel load"
        );
        f.braking[i] = r.flag()?;
        let skill = r.byte()?;
        ensure!(skill <= 200 || skill == 255, "Invalid replay skill");
        f.ai_skills[i] = (skill != 255).then_some(skill);
        f.controllers[i] = r.byte()?;
        ensure!(f.controllers[i] <= 2, "Invalid replay controller");
        f.controller_ghosts[i] = r.flag()?;
        let c = &mut f.consumables[i];
        c.waiting = r.flag()?;
        c.ghost = r.flag()?;
        c.pit_ghost = r.flag()?;
        c.wet_tyres = r.flag()?;
        c.pit_limiter = r.flag()?;
        f.servicing[i] = r.flag()?;
        let crew = r.u16()?;
        ensure!(
            crew == u16::MAX || (1..=255).contains(&crew),
            "Invalid replay pit crew"
        );
        c.pit_crew = (crew != u16::MAX).then_some(usize::from(crew));
        let at = r.u64()?;
        c.pit_allocated_at_tick = (at != u64::MAX).then_some(at);
        let at = r.u64()?;
        f.released_at[i] = (at != u64::MAX).then_some(at);
        c.tyre_condition_raw = r.u16()?;
        c.fuel_raw = r.u16()?;
        c.damage_raw = r.u16()?;
        c.runtime_mass = r.f64()?;
        ensure!(c.runtime_mass > 0., "Invalid replay mass");
        for x in &mut f.wheel_water[i].wetness {
            *x = r.f32()?;
            ensure!((0. ..=1.).contains(x), "Invalid wheel wetness");
        }
        for x in &mut f.wheel_water[i].paved {
            *x = r.flag()?;
        }
    }
    r.finish()?;
    Ok(f)
}

fn encode_tyre_choices(frame: &Frame) -> Result<Vec<u8>> {
    let mut out = Out::default();
    for car in &frame.consumables[..frame.count] {
        let choice = car.tyre_choice;
        let hold = choice.map_or(0, |c| c.hold);
        ensure!((-100..=100).contains(&hold), "Invalid replay tyre hold");
        out.flag(choice.is_some());
        out.flag(choice.is_some_and(|c| c.wet));
        out.byte(hold as u8);
    }
    Ok(out.0)
}

fn encode_blue_flags(frame: &Frame) -> Vec<u8> {
    let mut out = Out::default();
    for &mask in &frame.lapping[..frame.count] {
        out.0.extend(mask.to_le_bytes());
    }
    out.0
}

fn decode_blue_flags(bytes: &[u8], frame: &mut Frame) -> Result<()> {
    let mut input = In(Cursor::new(bytes));
    for mask in &mut frame.lapping[..frame.count] {
        *mask = u32::from_le_bytes(number(&mut input.0)?);
    }
    input.finish()?;
    ensure!(
        crate::physics::blue_flags::valid(&frame.lapping[..frame.count]),
        "Invalid replay blue flags"
    );
    Ok(())
}

fn decode_tyre_choices(bytes: &[u8], frame: &mut Frame) -> Result<()> {
    let mut input = In(Cursor::new(bytes));
    for car in &mut frame.consumables[..frame.count] {
        let present = input.flag()?;
        let wet = input.flag()?;
        let hold = input.byte()? as i8;
        ensure!(
            (-100..=100).contains(&hold) && (present || !wet && hold == 0),
            "Invalid replay tyre choice"
        );
        car.tyre_choice = present.then_some(crate::physics::tyres::Choice { wet, hold });
    }
    input.finish()
}

struct ViewParts<'a> {
    frame: &'a [u8],
    wheels: &'a [u8],
    scene: &'a [u8],
    ai: &'a [u8],
    race: &'a [u8],
    tyre_choices: Option<&'a [u8]>,
    blue_flags: Option<&'a [u8]>,
}

struct WheelSamples<'a> {
    frame: Frame,
    sound: SoundFrame,
    particles: crate::session::particles::Frame,
    material: &'a [u8],
    sampled: std::collections::BTreeMap<usize, u8>,
}

impl Schema {
    pub fn is_view(&self) -> bool {
        self.0.first().is_some_and(|(p, _)| p == FIELDS[0])
    }

    pub fn playback(world: &World) -> Result<Self> {
        use crate::reference::Bytes;
        let mut constants = constants::Constants::default();
        let mut put = |name: &str, data: Vec<u8>| {
            constants.fields.insert(
                name.into(),
                Bytes {
                    layout: "bytes".into(),
                    data,
                },
            );
        };
        put("/view/material", world.material.iter().copied().collect());
        put("/view/size", world.drawing.size.to_le_bytes().to_vec());
        put("/view/water", world.water.to_le_bytes().to_vec());
        put("/view/cell", world.drawing.cell.to_le_bytes().to_vec());
        let guidance = world.gr2_ai.as_ref().map_or_else(Guidance::default, |ai| {
            let point = |p: [f32; 2]| {
                [
                    p[0],
                    world.heightmap.height([p[0], 0., p[1]], true) + 0.16,
                    -p[1],
                ]
            };
            Guidance {
                sections: ai
                    .route
                    .corridor
                    .sections
                    .iter()
                    .zip(&ai.route.samples)
                    .map(|(s, p)| [point(s.left), point(s.right), point(p.position)])
                    .collect(),
            }
        });
        put("/view/guidance", encode_typed(&guidance)?);
        Ok(Self(
            FIELDS
                .iter()
                .map(|p| ((*p).into(), "bytes".into()))
                .chain([TYRE_CHOICES, BLUE_FLAGS].map(|p| (p.into(), "bytes".into())))
                .collect(),
            Default::default(),
            Arc::new(constants::Constants::from_fields(constants.fields)?),
        ))
    }

    pub fn capture_view(
        &self,
        world: &World,
        frame: &Frame,
        race: &impl serde::Serialize,
    ) -> Result<Vec<u8>> {
        ensure!(self.is_view(), "Expected playback schema");
        ensure!(
            frame.count == world.cars.len() && frame.source_tick == world.tick,
            "Replay observation identity differs"
        );
        let mut image = Vec::new();
        blob(&mut image, &encode_frame(frame)?)?;
        let mut wheels = Out::default();
        wheels.f32(world.impact);
        for car in &world.cars {
            for wheel in 0..4 {
                for x in car.point(wheel) {
                    wheels.f32(x);
                }
                wheels.byte(car.state.raw[0xe4 + wheel]);
                let p = car.point(wheel);
                let side = world.surface_side();
                let x =
                    (p[0] / world.drawing.size * side as f32).clamp(0., (side - 1) as f32) as usize;
                let z =
                    (p[2] / world.drawing.size * side as f32).clamp(0., (side - 1) as f32) as usize;
                wheels.byte(world.material[z * side + x]);
            }
            for offset in [0xbc, 0xc0] {
                wheels.f32(car.state.get(offset));
            }
        }
        blob(&mut image, &wheels.0)?;
        let scene =
            crate::session::scene::Scene::from_records(world.objects.iter(), &world.pits, 0, 0);
        blob(
            &mut image,
            &encode_typed(&super::stored::Scene::capture(&scene))?,
        )?;
        // Arrays keep field names out of the per-tick AI stream.
        let mut ai = Out::default();
        for d in drivers(world) {
            ai.flag(d.is_some());
            let d = d.unwrap_or_default();
            for x in [
                d.target[0],
                d.target[1],
                d.target_height,
                d.clearance,
                d.target_speed,
                d.free_speed,
                d.progress,
                d.lateral_error,
                d.traffic_offset,
                d.traffic_lane,
            ] {
                ai.f32(x);
            }
            ai.byte(d.traffic_target.map_or(255, |x| x as u8));
            for x in [d.boundary_active, d.defending, d.recovering] {
                ai.flag(x);
            }
            for x in [d.pit_phase, d.consistency, d.mistake] {
                ai.byte(x);
            }
        }
        blob(&mut image, &ai.0)?;
        for (path, layout) in self.0.iter().skip(FIELDS.len()) {
            ensure!(
                layout == "bytes",
                "Cannot capture unknown optional replay observation"
            );
            match path.as_str() {
                TYRE_CHOICES => blob(&mut image, &encode_tyre_choices(frame)?)?,
                BLUE_FLAGS => blob(&mut image, &encode_blue_flags(frame))?,
                _ => anyhow::bail!("Cannot capture unknown optional replay observation"),
            }
        }
        blob(&mut image, &encode_typed(race)?)?;
        Ok(image)
    }

    fn view_parts<'a>(&self, image: &'a [u8]) -> Result<ViewParts<'a>> {
        let mut c = Cursor::new(image);
        let mut selected = [None; 4];
        let mut tyre_choices = None;
        let mut blue_flags = None;
        for (path, layout) in &self.0 {
            let data = slice(&mut c)?;
            if let Some(slot) = FIELDS.iter().position(|p| *p == path) {
                ensure!(
                    layout == "bytes" && selected[slot].replace(data).is_none(),
                    "Invalid replay observation layout"
                );
            } else if path == TYRE_CHOICES {
                ensure!(
                    layout == "bytes" && tyre_choices.replace(data).is_none(),
                    "Invalid replay tyre choice layout"
                );
            } else if path == BLUE_FLAGS {
                ensure!(
                    layout == "bytes" && blue_flags.replace(data).is_none(),
                    "Invalid replay blue flag layout"
                );
            } else {
                ensure!(
                    path.starts_with("/view/optional/"),
                    "Unknown required replay observation"
                );
            }
        }
        let parts = ViewParts {
            frame: selected[0].context("Missing replay frame")?,
            wheels: selected[1].context("Missing replay wheel observations")?,
            scene: selected[2].context("Missing replay scene")?,
            ai: selected[3].context("Missing replay diagnostics")?,
            race: slice(&mut c)?,
            tyre_choices,
            blue_flags,
        };
        ensure!(c.position() == image.len() as u64, "Trailing replay image");
        Ok(parts)
    }
    pub fn view_drivers(&self, image: &[u8]) -> Result<Vec<Option<Driver>>> {
        let parts = self.view_parts(image)?;
        let count = decode_frame(parts.frame)?.count;
        let mut r = In(Cursor::new(parts.ai));
        let mut result = Vec::with_capacity(count);
        for _ in 0..count {
            let present = r.flag()?;
            let mut d = Driver {
                target: [r.f32()?, r.f32()?],
                target_height: r.f32()?,
                clearance: r.f32()?,
                target_speed: r.f32()?,
                free_speed: r.f32()?,
                progress: r.f32()?,
                lateral_error: r.f32()?,
                traffic_offset: r.f32()?,
                traffic_lane: r.f32()?,
                ..Default::default()
            };
            let target = r.byte()?;
            ensure!(
                target == 255 || usize::from(target) < count,
                "Invalid AI target"
            );
            d.traffic_target = (target != 255).then_some(usize::from(target));
            d.boundary_active = r.flag()?;
            d.defending = r.flag()?;
            d.recovering = r.flag()?;
            d.pit_phase = r.byte()?;
            d.consistency = r.byte()?;
            d.mistake = r.byte()?;
            ensure!(
                d.pit_phase <= 6
                    && d.consistency <= 10
                    && d.mistake <= 3
                    && d.target_speed >= 0.
                    && d.free_speed >= 0.,
                "Invalid AI replay observation"
            );
            result.push(present.then_some(d));
        }
        r.finish()?;
        Ok(result)
    }
    pub fn view_guidance(&self) -> Result<Guidance> {
        let g: Guidance = decode_typed(
            &self
                .2
                .fields
                .get("/view/guidance")
                .context("Missing replay guidance")?
                .data,
        )?;
        ensure!(
            g.sections.len() <= 1_000_000
                && g.sections.iter().flatten().flatten().all(|x| x.is_finite()),
            "Invalid replay guidance"
        );
        Ok(g)
    }
    // A history pass only needs the car and wheel samples. Decode scenery
    // and race state once for the displayed tick, not for each prior emission.
    fn wheel_samples(
        &self,
        parts: &ViewParts<'_>,
        roster: &Roster,
        tick: u64,
        generation: u64,
        sample_material: bool,
    ) -> Result<WheelSamples<'_>> {
        let mut frame = decode_frame(parts.frame)?;
        if let Some(bytes) = parts.tyre_choices {
            decode_tyre_choices(bytes, &mut frame)?;
        }
        if let Some(bytes) = parts.blue_flags {
            decode_blue_flags(bytes, &mut frame)?;
        }
        ensure!(
            frame.count == roster.ids.len(),
            "Replay frame roster differs"
        );
        let constant = |p: &str| -> Result<&[u8]> {
            Ok(&self
                .2
                .fields
                .get(p)
                .with_context(|| format!("Missing replay constant {p}"))?
                .data)
        };
        let float = |p: &str| -> Result<f32> {
            let x = f32::from_le_bytes(constant(p)?.try_into()?);
            ensure!(x.is_finite(), "Invalid replay constant");
            Ok(x)
        };
        let material = constant("/view/material")?;
        let mut r = In(Cursor::new(parts.wheels));
        let impact = r.f32()?;
        let mut cars = Vec::with_capacity(frame.count);
        let mut particles = crate::session::particles::Frame::from_records(&[], generation, tick);
        let mut sampled = std::collections::BTreeMap::new();
        let size = float("/view/size")?;
        let cell = float("/view/cell")?;
        let side = material.len().isqrt();
        for slot in 0..frame.count {
            let mut car = Vehicle {
                state: CarRecord::default(),
                definition: roster.definitions[slot].clone(),
            };
            for i in 0..19 {
                car.state
                    .set(0x58 + i * 4, frame.cars[slot].values[i] as f32);
            }
            let (contacts, slip) = r.wheels()?;
            for (wheel, contact) in contacts.iter().enumerate() {
                car.set_point(wheel, contact.point);
                car.state.raw[0xe4 + wheel] = contact.flag;
                if sample_material {
                    sampled.insert(contact.index(size, side), contact.surface);
                }
            }
            car.state.set(0xbc, slip[0]);
            car.state.set(0xc0, slip[1]);
            let surfaces = contacts.map(|c| c.surface);
            bursts::observe(&frame, slot, &car, surfaces, cell, &mut particles.items);
            cars.push(car);
        }
        r.finish()?;
        particles.validate(generation, tick)?;
        Ok(WheelSamples {
            frame,
            particles,
            material,
            sampled,
            sound: SoundFrame {
                cars,
                impact,
                water: float("/view/water")?,
                cell,
            },
        })
    }
    pub(super) fn observe_view<R: serde::de::DeserializeOwned>(
        &self,
        image: &[u8],
        roster: &Roster,
        tick: u64,
        generation: u64,
        material_delta: Option<Material>,
    ) -> Result<Observation<R>> {
        let parts = self.view_parts(image)?;
        let WheelSamples {
            frame,
            particles,
            material,
            sampled,
            sound,
        } = self.wheel_samples(
            &parts,
            roster,
            tick,
            generation,
            !matches!(material_delta, Some(Material::Pages(_))),
        )?;
        let scene = decode_typed::<super::stored::Scene>(parts.scene)?.restore(generation, tick);
        scene.validate(generation, tick)?;
        let local_water = self
            .2
            .view_water
            .as_ref()
            .context("Missing replay water presentation")?
            .clone();
        let material = match material_delta {
            Some(pages @ Material::Pages(_)) => pages,
            Some(Material::Delta { from_tick, .. }) => Material::Delta {
                from_tick,
                changes: sampled.into_iter().collect(),
            },
            _ => {
                let mut cells = material.to_vec();
                for (i, m) in sampled {
                    cells[i] = m;
                }
                Material::Full(cells)
            }
        };
        Ok(Observation {
            frame,
            race: decode_typed(parts.race)?,
            scene,
            particles,
            local_water,
            material,
            sound,
        })
    }

    pub(super) fn view_history<'a>(
        &'a self,
        image: &[u8],
        roster: &Roster,
    ) -> Result<HistoryObservation<'a>> {
        let parts = self.view_parts(image)?;
        let o = self.wheel_samples(&parts, roster, 0, 0, false)?;
        Ok(HistoryObservation {
            impacts: Some(ImpactFrame::new(&o.frame, &o.sound)),
            cars: o.frame.cars[..o.frame.count]
                .iter()
                .map(|s| s.values)
                .collect(),
            wetness: o.frame.weather.wetness,
            wheel_water: o.frame.wheel_water[..o.frame.count].to_vec(),
            material: HistoryMaterial::Flat(o.material),
            particles: o.particles.items,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            let root =
                std::env::temp_dir().join(format!("replay-view-{}", crate::profiles::new_id()));
            fs::create_dir(&root).unwrap();
            Self(root)
        }
        fn session(&self, ai: bool) -> crate::session::Session {
            let root = PathBuf::from(env!("GAME_ROOT"));
            let car = root.join("assets/cars/RR/ReverseRally.car");
            let roster = self.0.join("roster.json");
            let second = if ai {
                json!({"name":"AI","car":car,"car_index":0,"controller":"ai","skill":100})
            } else {
                json!({"name":"Human 2","car":car,"car_index":0,"controller":"human","input_slot":1})
            };
            fs::write(&roster,serde_json::to_vec(&json!([
                {"name":"Human","car":car,"car_index":0,"controller":"human","input_slot":0},second
            ])).unwrap()).unwrap();
            crate::session::Session::new(
                &json!({"roster":roster,"track":root.join("assets/tracks/RR/Aragon.track"),
                "palette":root.join("assets/palettes/RR/ReverseRally.pal"),"no_scenery":true}),
                &self.0,
            )
            .unwrap()
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }

    #[test]
    fn replay_skids_survive_long_seeks_and_reverse_without_marks_from_the_future() {
        let fixture = Fixture::new();
        let mut session = fixture.session(false);
        let world = &mut session.world;
        let side = world.surface_side();
        let centre = (side + 1) * (side / 2);
        world.material.fill(2);
        world.material[centre + 1] = 28;
        world.material[centre - 1] = 16;
        let schema = Schema::playback(world).unwrap();
        let initial = schema.capture(world, &Value::Null).unwrap();
        let header = json!({"compatibility":COMPATIBILITY,"roster":world.ids.iter().zip(&world.cars)
            .map(|(id,c)|json!({"id":id,"definition_hex":crate::assets::hex(&c.definition.raw)})).collect::<Vec<_>>()});
        let path = fixture.0.join("skids.rrr");
        let mut writer =
            Writer::playback_session(&path, header, initial, schema.clone(), false).unwrap();
        let p = world.drawing.size / 2.;
        let car = &mut world.cars[0];
        let away = car.point(0);
        car.state.raw[0xe4] = 0;
        car.state.set(0xbc, 20.);
        for tick in 1..=1200 {
            world.tick = tick;
            if matches!(tick, 5 | 1199) {
                world.cars[0].set_point(0, [p, 0., p]);
                world.material[centre] = if tick == 5 { 5 } else { 7 };
            } else {
                world.cars[0].set_point(0, away);
            }
            writer
                .push_blocking(
                    tick,
                    schema.capture(world, &Value::Null).unwrap(),
                    json!({}),
                )
                .unwrap();
        }
        writer.finish("completed").unwrap();

        let mut reader = Reader::open(&path).unwrap();
        let mut direct = reader.fork().unwrap();
        for tick in 1..=1200 {
            reader.seek_playback(tick, 1., &|| false).unwrap();
        }
        let expected = reader.observation_since(1, 1199).unwrap().material;
        let visits = std::cell::Cell::new(0);
        assert!(
            !direct
                .seek_playback(1200, 1., &|| {
                    visits.set(visits.get() + 1);
                    visits.get() == 40
                })
                .unwrap()
        );
        direct.seek_playback(1200, 1., &|| false).unwrap();
        assert_eq!(direct.observation(1).unwrap().material, expected);
        // A complete or interrupted scan keeps the cursor still. The
        // next seek uses the nearest finished checkpoint or partial prefix.
        for stop in [620, 1200] {
            let mut warm = Reader::open(&path).unwrap();
            let visits = std::cell::Cell::new(0);
            warm.warm_playback_surface(1200, 1., &|| {
                visits.set(visits.get() + 1);
                visits.get() > stop + 1
            })
            .unwrap();
            assert_eq!(warm.tick, 0);
            visits.set(0);
            warm.seek_playback(1150, 1., &|| {
                visits.set(visits.get() + 1);
                false
            })
            .unwrap();
            // The complete scan starts at checkpoint 1000, the interrupted
            // scan continues directly from 620.
            assert_eq!(visits.get(), if stop == 1200 { 150 } else { 530 });
            warm.seek_playback(1200, 1., &|| false).unwrap();
            assert_eq!(warm.observation(1).unwrap().material, expected);
        }
        let mut fork = direct.fork().unwrap();
        for (tick, shade) in [(1198, 5), (4, 2), (5, 5), (1150, 5), (1200, 7), (0, 2)] {
            fork.seek_playback(tick, 1., &|| false).unwrap();
            let Material::Pages(cells) = fork.observation(1).unwrap().material else {
                panic!("Missing accumulated replay surface");
            };
            assert_eq!(cells[centre], shade, "tick {tick}");
            assert_eq!(cells[centre + side], shade, "tyre width at {tick}");
            assert_eq!(cells[centre + 1], 28);
            assert_eq!(cells[centre - 1], 16);
        }
        assert_eq!(direct.observation(1).unwrap().material, expected);
    }

    #[test]
    fn replay_ruts_cover_loaded_footprints_and_restore_wear_on_reverse() {
        let fixture = Fixture::new();
        let mut session = fixture.session(false);
        let world = &mut session.world;
        let side = world.surface_side();
        let p = world.drawing.size / 2.;
        let centre = (side + 1) * (side / 2);
        let materials = [8, 16, 20, 24];
        world.material.fill(2);
        for (wheel, value) in materials.into_iter().enumerate() {
            let offset = wheel * 32;
            let x = p + offset as f32 * world.drawing.size / side as f32;
            world.cars[0].set_point(wheel, [x, 0., p]);
            world.cars[0].state.raw[0xe4 + wheel] = 0;
            for row in 0..=12 {
                for col in 0..=12 {
                    world.material[centre + offset + row * side + col - 6 * (side + 1)] = value;
                }
            }
            world.material[centre + offset - 1] = 28;
        }
        let mut frame = Frame::from_world(world).unwrap();
        frame.consumables[0].waiting = false;
        frame.cars[0].values[3] = 25.;
        frame.cars[0].values[20..24].fill(1.);
        let schema = Schema::playback(world).unwrap();
        let initial = schema.capture_view(world, &frame, &Value::Null).unwrap();
        let header = json!({"compatibility":COMPATIBILITY,"roster":world.ids.iter().zip(&world.cars)
            .map(|(id,c)|json!({"id":id,"definition_hex":crate::assets::hex(&c.definition.raw)})).collect::<Vec<_>>()});
        let path = fixture.0.join("ruts.rrr");
        let mut writer =
            Writer::playback_session(&path, header, initial, schema.clone(), false).unwrap();
        // Front grass contact slides, rear sand and snow roll without slip.
        world.cars[0].state.set(0xbc, 40.);
        world.cars[0].state.set(0xc0, 0.);
        for tick in 1..=12 {
            world.tick = tick;
            frame.source_tick = tick;
            writer
                .push_blocking(
                    tick,
                    schema.capture_view(world, &frame, &Value::Null).unwrap(),
                    json!({}),
                )
                .unwrap();
        }
        writer.finish("completed").unwrap();
        let mut reader = Reader::open(&path).unwrap();
        let mut forward = Vec::new();
        for tick in 0..=12 {
            reader.seek_playback(tick, 1., &|| false).unwrap();
            let Material::Pages(cells) = reader.observation(0).unwrap().material else {
                panic!("Missing replay surface");
            };
            for (wheel, value) in materials.into_iter().enumerate() {
                let i = centre + wheel * 32;
                assert_eq!(cells[i], value, "Recorded centre wins");
                assert_eq!(cells[i - 1], 28, "Paint is preserved");
                if tick == 12 {
                    assert!(cells[i + side] > value, "No rut on material {value}");
                    assert!(cells[i + side] < if value == 8 { 16 } else { value + 4 });
                }
            }
            forward.push(cells);
        }
        for tick in [7, 8, 9, 3, 0, 12] {
            reader.seek_playback(tick, 1., &|| false).unwrap();
            assert_eq!(reader.view_surface().unwrap().0, &forward[tick as usize]);
        }
    }

    #[test]
    fn replay_restores_loose_grains_and_rain_washes_out_loaded_paved_tracks() {
        let fixture = Fixture::new();
        let mut session = fixture.session(false);
        let world = &mut session.world;
        let side = world.surface_side();
        let centre = (side + 1) * (side / 2);
        world.material.fill(2);
        world.material[centre] = 43;
        let p = world.drawing.size / 2.;
        let road = [p, 0., p + 6.];
        let deck = [p, 0., p + 12.];
        let car = &mut world.cars[0];
        let away = car.point(0);
        car.set_point(0, [p, 0., p]);
        car.set_point(1, road);
        car.set_point(2, deck);
        car.state.raw[0xe4..0xe7].copy_from_slice(&[0, 0, 2]);
        let mut frame = Frame::from_world(world).unwrap();
        frame.consumables[0].waiting = false;
        frame.weather.wetness = 0.65;
        frame.weather.rain = 0.;
        frame.cars[0].values[3] = 70.;
        frame.cars[0].values[18] = 0.;
        frame.cars[0].values[20..23].fill(1.);
        frame.wheel_water[0].paved = [false, true, true, false];
        let schema = Schema::playback(world).unwrap();
        let initial = schema.capture_view(world, &frame, &Value::Null).unwrap();
        let header = json!({"compatibility":COMPATIBILITY,"roster":world.ids.iter().zip(&world.cars)
            .map(|(id,c)|json!({"id":id,"definition_hex":crate::assets::hex(&c.definition.raw)})).collect::<Vec<_>>()});
        let path = fixture.0.join("surface.rrr");
        let mut writer =
            Writer::playback_session(&path, header, initial, schema.clone(), false).unwrap();
        world.cars[0].set_point(0, away);
        frame.cars[0].values[3] = 0.;
        frame.weather.rain = 1.;
        for tick in 1..=100 {
            world.tick = tick;
            frame.source_tick = tick;
            writer
                .push_blocking(
                    tick,
                    schema.capture_view(world, &frame, &Value::Null).unwrap(),
                    json!({}),
                )
                .unwrap();
        }
        writer.finish("completed").unwrap();

        let mut reader = Reader::open(&path).unwrap();
        reader.seek_playback(1, 1., &|| false).unwrap();
        let observed = reader.observation(0).unwrap();
        let Material::Pages(cells) = &observed.material else {
            panic!("Missing replay surface")
        };
        assert_eq!(cells[centre], 16);
        assert!((1..=70).any(|dx| cells[centre + dx] == 41));
        let dry = observed.local_water.sample(0, road, 0.65);
        assert!(dry < 0.65);
        assert_eq!(observed.local_water.sample(0, deck, 0.65), 0.65);
        reader.seek_playback(100, 1., &|| false).unwrap();
        assert!(
            reader
                .observation(0)
                .unwrap()
                .local_water
                .sample(0, road, 0.65)
                > dry
        );
        reader.seek_playback(0, 1., &|| false).unwrap();
        let initial = reader.observation(0).unwrap();
        let Material::Pages(cells) = initial.material else {
            panic!("Missing replay surface")
        };
        assert_eq!(cells[centre], 43);
        assert_eq!(initial.local_water.sample(0, road, 0.65), 0.65);
        reader.seek_playback(1, 1., &|| false).unwrap();
        let again = reader.observation(0).unwrap();
        assert_eq!(again.material, observed.material);
        assert_eq!(again.local_water.sample(0, road, 0.65), dry);

        // A seek must sample the displaced grain for dust from its first
        // appearance onwards, even when starting the history in mid-replay.
        let Material::Pages(cells) = &again.material else {
            unreachable!()
        };
        let grain = (centre + 1..=centre + 70)
            .find(|&i| cells[i] == 41)
            .unwrap();
        let mut seek = Reader::open(&path).unwrap();
        for range in [90..95, 0..3, 1..2] {
            let mut visits = 0;
            assert!(
                seek.visit_playback_history(range.clone(), 1., &|| false, |tick, sample| {
                    let HistoryMaterial::Pages(map) = sample.material else {
                        panic!("Dust was sampled on the initial map");
                    };
                    assert_eq!(map[grain], if tick == 0 { 2 } else { 41 });
                    assert_eq!(map[centre], if tick == 0 { 43 } else { 16 });
                    visits += 1;
                })
                .unwrap()
            );
            assert_eq!(visits, range.count());
        }
    }

    #[test]
    fn replay_impacts_need_a_new_hit_and_follow_the_strongest_velocity_change() {
        let fixture = Fixture::new();
        let session = fixture.session(false);
        let mut frame = Frame::from_world(&session.world).unwrap();
        let mut sound = SoundFrame {
            cars: session.world.cars.clone(),
            impact: 0.,
            cell: 0.2,
            water: 0.,
        };
        frame.consumables[1].waiting = false;
        let car = &mut sound.cars[1];
        car.state.set_vec(0x58, [20., 0., 40.]);
        car.state.set_vec(0x64, [30., 0., 0.]);
        let before = ImpactFrame::new(&frame, &sound);
        sound.cars[1].state.set_vec(0x64, [-2., 0., 0.]);
        assert!(ImpactFrame::new(&frame, &sound).burst(&before, 7).is_none());
        sound.impact = 500. * 10_000. * frame.consumables[1].runtime_mass as f32;
        let after = ImpactFrame::new(&frame, &sound);
        let hit = after.burst(&before, 7).unwrap();
        assert_eq!(hit.kind, 2);
        assert!(hit.remaining > 25);
        assert!((240..256).contains(&hit.slot));
        assert!(hit.position[0] > 20.);
        assert_eq!(hit.velocity, [-2., 0., 0.]);
        assert!(after.burst(&after, 8).is_none());
        assert!(before.burst(&after, 6).is_none());
    }

    #[test]
    fn replay_view_keeps_wet_contacts_without_duplicate_particle_clouds() {
        let fixture = Fixture::new();
        let mut session = fixture.session(false);
        session.world.tick = 123;
        let schema = Schema::playback(&session.world).unwrap();
        let roster = Roster::from_drivers(&session.metadata.roster).unwrap();
        let mut frame = Frame::from_world(&session.world).unwrap();
        frame.consumables[0].waiting = false;
        frame.cars[0].values[3] = 20.;
        frame.cars[0].values[20..24].fill(1.);
        frame.wheel_water[0].wetness = [0.5; 4];
        frame.wheel_water[0].paved = [true; 4];
        let image = schema
            .capture_view(&session.world, &frame, &Value::Null)
            .unwrap();

        let observed: Observation = schema.observe_view(&image, &roster, 12, 3, None).unwrap();
        assert_eq!(observed.frame, frame);
        observed.particles.validate(3, 12).unwrap();
        assert!(observed.particles.items.is_empty());

        let history = schema.view_history(&image, &roster).unwrap();
        assert_eq!(history.wheel_water, &frame.wheel_water[..frame.count]);
        assert!(history.particles.is_empty());
    }

    #[test]
    fn replay_bursts_follow_load_slip_material_water_and_damage() {
        let fixture = Fixture::new();
        let session = fixture.session(false);
        let mut car = session.world.cars[0].clone();
        car.state.set_vec(0x64, [0., 0., 18.]);
        car.state.set(0xa0, 20.);
        car.state.set(0xbc, 40.);
        car.state.set(0xc0, 40.);
        car.state.raw[0xe4..0xe8].fill(0);
        let mut frame = Frame::from_world(&session.world).unwrap();
        frame.cars[0].values[20..24].fill(1.);
        frame.consumables[0].waiting = false;
        let collect = |mut f: Frame, car: &Vehicle, surfaces| {
            let mut items = Vec::new();
            for tick in 1..=300 {
                f.source_tick = tick;
                bursts::observe(&f, 0, car, surfaces, 0.2, &mut items);
            }
            items
        };
        let mixed = collect(frame, &car, [1, 12, 16, 24]);
        assert_eq!(mixed, collect(frame, &car, [1, 12, 16, 24]));
        for (wheel, kind) in [3, 4, 5, 7].into_iter().enumerate() {
            assert!(
                mixed
                    .iter()
                    .any(|p| p.kind == kind && p.position == car.point(wheel).map(f64::from))
            );
        }
        assert!(mixed.iter().all(|p| matches!(p.kind, 3..=5 | 7)));
        frame.wheel_water[0].wetness = [1.; 4];
        assert!(collect(frame, &car, [1; 4]).is_empty());
        frame.wheel_water[0].wetness = [0.; 4];
        car.state.set(0xbc, 0.);
        car.state.set(0xc0, 0.);
        assert!(collect(frame, &car, [1; 4]).is_empty());
        assert!(collect(frame, &car, [16; 4]).iter().any(|p| p.kind == 5));
        car.state.raw[0xe4..0xe8].fill(2);
        assert!(collect(frame, &car, [16; 4]).is_empty());
        car.state.raw[0xe4..0xe8].fill(0);
        frame.cars[0].values[20..24].fill(0.);
        frame.consumables[0].damage_raw = 4999;
        assert!(collect(frame, &car, [16; 4]).is_empty());
        frame.consumables[0].damage_raw = 60000;
        let smoke = collect(frame, &car, [16; 4]);
        assert!(!smoke.is_empty() && smoke.len() < 300);
        assert!(smoke.iter().all(|p| p.kind == 0));
        car.state.set(0xa0, -20.);
        assert_eq!(smoke, collect(frame, &car, [16; 4]));
        frame.consumables[0].waiting = true;
        assert!(collect(frame, &car, [16; 4]).is_empty());
    }

    #[test]
    fn replay_bursts_match_seek_history_and_fit_the_pool_on_a_full_grid() {
        let fixture = Fixture::new();
        let mut session = fixture.session(false);
        let roster = Roster::from_drivers(&session.metadata.roster).unwrap();
        let car = &mut session.world.cars[0];
        car.state.set(0xbc, 50.);
        car.state.set(0xc0, 50.);
        car.state.raw[0xe4..0xe8].fill(0);
        session.world.tick = 123;
        let schema = Schema::playback(&session.world).unwrap();
        let mut frame = Frame::from_world(&session.world).unwrap();
        frame.cars[0].values[20..24].fill(1.);
        frame.consumables[0].waiting = false;
        let image = schema
            .capture_view(&session.world, &frame, &Value::Null)
            .unwrap();
        let observation: Observation = schema.observe_view(&image, &roster, 12, 3, None).unwrap();
        let history = schema.view_history(&image, &roster).unwrap();
        assert!(!observation.particles.items.is_empty());
        assert_eq!(history.particles, observation.particles.items);

        frame.count = MAX_PLAYERS;
        let mut pool = crate::session::particles::Frame::from_records(&[], 3, 12);
        for slot in 0..frame.count {
            frame.cars[slot].values[20..24].fill(1.);
            frame.consumables[slot].damage_raw = 60000;
            bursts::observe(
                &frame,
                slot,
                &session.world.cars[0],
                [12; 4],
                0.01,
                &mut pool.items,
            );
        }
        pool.validate(3, 12).unwrap();
        assert!(pool.items.len() >= 4 * MAX_PLAYERS);
    }

    #[test]
    fn replay_view_preserves_every_observation_and_never_changes_the_world() {
        let fixture = Fixture::new();
        let mut session = fixture.session(true);
        let schema = Schema::playback(&session.world).unwrap();
        let roster = Roster {
            ids: session.world.ids.clone(),
            definitions: session
                .world
                .cars
                .iter()
                .map(|c| c.definition.clone())
                .collect(),
        };
        for tick in 0..80 {
            let before = session.world.clone();
            let expected = Frame::from_world(&session.world).unwrap();
            let image = schema
                .capture_view(&session.world, &expected, &json!({"elapsed":tick}))
                .unwrap();
            let actual: Observation = schema.observe_view(&image, &roster, tick, 9, None).unwrap();
            assert_eq!(actual.frame, expected);
            assert_eq!(actual.race, json!({"elapsed":tick}));
            let debug = schema.view_drivers(&image).unwrap();
            assert!(debug[0].is_none());
            assert_eq!(
                debug[1].as_ref().unwrap().target,
                session.world.gr2_ai.as_ref().unwrap().drivers[1].target
            );
            for (actual, expected) in actual.sound.cars.iter().zip(&session.world.cars) {
                for wheel in 0..4 {
                    assert_eq!(
                        actual.point(wheel).map(f32::to_bits),
                        expected.point(wheel).map(f32::to_bits)
                    );
                }
            }
            crate::assert_same_fields!(session.world, before, "{tick}");
            crate::physics::step::advance_observed(
                &mut session.world,
                &[[true, false, false, false], [false; 4]],
                None,
            )
            .unwrap();
        }
    }

    #[test]
    fn replay_view_playback_ignores_ai_build_identity_and_cannot_resume() {
        let fixture = Fixture::new();
        let session = fixture.session(true);
        let schema = Schema::playback(&session.world).unwrap();
        let initial = schema.capture(&session.world, &Value::Null).unwrap();
        let header = json!({"compatibility":"unrelated-ai-and-physics-version/another-target",
            "metadata":{"game_version":"old alpha"},"roster":session.world.ids.iter().zip(&session.world.cars)
                .map(|(id,c)|json!({"id":id,"definition_hex":crate::assets::hex(&c.definition.raw)})).collect::<Vec<_>>()});
        let path = fixture.0.join("recording.rrr");
        Writer::playback_session(&path, header, initial, schema, false)
            .unwrap()
            .finish("completed")
            .unwrap();
        let reader = Reader::open_verified(&path).unwrap();
        assert_eq!(
            reader.observation(5).unwrap().frame,
            Frame::from_world(&session.world).unwrap()
        );
        assert!(
            reader
                .continuation()
                .unwrap_err()
                .to_string()
                .contains("cannot resume")
        );
    }

    #[test]
    fn replay_view_frame_is_lossless_bounded_and_accepts_optional_fields() {
        let fixture = Fixture::new();
        let session = fixture.session(false);
        let mut frame = Frame::from_world(&session.world).unwrap();
        frame.cars[0].values[3] = -0.;
        let encoded = encode_frame(&frame).unwrap();
        assert_eq!(
            decode_frame(&encoded).unwrap().cars[0].values[3].to_bits(),
            (-0_f64).to_bits()
        );
        for end in 0..encoded.len() {
            assert!(decode_frame(&encoded[..end]).is_err());
        }
        let mut bad = encoded.clone();
        bad[0] = 255;
        assert!(decode_frame(&bad).is_err());
        let mut schema = Schema::playback(&session.world).unwrap();
        let mut image = schema.capture(&session.world, &Value::Null).unwrap();
        image.truncate(image.len() - 5);
        blob(&mut image, b"future diagnostic").unwrap();
        blob(&mut image, &encode_typed(&Value::Null).unwrap()).unwrap();
        schema
            .0
            .push(("/view/optional/new_debug_value".into(), "bytes".into()));
        assert!(schema.view_drivers(&image).is_ok());
    }

    #[test]
    fn replay_view_preserves_manual_tyre_choices_and_accepts_the_original_v1_layout() {
        let fixture = Fixture::new();
        let session = fixture.session(false);
        let schema = Schema::playback(&session.world).unwrap();
        let roster = Roster {
            ids: session.world.ids.clone(),
            definitions: session
                .world
                .cars
                .iter()
                .map(|c| c.definition.clone())
                .collect(),
        };
        let mut frame = Frame::from_world(&session.world).unwrap();
        frame.servicing[0] = true;
        for wet in [false, true] {
            for hold in [-100, -67, 0, 51, 100] {
                frame.consumables[0].tyre_choice =
                    Some(crate::physics::tyres::Choice { wet, hold });
                let image = schema
                    .capture_view(&session.world, &frame, &Value::Null)
                    .unwrap();
                let observed: Observation =
                    schema.observe_view(&image, &roster, 0, 0, None).unwrap();
                assert_eq!(observed.frame, frame);
            }
        }
        let encoded = encode_tyre_choices(&frame).unwrap();
        for end in 0..encoded.len() {
            let mut decoded = frame;
            assert!(decode_tyre_choices(&encoded[..end], &mut decoded).is_err());
        }
        for (offset, invalid) in [(0, 2), (1, 2), (2, 101), (2, (-101_i8) as u8), (0, 0)] {
            let mut bytes = encoded.clone();
            bytes[offset] = invalid;
            let mut decoded = frame;
            assert!(decode_tyre_choices(&bytes, &mut decoded).is_err());
        }
        let mut original_schema = schema;
        original_schema.0.retain(|(path, _)| path != TYRE_CHOICES);
        let image = original_schema
            .capture_view(&session.world, &frame, &Value::Null)
            .unwrap();
        let observed: Observation = original_schema
            .observe_view(&image, &roster, 0, 0, None)
            .unwrap();
        frame.consumables[0].tyre_choice = None;
        assert_eq!(observed.frame, frame);
    }

    /// A full image whose material field is empty is refused before wheel
    /// water reads the surface.
    #[test]
    fn full_images_without_material_cells_are_refused() {
        let fixture = Fixture::new();
        let session = fixture.session(false);
        let schema = Schema::new(&session.world);
        let roster = Roster {
            ids: session.world.ids.clone(),
            definitions: session
                .world
                .cars
                .iter()
                .map(|c| c.definition.clone())
                .collect(),
        };
        let image = schema.capture(&session.world, &Value::Null).unwrap();
        let observed: Result<Observation> = schema.observe_typed(&image, &roster, 0, 0);
        assert!(observed.is_ok());
        let mut cursor = std::io::Cursor::new(image.as_slice());
        let mut emptied = Vec::new();
        for (path, _) in schema.fields() {
            let field = slice(&mut cursor).unwrap();
            let field: &[u8] = if path == "/world/material" {
                &[]
            } else {
                field
            };
            emptied.extend((field.len() as u32).to_le_bytes());
            emptied.extend_from_slice(field);
        }
        emptied.extend_from_slice(&image[cursor.position() as usize..]);
        let observed: Result<Observation> = schema.observe_typed(&emptied, &roster, 0, 0);
        let error = observed.err().unwrap().to_string();
        assert!(error.contains("Invalid recorded material shape"), "{error}");
    }

    #[test]
    fn replay_view_preserves_blue_flags_and_reads_older_replays_without_them() {
        let fixture = Fixture::new();
        let session = fixture.session(false);
        let schema = Schema::playback(&session.world).unwrap();
        let roster = Roster {
            ids: session.world.ids.clone(),
            definitions: session
                .world
                .cars
                .iter()
                .map(|c| c.definition.clone())
                .collect(),
        };
        let mut frame = Frame::from_world(&session.world).unwrap();
        for lapping in [[0, 0], [0b10, 0], [0, 0b01]] {
            frame.lapping[..2].copy_from_slice(&lapping);
            let image = schema
                .capture_view(&session.world, &frame, &Value::Null)
                .unwrap();
            let observed: Observation = schema.observe_view(&image, &roster, 0, 0, None).unwrap();
            assert_eq!(observed.frame, frame);
        }
        let encoded = encode_blue_flags(&frame);
        for end in 0..encoded.len() {
            let mut decoded = frame;
            assert!(decode_blue_flags(&encoded[..end], &mut decoded).is_err());
        }
        // A car never laps itself, and a pair never laps both ways.
        for invalid in [[0b01, 0], [0b10, 0b01], [0b100, 0]] {
            let mut flagged = frame;
            flagged.lapping[..2].copy_from_slice(&invalid);
            let mut decoded = frame;
            assert!(decode_blue_flags(&encode_blue_flags(&flagged), &mut decoded).is_err());
        }
        let mut older = schema;
        older.0.retain(|(path, _)| path != BLUE_FLAGS);
        let image = older
            .capture_view(&session.world, &frame, &Value::Null)
            .unwrap();
        let observed: Observation = older.observe_view(&image, &roster, 0, 0, None).unwrap();
        frame.lapping = [0; MAX_PLAYERS];
        assert_eq!(observed.frame, frame);
    }

    #[test]
    fn replay_view_controls_only_evidence_preserves_complete_worlds() {
        let fixture = Fixture::new();
        let session = fixture.session(true);
        for gr2 in [true, false] {
            let mut full = session.world.clone();
            if !gr2 {
                full.gr2_ai = None;
            }
            let mut compact = full.clone();
            for tick in 0..150 {
                let keys = [[tick % 3 == 0, false, tick % 13 == 0, false], [false; 4]];
                let a = crate::physics::step::advance_observed(&mut full, &keys, None).unwrap();
                let b = crate::physics::step::advance_controls(&mut compact, &keys).unwrap();
                crate::assert_same_fields!(full, compact, "{gr2}/{tick}");
                assert_eq!(a.contacts, b.contacts);
                for (a, b) in a.decisions.iter().zip(&b.decisions) {
                    assert_eq!(
                        a.as_ref().map(|d| (d.action, d.steering.to_bits())),
                        b.as_ref().map(|d| (d.action, d.steering.to_bits()))
                    );
                    if let Some(b) = b {
                        assert!(b.before.is_none() && b.writes.is_none() && b.gr2_state.is_none());
                    }
                }
            }
        }
    }

    /// Legacy replays numbered the view contract from 1, and a
    /// newer build's replay names a later release. Both are refused unchanged.
    #[test]
    fn replays_before_0_5_0_and_from_newer_builds_are_refused_with_their_reason() {
        use crate::release::{Release, Version};
        let fixture = Fixture::new();
        let session = fixture.session(true);
        let schema = Schema::playback(&session.world).unwrap();
        let initial = schema.capture(&session.world, &Value::Null).unwrap();
        let header = json!({"compatibility":COMPATIBILITY,"roster":session.world.ids.iter().zip(&session.world.cars)
            .map(|(id,c)|json!({"id":id,"definition_hex":crate::assets::hex(&c.definition.raw)})).collect::<Vec<_>>()});
        let path = fixture.0.join("current.rrr");
        Writer::playback_session(&path, header, initial, schema, false)
            .unwrap()
            .finish("completed")
            .unwrap();
        let reader = Reader::open_verified(&path).unwrap();
        let written = FORMAT.stamp();
        assert_eq!(reader.header["view_schema"], json!(written));
        let current = fs::read(&path).unwrap();
        let newer = Version {
            release: Release::new(
                written.release.major,
                written.release.minor,
                written.release.patch + 1,
            ),
            development: true,
        };
        for (stamp, reason) in [
            (json!(1), "replay version 1 is too old for this build"),
            (
                json!("0.4.1"),
                "replay version \"0.4.1\" is too old for this build",
            ),
            (json!(newer), "newer ReverseRally build"),
        ] {
            let mut old = reader.header.as_ref().clone();
            old["view_schema"] = stamp;
            let rejected = fixture.0.join("rejected.rrr");
            fs::write(&rejected, &current[..64]).unwrap();
            let file = File::options()
                .read(true)
                .append(true)
                .open(&rejected)
                .unwrap();
            let mut chunks = ChunkWriter {
                file,
                sequence: 0,
                bookmarks: Vec::new(),
                contact: false,
                entries: Vec::new(),
                startup: Vec::new(),
            };
            chunks
                .chunk(b"INIT", 0, 0, &encode_value(&old).unwrap())
                .unwrap();
            drop(chunks);
            let before = fs::read(&rejected).unwrap();
            let message = format!("{:#}", Reader::open(&rejected).err().unwrap());
            assert!(message.contains(reason), "{message}");
            assert_eq!(fs::read(&rejected).unwrap(), before);
        }
    }
}
