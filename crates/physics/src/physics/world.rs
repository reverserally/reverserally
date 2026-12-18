use super::{
    fields::{Data, View},
    land,
    math::*,
    records::*,
    rng::RandomState,
    shared::Shared,
    terrain::Heightmap,
};
use crate::{
    assets::{car::Car, track::Track},
    reference::{Bytes, World as Fields},
};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};

pub const MAX_DRIVERS: usize = 24;
pub fn driver_limit(extended_starting_grid: bool, grid_slots: usize) -> usize {
    if extended_starting_grid {
        MAX_DRIVERS
    } else {
        grid_slots
    }
}
pub const IDS: [&str; MAX_DRIVERS] = [
    "Player",
    "Jukka da Kre",
    "Lasoleso",
    "Driver 4",
    "Driver 5",
    "Driver 6",
    "Driver 7",
    "Driver 8",
    "Driver 9",
    "Driver 10",
    "Driver 11",
    "Driver 12",
    "Driver 13",
    "Driver 14",
    "Driver 15",
    "Driver 16",
    "Driver 17",
    "Driver 18",
    "Driver 19",
    "Driver 20",
    "Driver 21",
    "Driver 22",
    "Driver 23",
    "Driver 24",
];
pub const BINDINGS: [[u32; 4]; MAX_DRIVERS] = [
    [273, 274, 276, 275],
    [119, 115, 97, 100],
    [105, 107, 106, 108],
    [273, 274, 276, 275],
    [273, 274, 276, 275],
    [273, 274, 276, 275],
    [273, 274, 276, 275],
    [273, 274, 276, 275],
    [273, 274, 276, 275],
    [273, 274, 276, 275],
    [273, 274, 276, 275],
    [273, 274, 276, 275],
    [273, 274, 276, 275],
    [273, 274, 276, 275],
    [273, 274, 276, 275],
    [273, 274, 276, 275],
    [273, 274, 276, 275],
    [273, 274, 276, 275],
    [273, 274, 276, 275],
    [273, 274, 276, 275],
    [273, 274, 276, 275],
    [273, 274, 276, 275],
    [273, 274, 276, 275],
    [273, 274, 276, 275],
];
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    pub tyre_wear: u8,
    pub fuel_use: u8,
    pub damage: u8,
    pub car_collision_damage: i16,
    pub scenery_collision_damage: i16,
    pub fuel_mass: u8,
    /// A car that reaches full damage or runs out of fuel stops for the rest
    /// of the race, and the race retires it.
    pub terminal_damage: bool,
}
/// Each car's retirement tick, `u64::MAX` before it retires.
pub(crate) fn retired_at_bytes(retired_at: &[Option<u64>]) -> Vec<u8> {
    retired_at
        .iter()
        .flat_map(|at| at.unwrap_or(u64::MAX).to_le_bytes())
        .collect()
}
/// Whether this car retired long enough ago to have left the track.
pub fn retired_removed(retired_at: &[Option<u64>], slot: usize, tick: u64) -> bool {
    retired_at
        .get(slot)
        .copied()
        .flatten()
        .is_some_and(|at| tick.saturating_sub(at) >= RETIRED_REMOVAL_TICKS)
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            tyre_wear: 0,
            fuel_use: 0,
            damage: 0,
            car_collision_damage: -1,
            scenery_collision_damage: -1,
            fuel_mass: 0,
            terminal_damage: false,
        }
    }
}
/// The least damage the meters round to 100%.
pub const TERMINAL_DAMAGE_RAW: u16 = 65208;
/// A car's condition when its session starts, in the vehicle model's raw
/// units as lap history records them. Fields left out start new: undamaged,
/// a full tank and new tyres.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Condition {
    /// 0 undamaged; [`TERMINAL_DAMAGE_RAW`] is what the meters show as 100%.
    #[serde(default)]
    pub damage_raw: u16,
    /// 65535 full, 0 empty.
    #[serde(default = "full")]
    pub fuel_raw: u16,
    /// 65535 new, 0 worn out.
    #[serde(default = "full")]
    pub tyre_condition_raw: u16,
}
fn full() -> u16 {
    u16::MAX
}
impl Condition {
    pub const NEW: Self = Self {
        damage_raw: 0,
        fuel_raw: u16::MAX,
        tyre_condition_raw: u16::MAX,
    };
    /// A car may not start already retired or with nothing in the tank.
    pub fn validate(self) -> Result<Self> {
        ensure!(
            self.damage_raw < TERMINAL_DAMAGE_RAW,
            "Starting damage must stay below {TERMINAL_DAMAGE_RAW}, where a car retires"
        );
        ensure!(self.fuel_raw > 0, "A car cannot start with an empty tank");
        Ok(self)
    }
}
/// A retired car leaves the track three seconds after it retires, as a rally
/// finisher does.
pub const RETIRED_REMOVAL_TICKS: u64 = 300;
impl Settings {
    /// Whether terminal damage retires a car with this fuel and damage. Fuel
    /// only runs out while fuel use is on; neither recovers, since a retired
    /// car receives no service.
    pub fn retires(self, fuel_raw: u16, damage_raw: u16) -> bool {
        self.terminal_damage
            && (damage_raw >= TERMINAL_DAMAGE_RAW || (self.fuel_use > 0 && fuel_raw == 0))
    }
    pub fn collision_damage(self, override_value: i16) -> u8 {
        if override_value < 0 {
            self.damage
        } else {
            override_value as u8
        }
    }
    pub fn damage_enabled(self) -> bool {
        self.damage > 0
            || self.collision_damage(self.car_collision_damage) > 0
            || self.collision_damage(self.scenery_collision_damage) > 0
    }
    pub fn validate(self) -> Result<Self> {
        for (name, value, min, max) in [
            ("tyre_wear", i32::from(self.tyre_wear), 0, 100),
            ("fuel_use", i32::from(self.fuel_use), 0, 100),
            ("damage", i32::from(self.damage), 0, 100),
            (
                "car_collision_damage",
                i32::from(self.car_collision_damage),
                i32::from(i16::MIN),
                100,
            ),
            (
                "scenery_collision_damage",
                i32::from(self.scenery_collision_damage),
                i32::from(i16::MIN),
                100,
            ),
            ("fuel_mass", i32::from(self.fuel_mass), 0, 200),
        ] {
            ensure!(
                (min..=max).contains(&value),
                "Settings outside supported limits: {name} = {value}; expected {min}..{max}"
            );
        }
        Ok(self)
    }
}
/// Where the field lines up: a lone car's slot, or each roster slot's grid
/// position, and whether the grid extends past the track's authored slots.
#[derive(Clone, Copy, Debug)]
pub struct StartingGrid<'a> {
    /// The grid slot of a lone participant; 0 when more than one car starts.
    pub start: usize,
    /// The grid position of each roster slot.
    pub order: &'a [usize],
    pub extended: bool,
}
#[derive(Clone, Debug)]
pub struct Participant {
    pub id: String,
    pub car: Car,
    pub skill: Option<u8>,
}
#[derive(Clone, Debug)]
pub struct Drawing {
    /// Simulation-owned raster dimensions, independent of the material map.
    /// Dimensions of the material raster sampled by the tyres.
    pub width: usize,
    pub rows: usize,
    pub camera: V3,
    pub depth_axis: V3,
    pub horizontal: V3,
    pub vertical: V3,
    pub scale: f32,
    pub aspect: f32,
    pub depth_scale: f32,
    pub size: f32,
    pub cell: f32,
    pub height: f32,
    pub depth: super::paged::Paged<u16>,
    pub base: super::paged::Paged<u8>,
    pub pixels: super::paged::Paged<u8>,
    pub light: [u8; 256],
    pub dark: [u8; 256],
}
#[derive(Clone, Debug)]
pub struct World {
    pub gr2_ai: Option<super::gr2_ai::Context>,
    /// Optional read-only contact diagnostics; excluded from authoritative state.
    pub observe_scenery: bool,
    pub scenery_contacts: Vec<super::objects::SceneryContact>,
    pub weather: crate::weather::Weather,
    pub weather_seed: u32,
    pub weather_cycle_ticks: u64,
    /// Estimated race length in cycles: the span Rain chance covers.
    pub weather_race_cycles: u32,
    pub wetness: f32,
    /// Per-car crew observations for tyre strategy, saved with the world.
    pub tyre_strategy: Vec<super::tyres::Strategy>,
    pub local_water: crate::local_water::LocalWater,
    /// Wheels still settling after a bollard or cone strike (four bits per car).
    pub bollard_wheels: Vec<u8>,
    /// Remaining 100 Hz ticks of the Hotlap/qualifying scenery speed cap.
    pub scenery_penalty_ticks: Vec<u8>,
    /// The tick terminal damage first held each car; it leaves the track
    /// `RETIRED_REMOVAL_TICKS` later.
    pub retired_at: Vec<Option<u64>>,
    /// Last effective brake demand, retained for presentation across transport.
    pub braking: Vec<u8>,
    pub tyres: Vec<super::tyres::State>,
    // Transient dispatch context; each step assigns this before use.
    pub contact_car: usize,
    pub recovery: super::recovery::Recovery,
    pub takeover: super::takeover::Takeover,
    pub extended_starting_grid: bool,
    pub cars: Vec<Vehicle>,
    pub start_grid: Option<super::start_grid::StartGrid>,
    pub pit_traffic: Option<super::pit_traffic::PitTraffic>,
    pub heightmap: Shared<Heightmap>,
    pub material: super::paged::Paged<u8>,
    // Transient observation scratch; never part of authoritative world state.
    material_changes: Vec<(usize, u8)>,
    pub drawing: Drawing,
    pub rng: RandomState,
    pub objects: super::spatial::Objects,
    pub pits: Vec<PitRecord>,
    pub particles: Vec<ParticleRecord>,
    pub counters: [u8; 4],
    pub ring: usize,
    pub tick: u64,
    pub water: f32,
    pub acceleration: V3,
    pub impact: f32,
    pub settings: Settings,
    pub hotlap: bool,
    // Slots retained for timing and identity, with no active car in this world.
    pub(super) inactive_cars: u32,
    pub scenery_penalty: super::scenery_penalty::SceneryPenalty,
    pub slipstream: super::slipstream::Slipstream,
    /// Present when cars half a lap or more apart pass through each other.
    pub blue_flags: Option<super::blue_flags::BlueFlags>,
    pub ids: Vec<String>,
    pub limiters: Shared<Vec<[f32; 5]>>,
    pub limiter_polygons: Shared<Vec<crate::pit_limits::Polygon>>,
    pub ai_racing: Shared<Vec<V3>>,
    pub ai_pit: Shared<Vec<V3>>,
    pub ai_entry: usize,
    pub ai_exit: usize,
    pub track_length: u32,
    pub skills: Vec<Option<u8>>,
    pub skill_randomisation: super::skill_randomisation::SkillRandomisation,
    pub ai_applied: Vec<Option<(i32, f64)>>,
    pub ai_tick: u64,
    pub laps: u16,
    pub leader_lap: u16,
}
fn position(x: u16, z: u16, size: f32) -> V3 {
    [
        (f32::from(x) * (size / 512.0)) * 0.5,
        0.0,
        (f32::from(z) * (size / 512.0)) * 0.5,
    ]
}
fn axis(angle: u16) -> V3 {
    let a = f32::from(angle) / 10000.0;
    [cos(a), 0.0, -sin(a)]
}
fn objects(track: &Track, heights: &Heightmap, water: f32) -> Vec<ObjectRecord> {
    track
        .objects
        .iter()
        .enumerate()
        .map(|(index, source)| {
            let mut row = ObjectRecord::default();
            row.raw[0] = source.kind;
            if track.gr2.is_some() {
                row.raw[1] = source.auxiliary;
            }
            // Immutable representation marker, captured in full object records.
            // GR2 AI must use GR1 clearance parts after the runtime kind remap.
            row.raw[2] = u8::from(
                (1..=36).contains(&source.kind)
                    && track
                        .gr2
                        .as_ref()
                        .is_some_and(|g| g.defaults.use_gr1_objects),
            );
            let (mut p, angle) = track.pose(index);
            let mut a = [cos(angle), 0., -sin(angle)];
            row.set(
                32,
                if source.kind == super::bollards::KIND {
                    0.
                } else {
                    0.001
                },
            );
            row.set(48, 0.8);
            if index >= 6 {
                let span = match source.kind {
                    1 | 2 | 29 | 31 => Some(3.0),
                    3 | 34 => Some(2.0),
                    35 | 25 => Some(1.0),
                    10 | 172 => Some(0.7),
                    15 => Some(4.0),
                    17 | 18 => Some(16.0),
                    _ => None,
                };
                if let Some(spec) = crate::gr2_objects::get(source.kind).filter(|s| s.source != 44)
                {
                    (p, a) = crate::gr2_objects::crossings::place(spec.source, p, a, water, |q| {
                        heights.height(q, false)
                    });
                    if spec.source == 46 {
                        super::gr2_cones::init(&mut row);
                    }
                } else if let Some(span) = span {
                    let delta = scale(a, span);
                    let (mut high, mut low) = (
                        heights.height(add(p, delta), false),
                        heights.height(sub(p, delta), false),
                    );
                    if source.kind == 15 {
                        high = water.max(high);
                        low = water.max(low);
                    }
                    let difference = high - low;
                    a[1] = match source.kind {
                        10 | 25 | 172 => difference / 1.4,
                        15 => difference * 0.125,
                        17 | 18 => difference * 0.03125,
                        _ => (difference / span) * 0.5,
                    };
                    a = divide(
                        a,
                        sqrt(if source.kind == 15 {
                            yxz(a, a)
                        } else {
                            xyz(a, a)
                        }) + 0.001,
                    );
                    p[1] = (low + high) * 0.5;
                    if source.kind == 18 {
                        p[1] += 0.25;
                    }
                } else if source.kind == 36 {
                    row.raw[28] = 1;
                } else if source.kind == 16 {
                    p[1] = water;
                } else {
                    p[1] = heights.height(p, false);
                    if source.kind == 12 {
                        p[1] += 0.5;
                    }
                }
            }
            row.set_vec(4, p);
            row.set_vec(16, a);
            row
        })
        .collect()
}
fn pits(track: &Track, heights: &Heightmap) -> Vec<PitRecord> {
    track
        .pits
        .iter()
        .enumerate()
        .map(|(index, &[x, z, angle])| {
            let mut pit = PitRecord::default();
            pit.raw[0] = 6;
            let mut c = track.gr2.as_ref().map_or_else(
                || position(x, z, heights.size),
                |g| [g.pits[index][0], 0., g.pits[index][1]],
            );
            c[1] = heights.height(c, false);
            let a = track.gr2.as_ref().map_or_else(
                || axis(angle),
                |g| {
                    let a = g.pits[index][2];
                    [cos(a), 0., -sin(a)]
                },
            );
            pit.set_vec(0x16c, c);
            pit.set_vec(0x178, a);
            let side = scale([a[2], 0.0, -a[0]], 3.0);
            let targets = [
                add(c, scale(a, 2.0)),
                add(sub(c, scale(a, 3.0)), side),
                add(add(scale(a, 1.5), c), side),
                sub(add(scale(a, 1.5), c), side),
                add(sub(c, scale(a, 1.5)), side),
                sub(sub(c, scale(a, 1.5)), side),
                sub(c, side),
                add(c, side),
            ];
            let faces = [
                scale(a, -1.0),
                [-a[2], 0.0, a[0]],
                [-a[2], 0.0, a[0]],
                [a[2], 0.0, -a[0]],
                [-a[2], 0.0, a[0]],
                [a[2], 0.0, -a[0]],
                [a[2], 0.0, -a[0]],
                [-a[2], 0.0, a[0]],
            ];
            for i in 0..8 {
                pit.set(12 + i * 4, faces[i][0]);
                pit.set(44 + i * 4, faces[i][2]);
                pit.set_vec(0x10c + i * 12, targets[i]);
                let mut p = targets[i];
                p[1] = heights.height(p, true) + 0.7;
                pit.set_vec(0x4c + i * 12, p);
            }
            pit
        })
        .collect()
}
fn vehicle(
    car: &Car,
    start: &ObjectRecord,
    heights: &Heightmap,
    rng: &mut RandomState,
    slot: usize,
    bindings: [u32; 4],
) -> Result<Vehicle> {
    car.validate_handling()?;
    let mut v = Vehicle {
        state: CarRecord::default(),
        definition: car.definition.clone(),
    };
    v.state.raw[0] = slot as u8;
    v.state.raw[3] = 10;
    for o in [0x18, 0x24, 0x30, 0x3c] {
        v.state.raw[o..o + 4].fill(255);
    }
    v.state.set_u32(0xc, (rng.take() * 20.0) as u32);
    for (i, k) in bindings.into_iter().enumerate() {
        v.state.set_u32(0x48 + i * 4, k);
    }
    v.state.raw[0xd8..0xdb].copy_from_slice(&[0, 255, 255]);
    v.state.set_u16(0xdc, 6000);
    v.state.raw[0xde..0xe2].fill(255);
    v.state.set(0xa0, 0.2);
    v.state.set(0xc8, v.param(0xb0));
    v.state.set(0xc4, 1200.0 / (v.param(0xb0) + 200.0));
    place_vehicle(&mut v, start.vec(4), start.vec(16), heights)?;
    Ok(v)
}

/// Fuel and the mass it adds, as the vehicle model derives them each tick.
fn fill_tank(v: &mut Vehicle, fuel_mass: u8, fuel_raw: u16) {
    v.state.set_u16(0xe0, fuel_raw);
    let mass = (f32::from(fuel_mass) * f32::from(fuel_raw)) * (1.0 / 65536.0) + v.param(0xb0);
    v.state.set(0xc8, mass);
    v.state.set(0xc4, 1200.0 / (mass + 200.0));
}

fn latch_fuel_warning(v: &mut Vehicle, fuel_use: u8, track_length: u32) {
    v.state.raw[2] = u8::from(super::ai::fuel_pit_required(
        v.state.u16(0xe0),
        fuel_use,
        track_length,
        false,
    ));
}

pub(super) fn place_vehicle(
    v: &mut Vehicle,
    position: V3,
    direction: V3,
    heights: &Heightmap,
) -> Result<()> {
    let (mut pos, up) = heights.query(position)?;
    let right = cross(up, direction);
    let right = divide(right, sqrt(xyz(right, right)) + 0.001);
    let forward = cross(right, up);
    pos = add(pos, scale(up, v.param(0x14)));
    v.state.set_vec(0x58, pos);
    v.state.set_vec(0x7c, right);
    v.state.set_vec(0x88, up);
    v.state.set_vec(0x94, forward);
    for i in 0..4 {
        let local = v.wheel(i);
        let mut p = add(
            add(add(scale(right, local[0]), pos), scale(up, local[1])),
            scale(forward, local[2]),
        );
        p[1] = heights.height(p, false);
        v.set_point(i, p);
    }
    Ok(())
}
/// The GR1 controller advances and looks ahead in nodes, assuming about five world
/// units per node. GR2 imports discard every other GR1 node, and authored GR2
/// routes can have other spacing. Normalize only their runtime route by arc
/// length; keep source coordinates and GR1 construction untouched.
pub(super) fn gr2_route(line: &[[f32; 2]], closed: bool) -> Vec<[f32; 2]> {
    if line.len() < 2 {
        return line.to_vec();
    }
    let segments: Vec<_> = line
        .iter()
        .zip(line.iter().cycle().skip(1))
        .take(line.len() - usize::from(!closed))
        .filter_map(|(a, b)| {
            let dx = f64::from(b[0]) - f64::from(a[0]);
            let dz = f64::from(b[1]) - f64::from(a[1]);
            let length = (dx * dx + dz * dz).sqrt();
            (length > 0.).then_some((a, b, length))
        })
        .collect();
    let length: f64 = segments.iter().map(|s| s.2).sum();
    if length == 0. {
        return line.to_vec(); // Existing AI admission rejects a degenerate route.
    }
    let intervals = (length / 5.).round().max(if closed { 2. } else { 1. }) as usize;
    let mut result = Vec::with_capacity(intervals + usize::from(!closed));
    let (mut segment, mut start) = (0, 0.);
    for i in 0..intervals {
        let distance = length * i as f64 / intervals as f64;
        while segment + 1 < segments.len() && distance > start + segments[segment].2 {
            start += segments[segment].2;
            segment += 1;
        }
        let (a, b, span) = segments[segment];
        let t = ((distance - start) / span).clamp(0., 1.);
        result.push(std::array::from_fn(|axis| {
            (f64::from(a[axis]) + (f64::from(b[axis]) - f64::from(a[axis])) * t) as f32
        }));
    }
    if !closed {
        result.push(*line.last().unwrap());
    }
    result
}

fn paths(track: &Track, heightmap: &Heightmap) -> (Vec<V3>, Vec<V3>, usize, usize) {
    let points = |records: &[[u16; 2]]| {
        records
            .iter()
            .map(|&[x, z]| {
                let mut p = position(x, z, heightmap.size);
                p[1] = heightmap.height(p, true);
                p
            })
            .collect::<Vec<_>>()
    };
    let (racing, pit) = if let Some(g) = &track.gr2 {
        let points = |line: &[[f32; 2]]| {
            line.iter()
                .map(|&[x, z]| [x, heightmap.height([x, 0., z], true), z])
                .collect::<Vec<_>>()
        };
        (
            points(&gr2_route(&g.racing, true)),
            points(&gr2_route(&g.pit_line, false)),
        )
    } else {
        (points(&track.ai_line), points(&track.pit_line))
    };
    let nearest = |target: V3| {
        let (mut best, mut index) = (heightmap.size * heightmap.size, 0);
        for (i, &p) in racing.iter().enumerate() {
            let d = sub(p, target);
            let distance = xyz(d, d);
            if best > distance {
                best = distance;
                index = if track.gr2.is_some() { i } else { i & 255 };
            }
        }
        index
    };
    let (entry, exit) = if pit.len() > 1 {
        (
            nearest(sub(scale(pit[0], 2.0), pit[1])),
            nearest(sub(scale(pit[pit.len() - 1], 2.0), pit[pit.len() - 2])),
        )
    } else {
        (0, 0)
    };
    (racing, pit, entry, exit)
}
fn limiter_lines(track: &Track) -> Vec<[f32; 5]> {
    let cell = f32::from(track.size) / 512.0;
    track
        .limiters
        .iter()
        .map(|&[x, z, ex, ez]| {
            let (dx, dz) = (
                ((i32::from(ex) - i32::from(x)) as f32 * cell) * 0.5,
                ((i32::from(ez) - i32::from(z)) as f32 * cell) * 0.5,
            );
            let length = sqrt(dx * dx + dz * dz);
            let nan = f32::from_bits(0xffc00000);
            [
                (f32::from(x) * cell) * 0.5,
                (f32::from(z) * cell) * 0.5,
                if length == 0.0 { nan } else { dx / length },
                if length == 0.0 { nan } else { dz / length },
                length,
            ]
        })
        .collect()
}
impl World {
    pub fn weather_schedule(&self) -> crate::weather::Schedule {
        crate::weather::Schedule::new(
            self.weather_seed,
            self.weather_cycle_ticks,
            self.weather_race_cycles,
        )
    }
    /// Scratch for the selected native vehicle stages only. Forecasts never draw
    /// wheels or advance world particles, so raster pages and observation deltas
    /// must not be cloned into each candidate. All physics inputs remain intact.
    /// Whether a forecast made from `snapshot` is also the forecast of this
    /// world: every input `road_forecast_snapshot` copies is bit-identical.
    /// Shared immutable tables must still be the same allocation; a detached
    /// copy counts as different. Naming every field makes a new one a
    /// compile error here until it is classified.
    pub fn same_forecast_inputs(&self, snapshot: &Self) -> bool {
        let Self {
            gr2_ai,
            // Diagnostics and observation scratch, reset in every snapshot.
            observe_scenery: _,
            scenery_contacts: _,
            material_changes: _,
            weather,
            weather_seed,
            weather_cycle_ticks,
            weather_race_cycles,
            wetness,
            local_water,
            bollard_wheels,
            scenery_penalty_ticks,
            retired_at,
            braking,
            tyres,
            tyre_strategy,
            contact_car,
            recovery,
            takeover,
            extended_starting_grid,
            cars,
            start_grid,
            pit_traffic,
            heightmap,
            material,
            drawing,
            rng,
            objects,
            pits,
            particles,
            counters,
            ring,
            tick,
            water,
            acceleration,
            impact,
            settings,
            hotlap,
            inactive_cars,
            scenery_penalty,
            slipstream,
            blue_flags,
            ids,
            limiters,
            limiter_polygons,
            ai_racing,
            ai_pit,
            ai_entry,
            ai_exit,
            track_length,
            skills,
            skill_randomisation,
            ai_applied,
            ai_tick,
            laps,
            leader_lap,
        } = self;
        let o = snapshot;
        fn bits<const N: usize>(v: &[f32; N]) -> [u32; N] {
            v.map(f32::to_bits)
        }
        let Drawing {
            width,
            rows,
            camera,
            depth_axis,
            horizontal,
            vertical,
            scale,
            aspect,
            depth_scale,
            size,
            cell,
            height,
            // Rasters are never copied into a forecast.
            depth: _,
            base: _,
            pixels: _,
            light,
            dark,
        } = drawing;
        let d = &o.drawing;
        *tick == o.tick
            && cars == &o.cars
            && match (gr2_ai, &o.gr2_ai) {
                (Some(a), Some(b)) => a.shares_routes(b) && a.state_bytes() == b.state_bytes(),
                (None, None) => true,
                _ => false,
            }
            && *weather == o.weather
            && *weather_seed == o.weather_seed
            && *weather_cycle_ticks == o.weather_cycle_ticks
            && *weather_race_cycles == o.weather_race_cycles
            && wetness.to_bits() == o.wetness.to_bits()
            && local_water.same_state(&o.local_water)
            && bollard_wheels == &o.bollard_wheels
            && scenery_penalty_ticks == &o.scenery_penalty_ticks
            && retired_at == &o.retired_at
            && braking == &o.braking
            && tyres == &o.tyres
            && super::tyres::strategy_bytes(tyre_strategy)
                == super::tyres::strategy_bytes(&o.tyre_strategy)
            && *contact_car == o.contact_car
            && recovery.same_driving_state(&o.recovery)
            && takeover == &o.takeover
            && *extended_starting_grid == o.extended_starting_grid
            && match (start_grid, &o.start_grid) {
                (Some(a), Some(b)) => a.state_bytes() == b.state_bytes(),
                (None, None) => true,
                _ => false,
            }
            && match (pit_traffic, &o.pit_traffic) {
                (Some(a), Some(b)) => a.state_bytes() == b.state_bytes(),
                (None, None) => true,
                _ => false,
            }
            && heightmap.ptr_eq(&o.heightmap)
            && material == &o.material
            && (*width, *rows) == (d.width, d.rows)
            && [camera, depth_axis, horizontal, vertical].map(bits)
                == [&d.camera, &d.depth_axis, &d.horizontal, &d.vertical].map(bits)
            && bits(&[*scale, *aspect, *depth_scale, *size, *cell, *height])
                == bits(&[d.scale, d.aspect, d.depth_scale, d.size, d.cell, d.height])
            && (light, dark) == (&d.light, &d.dark)
            && rng.cursor == o.rng.cursor
            && bits(&rng.table) == bits(&o.rng.table)
            && objects.same_records(&o.objects)
            && pits == &o.pits
            && particles == &o.particles
            && *counters == o.counters
            && *ring == o.ring
            && bits(&[*water, *impact]) == bits(&[o.water, o.impact])
            && bits(acceleration) == bits(&o.acceleration)
            && (
                settings.tyre_wear,
                settings.fuel_use,
                settings.damage,
                settings.car_collision_damage,
                settings.scenery_collision_damage,
                settings.fuel_mass,
                settings.terminal_damage,
            ) == (
                o.settings.tyre_wear,
                o.settings.fuel_use,
                o.settings.damage,
                o.settings.car_collision_damage,
                o.settings.scenery_collision_damage,
                o.settings.fuel_mass,
                o.settings.terminal_damage,
            )
            && *hotlap == o.hotlap
            && *inactive_cars == o.inactive_cars
            && *scenery_penalty == o.scenery_penalty
            && *slipstream == o.slipstream
            && blue_flags == &o.blue_flags
            && ids == &o.ids
            && limiters.ptr_eq(&o.limiters)
            && limiter_polygons.ptr_eq(&o.limiter_polygons)
            && ai_racing.ptr_eq(&o.ai_racing)
            && ai_pit.ptr_eq(&o.ai_pit)
            && (*ai_entry, *ai_exit, *track_length) == (o.ai_entry, o.ai_exit, o.track_length)
            && skills == &o.skills
            && skill_randomisation == &o.skill_randomisation
            && ai_applied.len() == o.ai_applied.len()
            && ai_applied.iter().zip(&o.ai_applied).all(|(a, b)| {
                a.map(|(action, steering)| (action, steering.to_bits()))
                    == b.map(|(action, steering)| (action, steering.to_bits()))
            })
            && (*ai_tick, *laps, *leader_lap) == (o.ai_tick, o.laps, o.leader_lap)
    }

    pub fn road_forecast_snapshot(&self) -> Self {
        Self {
            observe_scenery: true,
            scenery_contacts: Vec::new(),
            material_changes: Vec::new(),
            drawing: Drawing {
                depth: Default::default(),
                base: Default::default(),
                pixels: Default::default(),
                width: self.drawing.width,
                rows: self.drawing.rows,
                camera: self.drawing.camera,
                depth_axis: self.drawing.depth_axis,
                horizontal: self.drawing.horizontal,
                vertical: self.drawing.vertical,
                scale: self.drawing.scale,
                aspect: self.drawing.aspect,
                depth_scale: self.drawing.depth_scale,
                size: self.drawing.size,
                cell: self.drawing.cell,
                height: self.drawing.height,
                light: self.drawing.light,
                dark: self.drawing.dark,
            },
            gr2_ai: self.gr2_ai.as_ref().map(|ai| ai.without_plans()),
            weather: self.weather,
            weather_seed: self.weather_seed,
            weather_cycle_ticks: self.weather_cycle_ticks,
            weather_race_cycles: self.weather_race_cycles,
            wetness: self.wetness,
            local_water: self.local_water.clone(),
            bollard_wheels: self.bollard_wheels.clone(),
            scenery_penalty_ticks: self.scenery_penalty_ticks.clone(),
            retired_at: self.retired_at.clone(),
            braking: self.braking.clone(),
            tyres: self.tyres.clone(),
            tyre_strategy: self.tyre_strategy.clone(),
            contact_car: self.contact_car,
            recovery: self.recovery.clone(),
            takeover: self.takeover.clone(),
            extended_starting_grid: self.extended_starting_grid,
            cars: self.cars.clone(),
            start_grid: self.start_grid.clone(),
            pit_traffic: self.pit_traffic.clone(),
            heightmap: self.heightmap.clone(),
            material: self.material.clone(),
            rng: self.rng.clone(),
            objects: self.objects.clone(),
            pits: self.pits.clone(),
            particles: self.particles.clone(),
            counters: self.counters,
            ring: self.ring,
            tick: self.tick,
            water: self.water,
            acceleration: self.acceleration,
            impact: self.impact,
            settings: self.settings,
            hotlap: self.hotlap,
            inactive_cars: self.inactive_cars,
            scenery_penalty: self.scenery_penalty,
            slipstream: self.slipstream,
            blue_flags: self.blue_flags.clone(),
            ids: self.ids.clone(),
            limiters: self.limiters.clone(),
            limiter_polygons: self.limiter_polygons.clone(),
            ai_racing: self.ai_racing.clone(),
            ai_pit: self.ai_pit.clone(),
            ai_entry: self.ai_entry,
            ai_exit: self.ai_exit,
            track_length: self.track_length,
            skills: self.skills.clone(),
            skill_randomisation: self.skill_randomisation.clone(),
            ai_applied: self.ai_applied.clone(),
            ai_tick: self.ai_tick,
            laps: self.laps,
            leader_lap: self.leader_lap,
        }
    }

    pub fn surface_side(&self) -> usize {
        crate::terrain_data::surface_side(self.material.len())
    }

    pub fn isolate_qualifying(&mut self, ai_drive: bool) {
        self.inactive_cars = 0;
        for (slot, skill) in self.skills.iter().enumerate() {
            if skill.is_some() != ai_drive {
                self.inactive_cars |= 1 << slot;
            }
        }
    }

    pub fn inactive(&self, slot: usize) -> bool {
        self.inactive_cars & (1 << slot) != 0
    }

    pub fn waiting(&self, slot: usize) -> bool {
        self.inactive(slot)
            || self.start_grid.as_ref().is_some_and(|g| g.waiting(slot))
            || self.removed(slot)
    }
    /// A rally finisher or a retired car has left the track.
    pub fn removed(&self, slot: usize) -> bool {
        self.start_grid
            .as_ref()
            .is_some_and(|g| g.removed(slot, self.tick))
            || retired_removed(&self.retired_at, slot, self.tick)
    }
    /// Start each newly retired car's removal clock.
    pub(super) fn observe_retirements(&mut self) {
        for slot in 0..self.cars.len() {
            if self.retired_at[slot].is_none() && self.retired(slot) {
                self.retired_at[slot] = Some(self.tick);
            }
        }
    }
    /// Terminal damage has stopped this car for the rest of the race.
    pub fn retired(&self, slot: usize) -> bool {
        let state = &self.cars[slot].state;
        self.settings.retires(state.u16(0xe0), state.u16(0xe2))
    }
    pub fn ghost(&self, slot: usize) -> bool {
        self.inactive(slot)
            || self.takeover.0[slot].ghost
            || self.recovery.cars[slot].ghost
            || self.start_grid.as_ref().is_some_and(|g| g.ghost[slot])
            || self.removed(slot)
            || self.pit_traffic.as_ref().is_some_and(|p| p.ghost[slot])
    }
    /// Blue flags let these two cars pass through each other.
    pub fn blue_flagged(&self, a: usize, b: usize) -> bool {
        self.blue_flags.as_ref().is_some_and(|f| f.apart(a, b))
    }
    pub fn construct(
        track: &Track,
        participants: &[Participant],
        seed: u32,
        settings: Settings,
        start: usize,
        laps: Option<u16>,
        extended_starting_grid: bool,
    ) -> Result<Self> {
        Self::construct_with_grid(
            track,
            participants,
            seed,
            settings,
            laps,
            StartingGrid {
                start,
                order: &(0..participants.len()).collect::<Vec<_>>(),
                extended: extended_starting_grid,
            },
        )
    }

    pub fn construct_with_grid(
        track: &Track,
        participants: &[Participant],
        seed: u32,
        settings: Settings,
        laps: Option<u16>,
        grid: StartingGrid<'_>,
    ) -> Result<Self> {
        Self::construct_session(track, participants, seed, settings, laps, grid, false)
    }
    pub fn construct_hotlap(
        track: &Track,
        participants: &[Participant],
        seed: u32,
        settings: Settings,
        laps: Option<u16>,
        extended_starting_grid: bool,
        grid: &[usize],
    ) -> Result<Self> {
        Self::construct_session(
            track,
            participants,
            seed,
            settings,
            laps,
            StartingGrid {
                start: 0,
                order: grid,
                extended: extended_starting_grid,
            },
            true,
        )
    }
    fn construct_session(
        track: &Track,
        participants: &[Participant],
        seed: u32,
        settings: Settings,
        laps: Option<u16>,
        grid: StartingGrid<'_>,
        hotlap: bool,
    ) -> Result<Self> {
        let StartingGrid {
            start,
            order: grid,
            extended: extended_starting_grid,
        } = grid;
        track.validate_handling()?;
        let grid_slots = track.grid_slots();
        let settings = settings.validate()?;
        ensure!(
            (1..=driver_limit(extended_starting_grid, grid_slots)).contains(&participants.len()),
            "One to {} participants required; enable Extended starting grid for up to twenty-four",
            driver_limit(extended_starting_grid, grid_slots)
        );
        ensure!(
            start < grid_slots && (start == 0 || participants.len() == 1),
            "Nondefault grid slot requires one car"
        );
        let mut slots = grid.to_vec();
        slots.sort_unstable();
        ensure!(
            slots == (0..participants.len()).collect::<Vec<_>>(),
            "Starting grid must assign every roster slot exactly once"
        );
        let mut ids = std::collections::BTreeSet::new();
        for p in participants {
            ensure!(
                IDS.contains(&p.id.as_str()) && ids.insert(p.id.as_str()),
                "Invalid/duplicate participant ID"
            );
            ensure!(p.skill.is_none_or(|s| s <= 200), "Invalid AI skill");
        }
        let heightmap = Heightmap::new(&track.heights, f32::from(track.size))?;
        let water = track.water_level();
        let (mut rng, crt) = RandomState::from_seed(seed);
        let (material, _) = land::generate(&track.land, crt)?;
        let surface_side = crate::terrain_data::surface_side(material.len());
        let objects = objects(track, &heightmap, water);
        let pits = pits(track, &heightmap);
        rng.scenery(
            &track.objects[grid_slots..]
                .iter()
                .map(|o| o.kind)
                .collect::<Vec<_>>(),
        );
        rng.take();
        // Crews time laps as they come; until then they expect the field's pace.
        let lap_ticks = (crate::weather::estimate_race_seconds(
            track.ai_track_length(),
            Some(1),
            None,
            participants
                .iter()
                .filter_map(|p| crate::car_performance::estimate(&p.car).map(|car| car.top_speed)),
        ) * 100.)
            .round() as u32;
        let mut cars = Vec::new();
        for (slot, p) in participants.iter().enumerate() {
            let start_slot = if hotlap {
                0
            } else if participants.len() == 1 {
                start
            } else {
                grid[slot] % grid_slots
            };
            let bindings = BINDINGS[IDS.iter().position(|&id| id == p.id).expect("validated ID")];
            let mut v = vehicle(
                &p.car,
                &objects[start_slot],
                &heightmap,
                &mut rng,
                if participants.len() == 1 { start } else { slot },
                bindings,
            )?;
            fill_tank(&mut v, settings.fuel_mass, u16::MAX);
            if let Some(skill) = p.skill {
                v.state.raw[0x18..0x58].fill(0);
                v.state.set_u32(0x4c, u32::from(skill));
                v.state.set_u32(0x54, 100);
            }
            cars.push(v);
        }
        let mut light = [14; 256];
        light[1] = 19;
        light[16..20].fill(64);
        light[43] = 64;
        let dark = light.map(|v: u8| v.saturating_sub(8));
        let base = material
            .iter()
            .map(|&m| light[usize::from(m)])
            .collect::<Vec<_>>();
        let size = heightmap.size;
        let drawing = Drawing {
            width: surface_side,
            rows: surface_side,
            camera: [size * 0.5, size + 1.0, size * 0.5],
            depth_axis: [0., -1., 0.],
            horizontal: [1., 0., 0.],
            vertical: [0., 0., 1.],
            scale: surface_side as f32,
            aspect: 1.,
            depth_scale: 1.,
            size,
            cell: size / surface_side as f32,
            height: 0.,
            depth: vec![65535; material.len()].into(),
            pixels: base.clone().into(),
            base: base.into(),
            light,
            dark,
        };
        let (ai_racing, ai_pit, ai_entry, ai_exit) = paths(track, &heightmap);
        let track_length = track.ai_track_length();
        let has_ai = participants.iter().any(|p| p.skill.is_some());
        if has_ai {
            ensure!(ai_racing.len() >= 2, "AI requires two racing points");
            for i in 0..ai_racing.len() {
                let a = ai_racing[i];
                let b = ai_racing[(i + ai_racing.len() - 1) % ai_racing.len()];
                ensure!(
                    a[0] != b[0] || a[2] != b[2],
                    "Zero-length AI racing segment"
                );
            }
            if (settings.fuel_use > 0 || settings.damage_enabled())
                && ai_pit.len() >= 2
                && !pits.is_empty()
            {
                for p in ai_pit.windows(2) {
                    ensure!(
                        p[0][0] != p[1][0] || p[0][2] != p[1][2],
                        "Zero-length AI pit segment"
                    );
                }
                ensure!(
                    u64::from(settings.fuel_use) * u64::from(track_length) <= 65536,
                    "AI strategy cannot cover one lap"
                );
            }
        }
        if let Some(l) = laps {
            ensure!(l > 0, "Invalid race lap target");
        }
        // The original introduction sets the classic fuel warning before the
        // first AI decision. Later warnings are latched at lap crossings and
        // service release, not recalculated on approach to the pit entry.
        if !extended_starting_grid && laps.unwrap_or(999) > 1 {
            for (car, participant) in cars.iter_mut().zip(participants) {
                if participant.skill.is_some() {
                    latch_fuel_warning(car, settings.fuel_use, track_length);
                }
            }
        }
        let start_grid = if !hotlap && cars.len() > grid_slots {
            let mut start = super::start_grid::StartGrid::new(grid, grid_slots, Default::default());
            start.observe(0, &cars, None);
            Some(start)
        } else {
            None
        };
        let pit_traffic = (extended_starting_grid && !pits.is_empty())
            .then(|| super::pit_traffic::PitTraffic::for_track(cars.len(), &pits, &ai_pit));
        let limiter_polygons = track
            .gr2
            .as_ref()
            .map_or_else(Vec::new, |g| g.limiter_polygons.clone());
        for car in &mut cars {
            if !limiter_polygons.is_empty() {
                let p = car.state.vec(0x58);
                car.state.raw[0xd8] = u8::from(crate::pit_limits::active(
                    &limiter_polygons,
                    [p[0], p[2]],
                    [p[0], p[2]],
                ));
            }
        }
        Ok(Self {
            weather: crate::weather::Weather::default(),
            weather_seed: 0,
            weather_cycle_ticks: crate::weather::Weather::default().cycle_ticks(600.),
            weather_race_cycles: crate::weather::Weather::default().race_cycles(600.),
            wetness: 0.,
            local_water: crate::local_water::LocalWater::new(drawing.size),
            bollard_wheels: vec![0; cars.len()],
            scenery_penalty_ticks: vec![0; cars.len()],
            retired_at: vec![None; cars.len()],
            braking: vec![0; cars.len()],
            tyres: vec![super::tyres::State::default(); cars.len()],
            tyre_strategy: vec![super::tyres::Strategy::new(lap_ticks); cars.len()],
            contact_car: 0,
            recovery: super::recovery::Recovery::new(
                track,
                [
                    objects[0].get(4),
                    objects[0].get(8),
                    objects[0].get(12),
                    objects[0].get(16),
                    objects[0].get(20),
                    objects[0].get(24),
                ],
                &cars,
            ),
            extended_starting_grid,
            cars,
            start_grid,
            pit_traffic,
            heightmap: heightmap.into(),
            material: material.into(),
            material_changes: Vec::new(),
            observe_scenery: false,
            gr2_ai: None,
            scenery_contacts: Vec::new(),
            drawing,
            rng,
            objects: objects.into(),
            pits,
            particles: vec![ParticleRecord::default(); 256],
            counters: [0; 4],
            ring: 0,
            tick: 0,
            water,
            acceleration: [0., -20., 0.],
            impact: 0.,
            settings,
            hotlap,
            inactive_cars: 0,
            scenery_penalty: super::scenery_penalty::SceneryPenalty::On,
            slipstream: Default::default(),
            blue_flags: None,
            ids: participants.iter().map(|p| p.id.clone()).collect(),
            limiters: limiter_lines(track).into(),
            limiter_polygons: limiter_polygons.into(),
            ai_racing: ai_racing.into(),
            ai_pit: ai_pit.into(),
            ai_entry,
            ai_exit,
            track_length,
            takeover: super::takeover::Takeover::new(participants.len()),
            skills: participants.iter().map(|p| p.skill).collect(),
            skill_randomisation: super::skill_randomisation::SkillRandomisation::disabled(
                participants.len(),
            ),
            ai_applied: participants
                .iter()
                .map(|p| p.skill.map(|_| (0, 0.0)))
                .collect(),
            ai_tick: 0,
            laps: if has_ai { laps.unwrap_or(999) } else { 10 },
            leader_lap: if has_ai { 0 } else { 10 },
        })
    }

    /// Start cars in the condition an earlier event left them, before the
    /// first tick. Cars without one keep the new car's condition, so a
    /// field without conditions is unchanged.
    pub fn start_in_condition(&mut self, conditions: &[Option<Condition>]) -> Result<()> {
        ensure!(
            self.tick == 0 && conditions.len() == self.cars.len(),
            "Starting conditions need one entry per car before the first tick"
        );
        let warn = !self.extended_starting_grid && self.laps > 1;
        for (slot, condition) in conditions.iter().enumerate() {
            let Some(condition) = condition else {
                continue;
            };
            let condition = condition.validate()?;
            let car = &mut self.cars[slot];
            car.state.set_u16(0xde, condition.tyre_condition_raw);
            car.state.set_u16(0xe2, condition.damage_raw);
            fill_tank(car, self.settings.fuel_mass, condition.fuel_raw);
            if warn && self.skills[slot].is_some() {
                latch_fuel_warning(car, self.settings.fuel_use, self.track_length);
            }
        }
        Ok(())
    }

    /// Complete field view for differential checking; does not reconstruct from telemetry.
    pub fn fields(&self) -> Fields {
        self.field_views()
            .into_iter()
            .map(|v| {
                (
                    v.path,
                    Bytes {
                        layout: v.layout,
                        data: v.data.into_owned(),
                    },
                )
            })
            .collect()
    }

    /// Paths whose layout or bytes differ, or that exist in only one world: the
    /// same comparison as `fields() == other.fields()` without copying either world.
    /// Use [`crate::assert_same_fields`] in tests.
    pub fn differing_fields(&self, other: &World) -> Vec<String> {
        let (mut a, mut b) = (
            self.field_views().into_iter().peekable(),
            other.field_views().into_iter().peekable(),
        );
        let mut differing = Vec::new();
        loop {
            let order = match (a.peek(), b.peek()) {
                (None, None) => return differing,
                (Some(_), None) => std::cmp::Ordering::Less,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (Some(x), Some(y)) => x.path.cmp(&y.path),
            };
            match order {
                std::cmp::Ordering::Less => differing.push(a.next().unwrap().path),
                std::cmp::Ordering::Greater => differing.push(b.next().unwrap().path),
                std::cmp::Ordering::Equal => {
                    let (x, y) = (a.next().unwrap(), b.next().unwrap());
                    if x.layout != y.layout || !x.data.same(&y.data) {
                        differing.push(x.path);
                    }
                }
            }
        }
    }

    /// Canonical sorted field spans without copying terrain, rasters or car records.
    pub fn field_views(&self) -> Vec<View<'_>> {
        self.selected_views(None)
    }

    /// Mutable recording fields, with only the authored movable object slots.
    /// Keep large constants out of restoration as well as snapshot capture.
    pub(crate) fn recording_views(&self, slots: &[usize]) -> Vec<View<'_>> {
        self.selected_views(Some(slots))
    }

    fn selected_views(&self, slots: Option<&[usize]>) -> Vec<View<'_>> {
        let mut f = Vec::new();
        fn put(f: &mut Vec<View<'_>>, path: &str, layout: &str, data: Vec<u8>) {
            f.push(View {
                path: path.into(),
                layout: layout.into(),
                data: Data::Owned(data),
            });
        }
        fn bytes<'a>(f: &mut Vec<View<'a>>, path: &str, data: &'a [u8], shape: &[usize]) {
            f.push(View {
                path: path.into(),
                layout: array_layout("|u1", shape),
                data: Data::Borrowed(data),
            });
        }
        fn paged<'a>(
            f: &mut Vec<View<'a>>,
            path: &str,
            data: &'a super::paged::Paged<u8>,
            shape: &[usize],
        ) {
            f.push(View {
                path: path.into(),
                layout: array_layout("|u1", shape),
                data: Data::PagedBytes(data),
            });
        }
        fn floats(f: &mut Vec<View<'_>>, path: &str, data: &[f32], shape: &[usize]) {
            put(
                f,
                path,
                &array_layout("<f4", shape),
                data.iter().flat_map(|v| v.to_le_bytes()).collect(),
            );
        }
        fn scalar(f: &mut Vec<View<'_>>, path: &str, v: f32) {
            put(f, path, "scalar:<f4", v.to_le_bytes().to_vec());
        }
        fn array_layout(kind: &str, shape: &[usize]) -> String {
            use std::fmt::Write;
            let mut layout = format!("array:{kind}:[");
            for (index, size) in shape.iter().enumerate() {
                if index > 0 {
                    layout.push(',');
                }
                write!(layout, "{size}").unwrap();
            }
            layout.push(']');
            layout
        }
        fn integer(f: &mut Vec<View<'_>>, path: &str, v: impl std::fmt::Display) {
            put(f, path, "integer", v.to_string().into_bytes());
        }
        fn container(f: &mut Vec<View<'_>>, path: &str, kind: &str, n: usize) {
            put(f, path, kind, (n as u64).to_le_bytes().to_vec());
        }
        for path in ["/", "/drawing", "/rng", "/world", "/world/ai_context"] {
            put(&mut f, path, "dict", vec![]);
        }
        if slots.is_none() {
            put(
                &mut f,
                "/world/weather",
                "json:Weather",
                serde_json::to_vec(&self.weather).unwrap(),
            );
            put(
                &mut f,
                "/world/local_water_grid",
                "json:WaterGrid",
                serde_json::to_vec(&self.local_water.grid).unwrap(),
            );
        }
        scalar(&mut f, "/world/wetness", self.wetness);
        put(
            &mut f,
            "/world/tyres",
            "binary:Tyres",
            super::tyres::bytes(&self.tyres),
        );
        put(
            &mut f,
            "/world/tyre_strategy",
            "binary:TyreStrategy",
            super::tyres::strategy_bytes(&self.tyre_strategy),
        );
        put(
            &mut f,
            "/world/braking",
            "binary:Braking",
            self.braking.clone(),
        );
        put(
            &mut f,
            "/world/bollard_wheels",
            "binary:BollardWheels",
            self.bollard_wheels.clone(),
        );
        put(
            &mut f,
            "/world/scenery_penalty_ticks",
            "binary:SceneryPenaltyTicks",
            self.scenery_penalty_ticks.clone(),
        );
        if self.settings.terminal_damage {
            put(
                &mut f,
                "/world/retired_at",
                "binary:RetiredAt",
                retired_at_bytes(&self.retired_at),
            );
        }
        put(
            &mut f,
            "/world/local_water_rain",
            "f64",
            self.local_water.rain.to_le_bytes().to_vec(),
        );
        put(
            &mut f,
            "/world/local_water_contacts",
            "binary:WaterContacts",
            self.local_water.contact_bytes(),
        );
        paged(
            &mut f,
            "/world/local_water_cells",
            &self.local_water.cells,
            &[self.local_water.cells.len()],
        );
        put(
            &mut f,
            "/world/weather_seed",
            "scalar:<u4",
            self.weather_seed.to_le_bytes().to_vec(),
        );
        put(
            &mut f,
            "/world/weather_cycle_ticks",
            "scalar:<u8",
            self.weather_cycle_ticks.to_le_bytes().to_vec(),
        );
        put(
            &mut f,
            "/world/weather_race_cycles",
            "scalar:<u4",
            self.weather_race_cycles.to_le_bytes().to_vec(),
        );
        integer(
            &mut f,
            "/world/extended_starting_grid",
            u8::from(self.extended_starting_grid),
        );
        integer(&mut f, "/world/scenery_penalty", self.scenery_penalty as u8);
        integer(&mut f, "/world/slipstream", self.slipstream as u8);
        if let Some(flags) = &self.blue_flags {
            put(
                &mut f,
                "/world/blue_flags",
                "binary:BlueFlags",
                flags.state_bytes(),
            );
        }
        if let Some(grid) = &self.start_grid {
            put(
                &mut f,
                "/world/start_grid",
                "binary:StartGrid",
                grid.state_bytes(),
            );
        }
        if let Some(ai) = &self.gr2_ai {
            put(
                &mut f,
                "/world/gr2_route",
                "binary:Gr2Route",
                ai.route_bytes(),
            );
            put(
                &mut f,
                "/world/gr2_drivers",
                "binary:Gr2Drivers",
                ai.state_bytes(),
            );
        }
        if let Some(traffic) = &self.pit_traffic {
            put(
                &mut f,
                "/world/pit_traffic",
                "binary:PitTraffic",
                traffic.state_bytes(),
            );
        }
        container(&mut f, "/cars", "list", self.cars.len());
        container(&mut f, "/definitions", "list", self.cars.len());
        for (i, c) in self.cars.iter().enumerate() {
            bytes(&mut f, &format!("/cars/{i}"), &c.state.raw, &[404]);
            bytes(
                &mut f,
                &format!("/definitions/{i}"),
                &c.definition.raw,
                &[1344],
            );
        }
        let d = &self.drawing;
        for (name, v) in [
            ("camera", d.camera),
            ("depth_axis", d.depth_axis),
            ("horizontal", d.horizontal),
            ("vertical", d.vertical),
        ] {
            floats(&mut f, &format!("/drawing/{name}"), &v, &[3]);
        }
        for (name, v) in [
            ("aspect", d.aspect),
            ("cell_size", d.cell),
            ("depth_scale", d.depth_scale),
            ("height", d.height),
            ("scale", d.scale),
            ("world_size", d.size),
        ] {
            scalar(&mut f, &format!("/drawing/{name}"), v);
        }
        paged(&mut f, "/drawing/base", &d.base, &[d.rows, d.width]);
        paged(&mut f, "/drawing/pixels", &d.pixels, &[d.rows, d.width]);
        bytes(&mut f, "/drawing/light", &d.light, &[256]);
        bytes(&mut f, "/drawing/dark", &d.dark, &[256]);
        f.push(View {
            path: "/drawing/depth".into(),
            layout: format!("array:<u2:[{},{}]", d.rows, d.width),
            data: Data::PagedU16(&d.depth),
        });
        for path in ["/drawing/heights", "/world/heights"] {
            if self.heightmap.samples.len() == 4096 {
                bytes(&mut f, path, &self.heightmap.samples, &[64, 64]);
            } else {
                f.push(View {
                    path: path.into(),
                    layout: "array:<f4:[256,256]".into(),
                    data: Data::Borrowed(&self.heightmap.samples),
                });
            }
        }
        put(
            &mut f,
            "/objects",
            "bytes",
            match slots {
                Some(slots) => slots.iter().flat_map(|&i| self.objects[i].raw).collect(),
                None => self.objects.iter().flat_map(|v| v.raw).collect(),
            },
        );
        put(
            &mut f,
            "/pits",
            "bytes",
            self.pits.iter().flat_map(|v| v.raw).collect(),
        );
        integer(&mut f, "/rng/cursor", self.rng.cursor);
        floats(&mut f, "/rng/table", &self.rng.table, &[256]);
        floats(&mut f, "/world/acceleration", &self.acceleration, &[3]);
        scalar(&mut f, "/world/impact_accumulator", self.impact);
        scalar(&mut f, "/world/water_height", self.water);
        put(
            &mut f,
            "/world/takeover",
            "binary:Takeover",
            self.takeover.state_bytes(),
        );
        put(
            &mut f,
            "/world/recovery",
            "binary:Recovery",
            self.recovery.state_bytes(),
        );
        put(
            &mut f,
            "/world/skill_randomisation",
            "binary:SkillRandomisation",
            self.skill_randomisation.state_bytes(),
        );
        // Hotlap also records its collision mode explicitly.
        if self.hotlap {
            put(&mut f, "/world/hotlap", "bool", vec![1]);
        }
        if self.inactive_cars != 0 {
            put(
                &mut f,
                "/world/inactive_cars",
                "u32",
                self.inactive_cars.to_le_bytes().to_vec(),
            );
        }
        bytes(&mut f, "/world/counters", &self.counters, &[4]);
        paged(
            &mut f,
            "/world/material",
            &self.material,
            &[self.material.len()],
        );
        put(
            &mut f,
            "/world/particles",
            &format!("array:|u1:[{},28]", self.particles.len()),
            self.particles.iter().flat_map(|v| v.raw).collect(),
        );
        if slots.is_none() {
            put(
                &mut f,
                "/world/limiter_polygons",
                "binary:PitLimitPolygons",
                crate::pit_limits::bytes(&self.limiter_polygons),
            );
            floats(
                &mut f,
                "/world/limiter_lines",
                &self.limiters.iter().flatten().copied().collect::<Vec<_>>(),
                &[self.limiters.len(), 5],
            );
            floats(
                &mut f,
                "/world/ai_racing",
                &self.ai_racing.iter().flatten().copied().collect::<Vec<_>>(),
                &[self.ai_racing.len(), 3],
            );
            floats(
                &mut f,
                "/world/ai_pit",
                &self.ai_pit.iter().flatten().copied().collect::<Vec<_>>(),
                &[self.ai_pit.len(), 3],
            );
        }
        for (name, v) in [
            ("ai_entry", self.ai_entry as u64),
            ("ai_exit", self.ai_exit as u64),
            ("ai_track_length", u64::from(self.track_length)),
            ("player_count", self.cars.len() as u64),
            ("ring", self.ring as u64),
            ("tick", self.tick),
        ] {
            integer(&mut f, &format!("/world/{name}"), v);
        }
        for (name, v) in [
            ("laps", u64::from(self.laps)),
            ("leader_lap", u64::from(self.leader_lap)),
            ("tick", self.ai_tick),
        ] {
            integer(&mut f, &format!("/world/ai_context/{name}"), v);
        }
        container(&mut f, "/world/participant_ids", "tuple", self.ids.len());
        container(&mut f, "/world/ai_skills", "tuple", self.skills.len());
        container(&mut f, "/world/ai_applied", "list", self.ai_applied.len());
        for (i, id) in self.ids.iter().enumerate() {
            put(
                &mut f,
                &format!("/world/participant_ids/{i}"),
                "utf8",
                id.as_bytes().to_vec(),
            );
        }
        for (i, skill) in self.skills.iter().enumerate() {
            let p = format!("/world/ai_skills/{i}");
            if let Some(s) = skill {
                integer(&mut f, &p, s);
            } else {
                put(&mut f, &p, "none", vec![]);
            }
        }
        for (i, applied) in self.ai_applied.iter().enumerate() {
            let p = format!("/world/ai_applied/{i}");
            if let Some((a, s)) = applied {
                container(&mut f, &p, "tuple", 2);
                integer(&mut f, &format!("{p}/0"), a);
                put(&mut f, &format!("{p}/1"), "f64", s.to_le_bytes().to_vec());
            } else {
                put(&mut f, &p, "none", vec![]);
            }
        }
        put(&mut f, "/world/settings", "dataclass:Settings", vec![]);
        for (name, v) in [
            ("tyre_wear", self.settings.tyre_wear),
            ("fuel_use", self.settings.fuel_use),
            ("damage", self.settings.damage),
            ("fuel_mass", self.settings.fuel_mass),
        ] {
            integer(&mut f, &format!("/world/settings/{name}"), v);
        }
        for (name, v) in [
            ("car_collision_damage", self.settings.car_collision_damage),
            (
                "scenery_collision_damage",
                self.settings.scenery_collision_damage,
            ),
        ] {
            integer(&mut f, &format!("/world/settings/{name}"), v);
        }
        integer(
            &mut f,
            "/world/settings/terminal_damage",
            u8::from(self.settings.terminal_damage),
        );
        if slots.is_some() {
            f.retain(|v| super::persistence::snapshot_mutable(&v.path));
        }
        f.sort_unstable_by(|a, b| a.path.cmp(&b.path));
        f
    }

    pub(crate) fn begin_material_changes(&mut self) {
        self.material_changes.clear();
    }

    pub(crate) fn set_material(&mut self, index: usize, value: u8) {
        let before = self.material[index];
        if before != value {
            self.material_changes.push((index, before));
            self.material[index] = value;
        }
    }

    /// Same sorted, net per-tick deltas as a whole-map comparison. Repeated writes
    /// retain the first pre-tick value, including cells that return to that value.
    pub fn append_material_changes(&mut self, tick: u64, out: &mut Vec<[u64; 3]>) {
        append_material_changes(&self.material, &mut self.material_changes, tick, out);
        self.material_changes.clear();
    }
}

fn append_material_changes(
    material: &(impl std::ops::Index<usize, Output = u8> + ?Sized),
    changes: &mut Vec<(usize, u8)>,
    tick: u64,
    out: &mut Vec<[u64; 3]>,
) {
    changes.sort_by_key(|&(index, _)| index);
    changes.dedup_by_key(|(index, _)| *index);
    out.extend(changes.iter().filter_map(|&(index, before)| {
        let after = material[index];
        (before != after).then_some([tick, index as u64, u64::from(after)])
    }));
}

/// Assert that two worlds hold identical fields, naming the paths that differ.
/// The same check as comparing `fields()` or `persistence::capture`, without
/// copying or hex-encoding either world, which dominated per-tick comparisons.
#[macro_export]
macro_rules! assert_same_fields {
    ($left:expr, $right:expr $(,)?) => {
        $crate::assert_same_fields!($left, $right, "worlds differ")
    };
    ($left:expr, $right:expr, $($message:tt)+) => {{
        let differing = $crate::physics::world::World::differing_fields(&$left, &$right);
        assert!(
            differing.is_empty(),
            "{}: fields differ: {differing:?}",
            format_args!($($message)+)
        );
    }};
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gr2_routes_have_controller_spacing_independent_of_authored_density() {
        let sparse = [[0., 0.], [20., 0.], [20., 20.], [0., 20.]];
        let dense: Vec<_> = (0..80)
            .map(|i| match i / 20 {
                0 => [i as f32, 0.],
                1 => [20., (i - 20) as f32],
                2 => [(60 - i) as f32, 20.],
                _ => [0., (80 - i) as f32],
            })
            .collect();
        let route = gr2_route(&sparse, true);
        assert_eq!(route, gr2_route(&dense, true));
        assert_eq!(route.len(), 16);
        assert_eq!(route[0], sparse[0]);
        assert_eq!(route.last(), Some(&[0., 5.])); // Closing edge, no duplicate seam.
        for (a, b) in route.iter().zip(route.iter().cycle().skip(1)) {
            assert_eq!((b[0] - a[0]).hypot(b[1] - a[1]), 5.);
        }
    }

    #[test]
    fn gr2_pit_route_keeps_both_endpoints_and_direction_without_closing() {
        let line = [[1.25, 2.5], [1.25, 2.5], [13.25, 2.5]];
        assert_eq!(
            gr2_route(&line, false),
            [[1.25, 2.5], [7.25, 2.5], [13.25, 2.5]]
        );
        let reversed: Vec<_> = line.into_iter().rev().collect();
        assert_eq!(
            gr2_route(&reversed, false),
            [[13.25, 2.5], [7.25, 2.5], [1.25, 2.5]]
        );
        assert!(gr2_route(&[], true).is_empty());
        assert_eq!(gr2_route(&[[1., 2.]], false), [[1., 2.]]);
        assert_eq!(gr2_route(&[[1., 2.], [1., 2.]], true), [[1., 2.], [1., 2.]]);
    }

    #[test]
    fn start_conditions_set_damage_fuel_tyres_and_derived_mass_before_the_first_tick() {
        let track =
            Track::decode(include_bytes!("../../../../assets/tracks/RR/kaward.trk")).unwrap();
        let car = crate::assets::car::decode_pack(include_bytes!(
            "../../../../assets/cars/RR/ReverseRally.car"
        ))
        .unwrap()
        .remove(0);
        let participants: Vec<_> = [None, Some(80)]
            .into_iter()
            .enumerate()
            .map(|(slot, skill)| Participant {
                id: IDS[slot].into(),
                car: car.clone(),
                skill,
            })
            .collect();
        let settings = Settings {
            fuel_use: 40,
            fuel_mass: 60,
            ..Default::default()
        };
        let build =
            || World::construct(&track, &participants, 7, settings, 0, Some(5), false).unwrap();
        // No condition, or a new car's, changes nothing.
        let base = build();
        for conditions in [[None, None], [Some(Condition::NEW), Some(Condition::NEW)]] {
            let mut world = build();
            world.start_in_condition(&conditions).unwrap();
            assert_eq!(world.fields(), base.fields());
        }
        let worn = Condition {
            damage_raw: 30000,
            fuel_raw: 1200,
            tyre_condition_raw: 20000,
        };
        let mut world = build();
        world.start_in_condition(&[None, Some(worn)]).unwrap();
        assert_eq!(world.cars[0].state.raw, base.cars[0].state.raw);
        let v = &world.cars[1];
        assert_eq!(
            [v.state.u16(0xe2), v.state.u16(0xe0), v.state.u16(0xde)],
            [30000, 1200, 20000]
        );
        let mass = (60. * 1200.) * (1.0 / 65536.0) + v.param(0xb0);
        assert_eq!(v.state.get(0xc8), mass);
        assert_eq!(v.state.get(0xc4), 1200.0 / (mass + 200.0));
        // The AI's first fuel decision sees the tank it starts with.
        assert_eq!(base.cars[1].state.raw[2], 0);
        assert_eq!(v.state.raw[2], 1);
        for (conditions, message) in [
            (
                vec![
                    None,
                    Some(Condition {
                        damage_raw: TERMINAL_DAMAGE_RAW,
                        ..Condition::NEW
                    }),
                ],
                "below 65208",
            ),
            (
                vec![Some(Condition {
                    fuel_raw: 0,
                    ..Condition::NEW
                })],
                "one entry per car",
            ),
            (
                vec![
                    Some(Condition {
                        fuel_raw: 0,
                        ..Condition::NEW
                    }),
                    None,
                ],
                "empty tank",
            ),
        ] {
            let error = build().start_in_condition(&conditions).unwrap_err();
            assert!(error.to_string().contains(message), "{error}");
        }
        let mut started = build();
        started.tick = 1;
        assert!(started.start_in_condition(&[None, None]).is_err());
        let parsed: Condition = serde_json::from_str(r#"{"damage_raw":5}"#).unwrap();
        assert_eq!(
            parsed,
            Condition {
                damage_raw: 5,
                ..Condition::NEW
            }
        );
        assert!(serde_json::from_str::<Condition>(r#"{"fuel":5}"#).is_err());
    }

    #[test]
    fn terrain_deltas_keep_first_old_value_and_sorted_net_changes() {
        let mut changes = vec![(3, 0), (1, 7), (3, 2), (0, 9), (0, 1), (1, 8)];
        let mut out = vec![[9, 5, 4]];
        append_material_changes(&[9, 8, 0, 3], &mut changes, 10, &mut out);
        assert_eq!(out, [[9, 5, 4], [10, 1, 8], [10, 3, 3]]);
    }
}
