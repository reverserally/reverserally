//! Gallery selections reuse the native track recipes in a deterministic flat frame.
use anyhow::{Context, Result, ensure};
use bevy::prelude::Vec3;
use reverserally_core::GalleryCategory;
use reverserally_engine::{
    assets, gr1_objects,
    gr2_objects::{self, Bounds, SPECS},
    scenery_native,
};
use reverserally_visual::visual_mesh;

// Type 0 is an empty placement and 33 is unused. Keep the invisible wall (31)
// selectable with an explicit no-mesh caption.
const GR1_KINDS: [u8; 35] = [
    1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26,
    27, 28, 29, 30, 31, 32, 34, 35, 36,
];

struct Gr1Entry {
    primitives: Vec<scenery_native::Primitive>,
    bounds: Option<Bounds>,
}

fn gr1_entries() -> &'static [Gr1Entry] {
    static ENTRIES: std::sync::OnceLock<Vec<Gr1Entry>> = std::sync::OnceLock::new();
    ENTRIES.get_or_init(|| {
        let terrain = scenery_native::Terrain {
            world_size: 200.,
            heights: vec![0; 4096],
            water_level: 0.,
        };
        GR1_KINDS
            .iter()
            .map(|&kind| {
                let primitives = scenery_native::generate(
                    &terrain,
                    &[scenery_native::Object {
                        kind,
                        style: 0,
                        position: [100., 0., 100.],
                        axis: [0., 0., 1.],
                    }],
                )
                .expect("Supported GR1 gallery recipe");
                measure(primitives)
            })
            .collect()
    })
}

fn measure(mut primitives: Vec<scenery_native::Primitive>) -> Gr1Entry {
    for primitive in &mut primitives {
        // Boxes store a centre plus half-axis vectors; only their centre
        // is a position. Triangle entries store three positions.
        let count = if primitive.shape == "box" {
            1
        } else {
            primitive.points.len()
        };
        for point in &mut primitive.points[..count] {
            point[0] -= 100.;
            point[2] -= 100.;
        }
    }
    let mut min = Vec3::splat(f32::INFINITY);
    let mut max = Vec3::splat(f32::NEG_INFINITY);
    for primitive in &primitives {
        for point in visual_mesh::scenery_triangles(&primitive.clone().into())
            .into_iter()
            .flatten()
        {
            min = min.min(point);
            max = max.max(point);
        }
    }
    let bounds = min.is_finite().then(|| Bounds {
        min: min.to_array(),
        max: max.to_array(),
    });
    Gr1Entry { primitives, bounds }
}

fn variant_sources() -> &'static [u8] {
    static SOURCES: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    SOURCES.get_or_init(|| {
        let mut sources = Vec::new();
        for &kind in &GR1_KINDS {
            let source = gr1_objects::source(kind).expect("GR1 counterpart");
            if !sources.contains(&source) {
                sources.push(source);
            }
        }
        sources
    })
}

fn variant_entry(index: usize, style: u8) -> &'static Gr1Entry {
    static ENTRIES: std::sync::OnceLock<Vec<Vec<std::sync::OnceLock<Gr1Entry>>>> =
        std::sync::OnceLock::new();
    let entries = ENTRIES.get_or_init(|| {
        variant_sources()
            .iter()
            .map(|&source| {
                let count = gr2_objects::source(source).map_or(1, |s| s.styles.len());
                (0..count).map(|_| std::sync::OnceLock::new()).collect()
            })
            .collect()
    });
    entries[index][usize::from(style)].get_or_init(|| {
        measure(
            reverserally_editor_core::track_editor::preview::catalogue_geometry_with_mode(
                variant_sources()[index],
                style,
                true,
            )
            .expect("Validated GR1 variant"),
        )
    })
}

pub(super) trait GalleryCategoryExt {
    fn name(self) -> &'static str;
    fn count(self) -> usize;
    fn default_source(self) -> u8;
}

impl GalleryCategoryExt for GalleryCategory {
    fn name(self) -> &'static str {
        match self {
            Self::Gr1 => "GR1",
            Self::Gr1Variants => "GR1 variants",
            Self::Gr2 => "GR2",
        }
    }

    fn count(self) -> usize {
        match self {
            Self::Gr1 => GR1_KINDS.len(),
            Self::Gr1Variants => variant_sources().len(),
            Self::Gr2 => SPECS.len(),
        }
    }

    fn default_source(self) -> u8 {
        match self {
            Self::Gr1 => 1,
            Self::Gr1Variants => 77,
            Self::Gr2 => 80,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Selection {
    pub category: GalleryCategory,
    pub index: usize,
    pub style: u8,
}

impl Selection {
    pub fn new(category: GalleryCategory, source: u8, style: u8) -> Result<Self> {
        let index = match category {
            GalleryCategory::Gr1 => GR1_KINDS.iter().position(|&kind| kind == source),
            GalleryCategory::Gr1Variants => {
                variant_sources().iter().position(|&kind| kind == source)
            }
            GalleryCategory::Gr2 => SPECS.iter().position(|spec| spec.source == source),
        }
        .with_context(|| format!("Object {source} is not in the {} gallery", category.name()))?;
        let selection = Self {
            category,
            index,
            style,
        };
        ensure!(
            (style as usize) < selection.style_count(),
            "Style {style} is not supported for {} ({} type {source})",
            selection.name(),
            category.name()
        );
        Ok(selection)
    }

    pub fn source(self) -> u8 {
        match self.category {
            GalleryCategory::Gr1 => GR1_KINDS[self.index],
            GalleryCategory::Gr1Variants => variant_sources()[self.index],
            GalleryCategory::Gr2 => SPECS[self.index].source,
        }
    }

    pub fn name(self) -> &'static str {
        match self.category {
            GalleryCategory::Gr1 => assets::visual::GR1_OBJECT_NAMES[self.source() as usize - 1],
            GalleryCategory::Gr1Variants => gr2_objects::source(self.source()).map_or_else(
                || {
                    assets::visual::GR1_OBJECT_NAMES[gr1_objects::counterpart(
                        self.source(),
                        self.style,
                    )
                    .unwrap()
                    .0 as usize
                        - 1]
                },
                |s| s.name,
            ),
            GalleryCategory::Gr2 => SPECS[self.index].name,
        }
    }

    pub fn style_count(self) -> usize {
        self.style_spec().map_or(1, |spec| spec.styles.len())
    }

    pub fn style_name(self) -> &'static str {
        self.style_spec()
            .map_or("Default", |spec| spec.styles[self.style as usize].name)
    }

    pub fn gr2_spec(self) -> Option<gr2_objects::Spec> {
        (self.category == GalleryCategory::Gr2).then(|| SPECS[self.index])
    }

    fn style_spec(self) -> Option<gr2_objects::Spec> {
        match self.category {
            GalleryCategory::Gr1 => None,
            GalleryCategory::Gr1Variants => gr2_objects::source(self.source()).copied(),
            GalleryCategory::Gr2 => self.gr2_spec(),
        }
    }

    pub fn visual_bounds(self) -> Option<Bounds> {
        match self.category {
            GalleryCategory::Gr1 => gr1_entries()[self.index].bounds,
            GalleryCategory::Gr1Variants => variant_entry(self.index, self.style).bounds,
            GalleryCategory::Gr2 => Some(SPECS[self.index].visual_bounds(self.style)),
        }
    }

    pub fn primitives(self) -> Vec<scenery_native::Primitive> {
        if self.category == GalleryCategory::Gr1Variants {
            return variant_entry(self.index, self.style).primitives.clone();
        }
        if let Some(spec) = self.gr2_spec() {
            let mut primitives = Vec::new();
            gr2_objects::generate(
                &scenery_native::Object {
                    kind: spec.kind(),
                    style: self.style,
                    position: [0.; 3],
                    axis: [0., 0., 1.],
                },
                &mut primitives,
            )
            .expect("Validated gallery specimen");
            primitives
        } else {
            gr1_entries()[self.index].primitives.clone()
        }
    }

    pub fn change_object(&mut self, forward: bool) {
        let count = self.category.count();
        self.index = (self.index + if forward { 1 } else { count - 1 }) % count;
        self.style = 0;
    }

    pub fn change_style(&mut self, forward: bool) {
        let count = self.style_count() as u8;
        self.style = (self.style + if forward { 1 } else { count - 1 }) % count;
    }

    pub fn change_category(&mut self, forward: bool) {
        let categories = [
            GalleryCategory::Gr1,
            GalleryCategory::Gr1Variants,
            GalleryCategory::Gr2,
        ];
        let index = categories.iter().position(|&c| c == self.category).unwrap();
        self.category =
            categories[(index + if forward { 1 } else { categories.len() - 1 }) % categories.len()];
        self.index = 0;
        self.style = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlapping_gr1_and_gr2_type_numbers_keep_distinct_objects() {
        let gr1 = Selection::new(GalleryCategory::Gr1, 10, 0).unwrap();
        let gr2 = Selection::new(GalleryCategory::Gr2, 10, 0).unwrap();
        assert_eq!(gr1.name(), "Sunk tyre");
        assert_eq!(gr2.name(), "Concrete barrier");
        assert_ne!(gr1.visual_bounds(), gr2.visual_bounds());
        assert!(gr1.gr2_spec().is_none());
        assert!(gr2.gr2_spec().is_some());
    }
}
