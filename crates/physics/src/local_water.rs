//! Deterministic traffic drying. A shared rain integral washes away deficits
//! even below global saturation. Decks always use global wetness.
use crate::physics::paged::Paged;
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

pub const GROUND_SIDE: usize = 256;
pub const MAX_CELLS: usize = GROUND_SIDE * GROUND_SIDE;
pub const MAX_DRYING: f32 = 0.30;
/// Minimum rain washout rate; saturation overflow can raise it further.
pub const RAIN_REWET_PER_SECOND: f32 = 0.008;

pub fn traffic_strength(field_size: usize) -> f32 {
    (6. / field_size.max(1) as f32).min(1.)
}

pub const NO_SURFACE: u32 = u32::MAX;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct WheelWater {
    pub wetness: [f32; 4],
    pub paved: [bool; 4],
}

pub fn paved(material: u8) -> bool {
    matches!(material, 1..=7 | 28..=39)
}
pub fn paved_deck(kind: u8) -> bool {
    // GR1 road bridges; GR2 road bridges and paved ramp. Piers, pedestrian
    // bridges, wooden decks and the stand's special hard contact are excluded.
    matches!(kind, 17 | 18 | 218 | 219 | 222)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Grid {
    pub size: f32,
}
impl Grid {
    pub fn taps(&self, p: [f32; 3]) -> Option<[(usize, f32); 4]> {
        let x = p[0] / self.size;
        let z = p[2] / self.size;
        if !(0. ..=1.).contains(&x) || !(0. ..=1.).contains(&z) {
            return None;
        }
        let x = (x * GROUND_SIDE as f32 - 0.5).clamp(0., (GROUND_SIDE - 1) as f32);
        let z = (z * GROUND_SIDE as f32 - 0.5).clamp(0., (GROUND_SIDE - 1) as f32);
        let a = x.floor() as usize;
        let b = z.floor() as usize;
        let dx = x - a as f32;
        let dz = z - b as f32;
        Some([
            (b * GROUND_SIDE + a, (1. - dx) * (1. - dz)),
            (
                b * GROUND_SIDE + (a + 1).min(GROUND_SIDE - 1),
                dx * (1. - dz),
            ),
            (
                (b + 1).min(GROUND_SIDE - 1) * GROUND_SIDE + a,
                (1. - dx) * dz,
            ),
            (
                (b + 1).min(GROUND_SIDE - 1) * GROUND_SIDE + (a + 1).min(GROUND_SIDE - 1),
                dx * dz,
            ),
        ])
    }
}

#[derive(Clone, Debug)]
pub struct LocalWater {
    pub grid: Grid,
    // Little endian f64 deficit threshold per cell. Zero is untouched. COW pages
    // integrate with replay's sparse byte deltas and transactional world clones.
    pub cells: Paged<u8>,
    pub rain: f64,
    // Derived upper bound, rebuilt on restore; never authoritative saved state.
    max_threshold: f64,
    // Previous native contact: 0 ground/no deck, 1 paved deck, MAX unpaved deck.
    // This only controls road mist; all deck grip and water stay global.
    pub contacts: [[u32; 4]; 24],
}
impl LocalWater {
    /// Bit-identical state, including the derived bound.
    pub(crate) fn same_state(&self, other: &Self) -> bool {
        let Self {
            grid,
            cells,
            rain,
            max_threshold,
            contacts,
        } = self;
        grid.size.to_bits() == other.grid.size.to_bits()
            && cells == &other.cells
            && rain.to_bits() == other.rain.to_bits()
            && max_threshold.to_bits() == other.max_threshold.to_bits()
            && contacts == &other.contacts
    }
    pub fn changed_cells(&self, previous: Option<&Self>) -> Vec<usize> {
        self.cells
            .pages()
            .iter()
            .enumerate()
            .flat_map(|(page, bytes)| {
                let old = previous.and_then(|p| p.cells.pages().get(page));
                let same = old.is_some_and(|old| Arc::ptr_eq(bytes, old));
                (0..if same { 0 } else { bytes.len() / 8 })
                    .filter(move |&i| {
                        old.is_none_or(|old| old[i * 8..i * 8 + 8] != bytes[i * 8..i * 8 + 8])
                    })
                    .map(move |i| page * crate::physics::paged::PAGE / 8 + i)
            })
            .collect()
    }
    pub fn wheels<M: std::ops::Index<usize, Output = u8> + ?Sized>(
        &self,
        car: &crate::physics::records::Vehicle,
        slot: usize,
        material: (&M, usize),
        size: f32,
        global: f32,
    ) -> WheelWater {
        let (material, side) = material;
        let mut result = WheelWater::default();
        for wheel in 0..4 {
            let p = car.point(wheel);
            let x = (p[0] / size * side as f32).clamp(0., (side - 1) as f32) as usize;
            let z = (p[2] / size * side as f32).clamp(0., (side - 1) as f32) as usize;
            let surface = self.surface(
                slot,
                wheel,
                material[z * side + x],
                car.state.raw[0xe4 + wheel],
            );
            result.paved[wheel] = surface != NO_SURFACE;
            result.wetness[wheel] = self.sample(surface, p, global);
        }
        result
    }
    pub fn surface(&self, slot: usize, wheel: usize, material: u8, flag: u8) -> u32 {
        if flag <= 1 {
            if paved(material) { 0 } else { NO_SURFACE }
        } else {
            let id = self.contacts[slot][wheel];
            if id == 0 { NO_SURFACE } else { id }
        }
    }
    pub fn from_state(grids: &[u8], cells: &[u8], rain: &[u8], contacts: &[u8]) -> Result<Self> {
        let grid: Grid = serde_json::from_slice(grids)?;
        Self::from_grid_state(grid, cells, rain, contacts)
    }
    /// Reuse the validated, immutable admission grid when observing snapshots.
    pub fn from_grid_state(grid: Grid, cells: &[u8], rain: &[u8], contacts: &[u8]) -> Result<Self> {
        ensure!(
            grid.size.is_finite() && grid.size > 0.,
            "Invalid water grid"
        );
        ensure!(cells.len() == MAX_CELLS * 8, "Invalid water atlas size");
        let mut result = Self {
            grid,
            cells: vec![0; cells.len()].into(),
            rain: 0.,
            max_threshold: 0.,
            contacts: [[0; 4]; 24],
        };
        result.restore(cells, rain, contacts)?;
        Ok(result)
    }
    /// The same, sharing a network image's cell pages.
    pub fn from_grid_paged(
        grid: Grid,
        cells: &Paged<u8>,
        rain: &[u8],
        contacts: &[u8],
    ) -> Result<Self> {
        ensure!(
            grid.size.is_finite() && grid.size > 0.,
            "Invalid water grid"
        );
        ensure!(cells.len() == MAX_CELLS * 8, "Invalid water atlas size");
        let mut result = Self {
            grid,
            cells: cells.clone(),
            rain: 0.,
            max_threshold: 0.,
            contacts: [[0; 4]; 24],
        };
        result.restore_paged(cells, rain, contacts)?;
        Ok(result)
    }
    pub fn new(size: f32) -> Self {
        Self {
            grid: Grid { size },
            cells: vec![0; MAX_CELLS * 8].into(),
            rain: 0.,
            max_threshold: 0.,
            contacts: [[0; 4]; 24],
        }
    }
    pub fn threshold(&self, cell: usize) -> f64 {
        f64::from_le_bytes(std::array::from_fn(|i| self.cells[cell * 8 + i]))
    }
    pub fn sample(&self, surface: u32, p: [f32; 3], global: f32) -> f32 {
        let Some(taps) = (surface == 0).then(|| self.grid.taps(p)).flatten() else {
            return global;
        };
        let deficit: f32 = taps
            .into_iter()
            .map(|(i, weight)| {
                ((self.threshold(i) - self.rain).max(0.) as f32).min(global.min(MAX_DRYING))
                    * weight
            })
            .sum();
        (global - deficit).clamp(0., global)
    }
    /// `rate` is the session's `Weather::water_rate`, which also scales how
    /// fast rain raises global water.
    pub fn advance_rain(&mut self, rain: f32, global: f32, rate: f32) {
        if rain <= 0. {
            return;
        }
        // Natural drying may have clipped local water to zero while the stored
        // deficit remained larger than global wetness. Materialize that lower
        // saturation before rain raises global wetness, so no hidden deficit
        // can prevent the first raindrops from wetting those cells.
        let ceiling = self.rain + f64::from(global.min(MAX_DRYING));
        if self.max_threshold > ceiling {
            for i in 0..MAX_CELLS {
                let threshold = self.threshold(i);
                if threshold > ceiling {
                    self.set_threshold(i, ceiling);
                }
            }
            self.max_threshold = ceiling;
        }
        // Wash out deficits below saturation too. Overflow sets a lower bound
        // on local rewetting; do not stack both rates for the same rain tick.
        let rain = f64::from(rain) * f64::from(rate);
        let wash = rain * f64::from(RAIN_REWET_PER_SECOND) / 100.;
        let overflow = (f64::from(global) + rain / 12000. - 1.).max(0.);
        self.rain += wash.max(overflow);
    }
    fn set_threshold(&mut self, cell: usize, value: f64) {
        for (j, byte) in value.to_le_bytes().into_iter().enumerate() {
            if self.cells[cell * 8 + j] != byte {
                self.cells[cell * 8 + j] = byte;
            }
        }
    }
    pub fn dry(
        &mut self,
        surface: u32,
        p: [f32; 3],
        global: f32,
        speed: f32,
        load: f32,
        field_size: usize,
    ) {
        if global <= 0. || speed <= 0.5 || load <= 0.001 {
            return;
        }
        let Some(taps) = (surface == 0).then(|| self.grid.taps(p)).flatten() else {
            return;
        };
        // Normalize distance by cell width: larger cells take longer to cross,
        // so remove less per world unit to keep drying per pass comparable.
        // Bilinear deposition still gives soft edges at the grid's resolution.
        let cell_width = self.grid.size / GROUND_SIDE as f32;
        let amount =
            f64::from(speed.min(100.) * 0.01 / cell_width * 0.045 * traffic_strength(field_size));
        let limit = f64::from(global.min(MAX_DRYING));
        for (i, weight) in taps {
            if weight == 0. {
                continue;
            }
            let deficit = (self.threshold(i) - self.rain).max(0.).min(limit);
            let value = self.rain + (deficit + amount * f64::from(weight)).min(limit);
            self.set_threshold(i, value);
            self.max_threshold = self.max_threshold.max(value);
        }
    }
    pub fn contact_bytes(&self) -> Vec<u8> {
        self.contacts
            .iter()
            .flatten()
            .flat_map(|n| n.to_le_bytes())
            .collect()
    }
    pub fn restore(&mut self, cells: &[u8], rain: &[u8], contacts: &[u8]) -> Result<()> {
        ensure!(cells.len() == self.cells.len(), "Invalid local water shape");
        let (rain, contacts) = Self::checked(rain, contacts)?;
        let max = Self::max_cell(cells, rain)?;
        self.cells.restore_slice(cells);
        self.rain = rain;
        self.max_threshold = max;
        self.contacts = contacts;
        Ok(())
    }
    /// Restore by sharing a network image's cell pages instead of copying them.
    pub fn restore_paged(&mut self, cells: &Paged<u8>, rain: &[u8], contacts: &[u8]) -> Result<()> {
        ensure!(cells.len() == self.cells.len(), "Invalid local water shape");
        let (rain, contacts) = Self::checked(rain, contacts)?;
        let mut max = 0_f64;
        // Pages hold whole cells, so each page validates on its own.
        for page in cells.pages() {
            max = max.max(Self::max_cell(page, rain)?);
        }
        self.cells = cells.clone();
        self.rain = rain;
        self.max_threshold = max;
        self.contacts = contacts;
        Ok(())
    }
    fn checked(rain: &[u8], contacts: &[u8]) -> Result<(f64, [[u32; 4]; 24])> {
        ensure!(contacts.len() == 24 * 16, "Invalid local water shape");
        let rain = f64::from_le_bytes(rain.try_into()?);
        ensure!(
            rain.is_finite() && rain >= 0.,
            "Invalid local rain integral"
        );
        let mut decoded = [[0; 4]; 24];
        for (to, from) in decoded
            .iter_mut()
            .flatten()
            .zip(contacts.as_chunks::<4>().0)
        {
            *to = u32::from_le_bytes(*from);
            ensure!(*to == NO_SURFACE || *to <= 1, "Invalid wheel water surface");
        }
        Ok((rain, decoded))
    }
    /// The largest valid deficit threshold in `cells`, after validating them all.
    fn max_cell(cells: &[u8], rain: f64) -> Result<f64> {
        let (values, rest) = cells.as_chunks::<8>();
        ensure!(rest.is_empty(), "Invalid local water shape");
        let mut max = 0_f64;
        for b in values {
            let n = f64::from_le_bytes(*b);
            ensure!(
                n.is_finite() && n >= 0. && n <= rain + f64::from(MAX_DRYING) + 0.000001,
                "Invalid local water cell"
            );
            max = max.max(n);
        }
        Ok(max)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn local_water_pass_strength_is_consistent_across_world_sizes() {
        // Two wheels following the same six-world-unit straight, at the same
        // physical speeds. Test both a cell centre and an offset tyre path;
        // endpoint sampling introduces a small, bounded discretization error.
        for size in [32., 63., 128., 255.] {
            for speed in [2_f32, 5.] {
                for offset in [0., 0.35] {
                    let mut water = LocalWater::new(size);
                    let cell_width = size / GROUND_SIDE as f32;
                    let p = [127.5 * cell_width, 0., (127.5 + offset) * cell_width];
                    let step = speed * 0.01;
                    let ticks = (6. / step).ceil() as usize;
                    for _wheel in 0..2 {
                        for tick in 0..=ticks {
                            water.dry(
                                0,
                                [p[0] - 3. + tick as f32 * step, 0., p[2]],
                                1.,
                                speed,
                                1.,
                                1,
                            );
                        }
                    }
                    let removed = 1. - water.sample(0, p, 1.);
                    let expected = 0.09 * ((1. - offset).powi(2) + offset.powi(2));
                    assert!(
                        (removed - expected).abs() < 0.004,
                        "size={size}, speed={speed}, offset={offset}: {removed} vs {expected}"
                    );
                }
            }
        }
    }

    #[test]
    fn field_scaling_limits_total_deposit_but_keeps_small_fields_strong() {
        let p = [40.25, 0., 40.25];
        let mut deficits = Vec::new();
        for count in [1, 6, 24] {
            let mut water = LocalWater::new(128.);
            for _ in 0..count {
                water.dry(0, p, 1., 20., 1., count);
            }
            deficits.push(1. - water.sample(0, p, 1.));
        }
        assert!((deficits[1] - 6. * deficits[0]).abs() < 1e-6);
        assert!((deficits[2] - deficits[1]).abs() < 1e-6);
        assert_eq!(traffic_strength(0), 1.);
        assert_eq!(traffic_strength(6), 1.);
        assert_eq!(traffic_strength(24), 0.25);
    }

    #[test]
    fn rain_preserves_a_partial_line_after_ten_seconds_without_raster_writes() {
        let p = [40.25, 0., 40.25];
        // A shorter Auto cycle's water rate washes the line out faster too.
        for (rain, rate) in [(0.2, 1.), (1., 1.), (0.2, 4.), (0.5, 0.5)] {
            let mut water = LocalWater::new(128.);
            for _ in 0..100 {
                water.dry(0, p, 0.6, 20., 1., 1);
            }
            let original = water.clone();
            for _ in 0..1000 {
                water.advance_rain(rain, 0.6, rate);
            }
            let deficit = 0.6 - water.sample(0, p, 0.6);
            let washed = (MAX_DRYING - RAIN_REWET_PER_SECOND * 10. * rain * rate).max(0.);
            assert!((deficit - washed).abs() < 1e-6);
            assert!(water.changed_cells(Some(&original)).is_empty());
        }
    }

    #[test]
    fn local_water_dense_traffic_never_exceeds_thirty_point_delta() {
        let p = [40.25, 0., 40.25];
        for global in [0.15, 0.3, 0.6, 1.] {
            let mut water = LocalWater::new(128.);
            for _car in 0..24 {
                for _wheel in 0..4 {
                    for _tick in 0..100 {
                        water.dry(0, p, global, 20., 1., 1);
                    }
                }
            }
            assert!((water.sample(0, p, global) - (global - MAX_DRYING).max(0.)).abs() < 1e-6);
            for x in 0..20 {
                let wet = water.sample(0, [39.5 + x as f32 * 0.1, 0., 40.25], global);
                assert!(wet >= (global - MAX_DRYING).max(0.) - 1e-6 && wet <= global);
            }
        }
    }

    #[test]
    fn local_water_rain_washes_line_below_and_at_saturation() {
        use crate::weather::{Rain, Weather};
        let p = [40.25, 0., 40.25];
        for rain in [Rain::Light, Rain::Moderate, Rain::Heavy] {
            let weather = Weather {
                rain,
                ..Weather::default()
            };
            for mut global in [0.2, 0.6, 0.99995, 1.] {
                let mut water = LocalWater::new(128.);
                for _ in 0..1000 {
                    water.dry(0, p, global, 20., 1., 1);
                }
                let original = water.clone();
                for tick in 0..300 {
                    let old = water.sample(0, p, global);
                    let next = weather.advance_wetness(
                        tick,
                        global,
                        crate::weather::Schedule::new(0, 6000, 10),
                    );
                    let amount = rain.intensity() / 12000.;
                    let wash = rain.intensity() * RAIN_REWET_PER_SECOND / 100.;
                    let overflow = (f64::from(global) + f64::from(amount) - 1.).max(0.) as f32;
                    let expected = (old + next - global + wash.max(overflow)).min(next);
                    water.advance_rain(rain.intensity(), global, 1.);
                    global = next;
                    assert!((water.sample(0, p, global) - expected).abs() < 2e-7);
                }
                // Ordinary rainfall remains uniform-only; no full-raster writes.
                assert!(water.changed_cells(Some(&original)).is_empty());
            }
        }
        let mut water = LocalWater::new(128.);
        for _ in 0..1000 {
            water.dry(0, p, 1., 20., 1., 1);
        }
        for _ in 0..500 {
            water.advance_rain(1., 1., 1.);
        }
        assert!((water.sample(0, p, 1.) - (0.7 + 500. / 12000.)).abs() < 1e-6);
        for _ in 0..3601 {
            water.advance_rain(1., 1., 1.);
        }
        assert_eq!(water.sample(0, p, 1.), 1.);
    }

    #[test]
    fn local_water_rain_after_natural_drying_has_no_hidden_deficit_after_restore() {
        let p = [40.25, 0., 40.25];
        let mut water = LocalWater::new(128.);
        for _ in 0..1000 {
            water.dry(0, p, 0.8, 20., 1., 1);
        }
        // Natural drying has reduced global wetness below the stored deficit.
        assert_eq!(water.sample(0, p, 0.1), 0.);
        let mut restored = LocalWater::from_state(
            &serde_json::to_vec(&water.grid).unwrap(),
            &water.cells,
            &water.rain.to_le_bytes(),
            &water.contact_bytes(),
        )
        .unwrap();
        let original = water.clone();
        for state in [&mut water, &mut restored] {
            state.advance_rain(1., 0.1, 1.);
        }
        let next = 0.1 + 1. / 12000.;
        assert!(
            (water.sample(0, p, next) - (1. / 12000. + RAIN_REWET_PER_SECOND / 100.)).abs() < 1e-7
        );
        assert_eq!(water.cells, restored.cells);
        assert_eq!(water.rain, restored.rain);
        assert_eq!(water.changed_cells(Some(&original)).len(), 1);
        let previous = water.clone();
        water.advance_rain(1., next, 1.);
        assert!(water.changed_cells(Some(&previous)).is_empty());
    }

    #[test]
    fn local_water_passes_edges_contact_gating_and_rewetting() {
        let mut w = LocalWater::new(128.);
        let p = [40.25, 0., 40.25];
        for (speed, load) in [(0., 1.), (20., 0.), (0.5, 1.)] {
            w.dry(0, p, 1., speed, load, 1);
        }
        assert_eq!(w.sample(0, p, 1.), 1.);
        w.dry(0, p, 1., 20., 1., 1);
        assert!(w.sample(0, p, 1.) > 0.98);
        for _ in 0..150 {
            w.dry(0, p, 1., 20., 1., 1);
        }
        assert!((w.sample(0, p, 1.) - 0.7).abs() < 1e-6);
        assert!(w.sample(0, [40.5, 0., 40.25], 1.) > w.sample(0, p, 1.));
        assert_eq!(w.sample(0, [42., 0., 40.25], 1.), 1.);
        assert_eq!(w.sample(0, p, 0.), 0.);
        for _ in 0..12001 {
            w.advance_rain(1., 1., 1.);
        }
        assert_eq!(w.sample(0, p, 1.), 1.);
    }
    #[test]
    fn local_water_decks_use_global_and_restore_exactly() {
        let mut w = LocalWater::new(128.);
        let p = [64., 4., 64.];
        w.contacts[0] = [1, NO_SURFACE, 0, 0];
        for _ in 0..100 {
            w.dry(w.surface(0, 0, 2, 2), p, 1., 20., 1., 1);
        }
        assert_eq!(w.sample(0, p, 1.), 1., "Deck traffic must not dry ground");
        for _ in 0..100 {
            w.dry(0, p, 1., 20., 1., 1);
        }
        assert!(w.sample(0, p, 1.) < 1.);
        assert_eq!(w.sample(w.surface(0, 0, 2, 2), p, 1.), 1.);
        assert_eq!(w.sample(w.surface(0, 1, 2, 2), p, 1.), 1.);
        let mut restored = LocalWater::new(128.);
        restored
            .restore(&w.cells, &w.rain.to_le_bytes(), &w.contact_bytes())
            .unwrap();
        assert_eq!(restored.cells, w.cells);
        assert_eq!(restored.contacts, w.contacts);
        assert_eq!(restored.sample(0, p, 1.), w.sample(0, p, 1.));
        for m in 0..48 {
            assert_eq!(paved(m), (1..=7).contains(&m) || (28..=39).contains(&m));
        }
        assert!(!paved_deck(14) && !paved_deck(16) && !paved_deck(229));
    }
}
