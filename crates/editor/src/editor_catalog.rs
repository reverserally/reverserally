//! Cached isometric catalogue thumbnails from the editor's procedural meshes.
use bevy::prelude::Vec3;
use bevy_egui::egui::{self, Color32, Vec2};
use reverserally_editor_core::track_editor::{self, Objects};
use reverserally_engine::{assets::visual::Palette, gr2_objects};
use reverserally_visual::{car_raster::DepthRaster, visual_mesh};
use std::thread::JoinHandle;

struct Tile {
    kind: u8,
    style: u8,
    name: String,
    /// Rasterized on the worker; the UI thread uploads it once as `texture`.
    image: Option<egui::ColorImage>,
    texture: Option<egui::TextureHandle>,
    note: String,
}
const TILE: Vec2 = Vec2::new(145., 105.);
/// Fixed thumbnail light from above, left of the isometric viewer. Sides
/// facing +x and +z then shade differently from each other and from tops.
const LIGHT: Vec3 = Vec3::new(0.5, 1.0, 0.25);
#[derive(Default)]
pub struct Catalog {
    pub open: bool,
    query: String,
    expanded: Option<u8>,
    tiles: Vec<Tile>,
    job: Option<JoinHandle<Vec<Tile>>>,
    objects: Objects,
    job_objects: Objects,
    pixels_per_point: f32,
}
impl Catalog {
    pub fn show(&mut self, ctx: &egui::Context, kind: &mut u8, style: &mut u8, objects: Objects) {
        let pixels_per_point = ctx.pixels_per_point();
        if self.objects != objects || self.pixels_per_point != pixels_per_point {
            self.objects = objects;
            self.pixels_per_point = pixels_per_point;
            self.tiles.clear();
            self.expanded = None;
        }
        if !self.open {
            return;
        }
        if self.tiles.is_empty() && self.job.is_none() {
            self.job_objects = objects;
            self.job = Some(std::thread::spawn(move || build(objects, pixels_per_point)));
        }
        if self.job.as_ref().is_some_and(|j| j.is_finished()) {
            let mut tiles = self.job.take().unwrap().join().unwrap_or_default();
            if self.job_objects == self.objects {
                for tile in &mut tiles {
                    tile.texture = tile.image.take().map(|image| {
                        ctx.load_texture(
                            format!("object-browser-{}-{}", tile.kind, tile.style),
                            image,
                            egui::TextureOptions::LINEAR,
                        )
                    });
                }
                self.tiles = tiles;
            }
        }
        egui::Window::new("Object browser").open(&mut self.open).default_width(650.).show(ctx, |ui| {
            ui.label("Choose an object to see its styles. Hold on the track and drag to set its heading.");
            if self.expanded.is_some() && ui.button("All objects").clicked() { self.expanded = None; }
            ui.text_edit_singleline(&mut self.query);
            if self.tiles.is_empty() { ui.spinner(); }
            let query = self.query.to_lowercase();
            let tiles: Vec<_> = self.tiles.iter().filter(|t| {
                self.expanded.map_or(t.style == 0, |kind| t.kind == kind)
                    && (self.expanded.is_some() || t.name.to_lowercase().contains(&query))
            }).collect();
            egui::ScrollArea::vertical().max_height(490.).show(ui, |ui| {
                for row in tiles.chunks(4) {
                    ui.horizontal(|ui| {
                        for tile in row {
                            ui.vertical(|ui| {
                                ui.set_width(145.);
                                let (rect, response) = ui.allocate_exact_size(TILE, egui::Sense::click());
                                if ui.is_rect_visible(rect) {
                                    let painter = ui.painter().with_clip_rect(rect);
                                    painter.rect_filled(rect, 4., Color32::from_rgb(29, 38, 46));
                                    if let Some(texture) = &tile.texture {
                                        painter.image(texture.id(), rect, egui::Rect::from_min_max(egui::pos2(0., 0.), egui::pos2(1., 1.)), Color32::WHITE);
                                    } else { painter.text(rect.center(), egui::Align2::CENTER_CENTER, &tile.note, egui::FontId::proportional(13.), Color32::LIGHT_GRAY); }
                                    if (*kind, *style) == (tile.kind, tile.style) {
                                        painter.rect_stroke(rect.shrink(1.), 4., egui::Stroke::new(2., Color32::YELLOW), egui::StrokeKind::Inside);
                                    }
                                    if self.expanded.is_none() {
                                        painter.text(rect.right_bottom() - Vec2::splat(7.), egui::Align2::RIGHT_BOTTOM, "+", egui::FontId::proportional(18.), Color32::WHITE);
                                    }
                                }
                                if response.on_hover_text(&tile.name).clicked() { *kind = tile.kind; *style = tile.style; self.expanded = Some(tile.kind); }
                                ui.add(egui::Label::new(if self.expanded.is_some() { tile.name.clone() } else { super::object_name(self.objects, tile.kind) }).truncate());
                            });
                        }
                    });
                }
            });
        });
    }
}
fn build(objects: Objects, pixels_per_point: f32) -> Vec<Tile> {
    let local = std::path::PathBuf::from("assets/palettes/RR/ReverseRally.pal");
    let exe = std::env::current_exe().ok().map(|p| {
        p.with_file_name("assets")
            .join("palettes/RR/ReverseRally.pal")
    });
    let path = exe.filter(|p| p.is_file()).unwrap_or(local);
    let palette = Palette::load(path.to_str(), &[])
        .inspect_err(|error| {
            eprintln!(
                "Object browser draws palette colours grey; {} unusable: {error:#}",
                path.display()
            );
        })
        .ok();
    let mut entries: Vec<_> = super::placeable_kinds(objects)
        .into_iter()
        .filter(|&kind| objects == Objects::Gr1 || gr2_objects::source(kind).is_none())
        .map(|kind| (kind, 0, super::object_name(objects, kind)))
        .collect();
    for spec in gr2_objects::SPECS
        .iter()
        .filter(|_| objects != Objects::Gr1)
    {
        for (style, s) in spec.styles.iter().enumerate() {
            entries.push((
                spec.source,
                style as u8,
                format!("{} · {}", spec.name, s.name),
            ));
        }
    }
    entries
        .into_iter()
        .map(|(kind, style, name)| {
            let geometry = track_editor::preview::catalogue(objects, kind, style);
            let note = match &geometry {
                Err(e) => format!("Unavailable: {e}"),
                _ => "No visible mesh".into(),
            };
            let mut triangles = Vec::new();
            for primitive in geometry.unwrap_or_default() {
                let color = if primitive.color > 255 {
                    [
                        (primitive.color >> 16) as u8,
                        (primitive.color >> 8) as u8,
                        primitive.color as u8,
                    ]
                } else {
                    palette.as_ref().map_or([128; 3], |p| {
                        p.colors[visual_mesh::palette_index(primitive.color as u8)]
                    })
                };
                for face in visual_mesh::triangles(&primitive.points, primitive.shape == "box") {
                    triangles.push((face, color));
                }
            }
            let size = (TILE * pixels_per_point).ceil();
            Tile {
                kind,
                style,
                name,
                image: render(&triangles, [size.x as usize, size.y as usize]),
                texture: None,
                note,
            }
        })
        .collect()
}

/// Isometric view with a per-pixel depth test, so overlapping faces need no
/// draw order and thin, near edge-on leaves cover only the pixels they cross.
fn render(
    triangles: &[([Vec3; 3], [u8; 3])],
    [width, height]: [usize; 2],
) -> Option<egui::ColorImage> {
    const SAMPLES: usize = 3;
    // Screen x, screen y down and depth toward a viewer above +x and +z.
    let (diagonal, rise) = (std::f32::consts::FRAC_1_SQRT_2, 0.75_f32.sqrt());
    let project = |p: Vec3| {
        [
            (p.x - p.z) * diagonal,
            (p.x + p.z) * diagonal * 0.5 - p.y * rise,
            (p.x + p.z) * diagonal * rise + p.y * 0.5,
        ]
    };
    let mut min = [f32::INFINITY; 2];
    let mut max = [f32::NEG_INFINITY; 2];
    for p in triangles.iter().flat_map(|(face, _)| face) {
        let p = project(*p);
        for i in 0..2 {
            min[i] = min[i].min(p[i]);
            max[i] = max[i].max(p[i]);
        }
    }
    if triangles.is_empty() || width == 0 || height == 0 {
        return None;
    }
    let size = [(width * SAMPLES) as f32, (height * SAMPLES) as f32];
    let scale = (0.9 * size[0] / (max[0] - min[0]).max(0.01))
        .min(0.85 * size[1] / (max[1] - min[1]).max(0.01));
    let light = LIGHT.normalize();
    let mut raster = DepthRaster::new(width * SAMPLES, height * SAMPLES);
    for (face, color) in triangles {
        // Leaves are two-sided, so shade by the absolute cosine.
        let normal = (face[1] - face[0])
            .cross(face[2] - face[0])
            .normalize_or_zero();
        let shade = 0.55 + 0.45 * normal.dot(light).abs();
        let color = color.map(|c| (f32::from(c) * shade) as u8);
        let points = face.map(|p| {
            let p = project(p);
            [
                0.5 * size[0] + (p[0] - 0.5 * (min[0] + max[0])) * scale,
                0.5 * size[1] + (p[1] - 0.5 * (min[1] + max[1])) * scale,
                p[2] * scale,
            ]
        });
        raster.triangle(points, |_| color);
    }
    let canvas = raster.resolve(SAMPLES);
    Some(egui::ColorImage::from_rgba_unmultiplied(
        [canvas.width, canvas.height],
        &canvas.pixels,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn visible(tile: &Tile) -> bool {
        tile.image
            .as_ref()
            .is_some_and(|image| image.pixels.iter().any(|p| p.a() > 0))
    }
    #[test]
    fn gr1_catalogue_offers_pit_crews_and_every_placeable_gr1_object() {
        let tiles = build(Objects::Gr1, 1.);
        // Pit crews plus kinds 1..=36 without the unused 33.
        assert_eq!(tiles.len(), 36);
        for tile in tiles {
            assert_eq!(tile.style, 0);
            // Pit crews are people at runtime and invisible walls have no mesh.
            if !matches!(tile.kind, 0 | 31) {
                assert!(visible(&tile), "{}: {}", tile.name, tile.note);
            }
        }
    }
}
