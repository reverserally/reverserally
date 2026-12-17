//! Derived route features shared by forecasts on each worker. Never world state.
use super::{Route, Shared, wrap_route_delta};
use std::cell::RefCell;

struct Features {
    // Retain the Arc so a route edit uses copy-on-write and invalidates identity.
    route: Shared<Route>,
    crests: Vec<usize>,
    notches: Vec<usize>,
    curvatures: Vec<LaneCurvatures>,
}
impl Features {
    fn new(route: &Shared<Route>) -> Self {
        Self {
            route: route.clone(),
            crests: route
                .samples
                .iter()
                .enumerate()
                .filter_map(|(i, s)| (s.crest > 0.1).then_some(i))
                .collect(),
            notches: route
                .samples
                .iter()
                .enumerate()
                .filter_map(|(i, s)| route.inside_notch(s).then_some(i))
                .collect(),
            curvatures: Vec::new(),
        }
    }
    fn near(&self, progress: f32, speed: f32) -> (bool, bool, bool) {
        let route = &self.route;
        let ahead = |i: usize| wrap_route_delta(route.samples[i].distance - progress, route.length);
        (
            self.crests.iter().any(|&i| {
                let d = ahead(i);
                d < route.limits[0] * 2. || route.length - d < 30.
            }),
            self.crests.iter().any(|&i| ahead(i) < 2.5 + speed * 0.6),
            self.notches.iter().any(|&i| ahead(i) < 5. + speed * 0.8),
        )
    }
}
thread_local! {
    static FEATURES: RefCell<Vec<Features>> = const { RefCell::new(Vec::new()) };
}

fn entry<'a>(entries: &'a mut Vec<Features>, route: &Shared<Route>) -> &'a mut Features {
    let index = if let Some(index) = entries.iter().position(|entry| entry.route.ptr_eq(route)) {
        index
    } else {
        if entries.len() == crate::physics::world::MAX_DRIVERS {
            entries.remove(0);
        }
        entries.push(Features::new(route));
        entries.len() - 1
    };
    &mut entries[index]
}

pub(super) fn near(route: &Shared<Route>, progress: f32, speed: f32) -> (bool, bool, bool) {
    FEATURES.with_borrow_mut(|entries| entry(entries, route).near(progress, speed))
}

struct LaneCurvatures {
    lane: u32,
    values: Vec<Option<f32>>,
}

pub(super) struct Curvatures<'a> {
    route: &'a Route,
    lane: f32,
    values: Option<&'a mut [Option<f32>]>,
}
impl Curvatures<'_> {
    pub(super) fn at(&mut self, index: usize) -> f32 {
        if let Some(values) = &mut self.values {
            *values[index].get_or_insert_with(|| self.route.passing_curvature(index, self.lane))
        } else {
            self.route.passing_curvature(index, self.lane)
        }
    }
}

// Lane transitions retain their exact float values. Reuse a small number of
// recent lanes, especially settled forecast lanes, without quantizing geometry.
pub(super) fn with_curvatures<R>(
    route: &Shared<Route>,
    lane: f32,
    use_values: impl FnOnce(&mut Curvatures<'_>) -> R,
) -> R {
    if lane.abs() < 0.001 {
        return use_values(&mut Curvatures {
            route,
            lane,
            values: None,
        });
    }
    FEATURES.with_borrow_mut(|entries| {
        let cache = &mut entry(entries, route).curvatures;
        let current = if let Some(index) = cache.iter().position(|c| c.lane == lane.to_bits()) {
            cache.remove(index)
        } else if cache.len() == 4 {
            let mut current = cache.remove(0);
            current.lane = lane.to_bits();
            current.values.fill(None);
            current
        } else {
            LaneCurvatures {
                lane: lane.to_bits(),
                values: vec![None; route.samples.len()],
            }
        };
        cache.push(current);
        let values = &mut cache.last_mut().unwrap().values;
        use_values(&mut Curvatures {
            route,
            lane,
            values: Some(values),
        })
    })
}

/// Material cells under the tyre contacts at each sample of a fixed lane.
/// They depend only on the lane, the route, the authored
/// contact offsets and the material grid; the materials themselves are read
/// from the world on every use.
struct ReferenceCells {
    // Retain the Arc so a route edit uses copy-on-write and invalidates identity.
    route: Shared<Route>,
    wheels: [[u32; 2]; 4],
    lane: u32,
    cell: u32,
    side: usize,
    cells: Vec<[u32; 4]>,
}
pub(super) const UNKNOWN_CELLS: [u32; 4] = [u32::MAX; 4];
thread_local! {
    static CELLS: RefCell<Vec<ReferenceCells>> = const { RefCell::new(Vec::new()) };
}

/// Entries start as `UNKNOWN_CELLS`; the caller fills the ones it visits.
pub(super) fn with_reference_cells<R>(
    route: &Shared<Route>,
    wheels: [[u32; 2]; 4],
    lane: f32,
    cell: f32,
    side: usize,
    use_cells: impl FnOnce(&mut [[u32; 4]]) -> R,
) -> R {
    CELLS.with_borrow_mut(|entries| {
        let cell = cell.to_bits();
        let lane = lane.to_bits();
        let index = if let Some(index) = entries.iter().position(|entry| {
            entry.route.ptr_eq(route)
                && entry.wheels == wheels
                && entry.lane == lane
                && entry.cell == cell
                && entry.side == side
        }) {
            index
        } else {
            if entries.len() == crate::physics::world::MAX_DRIVERS {
                entries.remove(0);
            }
            entries.push(ReferenceCells {
                route: route.clone(),
                wheels,
                lane,
                cell,
                side,
                cells: vec![UNKNOWN_CELLS; route.samples.len()],
            });
            entries.len() - 1
        };
        use_cells(&mut entries[index].cells)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reference_cells_are_kept_per_route_contacts_and_grid_and_stay_bounded() {
        let mut route: Shared<Route> = Route::new(
            &[[0., 0.], [20., 20.], [40., 0.]],
            &[[0., -4., 5.], [90., -4., 5.], [180., -4., 5.]],
        )
        .unwrap()
        .into();
        let wheels = [[1, 2], [3, 4], [5, 6], [7, 8]];
        let n = route.samples.len();
        with_reference_cells(&route, wheels, 0., 0.5, 512, |cells| {
            assert_eq!(cells.len(), n);
            assert!(cells.iter().all(|c| *c == UNKNOWN_CELLS));
            cells[3] = [1, 2, 3, 4];
        });
        with_reference_cells(&route, wheels, 0., 0.5, 512, |cells| {
            assert_eq!(cells[3], [1, 2, 3, 4]);
        });
        let mut other = wheels;
        other[2][1] = 9;
        with_reference_cells(&route, wheels, 2., 0.5, 512, |cells| {
            assert_eq!(cells[0], UNKNOWN_CELLS);
        });
        for (wheels, cell, side) in [(other, 0.5, 512), (wheels, 0.25, 512), (wheels, 0.5, 256)] {
            with_reference_cells(&route, wheels, 0., cell, side, |cells| {
                assert_eq!(cells[3], UNKNOWN_CELLS);
            });
        }
        // An edited route is a new allocation: its cells start unknown again.
        let kept = route.clone();
        route.samples[3].position[0] += 1.;
        with_reference_cells(&route, wheels, 0., 0.5, 512, |cells| {
            assert_eq!(cells[3], UNKNOWN_CELLS);
        });
        with_reference_cells(&kept, wheels, 0., 0.5, 512, |cells| {
            assert_eq!(cells[3], [1, 2, 3, 4]);
        });
        for side in 0..crate::physics::world::MAX_DRIVERS + 8 {
            with_reference_cells(&route, wheels, 0., 0.5, 1000 + side, |_| {});
        }
        CELLS.with_borrow(|entries| {
            assert_eq!(entries.len(), crate::physics::world::MAX_DRIVERS);
        });
    }

    fn scanned(route: &Route, progress: f32, speed: f32) -> (bool, bool, bool) {
        let ahead =
            |s: &super::super::Sample| wrap_route_delta(s.distance - progress, route.length);
        (
            route.samples.iter().any(|s| {
                s.crest > 0.1 && (ahead(s) < route.limits[0] * 2. || route.length - ahead(s) < 30.)
            }),
            route
                .samples
                .iter()
                .any(|s| ahead(s) < 2.5 + speed * 0.6 && s.crest > 0.1),
            route
                .samples
                .iter()
                .any(|s| ahead(s) < 5. + speed * 0.8 && route.inside_notch(s)),
        )
    }

    #[test]
    fn cached_curvatures_preserve_float_bits_lanes_and_route_edits() {
        let mut route: Shared<Route> = Route::new(
            &[[0., 0.], [20., 20.], [40., 0.]],
            &[[0., -4., 5.], [90., -4., 5.], [180., -4., 5.]],
        )
        .unwrap()
        .into();
        for revision in 0..3 {
            for sample in &mut route.samples {
                sample.passing_room = [1.5 + revision as f32, 3.5];
            }
            for step in -100..100 {
                let lane = step as f32 * 0.08;
                for _ in 0..2 {
                    with_curvatures(&route, lane, |values| {
                        for i in 0..route.samples.len() {
                            assert_eq!(
                                values.at(i).to_bits(),
                                route.passing_curvature(i, lane).to_bits()
                            );
                        }
                    });
                }
            }
        }
        FEATURES.with_borrow(|entries| assert!(entries.iter().all(|e| e.curvatures.len() <= 4)));
    }

    #[test]
    fn cached_features_match_full_scans_and_invalidate_on_route_edits() {
        let mut route: Shared<Route> = Route::new(
            &[[0., 0.], [20., 20.], [40., 0.]],
            &[[0., -4., 5.], [90., -4., 5.], [180., -4., 5.]],
        )
        .unwrap()
        .into();
        for revision in 0..28 {
            for (i, sample) in route.samples.iter_mut().enumerate() {
                sample.crest = if i % 17 == revision % 17 { 0.2 } else { 0. };
                sample.cut_room = if i % 11 == revision % 11 {
                    [0.5; 2]
                } else {
                    [3.; 2]
                };
                sample.curvature = if i % 2 == 0 { 0.1 } else { -0.1 };
            }
            for i in 0..=200 {
                let progress = route.length * (i as f32 / 200.);
                for speed in [0., 10., 40., 100.] {
                    assert_eq!(
                        near(&route, progress, speed),
                        scanned(&route, progress, speed)
                    );
                }
            }
        }
        FEATURES
            .with_borrow(|entries| assert_eq!(entries.len(), crate::physics::world::MAX_DRIVERS));
    }
}
