//! The live browser surface uses the same palette, mipmaps and GPU patches as the desktop race.
use super::*;
use reverserally_game::{
    physics::paged::Paged,
    settings::{Graphics, TerrainFilter},
    terrain_data::{MAX_SURFACE_CELLS, surface_side},
};
#[path = "../../crates/core/src/track/pixels.rs"]
mod pixels;

#[derive(Resource)]
pub(super) struct Ground {
    pub(super) texture: Handle<Image>,
    pub(super) cells: Vec<u8>,
    levels: Vec<Vec<Vec3>>,
    colors: Vec<[u8; 3]>,
    land: Vec<u8>,
    land_colors: Vec<[u8; 3]>,
}

impl Ground {
    pub(super) fn new(
        track: &reverserally_game::assets::visual::TrackView,
        land: Vec<u8>,
        material: &Paged<u8>,
        graphics: &Graphics,
        images: &mut Assets<Image>,
    ) -> Result<Self> {
        let cells: Vec<_> = material.iter().copied().collect();
        let side = surface_side(cells.len());
        let colors: Vec<[u8; 3]> = track.runtime_colors.clone();
        let land_colors: Vec<[u8; 3]> = track.land_colors.clone();
        let paint =
            (land.len() == MAX_SURFACE_CELLS).then_some((land.as_slice(), land_colors.as_slice()));
        let rgba = pixels::material_rgba(&cells, &colors, paint);
        let nearest = graphics.terrain_filter.for_surface(land.len()) == TerrainFilter::Nearest;
        let (image, levels) = pixels::texture(rgba, side, nearest, graphics.anisotropy);
        Ok(Self {
            texture: images.add(image),
            cells,
            levels,
            colors,
            land,
            land_colors,
        })
    }

    pub(super) fn update(
        &mut self,
        material: &Paged<u8>,
        changed: Vec<usize>,
        images: &mut Assets<Image>,
        uploads: &crate::terrain_upload::Uploads,
    ) {
        if changed.is_empty() {
            return;
        }
        let image = images
            .get_mut_untracked(&self.texture)
            .expect("registered terrain image");
        let paint = (self.land.len() == MAX_SURFACE_CELLS)
            .then_some((self.land.as_slice(), self.land_colors.as_slice()));
        pixels::update_material_indices(
            material,
            &mut self.cells,
            &self.colors,
            pixels::MipPixels {
                data: image.data.as_mut().expect("CPU terrain pixels"),
                mip_values: &mut self.levels,
            },
            changed,
            Some((&self.texture, uploads)),
            paint,
        );
    }
}
