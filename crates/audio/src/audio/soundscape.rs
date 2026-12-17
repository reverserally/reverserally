//! What a track sounds like when nothing drives on it: where its crowds,
//! woods and water are, and what stands close enough to the road to rush
//! past. Read once from the track's objects and land. Renderer coordinates
//! (physics Z reflected).
use bevy::math::Vec3;
use reverserally_engine::{gr1_objects, gr2_objects};
use std::collections::BTreeMap;

/// Things that sound alike within this many metres are heard as one source.
const CLUSTER: f32 = 12.;
/// A source sounds from this far above the ground.
const LIFT: f32 = 2.;
/// Metres between the points where the land is tested for a shore.
const SHORE_STEP: f32 = 3.;
const SHORE_WEIGHT: f32 = 0.08;
/// Land this far below the water level counts as under water.
const SHALLOW: f32 = 0.02;
/// Parts lower than this are driven past unnoticed.
const LOW: f32 = 0.6;
/// The wall around the track square.
const BOUNDARY: f32 = 1.;
/// Something this far to one side is half the rush of something touching.
const NEAR: f32 = 2.5;
/// Nothing further away than this rushes past at all.
const FAR: f32 = 8.;
/// What one metre of wall right beside the microphone adds to the rush.
const SOLID: f32 = 0.5;

/// The trackside loops.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bed {
    Murmur,
    Cheer,
    Birds,
    Leaves,
    Crickets,
    Cicadas,
    Water,
}

impl Bed {
    pub const ALL: [Self; 7] = [
        Self::Murmur,
        Self::Cheer,
        Self::Birds,
        Self::Leaves,
        Self::Crickets,
        Self::Cicadas,
        Self::Water,
    ];

    /// Metres at which the bed is half as loud as beside its source, and
    /// at which it is silent. A crowd carries further than a wood.
    pub fn reach(self) -> [f32; 2] {
        match self {
            Self::Murmur => [18., 90.],
            Self::Cheer => [22., 110.],
            Self::Birds => [12., 42.],
            Self::Leaves => [8., 28.],
            Self::Crickets => [12., 42.],
            Self::Cicadas => [12., 42.],
            Self::Water => [9., 32.],
        }
    }
}

/// One cluster of things that sound alike.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Source {
    pub position: Vec3,
    /// The cluster's sound energy beside it. One full stand is 1.
    pub weight: f32,
}

/// An object's kind in GR2's catalogue, which names GR1's objects too.
fn catalogue(kind: u8) -> Option<u8> {
    kind.checked_sub(128).or_else(|| gr1_objects::source(kind))
}

/// How much of each living sound one object makes:
/// `[crowd, birds, leaves, crickets, cicadas, water]`.
fn voices(kind: u8, style: u8, crowded: bool) -> [f32; 6] {
    if gr1_objects::is_stump(kind, style) {
        return [0.; 6];
    }
    // GR1 stands always hold a crowd. GR2's fill only for a field of cars.
    let seated = if kind < 128 || crowded { 1. } else { 0. };
    match catalogue(kind) {
        Some(77) => [seated, 0., 0., 0., 0., 0.],
        Some(83) => [0.5 * seated, 0., 0., 0., 0., 0.],
        Some(102) => [0.01, 0., 0., 0., 0., 0.],
        // Leaf, birch and cherry trees.
        Some(32 | 37) => [0., 0.08, 0.08, 0.04, 0., 0.],
        // Firs and pines.
        Some(31) => [0., 0.05, 0.05, 0.04, 0., 0.],
        Some(33) => [0., 0.05, 0.05, 0.04, 0.02, 0.],
        Some(30) => [0., 0.03, 0.06, 0.04, 0.1, 0.],
        Some(34) => [0., 0.03, 0.03, 0.08, 0., 0.],
        Some(35) => [0., 0., 0., 0.05, 0.1, 0.],
        Some(36) => [0., 0.02, 0., 0.03, 0.03, 0.],
        Some(17) => [0., 0.025, 0.025, 0.06, 0., 0.],
        Some(18) => [0., 0.012, 0.012, 0.03, 0., 0.],
        Some(100 | 101) => [0., 0., 0., 0., 0., 0.3],
        _ => [0.; 6],
    }
}

/// How strongly air rushes past one object, from 0 for things driven over or
/// through to 1 for a wall.
fn hardness(kind: u8) -> f32 {
    match catalogue(kind) {
        Some(10 | 12 | 13 | 19 | 20 | 70..=74 | 77 | 79..=83) => 1.,
        Some(11 | 30..=33 | 36 | 37) => 0.8,
        Some(92 | 93 | 105..=108) => 0.9,
        Some(16 | 21 | 22 | 40..=43 | 45 | 47..=49 | 51) => 0.7,
        Some(15) => 0.6,
        Some(14 | 17 | 18 | 23 | 35) => 0.5,
        Some(34) => 0.4,
        Some(104) => 0.3,
        Some(102) => 0.2,
        Some(44 | 46 | 50) => 0.15,
        _ => 0.,
    }
}

/// The ground an object's solid parts cover, in its own frame:
/// `[min x, min z, max x, max z]` with Z along its heading.
fn footprints(kind: u8, style: u8) -> Vec<[f32; 4]> {
    let own = if kind < 128 {
        gr1_objects::colliders(kind, style)
    } else {
        &[]
    };
    let spec = || {
        let spec = catalogue(kind).and_then(gr2_objects::source)?;
        let style = if kind < 128 { 0 } else { usize::from(style) };
        Some(
            spec.styles
                .get(style)
                .unwrap_or(&spec.styles[0])
                .colliders(),
        )
    };
    let parts = if own.is_empty() {
        spec().unwrap_or(&[])
    } else {
        own
    };
    if parts.is_empty() {
        // A sign, a lamp or a post.
        return vec![[-0.3, -0.3, 0.3, 0.3]];
    }
    parts
        .iter()
        .filter(|part| part.max[1] >= LOW)
        .map(|part| [part.min[0], part.min[2], part.max[0], part.max[2]])
        .collect()
}

/// Where solid things stand, in one-metre cells of the track square.
pub struct Solids {
    side: usize,
    cells: Vec<f32>,
}

impl Solids {
    fn new(world_size: f32) -> Self {
        let side = if world_size.is_finite() {
            (world_size.ceil() as usize).clamp(1, 1024)
        } else {
            1
        };
        let mut solids = Self {
            side,
            cells: vec![0.; side * side],
        };
        for i in 0..side {
            for (x, z) in [(i, 0), (i, side - 1), (0, i), (side - 1, i)] {
                solids.cells[z * side + x] = BOUNDARY;
            }
        }
        solids
    }

    /// Mark the cells one part of an object covers. Physics coordinates.
    fn cover(&mut self, position: [f32; 2], heading: f32, part: [f32; 4], hardness: f32) {
        let origin = [position[0], 0., position[1]];
        let axis = [heading.cos(), 0., heading.sin()];
        let [min_x, min_z, max_x, max_z] = part;
        let corners = [
            [min_x, min_z],
            [min_x, max_z],
            [max_x, min_z],
            [max_x, max_z],
        ]
        .map(|[x, z]| gr2_objects::point([x, 0., z], origin, axis));
        if corners.iter().flatten().any(|v| !v.is_finite()) {
            return;
        }
        let bound = |axis: usize, pick: fn(f32, f32) -> f32, start: f32| {
            corners.iter().map(|corner| corner[axis]).fold(start, pick)
        };
        let cell = |v: f32| (v.floor().max(0.) as usize).min(self.side - 1);
        let (low_x, high_x) = (
            cell(bound(0, f32::min, f32::INFINITY) - 0.5),
            cell(bound(0, f32::max, f32::NEG_INFINITY) + 0.5),
        );
        let (low_z, high_z) = (
            cell(bound(2, f32::min, f32::INFINITY) - 0.5),
            cell(bound(2, f32::max, f32::NEG_INFINITY) + 0.5),
        );
        for z in low_z..=high_z {
            for x in low_x..=high_x {
                let local = gr2_objects::local([x as f32 + 0.5, 0., z as f32 + 0.5], origin, axis);
                // Half a cell of margin, so a thin wall still marks its cells.
                if local[0] >= min_x - 0.5
                    && local[0] <= max_x + 0.5
                    && local[2] >= min_z - 0.5
                    && local[2] <= max_z + 0.5
                {
                    let stored = &mut self.cells[z * self.side + x];
                    *stored = stored.max(hardness);
                }
            }
        }
    }

    /// How much stands how close around `position`, heard on the left and on
    /// the right of a microphone `height` metres above the ground. A wall
    /// right beside it is about one; open land is zero.
    pub fn around(&self, position: Vec3, height: f32, right: Vec3, width: f32) -> [f32; 2] {
        let (x, z) = (position.x, -position.z);
        // A microphone on a car is about this high already.
        let lift = if height.is_finite() {
            (height - 1.5).max(0.)
        } else {
            FAR
        };
        if !(x.is_finite() && z.is_finite()) || lift >= FAR {
            return [0.; 2];
        }
        let floor = proximity(FAR, NEAR);
        let cell = |v: f32| (v.floor().clamp(0., self.side as f32 - 1.)) as usize;
        let mut heard = [0.; 2];
        for cell_z in cell(z - FAR)..=cell(z + FAR) {
            for cell_x in cell(x - FAR)..=cell(x + FAR) {
                let hardness = self.cells[cell_z * self.side + cell_x];
                if hardness <= 0. {
                    continue;
                }
                let (dx, dz) = (cell_x as f32 + 0.5 - x, cell_z as f32 + 0.5 - z);
                let flat = dx.hypot(dz);
                let near = proximity(flat.hypot(lift), NEAR) - floor;
                if near <= 0. {
                    continue;
                }
                // Renderer Z is reflected.
                let side = width * (dx * right.x - dz * right.z) / flat.hypot(1.);
                heard[0] += SOLID * hardness * near * (1. - side);
                heard[1] += SOLID * hardness * near * (1. + side);
            }
        }
        heard
    }
}

/// How close `distance` is, from one when touching down to zero far away.
/// Half at about two thirds of `near`.
pub fn proximity(distance: f32, near: f32) -> f32 {
    1. / (1. + (distance / near).powi(2)).powi(2)
}

/// Everything about a track that sounds without a car.
pub struct Soundscape {
    /// Crowds, birds, leaves, crickets, cicadas and water.
    sources: [Vec<Source>; 6],
    pub solids: Solids,
}

impl Soundscape {
    /// Read the track's objects and land. `cars` is the size of the field,
    /// which fills GR2's stands.
    pub fn new(track: &reverserally_core::track::Asset, cars: usize) -> Self {
        let ground = |x: f32, z: f32| Vec3::new(x, track.height(x, z) + LIFT, -z);
        let mut clusters: [BTreeMap<[i32; 2], (Vec3, f32)>; 6] = Default::default();
        let mut add = |bed: usize, x: f32, z: f32, weight: f32| {
            if weight > 0. && x.is_finite() && z.is_finite() {
                let key = [(x / CLUSTER).floor() as i32, (z / CLUSTER).floor() as i32];
                let cluster = clusters[bed].entry(key).or_insert((Vec3::ZERO, 0.));
                cluster.0 += ground(x, z) * weight;
                cluster.1 += weight;
            }
        };
        let mut solids = Solids::new(track.world_size);
        // Only GR2 tracks store a style in the auxiliary byte; GR1 tracks
        // leave anything there.
        let styled = track.landmap.len() == reverserally_engine::terrain_data::MAX_SURFACE_CELLS;
        // The first records are grid slots whatever their kind. Movable cones
        // and bollards belong to the world, which moves them.
        for object in track.objects.iter().skip(track.starts.len()) {
            let kind = object.kind;
            let known = catalogue(kind)
                .and_then(gr2_objects::source)
                .is_some_and(|spec| usize::from(object.auxiliary) < spec.styles.len());
            let style = if styled && known { object.auxiliary } else { 0 };
            if matches!(kind, 0 | 31 | 33 | 36 | 174 | 178) {
                continue;
            }
            let [x, z] = object.position;
            for (bed, weight) in voices(kind, style, cars > 1).into_iter().enumerate() {
                add(bed, x, z, weight);
            }
            let hardness = hardness(kind);
            if hardness > 0. {
                for part in footprints(kind, style) {
                    solids.cover(object.position, object.heading, part, hardness);
                }
            }
        }
        // Dry land beside water is a shore.
        let wet = |x: f32, z: f32| track.height(x, z) < track.water_level - SHALLOW;
        let steps = (track.world_size / SHORE_STEP).floor() as usize;
        if track.world_size.is_finite() && track.water_level.is_finite() {
            for step_z in 1..steps {
                for step_x in 1..steps {
                    let (x, z) = (step_x as f32 * SHORE_STEP, step_z as f32 * SHORE_STEP);
                    if !wet(x, z)
                        && [[-1., 0.], [1., 0.], [0., -1.], [0., 1.]]
                            .iter()
                            .any(|[dx, dz]| wet(x + dx * SHORE_STEP, z + dz * SHORE_STEP))
                    {
                        add(5, x, z, SHORE_WEIGHT);
                    }
                }
            }
        }
        Self {
            sources: clusters.map(|bed| {
                bed.into_values()
                    .map(|(position, weight)| Source {
                        position: position / weight,
                        weight,
                    })
                    .collect()
            }),
            solids,
        }
    }

    /// Where a bed is heard from.
    pub fn sources(&self, bed: Bed) -> &[Source] {
        &self.sources[match bed {
            Bed::Murmur | Bed::Cheer => 0,
            Bed::Birds => 1,
            Bed::Leaves => 2,
            Bed::Crickets => 3,
            Bed::Cicadas => 4,
            Bed::Water => 5,
        }]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use reverserally_core::track::Placement;

    fn track(
        world_size: f32,
        water_level: f32,
        heights: Vec<u8>,
        objects: Vec<Placement>,
    ) -> reverserally_core::track::Asset {
        reverserally_core::track::Asset {
            gr1_moving_styles: BTreeMap::new(),
            objects,
            surroundings: None,
            preview_material: None,
            reconstructed: None,
            reconstruction_notice: None,
            race_surface: None,
            pristine: None,
            name: "soundscape".into(),
            world_size,
            view_angle: 57,
            view_rotation: 0,
            original_zoom: 100,
            camera_height: 100,
            ai_line: Vec::new(),
            water_level,
            landmap: Vec::new(),
            heights,
            land_colors: Vec::new(),
            runtime_colors: Vec::new(),
            runtime_mark_colors: Vec::new(),
            water_color: [0; 3],
            starts: Vec::new(),
            omitted_objects: BTreeMap::new(),
            unknown_land_ids: Vec::new(),
            scenery: None,
            collision_scenery_visible: false,
        }
    }

    fn placed(kind: u8, x: f32, z: f32) -> Placement {
        Placement {
            kind,
            auxiliary: 0,
            position: [x, z],
            heading: 0.,
        }
    }

    fn flat(objects: Vec<Placement>) -> reverserally_core::track::Asset {
        track(200., 0., vec![0; 4096], objects)
    }

    /// The bed's source weights, in hundredths.
    fn weights(scape: &Soundscape, bed: Bed) -> Vec<f32> {
        scape
            .sources(bed)
            .iter()
            .map(|s| (s.weight * 1e4).round() / 100.)
            .collect()
    }

    #[test]
    fn stands_trees_and_boats_become_clustered_sources_where_they_stand() {
        let mut objects = vec![
            placed(14, 30., 40.),
            placed(32, 31., 41.),
            // Two leaf trees and a bush in one cluster, a fir in another.
            placed(5, 100., 100.),
            placed(5, 104., 100.),
            placed(6, 102., 106.),
            placed(19, 150., 20.),
            placed(4, 20., 150.),
            placed(21, 22., 150.),
            placed(15, 180., 180.),
            // Walls, buildings and invisible walls make no sound of their own.
            placed(1, 60., 60.),
            placed(13, 70., 70.),
            placed(31, 80., 80.),
        ];
        // On a GR2 track a stump has no leaves or birds, and a style the
        // catalogue lacks is the plain object.
        objects.push(Placement {
            auxiliary: 1,
            ..placed(5, 60., 150.)
        });
        objects.push(Placement {
            auxiliary: 200,
            ..placed(1, 61., 61.)
        });
        let mut asset = flat(objects);
        asset.landmap = vec![0; reverserally_engine::terrain_data::MAX_SURFACE_CELLS];
        let scape = Soundscape::new(&asset, 1);
        let crowds = scape.sources(Bed::Murmur);
        assert_eq!(crowds, scape.sources(Bed::Cheer));
        assert_eq!(crowds.len(), 1);
        assert!((crowds[0].weight - 1.01).abs() < 1e-6);
        // The source sits at the weighted middle, above the ground, with
        // physics Z reflected.
        let middle = Vec3::new(30. + 0.01 / 1.01, LIFT, -(40. + 0.01 / 1.01));
        assert!((crowds[0].position - middle).length() < 1e-4, "{crowds:?}");
        let birds = scape.sources(Bed::Birds);
        assert_eq!(weights(&scape, Bed::Birds), [3., 19., 5.]);
        assert!(
            (birds[1].position.x - (100. * 0.08 + 104. * 0.08 + 102. * 0.03) / 0.19).abs() < 1e-3
        );
        assert_eq!(weights(&scape, Bed::Leaves), [6., 19., 5.]);
        assert_eq!(weights(&scape, Bed::Cicadas), [20.]);
        assert_eq!(weights(&scape, Bed::Crickets), [9., 16., 4.]);
        assert_eq!(weights(&scape, Bed::Water), [30.]);
        let boat = scape.sources(Bed::Water)[0].position;
        assert!((boat - Vec3::new(180., LIFT, -180.)).length() < 1e-3);
    }
}
