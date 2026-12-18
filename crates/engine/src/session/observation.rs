//! Typed read-only car observations shared by simulation and presentation.
use anyhow::{Context, Result, bail, ensure};
use serde_json::Value;
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize)]
pub struct Pose {
    pub position: [f64; 3],
    pub basis: [[f64; 3]; 3],
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
pub struct State {
    pub values: [f64; 25],
}

impl State {
    pub fn parse(value: &Value, protocol: u64) -> Result<Self> {
        let state = match protocol {
            4 => {
                ensure!(
                    value["telemetry"]["schema"] == "physical-array25-v1",
                    "Unknown telemetry schema"
                );
                let pose: Pose = serde_json::from_value(value["pose"].clone())?;
                let values: [f64; 25] =
                    serde_json::from_value(value["telemetry"]["values"].clone())?;
                ensure!(
                    pose.position == values[..3] && pose.basis.as_flattened() == &values[9..18],
                    "Pose/telemetry mismatch"
                );
                Self { values }
            }
            _ => bail!("Unsupported state protocol"),
        };
        ensure!(
            state.values().iter().all(|v| v.is_finite()),
            "Nonfinite native session state"
        );
        Ok(state)
    }

    pub fn values(&self) -> &[f64] {
        &self.values
    }

    #[cfg(feature = "graphics")]
    pub fn readout(&self) -> [f64; 10] {
        let v = &self.values;
        [
            v[0],
            v[2],
            v[3],
            v[5],
            v[17].atan2(v[15]),
            v[7],
            v[18],
            v[19],
            v[16].clamp(-1., 1.).asin(),
            0.,
        ]
    }
}

/// Encoded throttle, brake, left and right. See [crate::physics::controls].
pub type Controls = [u8; 4];
pub const MAX_PLAYERS: usize = crate::physics::world::MAX_DRIVERS;
pub type InputFrame = [Controls; MAX_PLAYERS];

#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Deserialize, serde::Serialize)]
pub struct Consumables {
    pub waiting: bool,
    pub ghost: bool,
    pub pit_ghost: bool,
    #[serde(deserialize_with = "Option::deserialize")]
    pub pit_crew: Option<usize>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub pit_allocated_at_tick: Option<u64>,
    pub tyre_condition_raw: u16,
    pub wet_tyres: bool,
    #[serde(deserialize_with = "Option::deserialize")]
    pub tyre_choice: Option<crate::physics::tyres::Choice>,
    pub fuel_raw: u16,
    pub damage_raw: u16,
    pub runtime_mass: f64,
    pub pit_limiter: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
pub struct Frame {
    pub braking: [bool; MAX_PLAYERS],
    /// Effective skill at this boundary; humans and unused slots have no skill.
    pub ai_skills: [Option<u8>; MAX_PLAYERS],
    pub controllers: [u8; MAX_PLAYERS],
    pub controller_ghosts: [bool; MAX_PLAYERS],
    /// Blue flags: bit `j` of slot `i` is set while car `i` is ahead of car
    /// `j` and they pass through each other.
    pub lapping: [u32; MAX_PLAYERS],
    pub weather: crate::weather::Sample,
    pub wheel_water: [crate::local_water::WheelWater; MAX_PLAYERS],
    pub cars: [State; MAX_PLAYERS],
    pub consumables: [Consumables; MAX_PLAYERS],
    pub servicing: [bool; MAX_PLAYERS],
    pub released_at: [Option<u64>; MAX_PLAYERS],
    pub wave_countdown: Option<crate::physics::start_grid::WaveCountdown>,
    pub source_tick: u64,
    pub count: usize,
}

impl std::ops::Deref for Frame {
    type Target = State;
    fn deref(&self) -> &State {
        &self.cars[0]
    }
}

impl Frame {
    pub fn recovery_before_native(
        mut self,
        after: &Self,
        applied: &super::transport::Applied,
    ) -> Self {
        for &(slot, position) in &applied.recovery_positions {
            self.cars[slot] = after.cars[slot];
            for (axis, value) in position.into_iter().enumerate() {
                self.cars[slot].values[axis] = f64::from(value);
            }
            self.servicing[slot] = false;
        }
        self
    }
    /// A recovery teleport is not a driven segment and cannot cross race gates.
    pub fn recovery_before(mut self, after: &Self, ids: &[String], applied: &Value) -> Self {
        if let Some(recovered) = applied["recovery_positions"].as_object() {
            for (i, id) in ids.iter().enumerate() {
                if recovered.contains_key(id) {
                    self.cars[i] = after.cars[i];
                    for axis in 0..3 {
                        self.cars[i].values[axis] = applied["recovery_positions"][id][axis]
                            .as_f64()
                            .expect("Native recovery position");
                    }
                    self.servicing[i] = false;
                }
            }
        }
        self
    }
    pub fn parse(value: &Value, ids: &[String]) -> Result<Self> {
        ensure!(
            (1..=MAX_PLAYERS).contains(&ids.len()),
            "One to twenty-four participants required"
        );
        let cars = value["cars"].as_object().context("Missing roster frame")?;
        ensure!(
            cars.len() == ids.len() && ids.iter().all(|id| cars.contains_key(id)),
            "State participant IDs mismatch"
        );
        let mut result = Self {
            braking: serde_json::from_value(value["braking"].clone())?,
            ai_skills: [None; MAX_PLAYERS],
            controllers: [0; MAX_PLAYERS],
            controller_ghosts: [false; MAX_PLAYERS],
            lapping: [0; MAX_PLAYERS],
            weather: serde_json::from_value(value["weather"].clone())?,
            wheel_water: serde_json::from_value(value["wheel_water"].clone())?,
            cars: [State { values: [0.; 25] }; MAX_PLAYERS],
            consumables: [Consumables::default(); MAX_PLAYERS],
            servicing: [false; MAX_PLAYERS],
            released_at: [None; MAX_PLAYERS],
            wave_countdown: serde_json::from_value(value["wave_countdown"].clone())?,
            source_tick: value["source_tick"]
                .as_u64()
                .context("Missing source tick")?,
            count: ids.len(),
        };
        let controllers: Vec<u8> = serde_json::from_value(value["controllers"].clone())?;
        ensure!(
            controllers.len() == ids.len() && controllers.iter().all(|&m| m <= 2),
            "Invalid controller observation"
        );
        result.controllers[..ids.len()].copy_from_slice(&controllers);
        let ghosts: Vec<bool> = serde_json::from_value(value["controller_ghosts"].clone())?;
        ensure!(
            ghosts.len() == ids.len(),
            "Invalid controller ghost observation"
        );
        result.controller_ghosts[..ids.len()].copy_from_slice(&ghosts);
        if let Some(lapping) = value.get("lapping").filter(|v| !v.is_null()) {
            let lapping: Vec<u32> = serde_json::from_value(lapping.clone())?;
            ensure!(
                lapping.len() == ids.len() && crate::physics::blue_flags::valid(&lapping),
                "Invalid blue flag observation"
            );
            result.lapping[..ids.len()].copy_from_slice(&lapping);
        }
        result.weather.validate()?;
        ensure!(
            result.wheel_water.iter().all(|w| w
                .wetness
                .iter()
                .all(|v| v.is_finite() && (0. ..=1.).contains(v))),
            "Invalid wheel water observation"
        );
        let released: Vec<Option<u64>> = serde_json::from_value(value["released_at"].clone())?;
        ensure!(
            released.len() == ids.len(),
            "Release tick participant count differs"
        );
        result.released_at[..ids.len()].copy_from_slice(&released);
        for (i, id) in ids.iter().enumerate() {
            result.ai_skills[i] = serde_json::from_value(
                cars[id]
                    .get("ai_skill")
                    .context("Missing AI skill observation")?
                    .clone(),
            )?;
            ensure!(
                result.ai_skills[i].is_none_or(|skill| skill <= 200),
                "Invalid AI skill observation"
            );
            result.cars[i] = State::parse(&cars[id], 4)?;
            result.consumables[i] = serde_json::from_value(cars[id]["consumables"].clone())?;
            ensure!(
                result.consumables[i].waiting == result.released_at[i].is_none()
                    && result.released_at[i].is_none_or(|tick| tick <= result.source_tick),
                "Release timing differs from waiting status"
            );
            ensure!(
                result.consumables[i].runtime_mass.is_finite()
                    && result.consumables[i].runtime_mass > 0.,
                "Invalid runtime mass"
            );
            result.servicing[i] = !cars[id]["consumables"]["service"]
                .as_array()
                .context("Missing service status")?
                .is_empty();
        }
        Ok(result)
    }
}

impl Frame {
    pub fn from_records(
        vehicles: &[crate::physics::records::Vehicle],
        pits: &[crate::physics::records::PitRecord],
        tick: u64,
    ) -> Result<Self> {
        ensure!(
            (1..=MAX_PLAYERS).contains(&vehicles.len()),
            "One to twenty-four participants required"
        );
        let mut frame = Self {
            braking: [false; MAX_PLAYERS],
            ai_skills: [None; MAX_PLAYERS],
            controllers: [0; MAX_PLAYERS],
            controller_ghosts: [false; MAX_PLAYERS],
            lapping: [0; MAX_PLAYERS],
            weather: crate::weather::Sample::default(),
            wheel_water: [crate::local_water::WheelWater::default(); MAX_PLAYERS],
            cars: [State { values: [0.; 25] }; MAX_PLAYERS],
            consumables: [Consumables::default(); MAX_PLAYERS],
            servicing: [false; MAX_PLAYERS],
            released_at: [None; MAX_PLAYERS],
            wave_countdown: None,
            source_tick: tick,
            count: vehicles.len(),
        };
        frame.released_at[..vehicles.len()].fill(Some(0));
        for (i, v) in vehicles.iter().enumerate() {
            frame.ai_skills[i] = ai_skill(v)?;
            frame.cars[i] = State {
                values: super::telemetry(v, tick)?,
            };
            let mass = f64::from(v.state.get(0xc8));
            ensure!(mass.is_finite() && mass > 0., "Invalid runtime mass");
            frame.consumables[i] = Consumables {
                tyre_condition_raw: v.state.u16(0xde),
                fuel_raw: v.state.u16(0xe0),
                damage_raw: v.state.u16(0xe2),
                runtime_mass: mass,
                pit_limiter: v.state.raw[0xd8] != 0,
                ..Consumables::default()
            };
            frame.servicing[i] = pits
                .iter()
                .any(|p| crate::physics::pits::owner(p) == Some(i));
        }
        Ok(frame)
    }
    pub fn departures(&mut self, grid: &crate::physics::start_grid::StartGrid) {
        self.released_at[..self.count].copy_from_slice(&grid.released_at);
        self.wave_countdown = grid.countdown;
        for i in 0..self.count {
            self.consumables[i].waiting = grid.waiting(i);
            self.consumables[i].ghost = grid.ghost[i];
        }
    }
    pub fn pit_traffic(&mut self, traffic: &crate::physics::pit_traffic::PitTraffic) {
        for i in 0..self.count {
            self.consumables[i].ghost |= traffic.ghost[i];
            self.consumables[i].pit_ghost = traffic.ghost[i];
            self.servicing[i] = traffic.service(i).is_some();
            self.consumables[i].pit_crew = traffic.targets[i].map(|crew| crew + 1);
            self.consumables[i].pit_allocated_at_tick = traffic.allocated_at[i];
        }
    }
    pub fn recovery(&mut self, recovery: &crate::physics::recovery::Recovery, tick: u64) {
        for i in 0..self.count {
            self.consumables[i].ghost |= recovery.cars[i].ghost;
            self.consumables[i].pit_limiter |= recovery.limited(i, tick);
        }
    }
    pub fn blue_flags(&mut self, flags: &crate::physics::blue_flags::BlueFlags) {
        self.lapping[..self.count].copy_from_slice(flags.ahead());
    }
    /// Whether blue flags let cars `a` and `b` pass through each other.
    pub fn blue_flagged(&self, a: usize, b: usize) -> bool {
        (self.lapping[a] >> b | self.lapping[b] >> a) & 1 != 0
    }
    pub fn takeover(&mut self, takeover: &crate::physics::takeover::Takeover) {
        for (slot, driver) in takeover.0.iter().enumerate() {
            self.consumables[slot].ghost |= driver.ghost;
            self.controllers[slot] = driver.mode;
            self.controller_ghosts[slot] = driver.ghost;
        }
    }
    pub fn from_world(world: &crate::physics::world::World) -> Result<Self> {
        let mut frame = Self::from_records(&world.cars, &world.pits, world.tick)?;
        for (slot, &braking) in world.braking.iter().enumerate() {
            frame.braking[slot] = braking != 0;
        }
        frame.weather = world
            .weather
            .sample(world.tick, world.wetness, world.weather_schedule());
        for (slot, car) in world.cars.iter().enumerate() {
            frame.consumables[slot].wet_tyres = world.tyres[slot].wet;
            frame.wheel_water[slot] = world.local_water.wheels(
                car,
                slot,
                (&world.material, world.surface_side()),
                world.drawing.size,
                world.wetness,
            );
        }
        if let Some(grid) = &world.start_grid {
            frame.departures(grid);
        }
        if let Some(traffic) = &world.pit_traffic {
            frame.pit_traffic(traffic);
        }
        frame.recovery(&world.recovery, world.tick);
        frame.takeover(&world.takeover);
        if let Some(flags) = &world.blue_flags {
            frame.blue_flags(flags);
        }
        for i in 0..frame.count {
            if world.inactive(i) {
                frame.released_at[i] = None;
                frame.consumables[i].waiting = true;
                frame.consumables[i].ghost = true;
            }
        }
        frame.tyre_choices(
            &world.tyres,
            crate::physics::tyres::show_choice_by_default(
                world.wetness,
                world.weather,
                world.tick,
                world.weather_schedule(),
            ),
        );
        Ok(frame)
    }
    pub fn tyre_choices(&mut self, tyres: &[crate::physics::tyres::State], show_by_default: bool) {
        for (slot, tyres) in tyres.iter().enumerate() {
            self.consumables[slot].tyre_choice = tyres
                .choice(show_by_default)
                .filter(|_| self.servicing[slot] && self.ai_skills[slot].is_none());
        }
    }
}

pub(super) fn ai_skill(vehicle: &crate::physics::records::Vehicle) -> Result<Option<u8>> {
    if vehicle.state.u32(0x48) != 0 {
        return Ok(None);
    }
    let skill = vehicle.state.u32(0x4c);
    ensure!(skill <= 200, "Invalid AI skill observation");
    Ok(Some(skill as u8))
}
