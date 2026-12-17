//! Shared classic HUD canvas and selected-car thumbnails. No simulation access.
use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
const TEAL: [u8; 3] = [0, 100, 140];
const WHITE: [u8; 3] = [238, 246, 249];

pub struct Canvas {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<u8>,
}
impl Canvas {
    pub fn new(width: usize, height: usize, color: [u8; 3]) -> Self {
        let mut value = Self {
            width,
            height,
            pixels: vec![0; width * height * 4],
        };
        value.clear(color);
        value
    }
    pub fn clear(&mut self, color: [u8; 3]) {
        for p in self.pixels.as_chunks_mut::<4>().0 {
            p.copy_from_slice(&[color[0], color[1], color[2], 255]);
        }
    }
    fn pixel(&mut self, x: i32, y: i32, color: [u8; 3]) {
        if x < 0 || y < 0 || x as usize >= self.width || y as usize >= self.height {
            return;
        }
        let at = (y as usize * self.width + x as usize) * 4;
        self.pixels[at..at + 4].copy_from_slice(&[color[0], color[1], color[2], 255]);
    }
    pub fn rect(&mut self, x: i32, y: i32, width: i32, height: i32, color: [u8; 3]) {
        for y in y.max(0)..(y + height).min(self.height as i32) {
            for x in x.max(0)..(x + width).min(self.width as i32) {
                self.pixel(x, y, color);
            }
        }
    }
    pub fn chequered_flag(&mut self, [x, y, width, height]: [i32; 4]) {
        let pole = (width / 18).max(1);
        self.rect(x, y, pole, height, WHITE);
        let left = x + pole * 2;
        let cloth_width = width - pole * 2;
        let cloth_height = height - pole * 2;
        for row in 0..4 {
            for column in 0..6 {
                let x0 = left + column * cloth_width / 6;
                let y0 = y + row * cloth_height / 4;
                self.rect(
                    x0,
                    y0,
                    left + (column + 1) * cloth_width / 6 - x0,
                    y + (row + 1) * cloth_height / 4 - y0,
                    if (row + column) % 2 == 0 {
                        WHITE
                    } else {
                        [0; 3]
                    },
                );
            }
        }
    }
    pub fn blit_scaled(&mut self, x: i32, y: i32, source: &Self, scale: f32) {
        let width = (source.width as f32 * scale).round() as usize;
        let height = (source.height as f32 * scale).round() as usize;
        for sy in 0..height {
            for sx in 0..width {
                let source_x = (sx as f32 / scale) as usize;
                let source_y = (sy as f32 / scale) as usize;
                let at = (source_y * source.width + source_x) * 4;
                let alpha = u32::from(source.pixels[at + 3]);
                let dx = x + sx as i32;
                let dy = y + sy as i32;
                if alpha == 0
                    || dx < 0
                    || dy < 0
                    || dx as usize >= self.width
                    || dy as usize >= self.height
                {
                    continue;
                }
                let dest = (dy as usize * self.width + dx as usize) * 4;
                // Straight-alpha source-over also preserves solid car silhouettes
                // when the modern HUD's background is translucent.
                let background_alpha = u32::from(self.pixels[dest + 3]);
                let combined = alpha * 255 + background_alpha * (255 - alpha);
                for channel in 0..3 {
                    self.pixels[dest + channel] =
                        ((u32::from(source.pixels[at + channel]) * alpha * 255
                            + u32::from(self.pixels[dest + channel])
                                * background_alpha
                                * (255 - alpha)
                            + combined / 2)
                            / combined) as u8;
                }
                self.pixels[dest + 3] = combined.div_ceil(255) as u8;
            }
        }
    }
}

/// One orthonormal view for body vertices and spherical wheels/helmets.
/// The nose points down-right, matching the reference menu/HUD orientation.
fn icon_project([x, y, z]: [f32; 3]) -> [f32; 3] {
    let diagonal = std::f32::consts::FRAC_1_SQRT_2;
    [
        diagonal * (x + z),
        -0.5 * x - diagonal * y + 0.5 * z,
        -0.5 * x + diagonal * y + 0.5 * z,
    ]
}

/// Depth-buffered triangle raster for small thumbnails. Points are
/// `[x, y down, depth toward viewer]` in raster pixels; nearer pixels win, so
/// crossing and overlapping faces resolve correctly in any draw order.
pub struct DepthRaster {
    canvas: Canvas,
    depth: Vec<f32>,
}
impl DepthRaster {
    pub fn new(width: usize, height: usize) -> Self {
        let mut canvas = Canvas::new(width, height, TEAL);
        canvas.pixels.fill(0);
        Self {
            canvas,
            depth: vec![f32::NEG_INFINITY; width * height],
        }
    }
    fn pixel(&mut self, x: usize, y: usize, depth: f32, color: [u8; 3]) {
        let index = y * self.canvas.width + x;
        if depth >= self.depth[index] {
            self.depth[index] = depth;
            self.canvas.pixels[index * 4..index * 4 + 4]
                .copy_from_slice(&[color[0], color[1], color[2], 255]);
        }
    }
    fn sphere(&mut self, [x, y, depth]: [f32; 3], radius: f32, color: [u8; 3]) {
        if radius <= 0. {
            return;
        }
        for py in ((y - radius).floor() as i32).max(0)
            ..=((y + radius).ceil() as i32).min(self.canvas.height as i32 - 1)
        {
            for px in ((x - radius).floor() as i32).max(0)
                ..=((x + radius).ceil() as i32).min(self.canvas.width as i32 - 1)
            {
                let front =
                    radius * radius - (px as f32 + 0.5 - x).powi(2) - (py as f32 + 0.5 - y).powi(2);
                if front >= 0. {
                    self.pixel(px as usize, py as usize, depth + front.sqrt(), color);
                }
            }
        }
    }
    pub fn triangle(&mut self, points: [[f32; 3]; 3], color: impl Fn([f32; 3]) -> [u8; 3]) {
        let edge = |a: [f32; 3], b: [f32; 3], p: [f32; 3]| {
            (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
        };
        let area = edge(points[0], points[1], points[2]);
        if area.abs() < 0.01 {
            return;
        }
        let min = std::array::from_fn::<_, 2, _>(|i| {
            points
                .iter()
                .map(|p| p[i])
                .fold(f32::INFINITY, f32::min)
                .floor() as i32
        });
        let max = std::array::from_fn::<_, 2, _>(|i| {
            points
                .iter()
                .map(|p| p[i])
                .fold(f32::NEG_INFINITY, f32::max)
                .ceil() as i32
        });
        for y in min[1].max(0)..=max[1].min(self.canvas.height as i32 - 1) {
            for x in min[0].max(0)..=max[0].min(self.canvas.width as i32 - 1) {
                let p = [x as f32 + 0.5, y as f32 + 0.5, 0.];
                let weights = [
                    edge(points[1], points[2], p),
                    edge(points[2], points[0], p),
                    edge(points[0], points[1], p),
                ]
                .map(|w| w / area);
                if weights.iter().all(|w| *w >= 0.) {
                    let depth = (0..3).map(|i| weights[i] * points[i][2]).sum();
                    self.pixel(x as usize, y as usize, depth, color(weights));
                }
            }
        }
    }
    /// Box-filter `samples`×`samples` blocks into straight-alpha coverage.
    pub fn resolve(self, samples: usize) -> Canvas {
        let width = self.canvas.width / samples;
        let height = self.canvas.height / samples;
        let mut canvas = Canvas::new(width, height, TEAL);
        canvas.pixels.fill(0);
        for y in 0..height {
            for x in 0..width {
                let mut sum = [0_u32; 4];
                for sy in 0..samples {
                    for sx in 0..samples {
                        let offset =
                            ((y * samples + sy) * self.canvas.width + x * samples + sx) * 4;
                        let pixel = &self.canvas.pixels[offset..offset + 4];
                        let alpha = u32::from(pixel[3]);
                        for i in 0..3 {
                            sum[i] += u32::from(pixel[i]) * alpha;
                        }
                        sum[3] += alpha;
                    }
                }
                if let Some(alpha) = std::num::NonZeroU32::new(sum[3]) {
                    let pixel = &mut canvas.pixels[(y * width + x) * 4..][..4];
                    for i in 0..3 {
                        pixel[i] = ((sum[i] + alpha.get() / 2) / alpha) as u8;
                    }
                    pixel[3] = (sum[3] / (samples * samples) as u32) as u8;
                }
            }
        }
        canvas
    }
}

/// Rasterize the actual selected car once. No original font or sprite asset is required.
pub struct Icon {
    pub canvas: Canvas,
    pub primary: [u8; 3],
    pub secondary: [u8; 3],
}
impl Icon {
    pub fn new(
        vertices: &[[f32; 3]],
        indices: &[u8],
        colors: &[u8],
        palette: &[[u8; 3]],
        wheels: &[([f32; 3], f32)],
        head: Option<([f32; 3], [u8; 3])>,
    ) -> Self {
        Self::sized(vertices, indices, colors, palette, wheels, head, [40, 37])
    }

    pub fn sized(
        vertices: &[[f32; 3]],
        indices: &[u8],
        colors: &[u8],
        palette: &[[u8; 3]],
        wheels: &[([f32; 3], f32)],
        head: Option<([f32; 3], [u8; 3])>,
        [width, height]: [usize; 2],
    ) -> Self {
        use crate::assets::visual::lit_slot;
        let mut icon = Self::sized_rgb(
            vertices,
            &indices.iter().map(|&i| u32::from(i)).collect::<Vec<_>>(),
            &colors
                .iter()
                .map(|&i| palette[usize::from(lit_slot(i))])
                .collect::<Vec<_>>(),
            wheels,
            head,
            [width, height],
            None,
        );
        // The driver colours themselves: base slots of each ramp.
        icon.primary = palette[usize::from(lit_slot(0))];
        icon.secondary = palette[usize::from(lit_slot(4))];
        icon
    }

    #[expect(clippy::type_complexity, reason = "optional HD texture inputs")]
    pub fn sized_rgb(
        vertices: &[[f32; 3]],
        indices: &[u32],
        colors: &[[u8; 3]],
        wheels: &[([f32; 3], f32)],
        head: Option<([f32; 3], [u8; 3])>,
        [width, height]: [usize; 2],
        texture: Option<(
            &crate::assets::car_hd::texture::Texture,
            &[[f32; 2]],
            &std::collections::BTreeSet<usize>,
        )>,
    ) -> Self {
        let spheres: Vec<_> = wheels
            .iter()
            .copied()
            .filter(|(_, radius)| *radius > 0.)
            .chain(head.map(|(p, _)| (p, 0.3)))
            .collect();
        let points: Vec<_> = vertices
            .iter()
            .copied()
            .map(icon_project)
            .chain(spheres.iter().flat_map(|(p, radius)| {
                let [x, y, _] = icon_project(*p);
                [[x - radius, y - radius, 0.], [x + radius, y + radius, 0.]]
            }))
            .collect();
        let min = std::array::from_fn::<_, 2, _>(|i| {
            points.iter().map(|p| p[i]).fold(f32::INFINITY, f32::min)
        });
        let max = std::array::from_fn::<_, 2, _>(|i| {
            points
                .iter()
                .map(|p| p[i])
                .fold(f32::NEG_INFINITY, f32::max)
        });
        // More samples preserve the silhouette at the HUD's small native size.
        let samples = if width <= 40 { 4 } else { 2 };
        let scale = (((width as f32 - 6.) / (max[0] - min[0]).max(1.))
            .min((height as f32 - 6.) / (max[1] - min[1]).max(1.)))
            * samples as f32;
        let map = |p| {
            let p = icon_project(p);
            [
                width as f32 * samples as f32 * 0.5 + (p[0] - (min[0] + max[0]) * 0.5) * scale,
                height as f32 * samples as f32 * 0.5 + (p[1] - (min[1] + max[1]) * 0.5) * scale,
                p[2] * scale,
            ]
        };
        let mut raster = DepthRaster::new(width * samples, height * samples);
        for &(p, radius) in wheels {
            raster.sphere(map(p), radius * scale, [50, 50, 50]);
        }
        // Interpolate depth per pixel instead of sorting whole triangles. This
        // also lets near wheels and the cockpit correctly occlude one another.
        for (face, indices) in indices.as_chunks::<3>().0.iter().enumerate() {
            let points = std::array::from_fn(|i| map(vertices[indices[i] as usize]));
            if let Some((texture, uv, _)) = texture.filter(|(_, _, faces)| faces.contains(&face)) {
                let tint = colors[face].map(crate::assets::car_hd::texture::linear);
                raster.triangle(points, |weights| {
                    let uv = std::array::from_fn(|c| {
                        (0..3)
                            .map(|i| weights[i] * uv[indices[i] as usize][c])
                            .sum()
                    });
                    let rgb = texture.sample(uv);
                    std::array::from_fn(|c| crate::assets::car_hd::texture::srgb(rgb[c] * tint[c]))
                });
            } else {
                raster.triangle(points, |_| colors[face]);
            }
        }
        if let Some((p, color)) = head {
            raster.sphere(map(p), 0.3 * scale, color);
        }
        let canvas = raster.resolve(samples);
        Self {
            canvas,
            primary: [0; 3],
            secondary: [0; 3],
        }
    }

    pub fn image(self) -> Image {
        Image::new(
            Extent3d {
                width: self.canvas.width as u32,
                height: self.canvas.height as u32,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            self.canvas.pixels,
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::default(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const YELLOW: [u8; 3] = [255, 242, 0];
    const BLACK: [u8; 3] = [0, 24, 32];
    const RED: [u8; 3] = [255, 24, 12];
    #[test]
    fn icon_depth_handles_crossing_faces_and_sphere_occlusion_in_any_draw_order() {
        let body = [[1., 1., 1.], [15., 1., 1.], [1., 15., 1.]];
        let mut first = DepthRaster::new(16, 16);
        first.sphere([6., 6., 0.], 3., YELLOW);
        first.triangle(body, |_| BLACK);
        let mut second = DepthRaster::new(16, 16);
        second.triangle(body, |_| BLACK);
        second.sphere([6., 6., 0.], 3., YELLOW);
        assert_eq!(first.canvas.pixels, second.canvas.pixels);
        let color = |x: usize, y: usize| &first.canvas.pixels[(y * 16 + x) * 4..][..3];
        assert_eq!(color(6, 6), YELLOW); // Sphere's front cap is above the body.
        assert_eq!(color(8, 7), BLACK); // Body masks the sphere's lower rim.
        let mut crossing = DepthRaster::new(16, 16);
        crossing.triangle(body, |_| BLACK);
        crossing.triangle([[1., 1., 0.], [15., 1., 3.], [1., 15., 0.]], |_| RED);
        assert_eq!(&crossing.canvas.pixels[(2 * 16 + 2) * 4..][..3], BLACK);
        assert_eq!(&crossing.canvas.pixels[(2 * 16 + 10) * 4..][..3], RED);
    }
}
