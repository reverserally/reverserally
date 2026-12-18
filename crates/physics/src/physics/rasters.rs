//! A world's five large rasters, addressed by page. Network images keep these
//! copy-on-write pages by reference and send only pages that changed.
use super::{
    paged::{PAGE, Paged},
    world::World,
};
use anyhow::{Context, Result, ensure};
use std::borrow::Cow;

/// Recording schema paths of the rasters, in page order.
pub const PATHS: [&str; 5] = [
    "/world/material",
    "/drawing/base",
    "/drawing/pixels",
    "/drawing/depth",
    "/world/local_water_cells",
];

const SURFACE_PAGES: usize = crate::terrain_data::MAX_SURFACE_CELLS.div_ceil(PAGE);
const WATER_BYTES: usize = crate::local_water::MAX_CELLS * 8;
/// Bytes of the largest supported rasters: a 2048x2048 surface with u16
/// drawing depth, and the water atlas.
pub const MAX_BYTES: usize = crate::terrain_data::MAX_SURFACE_CELLS * 5 + WATER_BYTES;
/// Pages of the largest supported rasters.
pub const MAX_PAGES: usize = SURFACE_PAGES * 4 + WATER_BYTES.div_ceil(PAGE);

/// Copy-on-write views of one world's rasters. Built from a world or patched
/// page by page; material pages are validated whenever a page is written, so
/// restoring from them needs no second scan.
#[derive(Clone, Debug, PartialEq)]
pub struct Rasters {
    material: Paged<u8>,
    base: Paged<u8>,
    pixels: Paged<u8>,
    depth: Paged<u16>,
    water: Paged<u8>,
}
impl Rasters {
    pub fn of(w: &World) -> Self {
        Self {
            material: w.material.clone(),
            base: w.drawing.base.clone(),
            pixels: w.drawing.pixels.clone(),
            depth: w.drawing.depth.clone(),
            water: w.local_water.cells.clone(),
        }
    }
    pub fn material(&self) -> &Paged<u8> {
        &self.material
    }
    pub fn water(&self) -> &Paged<u8> {
        &self.water
    }
    pub(crate) fn drawing(&self) -> (&Paged<u8>, &Paged<u8>, &Paged<u16>) {
        (&self.base, &self.pixels, &self.depth)
    }
    fn counts(&self) -> [usize; 5] {
        [
            self.material.pages().len(),
            self.base.pages().len(),
            self.pixels.pages().len(),
            self.depth.pages().len(),
            self.water.pages().len(),
        ]
    }
    pub fn page_count(&self) -> usize {
        self.counts().iter().sum()
    }
    fn locate(&self, index: usize) -> Option<(usize, usize)> {
        let mut index = index;
        for (raster, count) in self.counts().into_iter().enumerate() {
            if index < count {
                return Some((raster, index));
            }
            index -= count;
        }
        None
    }
    fn bytes(&self, raster: usize) -> &Paged<u8> {
        match raster {
            0 => &self.material,
            1 => &self.base,
            2 => &self.pixels,
            _ => &self.water,
        }
    }
    /// Little-endian bytes of page `index`.
    pub fn page(&self, index: usize) -> Result<Cow<'_, [u8]>> {
        let (raster, page) = self.locate(index).context("Raster page out of range")?;
        Ok(if raster == 3 {
            Cow::Owned(
                self.depth.pages()[page]
                    .iter()
                    .flat_map(|v| v.to_le_bytes())
                    .collect(),
            )
        } else {
            Cow::Borrowed(self.bytes(raster).pages()[page].as_slice())
        })
    }
    /// Byte length of page `index`, without copying it.
    pub fn page_len(&self, index: usize) -> Option<usize> {
        let (raster, page) = self.locate(index)?;
        Some(if raster == 3 {
            self.depth.pages()[page].len() * 2
        } else {
            self.bytes(raster).pages()[page].len()
        })
    }
    /// Pages of `self` that are not the same allocation in `base`. Pages that
    /// are shared are equal; listed pages may still hold equal bytes.
    pub fn changed_pages(&self, base: &Self) -> Vec<usize> {
        let mut changed = Vec::new();
        let mut offset = 0;
        let same_shape = self.counts() == base.counts();
        for (raster, count) in self.counts().into_iter().enumerate() {
            for page in 0..count {
                let shared = same_shape
                    && match raster {
                        0 => self.material.same_page(&base.material, page),
                        1 => self.base.same_page(&base.base, page),
                        2 => self.pixels.same_page(&base.pixels, page),
                        3 => self.depth.same_page(&base.depth, page),
                        _ => self.water.same_page(&base.water, page),
                    };
                if !shared {
                    changed.push(offset + page);
                }
            }
            offset += count;
        }
        changed
    }
    /// Memory these rasters hold beyond `previous`: pages not shared with it
    /// and the page tables themselves.
    pub fn retained_since(&self, previous: &Self) -> usize {
        self.page_count() * std::mem::size_of::<usize>()
            + self
                .changed_pages(previous)
                .into_iter()
                .filter_map(|index| self.page_len(index))
                .sum::<usize>()
    }
    /// Replace page `index` with little-endian `bytes` of its length. Only that
    /// page is detached from earlier copies.
    pub fn set_page(&mut self, index: usize, bytes: &[u8]) -> Result<()> {
        let length = self.page_len(index).context("Raster page out of range")?;
        ensure!(bytes.len() == length, "Raster page length differs");
        let (raster, page) = self.locate(index).unwrap();
        match raster {
            3 => {
                for (to, from) in self
                    .depth
                    .page_mut(page)
                    .iter_mut()
                    .zip(bytes.as_chunks::<2>().0)
                {
                    *to = u16::from_le_bytes(*from);
                }
            }
            0 => {
                ensure!(bytes.iter().all(|&v| v < 48), "Invalid surface material");
                self.material.page_mut(page).copy_from_slice(bytes);
            }
            1 => self.base.page_mut(page).copy_from_slice(bytes),
            2 => self.pixels.page_mut(page).copy_from_slice(bytes),
            _ => self.water.page_mut(page).copy_from_slice(bytes),
        }
        Ok(())
    }
    /// Make page `index` the same allocation as `other`'s, which has the same
    /// shape. The caller has checked that both pages hold the same bytes.
    pub fn share_page(&mut self, other: &Self, index: usize) -> Result<()> {
        ensure!(self.lengths() == other.lengths(), "Raster shapes differ");
        let (raster, page) = self.locate(index).context("Raster page out of range")?;
        match raster {
            0 => self.material.share_page(&other.material, page),
            1 => self.base.share_page(&other.base, page),
            2 => self.pixels.share_page(&other.pixels, page),
            3 => self.depth.share_page(&other.depth, page),
            _ => self.water.share_page(&other.water, page),
        }
        Ok(())
    }
    /// The recording field bytes of `path`, one of [`PATHS`].
    pub fn field(&self, path: &str) -> Option<Vec<u8>> {
        let raster = PATHS.iter().position(|p| *p == path)?;
        let counts = self.counts();
        let start: usize = counts[..raster].iter().sum();
        let mut out = Vec::new();
        for index in start..start + counts[raster] {
            out.extend_from_slice(&self.page(index).ok()?);
        }
        Some(out)
    }
    /// Element count of each raster, in page order.
    pub fn lengths(&self) -> [usize; 5] {
        [
            self.material.len(),
            self.base.len(),
            self.pixels.len(),
            self.depth.len(),
            self.water.len(),
        ]
    }
    /// Whether these rasters fit `w`'s dimensions.
    pub fn same_shape(&self, w: &World) -> bool {
        self.lengths()
            == [
                w.material.len(),
                w.drawing.base.len(),
                w.drawing.pixels.len(),
                w.drawing.depth.len(),
                w.local_water.cells.len(),
            ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::{car, track::Track};
    use crate::physics::world::{IDS, Participant, Settings};

    fn world() -> World {
        let track =
            Track::decode(include_bytes!("../../../../assets/tracks/RR/kaward.trk")).unwrap();
        let car = car::decode_pack(include_bytes!(
            "../../../../assets/cars/RR/ReverseRally.car"
        ))
        .unwrap()
        .remove(0);
        let human = Participant {
            id: IDS[0].into(),
            car,
            skill: None,
        };
        World::construct(&track, &[human], 1, Settings::default(), 0, Some(3), false).unwrap()
    }

    #[test]
    fn pages_round_trip_and_only_written_pages_detach() {
        let mut w = world();
        let admitted = Rasters::of(&w);
        let surface = w.material.pages().len();
        assert_eq!(
            admitted.page_count(),
            surface * 4 + w.local_water.cells.pages().len()
        );
        assert!(Rasters::of(&w).changed_pages(&admitted).is_empty());
        // One write in each raster, the depth write crossing into its second byte.
        w.material[5] = 7;
        w.drawing.base[PAGE + 1] = 9;
        w.drawing.pixels[3] = 1;
        w.drawing.depth[PAGE * 2 + 7] = 0x1234;
        w.local_water.cells[PAGE * 3] = 2;
        let now = Rasters::of(&w);
        let changed = now.changed_pages(&admitted);
        assert_eq!(
            changed,
            [
                0,
                surface + 1,
                surface * 2,
                surface * 3 + 2,
                surface * 4 + 3
            ]
        );
        let mut rebuilt = admitted.clone();
        for &index in &changed {
            rebuilt.set_page(index, &now.page(index).unwrap()).unwrap();
        }
        assert_eq!(rebuilt, now);
        assert!(rebuilt.same_shape(&w));
        // Patching copies only the written pages; the rest stay shared.
        assert_eq!(rebuilt.changed_pages(&admitted), changed);
        assert_eq!(
            rebuilt.retained_since(&admitted),
            admitted.page_count() * std::mem::size_of::<usize>() + 4 * PAGE + 2 * PAGE
        );
        assert_eq!(admitted, Rasters::of(&world()));
    }

    #[test]
    fn invalid_pages_are_rejected_before_anything_changes() {
        let w = world();
        let mut rasters = Rasters::of(&w);
        let before = rasters.clone();
        let mut page = rasters.page(0).unwrap().into_owned();
        page[10] = 48;
        assert!(rasters.set_page(0, &page).is_err());
        assert!(rasters.set_page(1, &page[1..]).is_err());
        assert!(rasters.set_page(rasters.page_count(), &page).is_err());
        assert_eq!(rasters, before);
        assert!(rasters.changed_pages(&before).is_empty());
    }

    #[test]
    fn the_largest_surface_fits_the_declared_bounds() {
        assert_eq!(MAX_BYTES, 2048 * 2048 * 5 + 256 * 256 * 8);
        assert_eq!(MAX_PAGES, 1024 * 4 + 128);
    }
}
