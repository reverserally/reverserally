//! Filtered presentation fields, independent of the authoritative material map.
use bevy::{
    asset::RenderAssetUsages,
    image::{ImageSampler, ImageSamplerDescriptor},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
    tasks::{ComputeTaskPool, TaskPool},
};

pub fn family(id: u8, runtime: bool) -> u8 {
    if runtime {
        let id = if id >= 40 {
            reverserally_engine::terrain_data::LOOSE_BASE[(id - 40) as usize]
        } else {
            id
        };
        match id {
            1..=7 => 0,
            8..=11 => 1,
            12..=15 => 2,
            16..=19 => 3,
            20..=23 => 4,
            24..=27 => 5,
            _ => 6,
        }
    } else {
        match id {
            0 | 1 => 0,
            2 => 1,
            4 => 2,
            3 | 5 | 13..=15 => 3,
            6 => 4,
            7 | 8 => 5,
            _ => 6,
        }
    }
}

/// Loose material 40..47 is not paint: GR1 draws its grey particles over
/// markings and oil as over every other surface.
fn paint(id: u8, runtime: bool) -> Vec4 {
    let channel = if runtime {
        match id {
            28..=31 => Some(0),
            32..=35 => Some(1),
            36..=39 => Some(2),
            0 => Some(3),
            _ => None,
        }
    } else {
        match id {
            9..=12 => Some((id - 9) as usize),
            _ => None,
        }
    };
    let mut result = Vec4::ZERO;
    if let Some(channel) = channel {
        result[channel] = 1.;
    }
    result
}

/// Paint coverage of a runtime material. Native GR2 oil is ground, not a
/// marking: authors dither it into tarmac for aprons and pit lanes, and GR2
/// averages it with its surroundings. A thresholded paint contour would turn
/// that dither into solid black.
fn runtime_paint(id: u8, native: bool) -> Vec4 {
    if native && id == 0 {
        Vec4::ZERO
    } else {
        paint(id, true)
    }
}

fn palette(colors: &[[u8; 3]], runtime: bool) -> Vec<Vec4> {
    colors
        .iter()
        .enumerate()
        .map(|(id, &[r, g, b])| {
            let c = Color::srgb_u8(r, g, b).to_linear();
            Vec4::new(
                c.red,
                c.green,
                c.blue,
                f32::from(family(id as u8, runtime) == 1),
            )
        })
        .collect()
}

// Native tarmac starts at 2 (authored 0) or 1 (authored 1); tyre marks advance
// its shade towards 7. Keep those shades out of the broad background filter.
// Compare other surfaces with pristine seeded cells to keep natural speckles
// smooth and tyre shade increments sharp, including restored checkpoints.
fn unmarked(id: u8, authored: u8, initial: u8, runtime: bool) -> u8 {
    if runtime && authored <= 1 && (1..=7).contains(&id) {
        id.min(if authored == 0 { 2 } else { 1 })
    } else if runtime && (8..28).contains(&id) {
        let initial = if initial >= 40 {
            [0, 1, 12, 16, 20, 28, 32, 36][(initial - 40) as usize]
        } else {
            initial
        };
        let group = |v: u8| if v < 16 { 8 } else { v & 0xfc };
        if (8..28).contains(&initial) && group(id) == group(initial) && id > initial {
            initial
        } else {
            id
        }
    } else {
        id
    }
}

/// Classic dither material in R. G marks paint: the ground filled beneath it is
/// a neighbour blend without its own shade ramp, so it stays undithered.
fn pattern_value(id: u8, authored: u8, initial: u8, runtime: bool) -> Vec4 {
    Vec4::new(
        f32::from(unmarked(id, authored, initial, runtime)) / 255.,
        f32::from(paint(id, runtime) != Vec4::ZERO),
        0.,
        1.,
    )
}

fn skid(id: u8, authored: u8, initial: u8, colors: &[Vec4], runtime: bool) -> Vec4 {
    if unmarked(id, authored, initial, runtime) != id {
        colors[id as usize].truncate().extend(1.)
    } else {
        Vec4::ZERO
    }
}

/// Per-cell inputs of the neighbourhood blend.
trait Classes {
    /// Ground shade beneath any paint.
    fn source(&self, at: usize) -> u8;
    fn painted(&self, at: usize) -> bool;
    fn authored_family(&self, at: usize) -> u8;
    /// Family of `source`, which is this cell's `source(at)`.
    fn source_family(&self, at: usize, source: u8) -> u8;
}

/// Classifies cells on demand, for incremental updates of a few pixels.
struct Direct<'a> {
    cells: &'a [u8],
    authored: &'a [u8],
    initial: &'a [u8],
    runtime: bool,
    native: bool,
}

impl Direct<'_> {
    fn marks(&self, at: usize) -> Vec4 {
        if self.runtime {
            runtime_paint(self.cells[at], self.native)
        } else {
            paint(self.cells[at], false)
        }
    }
}

impl Classes for Direct<'_> {
    fn source(&self, at: usize) -> u8 {
        unmarked(
            self.cells[at],
            self.authored[at],
            self.initial[at],
            self.runtime,
        )
    }
    fn painted(&self, at: usize) -> bool {
        self.marks(at) != Vec4::ZERO
    }
    fn authored_family(&self, at: usize) -> u8 {
        family(self.authored[at], false)
    }
    fn source_family(&self, _: usize, source: u8) -> u8 {
        family(source, self.runtime)
    }
}

/// Every cell classified once. A whole surface otherwise classifies each cell
/// again for every pixel whose neighbourhood includes it (81 times when smooth).
struct Classified {
    source: Vec<u8>,
    painted: Vec<bool>,
    authored_family: Vec<u8>,
    source_family: Vec<u8>,
}

impl Classified {
    fn new(direct: &Direct<'_>) -> Self {
        let cells = 0..direct.cells.len();
        Self {
            source: cells.clone().map(|at| direct.source(at)).collect(),
            painted: cells.clone().map(|at| direct.painted(at)).collect(),
            authored_family: cells.clone().map(|at| direct.authored_family(at)).collect(),
            source_family: cells
                .map(|at| direct.source_family(at, direct.source(at)))
                .collect(),
        }
    }
}

impl Classes for Classified {
    fn source(&self, at: usize) -> u8 {
        self.source[at]
    }
    fn painted(&self, at: usize) -> bool {
        self.painted[at]
    }
    fn authored_family(&self, at: usize) -> u8 {
        self.authored_family[at]
    }
    fn source_family(&self, at: usize, _: u8) -> u8 {
        self.source_family[at]
    }
}

fn blend(radius: isize, index: usize, side: usize, cells: &impl Classes, colors: &[Vec4]) -> Vec4 {
    let target = cells.authored_family(index);
    let center_paint = cells.painted(index);
    // Classic keeps every seeded shade. Only paint needs neighbouring ground
    // for its separate reconstructed coverage field.
    if radius == 0 && !center_paint {
        return colors[cells.source(index) as usize];
    }
    // Classic still fills beneath the separate paint field from nearby ground.
    let radius = radius.max(1);
    let center_family = cells.source_family(index, cells.source(index));
    let x = (index % side) as isize;
    let y = (index / side) as isize;
    let mut sum = Vec4::ZERO;
    let mut weight = 0.;
    for dy in -radius..=radius {
        for dx in -radius..=radius {
            let nx = (x + dx).clamp(0, side as isize - 1) as usize;
            let ny = (y + dy).clamp(0, side as isize - 1) as usize;
            let at = ny * side + nx;
            let source = cells.source(at);
            if cells.painted(at)
                || (!center_paint && cells.authored_family(at) != target)
                || (radius == 1
                    && !center_paint
                    && cells.source_family(at, source) != center_family)
            {
                continue;
            }
            let w = ((radius + 1 - dx.abs()) * (radius + 1 - dy.abs())) as f32;
            sum += colors[source as usize] * w;
            weight += w;
        }
    }
    if weight > 0. {
        sum / weight
    } else {
        colors[cells.source(index) as usize]
    }
}

fn background_values(
    radius: isize,
    side: usize,
    cells: &Direct<'_>,
    colors: &[Vec4],
    pool: Option<&TaskPool>,
) -> Vec<Vec4> {
    let classified = Classified::new(cells);
    let classified = &classified;
    let len = cells.cells.len();
    let Some(pool) = pool.filter(|pool| len >= 16 * 1024 && pool.thread_num() > 1) else {
        return (0..len)
            .map(|i| blend(radius, i, side, classified, colors))
            .collect();
    };
    let mut values = vec![Vec4::ZERO; len];
    // Disjoint row batches share immutable inputs. Each pixel keeps the original
    // neighbor scan and addition order, regardless of task completion order.
    let batch = len.div_ceil(pool.thread_num() * 2).div_ceil(side) * side;
    pool.scope(|scope| {
        for (index, output) in values.chunks_mut(batch).enumerate() {
            scope.spawn(async move {
                for (offset, value) in output.iter_mut().enumerate() {
                    *value = blend(radius, index * batch + offset, side, classified, colors);
                }
            });
        }
    });
    values
}

fn encode(value: Vec4, srgb: bool) -> [u8; 4] {
    if srgb {
        Color::linear_rgba(value.x, value.y, value.z, value.w)
            .to_srgba()
            .to_u8_array()
    } else {
        value
            .to_array()
            .map(|v| (v.clamp(0., 1.) * 255.).round() as u8)
    }
}

struct Field {
    handle: Handle<Image>,
    levels: Vec<Vec<Vec4>>,
    srgb: bool,
}

impl Field {
    fn replace(
        &mut self,
        values: Vec<Vec4>,
        side: usize,
        images: &mut Assets<Image>,
        uploads: Option<&crate::terrain_upload::Uploads>,
    ) {
        let replacement = Self::new(values, side, self.srgb, images);
        let mut image = images.remove(&replacement.handle).unwrap();
        image.sampler = images.get(&self.handle).unwrap().sampler.clone();
        if let Some(uploads) = uploads {
            let mut offset = 0;
            for (mip, _) in replacement.levels.iter().enumerate() {
                let size = side >> mip;
                let bytes = size * size * 4;
                uploads.queue(
                    &self.handle,
                    mip,
                    size,
                    &image.data.as_ref().unwrap()[offset..offset + bytes],
                    &(0..size * size).collect::<Vec<_>>(),
                );
                offset += bytes;
            }
            *images.get_mut_untracked(&self.handle).unwrap() = image;
        } else {
            *images.get_mut(&self.handle).unwrap() = image;
        }
        self.levels = replacement.levels;
    }

    fn new(values: Vec<Vec4>, side: usize, srgb: bool, images: &mut Assets<Image>) -> Self {
        let mut levels = vec![values];
        let mut size = side;
        while size > 1 {
            let prev = levels.last().unwrap();
            let next_side = size / 2;
            let mut next = Vec::with_capacity(next_side * next_side);
            for y in 0..next_side {
                for x in 0..next_side {
                    let i = y * 2 * size + x * 2;
                    next.push((prev[i] + prev[i + 1] + prev[i + size] + prev[i + size + 1]) * 0.25);
                }
            }
            levels.push(next);
            size = next_side;
        }
        let data: Vec<_> = levels
            .iter()
            .flatten()
            .flat_map(|&c| encode(c, srgb))
            .collect();
        let mut image = Image::new_uninit(
            Extent3d {
                width: side as u32,
                height: side as u32,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            if srgb {
                TextureFormat::Rgba8UnormSrgb
            } else {
                TextureFormat::Rgba8Unorm
            },
            RenderAssetUsages::default(),
        );
        image.texture_descriptor.mip_level_count = levels.len() as u32;
        image.data = Some(data);
        image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor::linear());
        Self {
            handle: images.add(image),
            levels,
            srgb,
        }
    }

    fn publish_image(&mut self, source: &mut Assets<Image>, target: &mut Assets<Image>) {
        self.handle = target.add(
            source
                .remove(self.handle.id())
                .expect("prepared terrain image"),
        );
    }

    fn update(
        &mut self,
        values: Vec<(usize, Vec4)>,
        side: usize,
        images: &mut Assets<Image>,
        uploads: Option<&crate::terrain_upload::Uploads>,
    ) -> bool {
        let changed: Vec<_> = values
            .into_iter()
            .filter(|&(i, c)| self.levels[0][i] != c)
            .collect();
        if changed.is_empty() {
            return false;
        }
        let image = if uploads.is_some() {
            images.get_mut_untracked(&self.handle).unwrap()
        } else {
            images.get_mut(&self.handle).unwrap().into_inner()
        };
        let data = image.data.as_mut().unwrap();
        let mut indices = Vec::with_capacity(changed.len());
        for (i, c) in changed {
            self.levels[0][i] = c;
            data[i * 4..i * 4 + 4].copy_from_slice(&encode(c, self.srgb));
            indices.push(i);
        }
        if let Some(uploads) = uploads {
            uploads.queue(&self.handle, 0, side, &data[..side * side * 4], &indices);
        }
        let mut size = side;
        let mut offset = size * size * 4;
        for level in 1..self.levels.len() {
            let next_side = size / 2;
            for i in &mut indices {
                *i = (*i / size / 2) * next_side + (*i % size / 2);
            }
            indices.sort_unstable();
            indices.dedup();
            for &i in &indices {
                let from = (i / next_side * 2) * size + (i % next_side * 2);
                let prev = &self.levels[level - 1];
                let c = (prev[from] + prev[from + 1] + prev[from + size] + prev[from + size + 1])
                    * 0.25;
                self.levels[level][i] = c;
                data[offset + i * 4..offset + i * 4 + 4].copy_from_slice(&encode(c, self.srgb));
            }
            if let Some(uploads) = uploads {
                uploads.queue(
                    &self.handle,
                    level,
                    next_side,
                    &data[offset..offset + next_side * next_side * 4],
                    &indices,
                );
            }
            size = next_side;
            offset += size * size * 4;
        }
        true
    }
}

/// Additional paint coverage, allocated only for GR2 tracks using green/blue.
/// The shader replaces their ordinary white-tarmac paint contribution.
pub struct ExtraPaint {
    field: Field,
    side: usize,
}

impl ExtraPaint {
    pub fn publish_images(&mut self, source: &mut Assets<Image>, target: &mut Assets<Image>) {
        self.field.publish_image(source, target);
    }
    pub fn new(
        authored: &[u8],
        cells: &[u8],
        runtime: bool,
        images: &mut Assets<Image>,
    ) -> Option<Self> {
        if authored.len() != reverserally_engine::terrain_data::MAX_SURFACE_CELLS
            || !authored.iter().any(|id| matches!(id, 13 | 14))
        {
            return None;
        }
        let side = authored.len().isqrt();
        let values = authored
            .iter()
            .zip(cells)
            .map(|(&land, &cell)| extra_paint(land, cell, runtime))
            .collect();
        Some(Self {
            field: Field::new(values, side, false, images),
            side,
        })
    }

    pub fn texture(&self) -> Handle<Image> {
        self.field.handle.clone()
    }

    pub fn update(
        &mut self,
        authored: &[u8],
        cells: &[u8],
        indices: &[usize],
        images: &mut Assets<Image>,
        uploads: Option<&crate::terrain_upload::Uploads>,
    ) {
        let values = indices
            .iter()
            .map(|&i| (i, extra_paint(authored[i], cells[i], true)))
            .collect();
        self.field.update(values, self.side, images, uploads);
    }
}

fn extra_paint(authored: u8, material: u8, runtime: bool) -> Vec4 {
    let mut result = Vec4::ZERO;
    if let Some(channel) =
        reverserally_engine::terrain_data::gr2_paint_channel(authored, material, runtime)
    {
        result[channel] = 1.;
    }
    result
}

pub struct SurfaceLayer {
    base: Field,
    paint: Field,
    skids: Field,
    pattern: Option<Field>,
    side: usize,
    radius: isize,
    /// Native GR2 surface: authored pixels stay unblended and oil is ground.
    native: bool,
    initial: Vec<u8>,
    mark_colors: Vec<Vec4>,
    upscaled: Option<Upscaled>,
}

struct Upscaled {
    base: Field,
    paint: Field,
    delta: Field,
    authored: Vec<Vec4>,
    prepared: Option<std::sync::Arc<Vec<u8>>>,
    materials: Option<MaterialCoverage>,
}

struct MaterialCoverage {
    coverage: std::sync::Arc<Vec<u8>>,
    colors: Vec<Vec4>,
    reference: Vec<Vec4>,
    authored: Vec<u8>,
    scatter: Vec<Vec4>,
}
impl MaterialCoverage {
    fn group(id: u8) -> u8 {
        // Authored tarmac and gravel shade variants are interior colour detail.
        // Other identities retain their own reconstructed boundary, including 7/8.
        match id {
            0 | 1 => 0,
            3 | 5 | 13..=15 => 3,
            _ => id,
        }
    }

    fn scatter_mask(authored: &[u8], side: usize) -> Vec<Vec4> {
        let mut visited = vec![false; authored.len()];
        let mut mask = vec![Vec4::ZERO; authored.len()];
        let mut pending = Vec::new();
        let mut island = Vec::new();
        for start in 0..authored.len() {
            if visited[start] || paint(authored[start], false) != Vec4::ZERO {
                continue;
            }
            let group = Self::group(authored[start]);
            let (mut min_x, mut max_x) = (start % side, start % side);
            let (mut min_y, mut max_y) = (start / side, start / side);
            island.clear();
            pending.push(start);
            visited[start] = true;
            while let Some(i) = pending.pop() {
                let (x, y) = (i % side, i / side);
                min_x = min_x.min(x);
                max_x = max_x.max(x);
                min_y = min_y.min(y);
                max_y = max_y.max(y);
                if island.len() < 16 {
                    island.push(i);
                }
                for next in [
                    (x > 0).then(|| i - 1),
                    (x + 1 < side).then_some(i + 1),
                    (y > 0).then(|| i - side),
                    (y + 1 < side).then_some(i + side),
                ]
                .into_iter()
                .flatten()
                {
                    if !visited[next] && Self::group(authored[next]) == group {
                        visited[next] = true;
                        pending.push(next);
                    }
                }
            }
            // Compact islands within four source cells are surface artwork,
            // not contours for the model to simplify. Keep long thin features
            // and all paint reconstructable. One cell of support lets the
            // original bilinear footprint survive around each fleck.
            if max_x - min_x < 4 && max_y - min_y < 4 {
                for &i in &island {
                    for y in (i / side).saturating_sub(1)..=(i / side + 1).min(side - 1) {
                        for x in (i % side).saturating_sub(1)..=(i % side + 1).min(side - 1) {
                            mask[y * side + x] = Vec4::ONE;
                        }
                    }
                }
            }
        }
        mask
    }
    fn color(&self, id: u8, side: usize, x: usize, y: usize) -> Vec4 {
        let px = (x as f32 + 0.5) / 4. - 0.5;
        let py = (y as f32 + 0.5) / 4. - 0.5;
        let ix = px.floor() as isize;
        let iy = py.floor() as isize;
        let tx = px - ix as f32;
        let ty = py - iy as f32;
        let mut color = Vec4::ZERO;
        let mut total = 0.;
        let group = Self::group(id);
        for (dx, wx) in [(0, 1. - tx), (1, tx)] {
            for (dy, wy) in [(0, 1. - ty), (1, ty)] {
                let sx = (ix + dx).clamp(0, side as isize - 1) as usize;
                let sy = (iy + dy).clamp(0, side as isize - 1) as usize;
                let i = sy * side + sx;
                if Self::group(self.authored[i]) == group {
                    let w = wx * wy;
                    color += self.reference[i] * w;
                    total += w;
                }
            }
        }
        if total > 1e-6 {
            return color / total;
        }
        // Model contours may extend beyond the four source neighbours. Borrow
        // interior colour from the nearest matching source, never across its edge.
        let mut closest = None;
        let mut distance = f32::INFINITY;
        for sy in (iy - 3).max(0)..=(iy + 4).min(side as isize - 1) {
            for sx in (ix - 3).max(0)..=(ix + 4).min(side as isize - 1) {
                let i = sy as usize * side + sx as usize;
                let d = (px - sx as f32).powi(2) + (py - sy as f32).powi(2);
                if Self::group(self.authored[i]) == group && d < distance {
                    closest = Some(i);
                    distance = d;
                }
            }
        }
        closest.map_or(self.colors[id as usize], |i| self.reference[i])
    }
    fn sample(&self, current: &[Vec4], side: usize, index: usize) -> Vec4 {
        let target = side * 4;
        let x = index % target;
        let y = index / target;
        let scatter = crate::ground_upscale::sample(&self.scatter, side, x, y).x;
        if scatter == 1. {
            return crate::ground_upscale::sample(current, side, x, y);
        }
        let weights = &self.coverage[index * 16..index * 16 + 16];
        let mut total = 0.;
        let mut color = Vec4::ZERO;
        for (id, &weight) in weights.iter().enumerate() {
            if !(9..=12).contains(&id) {
                let w = weight as f32 / 255.;
                total += w;
                if weight > 0 {
                    color += self.color(id as u8, side, x, y) * w;
                }
            }
        }
        let original = crate::ground_upscale::sample(&self.reference, side, x, y);
        let color = if total > 0. { color / total } else { original };
        // Preserve reconstruction through sparse wear, full restores and seeks.
        // Native tyre trails remain in their separate premultiplied field.
        let change = crate::ground_upscale::sample(current, side, x, y) - original;
        (color.lerp(original, scatter) + change).clamp(Vec4::ZERO, Vec4::ONE)
    }
    fn values(&self, current: &[Vec4], side: usize) -> Vec<Vec4> {
        (0..side * side * 16)
            .map(|i| self.sample(current, side, i))
            .collect()
    }
}

/// The cells a surface layer is drawn from and the palettes it draws them with.
#[derive(Clone, Copy)]
pub struct SurfaceSource<'a> {
    /// Current material of each cell.
    pub cells: &'a [u8],
    /// Material each cell was authored with.
    pub authored: &'a [u8],
    /// Material each cell held when the layer's session started.
    pub initial: &'a [u8],
    pub colors: &'a [[u8; 3]],
    pub mark_colors: &'a [[u8; 3]],
    /// Cells use runtime material IDs rather than authored land IDs.
    pub runtime: bool,
}

/// Cells that may differ from the ones a layer last drew.
#[derive(Clone, Copy)]
pub struct CellChanges<'a> {
    pub cells: &'a [u8],
    pub previous: &'a [u8],
    /// The only indices where `cells` and `previous` can differ.
    pub indices: &'a [usize],
}

impl SurfaceLayer {
    /// Move worker-created images into the owning world's asset storage.
    pub fn publish_images(&mut self, source: &mut Assets<Image>, target: &mut Assets<Image>) {
        for field in [&mut self.base, &mut self.paint, &mut self.skids] {
            field.publish_image(source, target);
        }
        if let Some(pattern) = &mut self.pattern {
            pattern.publish_image(source, target);
        }
        if let Some(upscaled) = &mut self.upscaled {
            for field in [&mut upscaled.base, &mut upscaled.paint, &mut upscaled.delta] {
                field.publish_image(source, target);
            }
        }
    }
    pub fn new(
        filter: crate::graphics::TerrainFilter,
        side: usize,
        source: SurfaceSource<'_>,
        images: &mut Assets<Image>,
    ) -> Self {
        let radius = match filter {
            crate::graphics::TerrainFilter::Classic => 0,
            crate::graphics::TerrainFilter::Nearest => 0,
            crate::graphics::TerrainFilter::Textured => 1,
            crate::graphics::TerrainFilter::Smooth => 4,
        };
        let classic = filter == crate::graphics::TerrainFilter::Classic;
        Self::build(radius, classic, false, side, source, images)
    }

    /// A native GR2 surface, whatever the GR1 filter. GR2 draws each authored
    /// pixel, so tarmac dithers and oil stay unblended; the shader's smooth
    /// sampling still softens them. Physics and the material map are unchanged.
    pub fn native_gr2(
        cells: &[u8],
        authored: &[u8],
        colors: &[[u8; 3]],
        initial: &[u8],
        mark_colors: &[[u8; 3]],
        images: &mut Assets<Image>,
    ) -> Self {
        let side = cells.len().isqrt();
        let source = SurfaceSource {
            cells,
            authored,
            initial,
            colors,
            mark_colors,
            runtime: true,
        };
        Self::build(0, false, true, side, source, images)
    }

    fn build(
        radius: isize,
        classic: bool,
        native: bool,
        side: usize,
        source: SurfaceSource<'_>,
        images: &mut Assets<Image>,
    ) -> Self {
        let SurfaceSource {
            cells,
            authored,
            initial,
            colors,
            mark_colors,
            runtime,
        } = source;
        let colors = palette(colors, runtime);
        let mark_colors = palette(mark_colors, runtime);
        let direct = Direct {
            cells,
            authored,
            initial,
            runtime,
            native,
        };
        let base = background_values(
            radius,
            side,
            &direct,
            &colors,
            ComputeTaskPool::try_get().map(|pool| &**pool),
        );
        let marks = (0..cells.len()).map(|at| direct.marks(at)).collect();
        let skids = cells
            .iter()
            .zip(authored)
            .zip(initial)
            .map(|((&id, &land), &base)| skid(id, land, base, &mark_colors, runtime))
            .collect();
        Self {
            base: Field::new(base, side, true, images),
            paint: Field::new(marks, side, false, images),
            skids: Field::new(skids, side, true, images),
            pattern: classic.then(|| {
                Field::new(
                    cells
                        .iter()
                        .zip(authored)
                        .zip(initial)
                        .map(|((&id, &land), &initial)| pattern_value(id, land, initial, runtime))
                        .collect(),
                    side,
                    false,
                    images,
                )
            }),
            side,
            radius,
            native,
            initial: initial.to_vec(),
            mark_colors,
            upscaled: None,
        }
    }

    fn with_prepared_paint(
        self,
        authored: &[u8],
        coverage: std::sync::Arc<Vec<u8>>,
        images: &mut Assets<Image>,
    ) -> Self {
        let values = authored.iter().map(|&id| paint(id, false)).collect();
        let reconstructed = coverage
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| Vec4::new(p[0] as f32, p[1] as f32, p[2] as f32, p[3] as f32) / 255.)
            .collect();
        let mut layer = self.with_reconstructed_paint(values, reconstructed, images);
        layer.upscaled.as_mut().unwrap().prepared = Some(coverage);
        let changed: Vec<_> = layer.paint.levels[0]
            .iter()
            .enumerate()
            .filter_map(|(i, &c)| (c != layer.upscaled.as_ref().unwrap().authored[i]).then_some(i))
            .collect();
        layer.update_prepared_paint(&changed, images, None);
        let values = layer.paint.levels[0]
            .iter()
            .zip(&layer.upscaled.as_ref().unwrap().authored)
            .enumerate()
            .map(|(i, (&c, &a))| {
                (
                    i,
                    crate::ground_upscale::delta((c - a).max(Vec4::ZERO), Vec4::ZERO),
                )
            })
            .collect();
        layer
            .upscaled
            .as_mut()
            .unwrap()
            .delta
            .update(values, layer.side, images, None);
        layer
    }

    pub fn with_prepared_materials(
        self,
        authored: &[u8],
        coverage: std::sync::Arc<Vec<u8>>,
        authored_colors: &[[u8; 3]],
        field_colors: &[[u8; 3]],
        runtime: bool,
        images: &mut Assets<Image>,
    ) -> Self {
        assert!(
            self.side <= 512,
            "GR2 terrain must retain its native resolution"
        );
        assert_eq!(coverage.len(), self.side * self.side * 16 * 16);
        let paint = coverage
            .as_chunks::<16>()
            .0
            .iter()
            .flat_map(|p| p[9..13].iter().copied())
            .collect();
        let reference = background_values(
            self.radius,
            self.side,
            &Direct {
                cells: &self.initial,
                authored,
                initial: &self.initial,
                runtime,
                native: false,
            },
            &palette(field_colors, runtime),
            ComputeTaskPool::try_get().map(|p| &**p),
        );
        let materials = MaterialCoverage {
            coverage,
            colors: palette(authored_colors, false),
            reference,
            authored: authored.to_vec(),
            scatter: MaterialCoverage::scatter_mask(authored, self.side),
        };
        let mut layer = self.with_prepared_paint(authored, std::sync::Arc::new(paint), images);
        let values = materials.values(&layer.base.levels[0], layer.side);
        let upscaled = layer.upscaled.as_mut().unwrap();
        upscaled.base.replace(values, layer.side * 4, images, None);
        upscaled.materials = Some(materials);
        layer
    }

    fn with_reconstructed_paint(
        mut self,
        authored: Vec<Vec4>,
        reconstructed: Vec<Vec4>,
        images: &mut Assets<Image>,
    ) -> Self {
        use crate::ground_upscale as upscale;
        assert_eq!(
            reconstructed.len(),
            self.side * self.side * upscale::SCALE * upscale::SCALE
        );
        self.upscaled = Some(Upscaled {
            base: Field::new(
                upscale::ground(&self.base.levels[0], self.side),
                self.side * upscale::SCALE,
                true,
                images,
            ),
            paint: Field::new(reconstructed, self.side * upscale::SCALE, false, images),
            delta: Field::new(
                self.paint.levels[0]
                    .iter()
                    .zip(&authored)
                    .map(|(&current, &original)| upscale::delta(current, original))
                    .collect(),
                self.side,
                false,
                images,
            ),
            authored,
            prepared: None,
            materials: None,
        });
        self
    }

    pub fn paint_delta(&self) -> Handle<Image> {
        self.upscaled
            .as_ref()
            .map_or_else(|| self.paint.handle.clone(), |u| u.delta.handle.clone())
    }

    pub fn pattern_material(&self) -> Handle<Image> {
        self.pattern
            .as_ref()
            .map_or_else(|| self.base.handle.clone(), |p| p.handle.clone())
    }

    pub fn classic(&self) -> bool {
        self.pattern.is_some()
    }

    pub fn sample_nearest(&self, images: &mut Assets<Image>) {
        for field in [&self.base, &self.paint, &self.skids].into_iter().chain(
            self.upscaled
                .iter()
                .flat_map(|u| [&u.base, &u.paint, &u.delta]),
        ) {
            images.get_mut(&field.handle).unwrap().sampler = ImageSampler::nearest();
        }
    }

    fn update_prepared_paint(
        &mut self,
        changed: &[usize],
        images: &mut Assets<Image>,
        uploads: Option<&crate::terrain_upload::Uploads>,
    ) -> bool {
        let Some(upscaled) = &mut self.upscaled else {
            return false;
        };
        let Some(prepared) = &upscaled.prepared else {
            return false;
        };
        if changed.is_empty() {
            return false;
        }
        let side = self.side;
        let target = side * 4;
        let mut affected = vec![false; side * side];
        for &i in changed {
            for y in (i / side).saturating_sub(3)..=(i / side + 3).min(side - 1) {
                for x in (i % side).saturating_sub(3)..=(i % side + 3).min(side - 1) {
                    affected[y * side + x] = true;
                }
            }
        }
        let mut values = Vec::new();
        for (i, _) in affected.iter().enumerate().filter(|&(_, v)| *v) {
            for y in i / side * 4..i / side * 4 + 4 {
                for x in i % side * 4..i % side * 4 + 4 {
                    let at = y * target + x;
                    let p = &prepared[at * 4..at * 4 + 4];
                    if p.iter().all(|&v| v == 0) {
                        continue;
                    }
                    let mut value = Vec4::ZERO;
                    for channel in 0..4 {
                        if p[channel] == 0 {
                            continue;
                        }
                        let mut closest = None;
                        let mut distance = f32::INFINITY;
                        for sy in (y / 4).saturating_sub(3)..=(y / 4 + 3).min(side - 1) {
                            for sx in (x / 4).saturating_sub(3)..=(x / 4 + 3).min(side - 1) {
                                let owner = sy * side + sx;
                                if upscaled.authored[owner][channel] < 0.5 {
                                    continue;
                                }
                                let dx = (x as f32 + 0.5) / 4. - (sx as f32 + 0.5);
                                let dy = (y as f32 + 0.5) / 4. - (sy as f32 + 0.5);
                                let d = dx * dx + dy * dy;
                                if d < distance {
                                    distance = d;
                                    closest = Some(owner);
                                }
                            }
                        }
                        if closest.is_some_and(|owner| self.paint.levels[0][owner][channel] > 0.5) {
                            value[channel] = p[channel] as f32 / 255.;
                        }
                    }
                    values.push((at, value));
                }
            }
        }
        upscaled.paint.update(values, target, images, uploads)
    }

    pub fn textures(&self) -> (Handle<Image>, Handle<Image>, Handle<Image>) {
        if let Some(upscaled) = &self.upscaled {
            return (
                upscaled.base.handle.clone(),
                upscaled.paint.handle.clone(),
                self.skids.handle.clone(),
            );
        }
        (
            self.base.handle.clone(),
            self.paint.handle.clone(),
            self.skids.handle.clone(),
        )
    }

    #[cfg(test)]
    pub fn update(
        &mut self,
        cells: &[u8],
        previous: &[u8],
        authored: &[u8],
        colors: &[[u8; 3]],
        images: &mut Assets<Image>,
    ) -> bool {
        let changed: Vec<_> = cells
            .iter()
            .zip(previous)
            .enumerate()
            .filter_map(|(i, (a, b))| (a != b).then_some(i))
            .collect();
        let changes = CellChanges {
            cells,
            previous,
            indices: &changed,
        };
        self.update_changed(changes, authored, colors, images, None)
    }

    pub fn update_changed(
        &mut self,
        changes: CellChanges<'_>,
        authored: &[u8],
        colors: &[[u8; 3]],
        images: &mut Assets<Image>,
        uploads: Option<&crate::terrain_upload::Uploads>,
    ) -> bool {
        let CellChanges {
            cells,
            previous,
            indices,
        } = changes;
        // Palette-identical materials may still have different dither ramps.
        // Update their IDs even when none of the colour fields changes.
        let pattern_changed = self.pattern.as_mut().is_some_and(|pattern| {
            pattern.update(
                indices
                    .iter()
                    .map(|&i| {
                        (
                            i,
                            pattern_value(cells[i], authored[i], self.initial[i], true),
                        )
                    })
                    .collect(),
                self.side,
                images,
                uploads,
            )
        });
        let colors = palette(colors, true);
        let native = self.native;
        let marks_of = |id: u8| runtime_paint(id, native);
        let family_changed = |i: usize| {
            self.radius == 1
                && family(unmarked(cells[i], authored[i], self.initial[i], true), true)
                    != family(
                        unmarked(previous[i], authored[i], self.initial[i], true),
                        true,
                    )
        };
        let changed: Vec<_> = indices
            .iter()
            .copied()
            .filter(|&i| {
                let (a, b) = (cells[i], previous[i]);
                a != b
                    && (colors[a as usize] != colors[b as usize]
                        || family_changed(i)
                        || marks_of(a) != marks_of(b)
                        || skid(a, authored[i], self.initial[i], &self.mark_colors, true)
                            != skid(b, authored[i], self.initial[i], &self.mark_colors, true))
            })
            .collect();
        if changed.is_empty() {
            return pattern_changed;
        }
        let side = self.side;
        let mut affected = Vec::new();
        let background_changes: Vec<_> = changed
            .iter()
            .copied()
            .filter(|&i| {
                let a = unmarked(cells[i], authored[i], self.initial[i], true);
                let b = unmarked(previous[i], authored[i], self.initial[i], true);
                colors[a as usize] != colors[b as usize]
                    || family_changed(i)
                    || marks_of(cells[i]) != marks_of(previous[i])
            })
            .collect();
        if background_changes.len() > cells.len() / 16 {
            affected.extend(0..cells.len());
        } else {
            let radius = self.radius.max(1);
            for &i in &background_changes {
                let x = (i % side) as isize;
                let y = (i / side) as isize;
                for ny in (y - radius).max(0)..=(y + radius).min(side as isize - 1) {
                    for nx in (x - radius).max(0)..=(x + radius).min(side as isize - 1) {
                        affected.push(ny as usize * side + nx as usize);
                    }
                }
            }
        }
        affected.sort_unstable();
        affected.dedup();
        let direct = Direct {
            cells,
            authored,
            initial: &self.initial,
            runtime: true,
            native,
        };
        let base: Vec<_> = affected
            .iter()
            .map(|&i| (i, blend(self.radius, i, side, &direct, &colors)))
            .collect();
        if let Some(upscaled) = &mut self.upscaled {
            use crate::ground_upscale as upscale;
            let delta = changed
                .iter()
                .map(|&i| {
                    (
                        i,
                        if upscaled.prepared.is_some() {
                            upscale::delta(
                                (paint(cells[i], true) - upscaled.authored[i]).max(Vec4::ZERO),
                                Vec4::ZERO,
                            )
                        } else {
                            upscale::delta(paint(cells[i], true), upscaled.authored[i])
                        },
                    )
                })
                .collect();
            upscaled.delta.update(delta, side, images, uploads);
        }
        let base_indices: Vec<_> = base
            .iter()
            .filter_map(|&(i, c)| {
                (self.upscaled.is_some() && self.base.levels[0][i] != c).then_some(i)
            })
            .collect();
        let marks = changed.iter().map(|&i| (i, marks_of(cells[i]))).collect();
        let base_changed = self.base.update(base, side, images, uploads);
        if let Some(upscaled) = &mut self.upscaled
            && base_changed
        {
            use crate::ground_upscale as upscale;
            let target = side * upscale::SCALE;
            if base_indices.len() > side * side / 64 {
                // Restores/seeks can replace the entire ground. Avoid expanding
                // every dirty source pixel into a large duplicate index list.
                upscaled.base.replace(
                    upscaled.materials.as_ref().map_or_else(
                        || upscale::ground(&self.base.levels[0], side),
                        |m| m.values(&self.base.levels[0], side),
                    ),
                    target,
                    images,
                    uploads,
                );
            } else {
                // A bilinear source sample affects at most eight output pixels on
                // either axis. Tyre marks bypass this path and retain native width.
                let mut indices = Vec::with_capacity(base_indices.len() * 64);
                for i in base_indices {
                    let x = (i % side * upscale::SCALE) as isize;
                    let y = (i / side * upscale::SCALE) as isize;
                    for ny in (y - 2).max(0)..(y + 6).min(target as isize) {
                        for nx in (x - 2).max(0)..(x + 6).min(target as isize) {
                            indices.push(ny as usize * target + nx as usize);
                        }
                    }
                }
                indices.sort_unstable();
                indices.dedup();
                let values = indices
                    .into_iter()
                    .map(|i| {
                        (
                            i,
                            upscaled.materials.as_ref().map_or_else(
                                || {
                                    upscale::sample(
                                        &self.base.levels[0],
                                        side,
                                        i % target,
                                        i / target,
                                    )
                                },
                                |m| m.sample(&self.base.levels[0], side, i),
                            ),
                        )
                    })
                    .collect();
                upscaled.base.update(values, target, images, uploads);
            }
        }
        let paint_changed = self.paint.update(marks, side, images, uploads);
        let paint_changes: Vec<_> = changed
            .iter()
            .copied()
            .filter(|&i| marks_of(cells[i]) != marks_of(previous[i]))
            .collect();
        let prepared_changed = self.update_prepared_paint(&paint_changes, images, uploads);
        let skid_values = changed
            .iter()
            .map(|&i| {
                (
                    i,
                    skid(
                        cells[i],
                        authored[i],
                        self.initial[i],
                        &self.mark_colors,
                        true,
                    ),
                )
            })
            .collect();
        let skids_changed = self.skids.update(skid_values, side, images, uploads);
        base_changed || paint_changed || skids_changed || prepared_changed || pattern_changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn colors() -> Vec<[u8; 3]> {
        (0..48).map(|i| [i * 5, 200 - i * 3, 30 + i * 4]).collect()
    }

    #[test]
    fn all_material_boundaries_palette_sparse_changes_and_seek_match_fresh() {
        for filter in [
            crate::graphics::TerrainFilter::Textured,
            crate::graphics::TerrainFilter::Classic,
            crate::graphics::TerrainFilter::Smooth,
            crate::graphics::TerrainFilter::Nearest,
        ] {
            let side = 16;
            let mut authored = vec![0; side * side];
            for x in 2..14 {
                authored[7 * side + x] = 7;
                authored[10 * side + x] = 9;
            }
            let initial: Vec<_> = authored
                .iter()
                .map(|&id| match id {
                    7 => 24,
                    9 => 28,
                    _ => 2,
                })
                .collect();
            let mut coverage = vec![0; side * side * 16 * 16];
            for y in 0..side * 4 {
                for x in 0..side * 4 {
                    coverage[(y * side * 4 + x) * 16 + authored[(y / 4) * side + x / 4] as usize] =
                        255;
                }
            }
            // A non-paint boundary displaced beyond the old colour interpolation.
            coverage[(26 * 64 + 10) * 16..(26 * 64 + 10) * 16 + 16].fill(0);
            coverage[(26 * 64 + 10) * 16 + 7] = 255;
            let coverage = std::sync::Arc::new(coverage);
            let mut colors = colors();
            let mut images = Assets::<Image>::default();
            let mut authored_colors = vec![[10, 10, 10]; 16];
            authored_colors[7] = [240, 240, 240];
            colors[2] = authored_colors[0];
            colors[24] = authored_colors[7];
            colors[28] = authored_colors[9];
            let build = |cells: &[u8], pal: &[[u8; 3]], images: &mut Assets<Image>| {
                let mut field_colors = colors.clone();
                field_colors[2] = pal[0];
                field_colors[24] = pal[7];
                field_colors[28] = pal[9];
                SurfaceLayer::new(
                    filter,
                    side,
                    SurfaceSource {
                        cells,
                        authored: &authored,
                        initial: &initial,
                        colors: &field_colors,
                        mark_colors: &field_colors,
                        runtime: true,
                    },
                    images,
                )
                .with_prepared_materials(
                    &authored,
                    coverage.clone(),
                    pal,
                    &field_colors,
                    true,
                    images,
                )
            };
            let mut layer = build(&initial, &authored_colors, &mut images);
            let (base, paint, skids) = layer.textures();
            let before = [base, paint, skids, layer.paint_delta()]
                .map(|handle| images.get(&handle).unwrap().data.clone());
            let mut published = Assets::<Image>::default();
            let unrelated = published.add(Image::default());
            layer.publish_images(&mut images, &mut published);
            let (base, paint, skids) = layer.textures();
            assert_eq!(
                before,
                [base, paint, skids, layer.paint_delta()].map(|handle| published
                    .get(&handle)
                    .unwrap()
                    .data
                    .clone())
            );
            assert!(published.get(&unrelated).is_some());
            images = published;
            let original = images.get(&layer.textures().0).unwrap().data.clone();
            let light = Color::srgb_u8(240, 240, 240).to_linear();
            assert_eq!(
                layer.upscaled.as_ref().unwrap().base.levels[0][26 * 64 + 10].truncate(),
                Vec3::new(light.red, light.green, light.blue)
            );
            let mut sparse = initial.clone();
            sparse[7 * side + 5] = 43;
            sparse[10 * side + 8] = 43;
            let dense = vec![43; side * side];
            let mut previous = initial.clone();
            for cells in [&sparse, &dense, &initial] {
                assert!(layer.update(cells, &previous, &authored, &colors, &mut images));
                let fresh = build(cells, &authored_colors, &mut images);
                let handles = |l: &SurfaceLayer| {
                    let (a, b, c) = l.textures();
                    [a, b, c, l.paint_delta()]
                };
                for (a, b) in handles(&layer).into_iter().zip(handles(&fresh)) {
                    assert_eq!(images.get(&a).unwrap().data, images.get(&b).unwrap().data);
                }
                previous = cells.clone();
            }
            assert_eq!(images.get(&layer.textures().0).unwrap().data, original);
            authored_colors[7] = [255, 0, 0];
            let recolored = build(&initial, &authored_colors, &mut images);
            let pixel = recolored.upscaled.as_ref().unwrap().base.levels[0][26 * 64 + 10];
            assert_eq!(pixel.truncate(), Vec3::X);
            assert_ne!(images.get(&recolored.textures().0).unwrap().data, original);
        }
    }

    #[test]
    fn prepared_displaced_paint_gravel_seek_palette_and_reset_match_fresh() {
        for filter in [
            crate::graphics::TerrainFilter::Textured,
            crate::graphics::TerrainFilter::Classic,
            crate::graphics::TerrainFilter::Smooth,
            crate::graphics::TerrainFilter::Nearest,
        ] {
            let side = 16;
            let mut authored = vec![0; side * side];
            authored[136] = 9;
            let mut initial = vec![2; side * side];
            initial[136] = 28;
            let mut bytes = vec![0; 64 * 64 * 4];
            // Deliberately displaced beyond bilinear source-pixel support.
            for y in 32..36 {
                for x in 40..44 {
                    bytes[(y * 64 + x) * 4] = 255;
                }
            }
            let prepared = std::sync::Arc::new(bytes);
            let colors = colors();
            let mut images = Assets::<Image>::default();
            let build = |cells: &[u8], colors: &[[u8; 3]], images: &mut Assets<Image>| {
                SurfaceLayer::new(
                    filter,
                    side,
                    SurfaceSource {
                        cells,
                        authored: &authored,
                        initial: &initial,
                        colors,
                        mark_colors: colors,
                        runtime: true,
                    },
                    images,
                )
                .with_prepared_paint(&authored, prepared.clone(), images)
            };
            let mut layer = build(&initial, &colors, &mut images);
            let original = images.get(&layer.textures().1).unwrap().data.clone();
            let mut covered = initial.clone();
            covered[136] = 43;
            let mut marked = initial.clone();
            marked[120] = 7;
            let dense = vec![43; side * side];
            let mut previous = initial.clone();
            for cells in [&marked, &covered, &dense, &initial] {
                assert!(layer.update(cells, &previous, &authored, &colors, &mut images));
                let fresh = build(cells, &colors, &mut images);
                let handles = |l: &SurfaceLayer| {
                    let (a, b, c) = l.textures();
                    [a, b, c, l.paint_delta()]
                };
                for (a, b) in handles(&layer).into_iter().zip(handles(&fresh)) {
                    assert_eq!(images.get(&a).unwrap().data, images.get(&b).unwrap().data);
                }
                if cells == &covered || cells == &dense {
                    assert!(
                        layer
                            .upscaled
                            .as_ref()
                            .unwrap()
                            .paint
                            .levels
                            .iter()
                            .flatten()
                            .all(|&v| v == Vec4::ZERO)
                    );
                }
                previous = cells.clone();
            }
            assert_eq!(images.get(&layer.textures().1).unwrap().data, original);
            let mut recolored = colors.clone();
            recolored[28] = [255, 0, 0];
            let alternate = build(&initial, &recolored, &mut images);
            assert_eq!(images.get(&alternate.textures().1).unwrap().data, original);
        }
    }

    #[test]
    fn precomputed_and_parallel_background_preserve_float_bits_pixels_and_every_mip() {
        for radius in [0, 1, 4] {
            let side = 128;
            let authored: Vec<_> = (0..side * side)
                .map(|i| ((i / 7 + i / side / 3) % 14) as u8)
                .collect();
            let colors = colors();
            for (runtime, native) in [(false, false), (true, false), (true, true)] {
                let initial: Vec<_> = authored
                    .iter()
                    .map(|&id| {
                        if runtime {
                            [2, 1, 8, 16, 12, 16, 20, 24, 27, 28, 32, 36, 0, 16][id as usize]
                        } else {
                            id
                        }
                    })
                    .collect();
                let mut cells = initial.clone();
                for (i, cell) in cells.iter_mut().enumerate() {
                    if i % 11 == 0 {
                        *cell = if runtime {
                            [7, 11, 19, 23, 27, 40, 41, 42, 43, 44, 45, 46, 47][i % 13]
                        } else {
                            (i % 14) as u8
                        };
                    }
                }
                let linear = palette(&colors, runtime);
                let cells = Direct {
                    cells: &cells,
                    authored: &authored,
                    initial: &initial,
                    runtime,
                    native,
                };
                let expected = background_values(radius, side, &cells, &linear, None);
                let bits = |values: &[Vec4]| {
                    values
                        .iter()
                        .map(|v| v.to_array().map(f32::to_bits))
                        .collect::<Vec<_>>()
                };
                // Incremental updates classify cells on demand per pixel.
                let direct: Vec<_> = (0..cells.cells.len())
                    .map(|i| blend(radius, i, side, &cells, &linear))
                    .collect();
                assert_eq!(bits(&direct), bits(&expected));
                let mut images = Assets::<Image>::default();
                let serial = Field::new(expected.clone(), side, true, &mut images);
                for threads in [1, 2, 4] {
                    let pool = bevy::tasks::TaskPoolBuilder::new()
                        .num_threads(threads)
                        .build();
                    let actual = background_values(radius, side, &cells, &linear, Some(&pool));
                    assert_eq!(bits(&actual), bits(&expected));
                    let parallel = Field::new(actual, side, true, &mut images);
                    for (a, b) in parallel.levels.iter().zip(&serial.levels) {
                        assert_eq!(bits(a), bits(b));
                    }
                    assert_eq!(
                        images.get(&parallel.handle).unwrap().data,
                        images.get(&serial.handle).unwrap().data
                    );
                }
            }
        }
    }

    /// A native GR2 apron (Tarmac 1/oil checker), a Tarmac 1 racing-line pixel
    /// in Tarmac 2 and a white line, as normalized land IDs and runtime cells.
    fn gr2_surface() -> (Vec<u8>, Vec<u8>) {
        let side = 16;
        let mut authored = vec![1u8; side * side];
        for y in 0..side {
            for x in 0..side / 2 {
                authored[y * side + x] = if (x + y) % 2 == 0 { 0 } else { 12 };
            }
            authored[y * side + 14] = 9;
        }
        authored[8 * side + 11] = 0;
        let cells = authored
            .iter()
            .map(|&id| reverserally_engine::physics::land::GR2_MATERIAL[usize::from(id)])
            .collect();
        (authored, cells)
    }

    #[test]
    fn native_gr2_sparse_changes_and_restore_match_fresh_surface() {
        let (authored, initial) = gr2_surface();
        let colors = colors();
        let mut images = Assets::<Image>::default();
        let build = |cells: &[u8], images: &mut Assets<Image>| {
            SurfaceLayer::native_gr2(cells, &authored, &colors, &initial, &colors, images)
        };
        let mut layer = build(&initial, &mut images);
        let mut cells = initial.clone();
        // Tyre marks on both tarmacs, loose material over oil and paint.
        for (i, id) in [
            (17, 5),
            (8 * 16 + 11, 4),
            (8 * 16 + 12, 3),
            (1, 40),
            (30, 45),
        ] {
            cells[i] = id;
        }
        for (current, previous) in [(&cells, &initial), (&initial, &cells)] {
            layer.update(current, previous, &authored, &colors, &mut images);
            let fresh = build(current, &mut images);
            assert_eq!(layer.base.levels, fresh.base.levels);
            assert_eq!(layer.paint.levels, fresh.paint.levels);
            assert_eq!(layer.skids.levels, fresh.skids.levels);
        }
    }
}
