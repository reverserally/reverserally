//! Disposable visual snapshot. Never normalizes or writes the authoring document.
use super::{Gr2, Layer, Objects};
use crate::{
    assets::{
        gr2,
        visual::{self, Palette},
    },
    scenery_native::{self, Object, Primitive, Terrain},
    terrain_data::GR2_SURFACES,
};
use anyhow::Result;

pub struct Snapshot {
    pub terrain: Terrain,
    pub rgba: Vec<u8>,
    pub water_color: [u8; 3],
    pub objects: Vec<Object>,
    /// Native authoring record indices, parallel to objects and primitive_ranges.
    pub object_indices: Vec<usize>,
    pub primitive_ranges: Vec<std::ops::Range<usize>>,
    /// Unknown types/styles have no supported geometry; preserve and report them.
    pub omitted: Vec<(u8, u8, usize)>,
    pub primitives: Vec<Primitive>,
}

/// Catalogue geometry in a flat local frame, using the same mapping as placed scenery.
pub fn catalogue_geometry(source: u8, style: u8) -> Result<Vec<Primitive>> {
    catalogue_geometry_with_mode(source, style, false)
}
/// Catalogue geometry for a document's object set, at record heading 0.
pub fn catalogue(objects: Objects, kind: u8, style: u8) -> Result<Vec<Primitive>> {
    match objects {
        Objects::Gr1 => super::trk::catalogue_geometry(kind),
        Objects::Gr2 => catalogue_geometry_with_mode(kind, style, false),
        Objects::Gr2WithGr1Models => catalogue_geometry_with_mode(kind, style, true),
    }
}
pub fn catalogue_geometry_with_mode(source: u8, style: u8, gr1: bool) -> Result<Vec<Primitive>> {
    if matches!(source, 1 | 2) {
        return Ok(Vec::new());
    }
    let (kind, offset) = gr2::object_mapping(source, style, gr1)?;
    let terrain = Terrain {
        world_size: 200.,
        heights: vec![0; 256 * 256 * 4],
        water_level: 0.,
    };
    let heights = crate::physics::terrain::Heightmap::new(&terrain.heights, terrain.world_size)?;
    let object = visual::place_object(
        &terrain,
        Some(&heights),
        kind,
        style,
        [100., 100.],
        f64::from(offset.to_radians()),
    );
    let mut primitives = scenery_native::generate(&terrain, &[object])?;
    if gr1 {
        crate::gr1_objects::default_paints(&mut primitives);
    }
    Ok(primitives)
}

impl Gr2 {
    /// Prepare on a worker. Uses the game importer’s mapping, grounding and recipes,
    /// but does not require a playable route or compress a temporary track file.
    pub fn preview(&self, palette: &Palette) -> Result<Snapshot> {
        palette.validate()?;
        let terrain = Terrain {
            world_size: self.size(),
            heights: self.sections[8].as_ref().clone(),
            water_level: f32::from(self.water()) * (18. / 255.),
        };
        let heights =
            crate::physics::terrain::Heightmap::new(&terrain.heights, terrain.world_size)?;
        let (colors, _, _) = visual::terrain_colors(palette, true)?;
        let rgba = self.sections[7]
            .iter()
            .flat_map(|&id| {
                let [r, g, b] = colors[usize::from(GR2_SURFACES[usize::from(id)])];
                [r, g, b, 255]
            })
            .collect();
        let mut objects = Vec::new();
        let mut object_indices = Vec::new();
        let mut omitted = std::collections::BTreeMap::new();
        let gr1 = self.defaults().use_gr1_objects;
        for i in 0..self.count(Layer::Objects) {
            let record = self.record(Layer::Objects, i);
            // Pit crews are runtime people, and invisible walls have no visual mesh.
            if matches!((record.kind, record.style), (1 | 2, 0)) {
                continue;
            }
            let Ok((kind, offset)) = gr2::object_mapping(record.kind, record.style, gr1) else {
                *omitted.entry((record.kind, record.style)).or_insert(0) += 1;
                continue;
            };
            let heading = -(record.values[2] - offset).rem_euclid(360.).to_radians();
            objects.push(visual::place_object(
                &terrain,
                Some(&heights),
                kind,
                record.style,
                [f64::from(record.values[0]), f64::from(record.values[1])],
                f64::from(heading),
            ));
            object_indices.push(i);
        }
        let (mut primitives, primitive_ranges) =
            scenery_native::generate_indexed(&terrain, &objects)?;
        if gr1 {
            crate::gr1_objects::default_paints(&mut primitives);
        }
        Ok(Snapshot {
            terrain,
            rgba,
            objects,
            object_indices,
            primitive_ranges,
            primitives,
            water_color: palette.colors[122],
            omitted: omitted
                .into_iter()
                .map(|((kind, style), count)| (kind, style, count))
                .collect(),
        })
    }

    /// The game's decoded track for this unsaved document, as the game would
    /// read it after saving, without compressing or decompressing the maps.
    pub fn game_track(&self) -> Result<crate::assets::track::Track> {
        let mut sections = self.sections.clone();
        for section in &mut sections[7..] {
            *section = std::sync::Arc::new(Vec::new());
        }
        gr2::decode_unpacked(
            &super::assemble(&sections),
            self.sections[7].to_vec(),
            self.sections[8].to_vec(),
        )
    }

    /// The ground, water and heights are unchanged; only objects may differ.
    pub fn same_terrain(&self, other: &Self) -> bool {
        self.size() == other.size()
            && self.water() == other.water()
            && [7, 8]
                .into_iter()
                .all(|i| self.sections[i] == other.sections[i])
    }

    /// Changes to routes and metadata do not invalidate the rendered scene.
    pub fn same_preview(&self, other: &Self) -> bool {
        self.size() == other.size()
            && self.defaults().use_gr1_objects == other.defaults().use_gr1_objects
            && self.water() == other.water()
            && [2, 7, 8]
                .into_iter()
                .all(|i| self.sections[i] == other.sections[i])
    }
}
