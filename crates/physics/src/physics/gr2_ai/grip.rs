//! Observed ground grip using the native material, water and compound formulas.
use crate::{local_water::LocalWater, physics::records::Vehicle};
use std::{cell::RefCell, rc::Rc};

#[derive(PartialEq, Eq)]
struct Key {
    surfaces: [u8; 56],
    wheels: [u8; 48],
}
impl Key {
    fn new(car: &Vehicle) -> Self {
        Self {
            surfaces: car.definition.raw[0x2c..0x64].try_into().unwrap(),
            wheels: car.definition.raw[0x504..0x534].try_into().unwrap(),
        }
    }
}

// Definition data only. Water, compound and materials remain live observations.
pub(super) struct Parameters {
    wheels: [[f32; 2]; 4],
    coefficients: [f32; 48],
    normalizer: f32,
    // Unclamped ratios: clamp after averaging four contacts, as in native preview.
    dry: [[f32; 48]; 2],
    uniform_dry: [[f32; 48]; 2],
}
impl Parameters {
    fn new(car: &Vehicle) -> Self {
        let wheels = std::array::from_fn(|i| {
            let p = car.wheel(i);
            [p[0], p[2]]
        });
        let coefficients: [f32; 48] = std::array::from_fn(|m| {
            crate::physics::surfaces::coefficient(&car.definition, m as u8, 0x2c)
                .expect("validated world material")
        });
        let normalizer = car.param(0x34).max(0.01);
        let dry = std::array::from_fn(|compound| {
            std::array::from_fn(|m| {
                let mut grip = coefficients[m];
                if compound != 0 {
                    grip *= crate::physics::tyres::grip(true, m as u8, 0, 0.);
                }
                grip / normalizer
            })
        });
        Self {
            wheels,
            coefficients,
            normalizer,
            dry,
            uniform_dry: dry.map(|ratios| ratios.map(|ratio| uniform_average(ratio * 0.25))),
        }
    }
    fn native_ratio(&self, material: u8, wet_tyres: bool, water: f32) -> f32 {
        if water == 0. {
            return self.dry[usize::from(wet_tyres)][usize::from(material)];
        }
        let mut grip = self.coefficients[usize::from(material)];
        if wet_tyres || water > 0. {
            grip *= crate::physics::tyres::grip(wet_tyres, material, 0, water);
        }
        grip / self.normalizer
    }
    pub(super) fn ratio(&self, material: u8, wet_tyres: bool, water: f32) -> f32 {
        self.native_ratio(material, wet_tyres, water)
            .clamp(0.15, 1.2)
    }
    /// Bits of the authored contact offsets, for caches derived from them.
    pub(super) fn wheel_bits(&self) -> [[u32; 2]; 4] {
        self.wheels.map(|wheel| wheel.map(f32::to_bits))
    }
    /// Tyre contact points of a body at `position` heading along `tangent`.
    pub(super) fn contacts(&self, position: [f32; 2], tangent: [f32; 2]) -> [[f32; 2]; 4] {
        self.wheels.map(|local| {
            [
                position[0] + tangent[1] * local[0] + tangent[0] * local[1],
                position[1] - tangent[0] * local[0] + tangent[1] * local[1],
            ]
        })
    }
    fn materials(
        &self,
        position: [f32; 2],
        tangent: [f32; 2],
        material_at: impl Fn([f32; 2]) -> u8,
    ) -> [u8; 4] {
        self.contacts(position, tangent).map(material_at)
    }
    // Preview authored tyre contacts; native forecasts resolve actual wheel loads.
    pub(super) fn footprint_ratio(
        &self,
        position: [f32; 2],
        tangent: [f32; 2],
        wet_tyres: bool,
        water: [f32; 2],
        material_at: impl Fn([f32; 2]) -> u8,
    ) -> f32 {
        self.contact_ratio(
            self.materials(position, tangent, material_at),
            wet_tyres,
            water,
        )
    }
    /// `footprint_ratio` for contact materials that were already looked up.
    pub(super) fn contact_ratio(
        &self,
        materials: [u8; 4],
        wet_tyres: bool,
        water: [f32; 2],
    ) -> f32 {
        average(materials, |material| {
            let water = water[usize::from(!crate::local_water::paved(material))];
            self.native_ratio(material, wet_tyres, water)
        })
    }
    pub(super) fn dry_footprint_ratio(
        &self,
        position: [f32; 2],
        tangent: [f32; 2],
        wet_tyres: bool,
        material_at: impl Fn([f32; 2]) -> u8,
    ) -> f32 {
        self.dry_contact_ratio(self.materials(position, tangent, material_at), wet_tyres)
    }
    /// `dry_footprint_ratio` for contact materials that were already looked up.
    pub(super) fn dry_contact_ratio(&self, materials: [u8; 4], wet_tyres: bool) -> f32 {
        let compound = usize::from(wet_tyres);
        if materials == [materials[0]; 4] {
            return self.uniform_dry[compound][usize::from(materials[0])];
        }
        let ratios = &self.dry[compound];
        materials
            .into_iter()
            .fold(0., |sum, m| sum + ratios[usize::from(m)] * 0.25)
            .clamp(0.15, 1.2)
    }
}

struct Entry {
    key: Key,
    parameters: Rc<Parameters>,
}
thread_local! {
    static CARS: RefCell<Vec<Entry>> = const { RefCell::new(Vec::new()) };
}

// Each forecast worker retains at most one roster's worth of definition tables.
// Exact relevant bytes invalidate edits/restores; the cache is never world state.
pub(super) fn parameters(car: &Vehicle) -> Rc<Parameters> {
    let key = Key::new(car);
    CARS.with_borrow_mut(|entries| {
        if let Some(entry) = entries.iter().find(|e| e.key == key) {
            return Rc::clone(&entry.parameters);
        }
        if entries.len() == crate::physics::world::MAX_DRIVERS {
            entries.remove(0);
        }
        let parameters = Rc::new(Parameters::new(car));
        entries.push(Entry {
            key,
            parameters: Rc::clone(&parameters),
        });
        parameters
    })
}

fn uniform_average(weighted: f32) -> f32 {
    (((weighted + weighted) + weighted) + weighted).clamp(0.15, 1.2)
}

fn average(materials: [u8; 4], ratio: impl Fn(u8) -> f32) -> f32 {
    let weighted = |material| ratio(material) * 0.25;
    // Preserve the original addition order, including signed-zero behavior.
    if materials.iter().all(|&m| m == materials[0]) {
        return uniform_average(weighted(materials[0]));
    }
    materials
        .into_iter()
        .fold(0., |sum, m| sum + weighted(m))
        .clamp(0.15, 1.2)
}

pub(super) fn ground_water(
    water: &LocalWater,
    material: u8,
    position: [f32; 2],
    global: f32,
) -> f32 {
    let surface = if crate::local_water::paved(material) {
        0
    } else {
        crate::local_water::NO_SURFACE
    };
    water.sample(surface, [position[0], 0., position[1]], global)
}

// Four local observations bound wet preview work across the existing 80 m horizon.
const DISTANCES: [f32; 4] = [0., 20., 40., 80.];
pub(super) struct WaterPreview(Option<[f32; 4]>);
impl WaterPreview {
    pub fn new(global: f32, sample: impl FnMut(f32) -> f32) -> Self {
        Self(if global > 0. {
            Some(DISTANCES.map(sample))
        } else {
            None
        })
    }
    pub fn at(&self, distance: f32) -> f32 {
        let Some(water) = &self.0 else {
            return 0.;
        };
        let i = DISTANCES
            .partition_point(|&d| d <= distance)
            .saturating_sub(1)
            .min(2);
        let t = ((distance - DISTANCES[i]) / (DISTANCES[i + 1] - DISTANCES[i])).clamp(0., 1.);
        water[i] + (water[i + 1] - water[i]) * t
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_grip_matches_native_loaded_wheels_across_materials_water_and_compounds() {
        let mut world = crate::physics::tyres::tests::world(1);
        let mut car = world.cars[0].clone();
        car.state.set_u32(0x48, 0);
        car.state.set_u32(0x4c, 100);
        car.state.raw[0xe4..0xe8].fill(0);
        car.state.set(0xb4, 0.);
        for wheel in 0..4 {
            car.state.set(0xa4 + wheel * 4, 0.25);
        }
        for material in 0..48 {
            world.material.fill(material);
            for wet in [false, true] {
                world.tyres[0].wet = wet;
                for water in [0., 0.15, 0.3, 0.4, 0.5, 1.] {
                    world.wetness = water;
                    let mut actual = car.clone();
                    crate::physics::vehicle::before_world(
                        &mut actual,
                        &mut world,
                        [false; 4],
                        |v, _| {
                            let loads: f32 = (0..4).map(|i| v.state.get(0xa4 + i * 4)).sum();
                            let native = (loads / v.param(0x34)).clamp(0.15, 1.2);
                            let grip = parameters(v);
                            let footprint =
                                grip.footprint_ratio([0.; 2], [0., 1.], wet, [water; 2], |_| {
                                    material
                                });
                            assert!(
                                (footprint - native).abs() < 1e-6,
                                "uniform footprint material {material}, wet {wet}, water {water}"
                            );
                            assert!(
                                (grip.ratio(material, wet, water) - native).abs() < 1e-6,
                                "material {material}, wet {wet}, water {water}"
                            );
                            Ok((1, 0.))
                        },
                    )
                    .unwrap();
                }
            }
        }
    }

    #[test]
    fn footprint_preview_matches_native_contacts_and_ignores_pixels_between_tyres() {
        let mut world = crate::physics::tyres::tests::world(1);
        let mut car = world.cars[0].clone();
        car.state.set_u32(0x48, 0);
        car.state.set_u32(0x4c, 100);
        car.state.raw[0xe4..0xe8].fill(0);
        car.state.set(0xb4, 0.);
        let position = [world.surface_side() as f32 * world.drawing.cell * 0.5; 2];
        let tangent = [0., 1.];
        for (wheel, material) in [2, 2, 2, 2].into_iter().enumerate() {
            let local = car.wheel(wheel);
            let p = [position[0] + local[0], 0., position[1] + local[2]];
            car.set_point(wheel, p);
            car.state.set(0xa4 + wheel * 4, 0.25);
            let side = world.surface_side();
            let x = (p[0] / world.drawing.cell) as usize;
            let z = (p[2] / world.drawing.cell) as usize;
            world.material[z * side + x] = material;
        }
        let side = world.surface_side();
        world.material[(position[1] / world.drawing.cell) as usize * side
            + (position[0] / world.drawing.cell) as usize] = 0;
        for (wheel, material) in [(0, 2), (0, 0), (1, 15), (2, 27)] {
            let p = car.point(wheel);
            let x = (p[0] / world.drawing.cell) as usize;
            let z = (p[2] / world.drawing.cell) as usize;
            world.material[z * side + x] = material;
            for wet in [false, true] {
                for water in [0., 0.3, 0.8] {
                    world.wetness = water;
                    world.tyres[0].wet = wet;
                    let material_at = |p: [f32; 2]| {
                        world.material[(p[1] / world.drawing.cell) as usize * side
                            + (p[0] / world.drawing.cell) as usize]
                    };
                    let preview = parameters(&car).footprint_ratio(
                        position,
                        tangent,
                        wet,
                        [water, water],
                        material_at,
                    );
                    let mut actual = car.clone();
                    crate::physics::vehicle::before_world(&mut actual, &mut world, [false; 4], |v, _| {
                        let loads: f32 = (0..4).map(|i| v.state.get(0xa4 + i * 4)).sum();
                        let native = (loads / v.param(0x34)).clamp(0.15, 1.2);
                        assert!((preview - native).abs() < 1e-6, "wheel {wheel}, material {material}, wet {wet}, water {water}: {preview} versus {native}");
                        Ok((1, 0.))
                    }).unwrap();
                }
            }
        }
    }

    #[test]
    fn wet_preview_uses_four_water_queries_and_dry_preview_uses_none() {
        let mut queries = Vec::new();
        let water = WaterPreview::new(0.8, |distance| {
            queries.push(distance);
            0.4 + distance * 0.005
        });
        assert_eq!(queries, DISTANCES);
        for distance in [0., 10., 30., 60., 80.] {
            assert!((water.at(distance) - (0.4 + distance * 0.005)).abs() < 1e-6);
        }
        let dry = WaterPreview::new(0., |_| panic!("Dry driving must skip atlas queries"));
        assert_eq!(dry.at(40.), 0.);
    }

    #[test]
    fn preview_uses_dried_pavement_but_global_water_on_loose_surfaces() {
        let mut water = LocalWater::new(100.);
        let p = [40.25, 40.25];
        for _ in 0..400 {
            water.dry(0, [p[0], 0., p[1]], 0.7, 20., 1., 1);
        }
        assert!((ground_water(&water, 1, p, 0.7) - 0.4).abs() < 1e-6);
        assert_eq!(ground_water(&water, 15, p, 0.7), 0.7);
    }
    fn uncached_ratio(car: &Vehicle, material: u8, wet_tyres: bool, water: f32) -> f32 {
        let mut grip = crate::physics::surfaces::coefficient(&car.definition, material, 0x2c)
            .expect("validated world material");
        if wet_tyres || water > 0. {
            grip *= crate::physics::tyres::grip(wet_tyres, material, 0, water);
        }
        grip / car.param(0x34).max(0.01)
    }

    fn uncached_footprint(
        car: &Vehicle,
        position: [f32; 2],
        tangent: [f32; 2],
        wet_tyres: bool,
        water: [f32; 2],
        material_at: impl Fn([f32; 2]) -> u8,
    ) -> f32 {
        let materials: [u8; 4] = std::array::from_fn(|wheel| {
            let local = car.wheel(wheel);
            material_at([
                position[0] + tangent[1] * local[0] + tangent[0] * local[2],
                position[1] - tangent[0] * local[0] + tangent[1] * local[2],
            ])
        });
        let weighted = |material| {
            let water = water[usize::from(!crate::local_water::paved(material))];
            uncached_ratio(car, material, wet_tyres, water) * 0.25
        };
        // Uniform ground needs one coefficient/compound evaluation. Preserve the
        // four-addition order used for mixed contacts, including floating-point bits.
        if materials.iter().all(|&m| m == materials[0]) {
            let g = weighted(materials[0]);
            return (((g + g) + g) + g).clamp(0.15, 1.2);
        }
        materials
            .into_iter()
            .fold(0., |sum, material| sum + weighted(material))
            .clamp(0.15, 1.2)
    }

    #[test]
    fn cached_grip_matches_uncached_bits_across_materials_water_and_compounds() {
        let car = crate::physics::tyres::tests::world(1).cars.remove(0);
        for normalizer in [-0., 0.005, 0.01, 0.03125, 1., car.param(0x34), 123.25] {
            let mut car = car.clone();
            car.definition.set(0x34, normalizer);
            // Include unclamped ratios on both sides of the final average clamp.
            car.definition.set(0x2c, 0.0001);
            car.definition.set(0x30, 2.5);
            let grip = parameters(&car);
            for wet in [false, true] {
                for water in [-0., 0., 0.00001, 0.15, 0.3, 0.4, 0.5, 0.8, 1.] {
                    for material in 0..48 {
                        assert_eq!(
                            grip.native_ratio(material, wet, water).to_bits(),
                            uncached_ratio(&car, material, wet, water).to_bits(),
                            "material {material}, wet {wet}, water {water}, normalizer {normalizer}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn cached_footprint_preserves_contact_positions_and_average_bits() {
        use std::cell::{Cell, RefCell};
        let mut car = crate::physics::tyres::tests::world(1).cars.remove(0);
        car.definition.set(0x2c, 0.05);
        car.definition.set(0x30, 2.5);
        car.definition.set(0x34, 1.);
        let grip = parameters(&car);
        for materials in [[2; 4], [0; 4], [0, 1, 0, 0], [0, 2, 15, 47]] {
            for position in [[-0., 0.], [12.345, -34.75], [255.875, 127.125]] {
                for tangent in [[0., 1.], [1., -0.], [0.6, 0.8], [-0.6, -0.8]] {
                    for wet in [false, true] {
                        for water in [[0., -0.], [0., 0.8], [0.3, 0.8], [0.8; 2]] {
                            let expected_points = RefCell::new(Vec::new());
                            let actual_points = RefCell::new(Vec::new());
                            let expected_index = Cell::new(0);
                            let actual_index = Cell::new(0);
                            let expected =
                                uncached_footprint(&car, position, tangent, wet, water, |p| {
                                    expected_points.borrow_mut().push(p.map(f32::to_bits));
                                    let i = expected_index.get();
                                    expected_index.set(i + 1);
                                    materials[i]
                                });
                            let actual = grip.footprint_ratio(position, tangent, wet, water, |p| {
                                actual_points.borrow_mut().push(p.map(f32::to_bits));
                                let i = actual_index.get();
                                actual_index.set(i + 1);
                                materials[i]
                            });
                            assert_eq!(expected_index.get(), 4);
                            assert_eq!(actual_index.get(), 4);
                            assert_eq!(actual_points, expected_points);
                            assert_eq!(actual.to_bits(), expected.to_bits());
                            if water[0] == 0. && water[1] == 0. {
                                let index = Cell::new(0);
                                let dry = grip.dry_footprint_ratio(position, tangent, wet, |_| {
                                    let i = index.get();
                                    index.set(i + 1);
                                    materials[i]
                                });
                                assert_eq!(dry.to_bits(), expected.to_bits());
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn cached_parameters_reuse_definitions_invalidate_edits_and_remain_bounded() {
        CARS.with_borrow_mut(Vec::clear);
        let mut car = crate::physics::tyres::tests::world(1).cars.remove(0);
        let original = car.clone();
        let first = parameters(&car);
        assert!(Rc::ptr_eq(&first, &parameters(&car)));
        car.state.set(0x64, 15.);
        car.definition.set(0x10, car.param(0x10) + 0.5);
        assert!(Rc::ptr_eq(&first, &parameters(&car)));
        for offset in (0x2c..0x64).step_by(4).chain((0x504..0x534).step_by(4)) {
            let mut edited = original.clone();
            edited.definition.set(offset, edited.param(offset) + 0.25);
            let changed = parameters(&edited);
            assert!(
                !Rc::ptr_eq(&first, &changed),
                "definition edit at {offset:x}"
            );
            assert!(Rc::ptr_eq(&changed, &parameters(&edited)));
        }
        for i in 0..crate::physics::world::MAX_DRIVERS + 8 {
            car.definition.set(0x2c, 3. + i as f32);
            parameters(&car);
            CARS.with_borrow(|entries| {
                assert!(entries.len() <= crate::physics::world::MAX_DRIVERS)
            });
        }
        let restored = parameters(&original);
        for material in 0..48 {
            assert_eq!(
                restored.ratio(material, false, 0.).to_bits(),
                first.ratio(material, false, 0.).to_bits()
            );
        }
    }
}
