//! Offscreen 3D view of the current authoring snapshot, drawn with the
//! game's terrain, water, scenery materials and lighting. No session state.
use bevy::{
    camera::{RenderTarget, visibility::RenderLayers},
    core_pipeline::{prepass::DepthPrepass, tonemapping::Tonemapping},
    ecs::{resource::IsResource, system::SystemState},
    light::{NotShadowCaster, NotShadowReceiver, ShadowFilteringMethod},
    mesh::VertexAttributeValues,
    prelude::*,
    render::render_resource::{Extent3d, TextureFormat},
};
use bevy_egui::{EguiTextureHandle, EguiUserTextures, egui};
use reverserally_editor_core::track_editor::Document;
use reverserally_engine::assets::visual::Palette;
use reverserally_visual::visual_mesh;
use std::{collections::HashSet, path::PathBuf, thread::JoinHandle};
#[path = "editor_brush.rs"]
mod brush;
#[path = "editor_conditions.rs"]
mod conditions;
#[path = "editor_guidance.rs"]
mod guidance;
#[path = "editor_overlay.rs"]
pub mod overlay;
#[path = "editor_picking.rs"]
mod picking;
use reverserally_editor_core::track_editor::Layer;
use reverserally_visual::track_camera::{TrackCameraFrame as _, height_offset};

/// The editor's track scene, apart from the menu preview and warm-up layers.
const LAYER: usize = 4;

pub enum Action {
    Stroke {
        points: Vec<Option<[f32; 2]>>,
        radius: f32,
        brush: reverserally_editor_core::track_editor::Brush,
    },
    SelectRecord(Layer, Option<usize>),
    ResetNode(usize),
    MoveRecord(Layer, usize, [f32; 2]),
    OffsetRecord(Layer, usize, reverserally_editor_core::track_editor::Record),
    PlaceRecord(Layer, [f32; 2]),
    ToggleSelect(Option<usize>),
    Place([f32; 2], f32),
    Rotate {
        index: usize,
        heading: f32,
    },
    Select(Option<usize>),
    Move {
        index: usize,
        position: [f32; 2],
    },
}

struct Request {
    document: Document,
    path: Option<PathBuf>,
}
impl Request {
    fn matches(&self, other: &Self) -> bool {
        self.path == other.path && self.document.same_preview(&other.document)
    }
}
#[cfg(test)]
fn default_graphics() -> reverserally_core::graphics::Settings {
    reverserally_core::graphics::Settings::from_options(
        reverserally_core::graphics::TerrainFilter::Classic,
        false,
        reverserally_core::graphics::ShadowMode::Full,
        reverserally_core::graphics::Antialiasing::Msaa4,
        2048,
        4,
    )
}
struct Prepared {
    /// The game's track without scenery: ground, walls, water, outside world.
    track: reverserally_core::track::Asset,
    /// The ground's textures; none when only objects changed since `base`.
    surface: Option<reverserally_core::track::PreparedSurface>,
    /// Fixture light cached on the ground, from the objects' current poses.
    scenery_lighting: (Image, bool),
    /// Each placed object's record index and scenery, with game materials.
    objects: Vec<(usize, reverserally_core::scenery::Prepared)>,
    picking: picking::Scene,
    height_scale: f32,
    height_range: reverserally_editor_core::track_editor::HeightRange,
    center: Vec3,
    radius: f32,
    note: String,
}
/// Prepare `request` on a worker. With `base`, the document of the scene now
/// shown, unchanged ground keeps its textures and only objects are rebuilt.
fn prepare(
    request: &Request,
    palette_path: Option<&str>,
    settings: &reverserally_core::graphics::Settings,
    base: Option<&Document>,
) -> anyhow::Result<Prepared> {
    // Match shipped assets, while supporting cargo runs from the source checkout.
    #[cfg(not(test))]
    let checkout = std::env::current_dir()?;
    // This crate's tests run in its own folder.
    #[cfg(test)]
    let checkout = std::path::PathBuf::from(env!("GAME_ROOT"));
    let local = checkout.join("assets/palettes/RR/ReverseRally.pal");
    let executable = std::env::current_exe()?
        .with_file_name("assets")
        .join("palettes/RR/ReverseRally.pal");
    let default_palette = [executable, local].into_iter().find(|p| p.is_file());
    let palette = Palette::load(
        palette_path.or_else(|| default_palette.as_ref().and_then(|p| p.to_str())),
        &request.path.as_deref().into_iter().collect::<Vec<_>>(),
    )?;
    let settings = *settings;
    let snapshot = request.document.preview(&palette)?;
    // The game's own reading of this document, as if saved and opened.
    let mut source = request.document.game_track()?;
    // The surface map is large and only the ground uses it; skip its JSON.
    let land = std::mem::take(&mut source.land);
    let name = request
        .path
        .clone()
        .unwrap_or_else(|| PathBuf::from("Untitled.track"));
    let value = reverserally_engine::assets::visual::track(
        &source,
        &name,
        &palette,
        true,
        reverserally_engine::assets::visual::TrackUse::Preview,
        0,
        None,
    )?;
    let mut track = reverserally_core::track::Asset::from_view(value)?;
    track.landmap = land;
    // The game's scenery preparation, applied to each object so it can move.
    let mut whole = reverserally_core::scenery::Asset::native(
        snapshot.primitives.clone(),
        &palette.colors,
        "native-procedural",
    );
    whole.prepare_quietly(settings);
    let field = whole.lighting_field();
    track.scenery = Some(whole);
    track.validate()?;
    track.prepare_preview_material()?;
    // The outside world also follows objects, so it always rebuilds whole.
    let terrain =
        settings.outside_world || base.is_none_or(|base| !base.same_terrain(&request.document));
    if terrain && settings.outside_world {
        let views = reverserally_core::surroundings::views(&track, None);
        track.surroundings = Some(Box::new(reverserally_core::surroundings::prepare(
            &track, &settings, &views,
        )?));
    }
    let surface = if terrain {
        let cells = track
            .preview_material
            .as_deref()
            .ok_or_else(|| anyhow::anyhow!("Preview terrain was not prepared"))?;
        Some(reverserally_core::track::prepare_surface(
            &track, &settings, cells, None,
        ))
    } else {
        None
    };
    let scenery_lighting = reverserally_core::scenery::ground_lighting::texture(&track);
    let size = snapshot.terrain.world_size;
    let terrain = visual_mesh::terrain_mesh(size, &snapshot.terrain.heights);
    let mut picking = picking::Scene {
        world_size: size,
        water: snapshot.terrain.water_level - 0.001,
        ..default()
    };
    let mut min = Vec3::new(0., 0., -size);
    let mut max = Vec3::new(size, snapshot.terrain.water_level, 0.);
    if let Some(VertexAttributeValues::Float32x3(points)) =
        terrain.attribute(Mesh::ATTRIBUTE_POSITION)
    {
        let indices: Vec<_> = terrain.indices().unwrap().iter().collect();
        picking.terrain = indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|face| {
                [
                    Vec3::from(points[face[0]]),
                    Vec3::from(points[face[1]]),
                    Vec3::from(points[face[2]]),
                ]
            })
            .collect();
        for &point in points {
            min = min.min(Vec3::from(point));
            max = max.max(Vec3::from(point));
        }
    }
    let mut objects = Vec::new();
    // Preserve source-record identity for picking and moving individual objects.
    // Generation still shares one RNG stream across the complete scene.
    for (&index, range) in snapshot
        .object_indices
        .iter()
        .zip(&snapshot.primitive_ranges)
    {
        let chunk = &snapshot.primitives[range.clone()];
        let mut triangles = Vec::new();
        for p in chunk {
            let lit_primitive = p.clone().into();
            for source in visual_mesh::scenery_triangles(&lit_primitive) {
                let reflect = |p: Vec3| Vec3::new(p.x, p.y, -p.z);
                let face = [reflect(source[0]), reflect(source[2]), reflect(source[1])];
                if (face[1] - face[0]).cross(face[2] - face[0]) == Vec3::ZERO {
                    continue;
                }
                for point in face {
                    min = min.min(point);
                    max = max.max(point);
                }
                triangles.push(face);
            }
        }
        if triangles.is_empty() {
            continue;
        }
        let mut object = picking::Object::new(index, triangles);
        object.fit_selection_bounds(
            request.document.record(Layer::Objects, index).values[2],
            &request.document,
        );
        picking.objects.push(object);
        let mut scenery = reverserally_core::scenery::Asset::native(
            chunk.to_vec(),
            &palette.colors,
            "native-procedural",
        );
        scenery.prepare_quietly(settings);
        objects.push((index, reverserally_core::scenery::prepare(&scenery, &field)));
    }
    let mut note = format!(
        "{} scenery objects · {} primitives",
        snapshot.objects.len(),
        snapshot.primitives.len()
    );
    if !snapshot.omitted.is_empty() {
        note.push_str("\nNot rendered (unsupported type/style):");
        for (kind, style, count) in &snapshot.omitted {
            note.push_str(&format!("\nType {kind}, style {style}: {count}"));
        }
    }
    Ok(Prepared {
        track,
        surface,
        scenery_lighting,
        objects,
        picking,
        height_scale: reverserally_engine::terrain_data::height_scale(&snapshot.terrain.heights),
        height_range: request.document.height_range(),
        center: (min + max) * 0.5,
        radius: ((max - min).length() * 0.5).max(1.),
        note,
    })
}

#[derive(Resource)]
pub struct Preview {
    /// Car mode is showing; stop rendering the track scene.
    pub suspended: bool,
    pub enabled: bool,
    pub height_opacity: f32,
    overlay: Option<Handle<overlay::Material>>,
    palette: Option<String>,
    /// The game's graphics settings; the preview draws like a race.
    graphics: reverserally_core::graphics::Settings,
    desired: Option<Request>,
    attempted: Option<Request>,
    built: Option<Request>,
    job: Option<JoinHandle<anyhow::Result<Prepared>>>,
    entities: Vec<Entity>,
    scenery: Vec<(usize, Entity)>,
    picking: picking::Scene,
    move_tool: bool,
    pub limiter_tool: bool,
    pub limiter_dragging: bool,
    pub viewport: egui::Rect,
    pub place_tool: bool,
    pub brush_tool: bool,
    pub brush: reverserally_editor_core::track_editor::Brush,
    pub brush_radius: f32,
    stroke: Option<Vec<Option<[f32; 2]>>>,
    brush_hover: Option<[f32; 2]>,
    pub guidance: Option<Layer>,
    pub append_guidance: bool,
    pub selected_record: Option<(Layer, usize)>,
    guide_drag: Option<(Layer, picking::Move)>,
    guide_offset: Option<usize>,
    pub reset_node_pick: bool,
    overlay_document: Option<Document>,
    show_guidance: bool,
    placing: Option<[f32; 2]>,
    pub placement_heading: f32,
    placement_kind: Option<(u8, u8, reverserally_editor_core::track_editor::Objects)>,
    placement_geometry: Vec<reverserally_engine::scenery_native::Primitive>,
    axis: Option<usize>,
    pub visible_layers: [bool; 5],
    /// GR1 limiter gates follow the toolbar's limiter toggle.
    pub show_limiters: bool,
    rotating: Option<picking::Rotate>,
    selected: Option<usize>,
    pub group: Vec<usize>,
    pub snap: reverserally_editor_core::track_editor::Snap,
    moving: Option<picking::Move>,
    /// Standing water entities, for the water layer toggle.
    waters: Vec<Entity>,
    /// Object roots with their parts, replaced when only objects change.
    object_entities: Vec<Entity>,
    ground: Option<Handle<reverserally_core::ground_material::GroundMaterial>>,
    overlay_entity: Option<Entity>,
    /// The scene's extent, for the sun's shadow cascade.
    bounds: Option<reverserally_core::graphics::scene::Bounds>,
    camera: Option<Entity>,
    sun: Option<Entity>,
    conditions: conditions::Conditions,
    image: Handle<Image>,
    texture: Option<egui::TextureId>,
    size: UVec2,
    ready: bool,
    note: String,
    error: Option<String>,
    center: Vec3,
    radius: f32,
    target: Vec3,
    distance: f32,
    reset_distance: f32,
    fov: f32,
    yaw: f32,
    pitch: f32,
    show_scenery: bool,
    show_water: bool,
    drag: Option<(egui::PointerButton, egui::Pos2)>,
    /// The file of the scene torn down for a test drive; its rebuild keeps
    /// the camera instead of refitting it.
    resumed: Option<Option<PathBuf>>,
}
impl Preview {
    #[cfg(test)]
    pub fn new(palette: Option<String>) -> Self {
        Self::with_graphics(palette, default_graphics())
    }
    pub fn with_graphics(
        palette: Option<String>,
        graphics: reverserally_core::graphics::Settings,
    ) -> Self {
        Self {
            suspended: false,
            enabled: false,
            height_opacity: 0.,
            overlay: None,
            palette,
            graphics,
            desired: None,
            attempted: None,
            built: None,
            job: None,
            entities: vec![],
            scenery: vec![],
            picking: default(),
            move_tool: true,
            limiter_tool: false,
            limiter_dragging: false,
            viewport: egui::Rect::NOTHING,
            place_tool: false,
            brush_tool: false,
            brush: reverserally_editor_core::track_editor::Brush::Surface(0),
            brush_radius: 2.,
            stroke: None,
            brush_hover: None,
            guidance: None,
            append_guidance: false,
            selected_record: None,
            guide_drag: None,
            guide_offset: None,
            reset_node_pick: false,
            overlay_document: None,
            show_guidance: true,
            placing: None,
            placement_heading: 90.,
            placement_kind: None,
            placement_geometry: Vec::new(),
            axis: None,
            visible_layers: [true; 5],
            show_limiters: true,
            rotating: None,
            selected: None,
            group: Vec::new(),
            snap: default(),
            moving: None,
            waters: Vec::new(),
            object_entities: Vec::new(),
            ground: None,
            overlay_entity: None,
            bounds: None,
            camera: None,
            sun: None,
            conditions: default(),
            image: Handle::default(),
            texture: None,
            size: UVec2::splat(512),
            ready: false,
            note: String::new(),
            error: None,
            center: Vec3::ZERO,
            radius: 1.,
            target: Vec3::ZERO,
            distance: 3.,
            reset_distance: 3.,
            fov: std::f32::consts::FRAC_PI_4,
            yaw: 0.,
            pitch: 0.85,
            show_scenery: true,
            show_water: true,
            drag: None,
            resumed: None,
        }
    }
    /// Despawn the scene, camera and sun for a test drive or when the editor
    /// closes. The document request and camera pose stay for the next `setup`.
    pub fn teardown(&mut self, world: &mut World) {
        self.cancel_move();
        let entities: Vec<_> = self
            .entities
            .drain(..)
            .chain(self.object_entities.drain(..))
            .chain(self.camera.take())
            .chain(self.sun.take())
            .collect();
        for entity in entities {
            if let Ok(entity) = world.get_entity_mut(entity) {
                entity.despawn();
            }
        }
        self.scenery.clear();
        self.waters.clear();
        self.ground = None;
        self.overlay = None;
        self.overlay_entity = None;
        if self.texture.take().is_some()
            && let Some(mut textures) = world.get_resource_mut::<EguiUserTextures>()
        {
            textures.remove_image(self.image.id());
        }
        self.image = Handle::default();
        self.resumed = self.built.take().map(|b| b.path).or(self.resumed.take());
        self.attempted = None;
        self.job = None;
        self.ready = false;
    }
    /// The preview camera's perspective, for matching captures.
    pub fn projection(&self) -> Projection {
        Projection::Perspective(PerspectiveProjection {
            fov: self.fov,
            near: 0.01,
            far: 20000.,
            ..default()
        })
    }
    pub fn reset_document(&mut self) {
        self.cancel_move();
        self.desired = None;
        self.attempted = None;
        self.built = None;
        self.ready = false;
        self.overlay_document = None;
        self.selected = None;
        self.selected_record = None;
        self.group.clear();
        self.error = None;
    }
    pub fn conditions_ui(&mut self, ui: &mut egui::Ui) {
        self.conditions.ui(ui, self.enabled);
    }
    pub fn sync(&mut self, document: Option<(&Document, Option<&std::path::Path>)>) {
        if let Some((document, path)) = document {
            if let Some(previous) = &self.overlay_document {
                let delta = height_offset(document.camera().height)
                    - height_offset(previous.camera().height);
                // Preserve navigation and projection; property-only edits need no scene rebuild.
                if delta != 0. {
                    self.target += self.transform().up() * delta;
                }
            }
            if self
                .overlay_document
                .as_ref()
                .is_none_or(|old| old.defaults() != document.defaults())
                || self
                    .desired
                    .as_ref()
                    .is_none_or(|old| old.path.as_deref() != path)
            {
                self.conditions.set_defaults(document.defaults());
            }
            self.overlay_document = Some(document.clone());
            let request = Request {
                document: document.clone(),
                path: path.map(std::path::Path::to_owned),
            };
            if self
                .desired
                .as_ref()
                .is_none_or(|old| !old.matches(&request))
            {
                self.cancel_move();
                // Undo can return to the already-rendered scene without ever
                // starting a worker (e.g. edit and undo while in 2D).
                self.ready = self
                    .built
                    .as_ref()
                    .is_some_and(|built| built.matches(&request));
                self.desired = Some(request);
                self.error = None;
            }
        }
    }
    pub fn fit(&mut self) {
        self.cancel_move();
        self.target = self.center;
        self.yaw = 0.;
        self.pitch = 0.85;
        self.fov = std::f32::consts::FRAC_PI_4;
        let aspect = self.size.x as f32 / self.size.y.max(1) as f32;
        let half_fov = 0.5 * std::f32::consts::FRAC_PI_4;
        let angle = half_fov.min((half_fov.tan() * aspect).atan());
        self.distance = self.radius / angle.sin() * 1.08;
        self.reset_distance = self.distance;
    }
    pub fn reset_camera(&mut self) {
        self.cancel_move();
        let Some(document) = &self.overlay_document else {
            self.fit();
            return;
        };
        // The game's own race camera for this document's format.
        let camera = document.camera();
        let (pose, projection) = camera.frame(self.size.x as f32 / self.size.y.max(1) as f32, 1.);
        let Projection::Perspective(projection) = projection else {
            unreachable!()
        };
        self.fov = projection.fov;
        let backward = *pose.back();
        self.yaw = camera.rotation.to_radians();
        self.pitch = camera.angle.to_radians();
        self.distance = (pose.translation - self.center).dot(backward).max(1.);
        self.reset_distance = self.distance;
        self.target = pose.translation - backward * self.distance;
    }
    pub fn zoom_percent(&self) -> f32 {
        self.reset_distance / self.distance * 100.
    }
    pub fn set_layers(&mut self, layers: [bool; 5]) {
        if self.visible_layers != layers {
            self.cancel_move();
        }
        self.visible_layers = layers;
        self.show_scenery = layers[0];
    }
    pub fn layer_buttons(&mut self, ui: &mut egui::Ui) {
        super::editor_ui::layer_button(ui, &mut self.show_water, "≈", "Water");
    }
    pub fn set_placement(&mut self, kind: u8, style: u8, heading: f32) {
        if self.placing.is_none() {
            self.placement_heading = heading;
        }
        let objects = self
            .overlay_document
            .as_ref()
            .map_or_else(Default::default, |d| d.objects());
        if self.place_tool && self.placement_kind != Some((kind, style, objects)) {
            self.placement_kind = Some((kind, style, objects));
            self.placement_geometry =
                reverserally_editor_core::track_editor::preview::catalogue(objects, kind, style)
                    .unwrap_or_default();
        }
    }
    pub fn tools(&mut self, ui: &mut egui::Ui) {
        ui.add_space(8.);
        ui.heading("Tools");
        ui.add_space(8.);
        if ui
            .selectable_label(self.move_tool, "Select & move")
            .clicked()
        {
            self.cancel_move();
            self.move_tool = true;
            self.limiter_tool = false;
            self.place_tool = false;
            self.guidance = None;
            self.brush_tool = false;
        }
        if ui
            .selectable_label(self.place_tool, "Place object")
            .clicked()
        {
            self.cancel_move();
            self.place_tool = true;
            self.limiter_tool = false;
            self.brush_tool = false;
            self.guidance = None;
            self.move_tool = false;
        }
        self.guidance_tools(ui);
        // GR1 limiters are gates among the guidance layers.
        let gr1 = self.overlay_document.as_ref().is_some_and(|d| d.is_gr1());
        if gr1 && self.limiter_tool {
            self.limiter_tool = false;
            self.move_tool = true;
        }
        if !gr1
            && ui
                .selectable_label(self.limiter_tool, "Pit limiter polygons")
                .clicked()
        {
            self.cancel_move();
            self.limiter_tool = true;
            self.move_tool = false;
            self.place_tool = false;
            self.brush_tool = false;
            self.guidance = None;
        }
        if ui
            .selectable_label(self.brush_tool, "Terrain brushes")
            .clicked()
        {
            self.cancel_move();
            self.brush_tool = true;
            self.limiter_tool = false;
            self.place_tool = false;
            self.move_tool = false;
            self.guidance = None;
        }
        if ui.button("Top view").clicked() {
            self.fit();
            self.pitch = 1.56;
        }
        ui.separator();
        ui.label(self.controls());
        ui.label("WASD: move · Q/E: down/up\nShift: faster · Hold right mouse: look\nMiddle drag: pan · Wheel: zoom\nTab: 2D/3D · R: reset camera");
        ui.separator();
        ui.weak("Move or rotate selected objects. Place: press on terrain, hold and drag to rotate. Release applies one undo step; Escape cancels.");
        ui.weak("RR procedural scenery and lighting. Pit crews and invisible walls use 2D markers. AI lines and gates are schematic overlays.");
        if let Some(error) = &self.error {
            ui.colored_label(egui::Color32::from_rgb(244, 179, 93), error);
            if ui.button("Retry preview").clicked() {
                self.attempted = None;
            }
        }
    }
    pub fn scenery_status(&self) -> Option<&str> {
        self.ready.then_some(self.note.as_str())
    }
    pub fn controls(&self) -> &'static str {
        if self.limiter_tool {
            "Left: select / move limiter vertex\nDraw polygon: click vertices, then Enter"
        } else if self.brush_tool {
            "Left: paint terrain · Escape: cancel\nRelease: apply stroke · Wheel: zoom"
        } else if self.guidance.is_some() {
            "Left: select / move node or append"
        } else if self.place_tool {
            "Hold: place and rotate · Escape: cancel"
        } else if self.move_tool {
            "Drag mesh: move · Ring: rotate\nAxis arrows: constrain movement · Escape: cancel"
        } else {
            "Left: select and edit"
        }
    }
    pub fn set_selection(&mut self, selected: Option<usize>) {
        if selected != self.selected {
            self.cancel_move();
        }
        self.selected = selected;
    }
    pub fn cancel_move(&mut self) {
        self.stroke = None;
        self.brush_hover = None;
        self.guide_drag = None;
        self.guide_offset = None;
        self.placing = None;
        self.moving = None;
        self.axis = None;
        self.rotating = None;
        self.drag = None;
    }
    fn editing_gesture(&self) -> bool {
        self.limiter_dragging
            || self.moving.is_some()
            || self.rotating.is_some()
            || self.guide_drag.is_some()
            || self.stroke.is_some()
            || self.placing.is_some()
    }
    pub fn fly(&mut self, keys: &ButtonInput<KeyCode>, dt: f32) {
        if !self.enabled
            || self.built.is_none()
            || self.editing_gesture()
            || keys.any_pressed([
                KeyCode::ControlLeft,
                KeyCode::ControlRight,
                KeyCode::SuperLeft,
                KeyCode::SuperRight,
                KeyCode::AltLeft,
                KeyCode::AltRight,
            ])
        {
            return;
        }
        let axis = |positive, negative| {
            f32::from(keys.pressed(positive)) - f32::from(keys.pressed(negative))
        };
        let heading = Quat::from_rotation_y(self.yaw);
        let movement = heading * Vec3::NEG_Z * axis(KeyCode::KeyW, KeyCode::KeyS)
            + heading * Vec3::X * axis(KeyCode::KeyD, KeyCode::KeyA)
            + Vec3::Y * axis(KeyCode::KeyE, KeyCode::KeyQ);
        let speed = if keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]) {
            100.
        } else {
            25.
        };
        self.target += movement.normalize_or_zero() * speed * dt.clamp(0., 0.1);
    }
    pub fn canvas(
        &mut self,
        ui: &mut egui::Ui,
        simulation: &crate::editor_ui::simulation::Simulator,
    ) -> Vec<Action> {
        let mut actions = Vec::new();
        let (rect, response) =
            ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag());
        self.viewport = rect;
        let pixels = rect.size() * ui.ctx().pixels_per_point();
        let scale = (2048. / pixels.x.max(pixels.y).max(1.)).min(1.);
        self.size = UVec2::new(
            (pixels.x * scale).round().max(1.) as u32,
            (pixels.y * scale).round().max(1.) as u32,
        );
        if self.built.is_some() {
            if let Some(texture) = self.texture {
                ui.painter().image(
                    texture,
                    rect,
                    egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
                    egui::Color32::WHITE,
                );
            }
            if ui.is_enabled() && self.ready {
                // A complete fast drag can arrive in one frame. Preserve its
                // press origin and release position instead of polling button state.
                actions.extend(self.pointer_events(rect, ui.input(|i| i.events.clone())));
                if response.hovered()
                    && self.moving.is_none()
                    && self.rotating.is_none()
                    && self.guide_drag.is_none()
                    && self.stroke.is_none()
                    && !self.limiter_dragging
                {
                    let scroll = ui.input(|i| i.smooth_scroll_delta.y);
                    self.distance = (self.distance * (-scroll * 0.003).exp())
                        .clamp(self.radius * 0.03, self.radius * 30.);
                }
            } else {
                self.cancel_move();
            }
        } else {
            self.cancel_move();
            let label = if self.desired.is_none() {
                "Open a track to preview"
            } else if self.error.is_some() {
                "Could not prepare 3D preview · see the left panel"
            } else {
                "Preparing current document…"
            };
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                label,
                egui::FontId::proportional(18.),
                egui::Color32::LIGHT_GRAY,
            );
        }
        let transform = self.transform();
        simulation.draw(&ui.painter().with_clip_rect(rect), |p| {
            let point = Vec3::new(p[0], p[1], -p[2]);
            let depth = (point - transform.translation).dot(*transform.forward());
            picking::project(
                transform,
                rect,
                self.size.x as f32 / self.size.y as f32,
                self.fov,
                point,
            )
            .map(|p| (p, depth))
        });
        self.selection_overlay(ui, rect);
        self.guidance_overlay(ui, rect);
        self.brush_overlay(ui, rect);
        self.placement_overlay(ui, rect);
        actions
    }
    fn pointer_events(
        &mut self,
        rect: egui::Rect,
        events: impl IntoIterator<Item = egui::Event>,
    ) -> Vec<Action> {
        let mut actions = Vec::new();
        for event in events {
            match event {
                egui::Event::PointerButton {
                    pos,
                    button,
                    pressed: true,
                    modifiers,
                } if rect.contains(pos)
                    && matches!(
                        button,
                        egui::PointerButton::Primary
                            | egui::PointerButton::Secondary
                            | egui::PointerButton::Middle
                    ) =>
                {
                    if self.drag.is_some() && button == egui::PointerButton::Primary {
                        continue;
                    }
                    if button != egui::PointerButton::Primary && self.editing_gesture() {
                        continue;
                    }
                    if self.limiter_tool && button == egui::PointerButton::Primary {
                        continue; // Shared limiter authoring handles this pointer stream after the image.
                    } else if self.brush_tool && button == egui::PointerButton::Primary {
                        self.stroke = Some(Vec::new());
                        self.brush_sample(rect, pos);
                    } else if self.guidance.is_some() && button == egui::PointerButton::Primary {
                        self.guidance_press(rect, pos, &mut actions);
                    } else if modifiers.shift
                        && self.move_tool
                        && button == egui::PointerButton::Primary
                    {
                        if self.show_scenery {
                            let hit = self
                                .picking
                                .pick(self.ray(rect, pos), self.show_water)
                                .map(|(index, _)| index);
                            actions.push(Action::ToggleSelect(hit));
                        }
                    } else if self.place_tool && button == egui::PointerButton::Primary {
                        self.placing = self
                            .picking
                            .ground(self.ray(rect, pos))
                            .map(|p| [p.x, -p.z]);
                        if let (Some(p), Some(document)) =
                            (&mut self.placing, &self.overlay_document)
                        {
                            *p = self.snap.position(*p, document.size());
                        }
                    } else if self.move_tool && button == egui::PointerButton::Primary {
                        if self.show_scenery {
                            let ray = self.ray(rect, pos);
                            if let Some((index, pivot, heading, _, handle)) =
                                self.rotation_handle(rect)
                                && handle.distance(pos) < 13.
                            {
                                self.rotating = picking::Rotate::new(index, pivot, heading, ray);
                            } else {
                                self.axis = self.axis_handles(rect).and_then(|(_, _, handles)| {
                                    handles
                                        .iter()
                                        .position(|p| p.is_some_and(|p| p.distance(pos) < 14.))
                                });
                                let hit = if self.axis.is_some() {
                                    self.rotation_handle(rect).and_then(
                                        |(index, pivot, _, _, _)| {
                                            ray.plane(pivot.y).map(|hit| (index, hit))
                                        },
                                    )
                                } else {
                                    self.picking.pick(ray, self.show_water)
                                };
                                self.selected = hit.map(|(index, _)| index);
                                actions.push(Action::Select(self.selected));
                                if let Some((index, hit)) = hit
                                    && let Some(built) = &self.built
                                {
                                    let record = built.document.record(Layer::Objects, index);
                                    self.moving = Some(picking::Move::new(
                                        index,
                                        [record.values[0], record.values[1]],
                                        hit,
                                        pos,
                                    ));
                                }
                            }
                        }
                    } else if button != egui::PointerButton::Primary {
                        self.drag = Some((button, pos));
                    }
                }
                egui::Event::PointerMoved(pos) => {
                    if self.brush_tool {
                        self.brush_sample(rect, pos);
                    }
                    self.guidance_move(rect, pos);
                    self.move_to(rect, pos);
                    self.rotate_placement(rect, pos);
                    let ray = self.ray(rect, pos);
                    if let Some(rotating) = &mut self.rotating {
                        rotating.update(ray);
                        rotating.drag.heading = self.snap.heading(rotating.drag.heading);
                    }
                    self.drag_to(pos, rect.height());
                }
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    ..
                } if self.stroke.is_some() => {
                    self.brush_sample(rect, pos);
                    let points = self.stroke.take().unwrap();
                    if points.iter().any(Option::is_some) {
                        actions.push(Action::Stroke {
                            points,
                            radius: self.brush_radius,
                            brush: self.brush,
                        });
                    }
                }
                egui::Event::PointerButton {
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    pos,
                    ..
                } if self.placing.is_some() => {
                    self.rotate_placement(rect, pos);
                    if let Some(position) = self.placing.take() {
                        if let Some(layer) = self.guidance {
                            if rect.contains(pos)
                                && let Some(p) = self.picking.ground(self.ray(rect, pos))
                            {
                                actions.push(Action::PlaceRecord(layer, [p.x, -p.z]));
                            }
                        } else {
                            actions.push(Action::Place(position, self.placement_heading));
                        }
                    }
                }
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    ..
                } if self.guide_drag.is_some() => {
                    self.guidance_move(rect, pos);
                    if let Some((layer, drag)) = self.guide_drag.take()
                        && drag.moved
                    {
                        if let Some(field) = self.guide_offset.take() {
                            let mut record = self
                                .overlay_document
                                .as_ref()
                                .unwrap()
                                .record(layer, drag.index);
                            let origin = record.offset_position(field);
                            record.drag_offset(
                                field,
                                [drag.position[0] - origin[0], drag.position[1] - origin[1]],
                            );
                            actions.push(Action::OffsetRecord(layer, drag.index, record));
                        } else {
                            actions.push(Action::MoveRecord(layer, drag.index, drag.position));
                        }
                    }
                }
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    ..
                } if self.rotating.is_some() => {
                    let ray = self.ray(rect, pos);
                    let mut rotating = self.rotating.take().unwrap();
                    rotating.update(ray);
                    rotating.drag.heading = self.snap.heading(rotating.drag.heading);
                    if rotating.drag.heading != rotating.original {
                        actions.push(Action::Rotate {
                            index: rotating.index,
                            heading: rotating.drag.heading,
                        });
                    }
                }
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    ..
                } if self.moving.is_some() => {
                    self.move_to(rect, pos);
                    if let Some(moving) = self.moving.take()
                        && moving.moved
                        && moving.position != moving.original
                    {
                        actions.push(Action::Move {
                            index: moving.index,
                            position: moving.position,
                        });
                    }
                }
                egui::Event::PointerButton {
                    pos,
                    button,
                    pressed: false,
                    ..
                } if self.drag.is_some_and(|(held, _)| held == button) => {
                    self.drag_to(pos, rect.height());
                    self.drag = None;
                }
                egui::Event::WindowFocused(false) | egui::Event::PointerGone => {
                    self.cancel_move();
                }
                egui::Event::Key {
                    key: egui::Key::Escape,
                    pressed: true,
                    ..
                } => self.cancel_move(),
                _ => {}
            }
        }
        actions
    }
    fn ray(&self, rect: egui::Rect, pos: egui::Pos2) -> picking::Ray {
        picking::Ray::viewport(
            self.transform(),
            rect,
            self.size.x as f32 / self.size.y as f32,
            self.fov,
            pos,
        )
    }
    pub fn limiter_ready(&self) -> bool {
        self.ready && self.built.is_some()
    }
    pub fn limiter_project(&self, rect: egui::Rect, point: [f32; 2]) -> Option<egui::Pos2> {
        let document = self.overlay_document.as_ref()?;
        picking::project(
            self.transform(),
            rect,
            self.size.x as f32 / self.size.y.max(1) as f32,
            self.fov,
            Vec3::new(
                point[0],
                picking::terrain_height(document, point) + 0.2,
                -point[1],
            ),
        )
    }
    pub fn limiter_ground(&self, rect: egui::Rect, pos: egui::Pos2) -> Option<[f32; 2]> {
        self.picking
            .ground(self.ray(rect, pos))
            .map(|p| [p.x, -p.z])
    }
    fn rotate_placement(&mut self, rect: egui::Rect, pos: egui::Pos2) {
        if self.guidance.is_some() {
            return;
        }
        if let Some(position) = self.placing
            && let Some(document) = &self.overlay_document
        {
            let height = picking::terrain_height(document, position);
            let center = Vec3::new(position[0], height, -position[1]);
            if let Some(screen) = picking::project(
                self.transform(),
                rect,
                self.size.x as f32 / self.size.y as f32,
                self.fov,
                center,
            ) && screen.distance(pos) > 8.
                && let Some(hit) = self.ray(rect, pos).plane(height)
            {
                self.placement_heading = self.snap.heading(
                    (hit.x - position[0])
                        .atan2(-hit.z - position[1])
                        .to_degrees()
                        .rem_euclid(360.),
                );
            }
        }
    }
    fn placement_overlay(&self, ui: &egui::Ui, rect: egui::Rect) {
        let Some(position) = self.placing.filter(|_| self.place_tool) else {
            return;
        };
        let Some(document) = &self.overlay_document else {
            return;
        };
        let height = picking::terrain_height(document, position);
        let (sin, cos) = self.placement_heading.to_radians().sin_cos();
        let project = |p: Vec3| {
            picking::project(
                self.transform(),
                rect,
                self.size.x as f32 / self.size.y as f32,
                self.fov,
                p,
            )
        };
        let painter = ui.painter().with_clip_rect(rect);
        for primitive in &self.placement_geometry {
            for face in visual_mesh::triangles(&primitive.points, primitive.shape == "box") {
                let points: Option<Vec<_>> = face
                    .into_iter()
                    .map(|p| {
                        let x = p.x - 100.;
                        let z = p.z - 100.;
                        project(Vec3::new(
                            position[0] + x * cos + z * sin,
                            height + p.y,
                            -(position[1] - x * sin + z * cos),
                        ))
                    })
                    .collect();
                if let Some(points) = points {
                    painter.add(egui::Shape::convex_polygon(
                        points,
                        egui::Color32::from_rgba_unmultiplied(245, 220, 70, 50),
                        egui::Stroke::new(0.7, egui::Color32::YELLOW),
                    ));
                }
            }
        }
        let pivot = Vec3::new(position[0], height + 0.3, -position[1]);
        if let Some(center) = project(pivot) {
            painter.circle_stroke(center, 48., egui::Stroke::new(1., egui::Color32::YELLOW));
            if let Some(tip) = project(pivot + Vec3::new(sin, 0., -cos) * 5.) {
                painter.arrow(
                    center,
                    (tip - center).normalized() * 48.,
                    egui::Stroke::new(2., egui::Color32::YELLOW),
                );
            }
        }
    }
    fn axis_handles(&self, rect: egui::Rect) -> Option<(usize, Vec3, [Option<egui::Pos2>; 2])> {
        let (index, pivot, _, radius, _) = self.rotation_handle(rect)?;
        let handles = [Vec3::X, Vec3::NEG_Z].map(|axis| {
            picking::project(
                self.transform(),
                rect,
                self.size.x as f32 / self.size.y as f32,
                self.fov,
                pivot + axis * radius * 1.5,
            )
        });
        Some((index, pivot, handles))
    }
    fn move_to(&mut self, rect: egui::Rect, pos: egui::Pos2) {
        let ray = self.ray(rect, pos);
        if let Some(moving) = &mut self.moving
            && let Some(built) = &self.built
        {
            moving.update(ray, pos, &built.document);
            if moving.moved {
                moving.position = self.snap.position(moving.position, built.document.size());
                if let Some(axis) = self.axis {
                    moving.position[1 - axis] = moving.original[1 - axis];
                }
                moving.offset = Vec3::new(
                    moving.position[0] - moving.original[0],
                    picking::terrain_height(&built.document, moving.position)
                        - picking::terrain_height(&built.document, moving.original),
                    moving.original[1] - moving.position[1],
                );
            }
        }
    }
    fn object_transform(&self, index: usize) -> Transform {
        let selected = |active| {
            active == index || (self.group.contains(&active) && self.group.contains(&index))
        };
        if let Some(rotating) = self.rotating.as_ref().filter(|r| selected(r.index)) {
            return rotating.transform();
        }
        if let Some(moving) = self.moving.as_ref().filter(|m| selected(m.index)) {
            return Transform::from_translation(moving.offset);
        }
        // Keep the committed pose visible while rebuilding its native grounding.
        // Index identity is only safe while the record list and object type agree.
        if !self.ready
            && let (Some(built), Some(desired)) = (&self.built, &self.desired)
            && built.path == desired.path
            && built.document.count(Layer::Objects) == desired.document.count(Layer::Objects)
            && index < built.document.count(Layer::Objects)
        {
            let old = built.document.record(Layer::Objects, index);
            let new = desired.document.record(Layer::Objects, index);
            if (old.kind, old.style) == (new.kind, new.style) {
                let pivot =
                    |document: &Document, r: &reverserally_editor_core::track_editor::Record| {
                        Vec3::new(
                            r.values[0],
                            picking::terrain_height(document, [r.values[0], r.values[1]]),
                            -r.values[1],
                        )
                    };
                let rotation = Quat::from_rotation_y(-(new.values[2] - old.values[2]).to_radians());
                return Transform {
                    rotation,
                    translation: pivot(&desired.document, &new)
                        - rotation * pivot(&built.document, &old),
                    ..default()
                };
            }
        }
        Transform::default()
    }

    fn selection_overlay(&self, ui: &egui::Ui, rect: egui::Rect) {
        if self.built.is_none() || !self.show_scenery {
            return;
        }
        let Some(object) = self
            .picking
            .objects
            .iter()
            .find(|o| Some(o.index) == self.selected)
        else {
            return;
        };
        let transform = self.object_transform(object.index);
        let project = |p| {
            picking::project(
                self.transform(),
                rect,
                self.size.x as f32 / self.size.y as f32,
                self.fov,
                transform.transform_point(p),
            )
        };
        let corners = object.selection_bounds;
        let painter = ui.painter().with_clip_rect(rect);
        if let Some(built) = &self.built {
            for &index in &self.group {
                if index >= built.document.count(Layer::Objects) {
                    continue;
                }
                let r = built.document.record(Layer::Objects, index);
                let position = [r.values[0], r.values[1]];
                if let Some(p) = project(Vec3::new(
                    position[0],
                    picking::terrain_height(&built.document, position) + 0.2,
                    -position[1],
                )) {
                    painter.circle_stroke(p, 8., egui::Stroke::new(2., egui::Color32::YELLOW));
                }
            }
        }
        for i in 0..8 {
            for bit in [1, 2, 4] {
                if i & bit == 0
                    && let (Some(a), Some(b)) = (project(corners[i]), project(corners[i | bit]))
                {
                    painter.line_segment([a, b], egui::Stroke::new(1.5, egui::Color32::YELLOW));
                }
            }
        }
        if let Some(pos) = project(Vec3::new(
            (object.min.x + object.max.x) * 0.5,
            object.max.y,
            (object.min.z + object.max.z) * 0.5,
        )) {
            painter.text(
                pos,
                egui::Align2::CENTER_BOTTOM,
                format!("Object #{}", object.index + 1),
                egui::FontId::proportional(14.),
                egui::Color32::YELLOW,
            );
        }
        if self.move_tool
            && let Some((_, pivot, heading, radius, handle)) = self.rotation_handle(rect)
        {
            let project = |point| {
                picking::project(
                    self.transform(),
                    rect,
                    self.size.x as f32 / self.size.y as f32,
                    self.fov,
                    point,
                )
            };
            for step in 0..64 {
                let point = |i: usize| {
                    let a = i as f32 / 64. * std::f32::consts::TAU;
                    pivot + Vec3::new(a.sin(), 0., -a.cos()) * radius
                };
                if let (Some(a), Some(b)) = (project(point(step)), project(point(step + 1))) {
                    painter.line_segment(
                        [a, b],
                        egui::Stroke::new(1., egui::Color32::from_rgb(170, 155, 55)),
                    );
                }
            }
            if let Some(center) = project(pivot) {
                if let Some((_, _, handles)) = self.axis_handles(rect) {
                    for (axis, handle) in handles.into_iter().enumerate() {
                        if let Some(handle) = handle {
                            let color = if axis == 0 {
                                egui::Color32::LIGHT_RED
                            } else {
                                egui::Color32::LIGHT_GREEN
                            };
                            painter.arrow(center, handle - center, egui::Stroke::new(2.5, color));
                            painter.text(
                                handle + egui::vec2(8., 8.),
                                egui::Align2::LEFT_TOP,
                                if axis == 0 { "X" } else { "Z" },
                                egui::FontId::proportional(12.),
                                color,
                            );
                        }
                    }
                }
                painter.line_segment(
                    [center, handle],
                    egui::Stroke::new(2., egui::Color32::YELLOW),
                );
            }
            painter.circle_filled(handle, 7., egui::Color32::YELLOW);
            painter.text(
                handle + egui::vec2(10., -10.),
                egui::Align2::LEFT_BOTTOM,
                format!("{heading:.1}°"),
                egui::FontId::proportional(14.),
                egui::Color32::YELLOW,
            );
        }
    }
    fn rotation_handle(&self, rect: egui::Rect) -> Option<(usize, Vec3, f32, f32, egui::Pos2)> {
        let index = self.selected?;
        let object = self.picking.objects.iter().find(|o| o.index == index)?;
        let record = self.built.as_ref()?.document.record(Layer::Objects, index);
        // Put the ring above the mesh, but keep its axis through the authored X/Z.
        let pivot = self.object_transform(index).transform_point(Vec3::new(
            record.values[0],
            object.max.y + 0.2,
            -record.values[1],
        ));
        let pending_heading = self
            .desired
            .as_ref()
            .filter(|_| !self.ready)
            .filter(|d| index < d.document.count(Layer::Objects))
            .map_or(record.values[2], |d| {
                d.document.record(Layer::Objects, index).values[2]
            });
        let heading = self
            .rotating
            .as_ref()
            .map_or(pending_heading, |r| r.drag.heading);
        let radius =
            ((self.transform().translation - pivot).length() * 2. * (self.fov * 0.5).tan()
                / rect.height().max(1.)
                * 65.)
                .max(0.2);
        let a = heading.to_radians();
        let handle = picking::project(
            self.transform(),
            rect,
            self.size.x as f32 / self.size.y as f32,
            self.fov,
            pivot + Vec3::new(a.sin(), 0., -a.cos()) * radius,
        )?;
        Some((index, pivot, heading, radius, handle))
    }
    fn drag_to(&mut self, pos: egui::Pos2, viewport_height: f32) {
        let Some((button, last)) = self.drag else {
            return;
        };
        let delta = pos - last;
        self.drag = Some((button, pos));
        if button == egui::PointerButton::Secondary {
            let eye = self.transform().translation;
            self.yaw = (self.yaw - delta.x * 0.003).rem_euclid(std::f32::consts::TAU);
            self.pitch =
                (self.pitch + delta.y * 0.003).clamp(-89_f32.to_radians(), 89_f32.to_radians());
            // Free look turns at the eye, never around the track or selection.
            self.target += eye - self.transform().translation;
        } else {
            let transform = self.transform();
            let scale = self.distance * 2. * (self.fov * 0.5).tan() / viewport_height.max(1.);
            self.target += (-*transform.right() * delta.x + *transform.up() * delta.y) * scale;
            self.target = self.target.clamp(
                self.center - Vec3::splat(self.radius * 4.),
                self.center + Vec3::splat(self.radius * 4.),
            );
        }
    }
    pub fn transform(&self) -> Transform {
        let direction = Vec3::new(
            self.yaw.sin() * self.pitch.cos(),
            self.pitch.sin(),
            self.yaw.cos() * self.pitch.cos(),
        );
        Transform {
            translation: self.target + direction * self.distance,
            rotation: Quat::from_rotation_y(self.yaw) * Quat::from_rotation_x(-self.pitch),
            ..default()
        }
    }
}

pub fn setup(world: &mut World) {
    let image = world
        .resource_mut::<Assets<Image>>()
        .add(Image::new_target_texture(
            512,
            512,
            TextureFormat::Rgba8UnormSrgb,
            None,
        ));
    let texture = world
        .resource_mut::<EguiUserTextures>()
        .add_image(EguiTextureHandle::Strong(image.clone()));
    let graphics = world.resource::<Preview>().graphics;
    // The race camera's tonemapping, antialiasing, depth prepass and cloud shadows.
    let msaa = if graphics.msaa_samples > 1
        && world
            .get_resource::<bevy::render::renderer::RenderAdapter>()
            .is_some_and(|adapter| graphics.supports_msaa(adapter))
    {
        Msaa::from_samples(graphics.msaa_samples)
    } else {
        Msaa::Off
    };
    let camera = world
        .spawn((
            Camera3d::default(),
            bevy::camera::ShadowLodOrigin,
            Camera {
                order: -1,
                is_active: false,
                clear_color: Color::srgb_u8(22, 27, 33).into(),
                ..default()
            },
            RenderTarget::Image(image.clone().into()),
            RenderLayers::layer(LAYER),
            Projection::Perspective(PerspectiveProjection {
                fov: std::f32::consts::FRAC_PI_4,
                near: 0.01,
                far: 20000.,
                ..default()
            }),
            DepthPrepass,
            Tonemapping::AcesFitted,
            reverserally_core::cloud_shadows::CloudShadows::default(),
            msaa,
            graphics.fxaa(),
            ShadowFilteringMethod::Gaussian,
            AmbientLight::default(),
        ))
        .id();
    if graphics.skybox == reverserally_core::graphics::Skybox::Enhanced {
        world
            .entity_mut(camera)
            .insert(reverserally_core::skybox::OpenSky::default());
    }
    let sun = world
        .spawn((
            DirectionalLight {
                illuminance: 10000.,
                shadow_maps_enabled: graphics.shadow_mode
                    == reverserally_core::graphics::ShadowMode::Full,
                shadow_normal_bias: graphics.shadow_normal_bias,
                shadow_depth_bias: graphics.shadow_depth_bias,
                ..default()
            },
            Transform::from_xyz(30., 60., 20.).looking_at(Vec3::ZERO, Vec3::Y),
            RenderLayers::layer(LAYER),
        ))
        .id();
    world.insert_resource(bevy::light::DirectionalLightShadowMap {
        size: graphics.shadow_map_size,
    });
    let mut preview = world.resource_mut::<Preview>();
    preview.camera = Some(camera);
    preview.sun = Some(sun);
    preview.image = image;
    preview.texture = Some(texture);
}

/// Resize a preview's render target to `size`. Compares the image itself, so a
/// target recreated after a test drive is resized too.
pub fn fit_target(images: &mut Assets<Image>, image: &Handle<Image>, size: UVec2) {
    if images.get(image).is_some_and(|i| i.size() != size)
        && let Some(mut image) = images.get_mut(image)
    {
        image.resize(Extent3d {
            width: size.x,
            height: size.y,
            depth_or_array_layers: 1,
        });
    }
}

pub fn update(world: &mut World) {
    world.resource_scope(|world, mut p: Mut<Preview>| {
        if !p.enabled {
            p.cancel_move();
        }
        if p.job.as_ref().is_some_and(|job| job.is_finished()) {
            let result = p
                .job
                .take()
                .unwrap()
                .join()
                .unwrap_or_else(|_| Err(anyhow::anyhow!("Preview worker failed")));
            // Never publish a result from an older document, even after undo or Open.
            if p.desired
                .as_ref()
                .zip(p.attempted.as_ref())
                .is_some_and(|(a, b)| a.matches(b))
            {
                match result {
                    Ok(scene) => {
                        install(world, &mut p, scene);
                        p.built = p.desired.as_ref().map(|d| Request {
                            document: d.document.clone(),
                            path: d.path.clone(),
                        });
                    }
                    Err(error) => p.error = Some(format!("{error:#}")),
                }
            }
        }
        if p.enabled
            && !p.ready
            && p.job.is_none()
            && p.desired
                .as_ref()
                .is_some_and(|d| p.attempted.as_ref().is_none_or(|a| !a.matches(d)))
        {
            let desired = p.desired.as_ref().unwrap();
            let request = Request {
                document: desired.document.clone(),
                path: desired.path.clone(),
            };
            p.attempted = Some(Request {
                document: request.document.clone(),
                path: request.path.clone(),
            });
            p.error = None;
            let palette = p.palette.clone();
            let graphics = p.graphics;
            // Only a scene that is still installed can keep its ground.
            let base = p
                .built
                .as_ref()
                .filter(|built| p.ground.is_some() && built.path == request.path)
                .map(|built| built.document.clone());
            p.job = Some(std::thread::spawn(move || {
                prepare(&request, palette.as_deref(), &graphics, base.as_ref())
            }));
        }
        let visible = p.enabled && !p.suspended && p.built.is_some();
        if let Some(camera) = p.camera {
            world.get_mut::<Camera>(camera).unwrap().is_active = visible;
            *world.get_mut::<Transform>(camera).unwrap() = p.transform();
            if let Projection::Perspective(projection) =
                &mut *world.get_mut::<Projection>(camera).unwrap()
            {
                projection.fov = p.fov;
            }
        }
        if p.enabled
            && let Some(mut images) = world.get_resource_mut::<Assets<Image>>()
        {
            fit_target(&mut images, &p.image, p.size);
        }
        if visible && let (Some(camera), Some(sun), Some(built)) = (p.camera, p.sun, &p.built) {
            let size = built.document.size();
            let scene: Vec<_> = p
                .entities
                .iter()
                .chain(&p.object_entities)
                .copied()
                .collect();
            p.conditions.apply(world, camera, sun, size, &scene);
            if let Some(bounds) = p.bounds
                && let Some(mut cascades) = world.get_mut::<bevy::light::CascadeShadowConfig>(sun)
            {
                *cascades = bounds.shadows(&p.transform());
            }
        }
        for &(index, entity) in &p.scenery {
            *world.get_mut::<Visibility>(entity).unwrap() = if p.show_scenery {
                Visibility::Visible
            } else {
                Visibility::Hidden
            };
            let transform = p.object_transform(index);
            world
                .get_mut::<Transform>(entity)
                .unwrap()
                .set_if_neq(transform);
        }
        if let Some(handle) = &p.overlay {
            if let Some(mut material) = world
                .resource_mut::<Assets<overlay::Material>>()
                .get_mut(handle)
                && material.extension.ramp.x != p.height_opacity
            {
                material.extension.ramp.x = p.height_opacity;
            }
            if let Some(entity) = p.overlay_entity {
                *world.get_mut::<Visibility>(entity).unwrap() = if p.height_opacity > 0. {
                    Visibility::Visible
                } else {
                    Visibility::Hidden
                };
            }
        }
        for &water in &p.waters {
            if let Some(mut visibility) = world.get_mut::<Visibility>(water) {
                *visibility = if p.show_water {
                    Visibility::Visible
                } else {
                    Visibility::Hidden
                };
            }
        }
    });
}

fn install(world: &mut World, p: &mut Preview, scene: Prepared) {
    // Objects are always replaced; the ground only when its textures changed
    // or the scene was torn down.
    let whole = scene.surface.is_some() || p.ground.is_none();
    let replaced: Vec<_> = if whole {
        p.entities
            .drain(..)
            .chain(p.object_entities.drain(..))
            .collect()
    } else {
        std::mem::take(&mut p.object_entities)
    };
    for entity in replaced {
        if let Ok(entity) = world.get_entity_mut(entity) {
            entity.despawn();
        }
    }
    p.scenery.clear();
    p.picking = scene.picking;
    p.cancel_move();
    world.init_resource::<Assets<reverserally_core::ground_material::GroundMaterial>>();
    world.init_resource::<Assets<overlay::Material>>();
    let graphics = p.graphics;
    let bounds = scene.track.bounds();
    let mut state = SystemState::<(
        Commands,
        ResMut<Assets<Mesh>>,
        ResMut<Assets<StandardMaterial>>,
        ResMut<Assets<Image>>,
        ResMut<Assets<reverserally_core::ground_material::GroundMaterial>>,
        ResMut<Assets<overlay::Material>>,
    )>::new(world);
    let mut roots = Vec::new();
    let mut overlay_entity = None;
    let existing: HashSet<_> = world
        .query_filtered::<Entity, Without<IsResource>>()
        .iter(world)
        .collect();
    {
        let (mut commands, mut meshes, mut materials, mut images, mut grounds, mut overlays) =
            state.get_mut(world).expect("preview render resources");
        let (lightmap, lights) = scene.scenery_lighting;
        if whole {
            let mut surface = scene.surface.unwrap_or_else(|| {
                let cells = scene.track.preview_material.as_deref().unwrap_or_default();
                reverserally_core::track::prepare_surface(&scene.track, &graphics, cells, None)
            });
            surface.scenery_lighting = Some((lightmap, lights));
            // Ground, boundary walls, water and outside world exactly as races
            // spawn them. No cars share this scene, so car fill stays untouched.
            reverserally_core::track::spawn_terrain(
                &mut commands,
                reverserally_core::track::TrackAssets {
                    meshes: &mut meshes,
                    materials: &mut materials,
                    images: &mut images,
                    grounds: &mut grounds,
                },
                &scene.track,
                &graphics,
                reverserally_core::track::GroundSource {
                    prepared: Some(surface),
                    ..Default::default()
                },
                false,
            );
            let terrain = visual_mesh::terrain_mesh(scene.track.world_size, &scene.track.heights);
            let ramp = overlays.add(overlay::height_overlay(Vec4::new(
                p.height_opacity,
                scene.height_scale.recip(),
                scene.height_range.low,
                scene.height_range.inverse_span(),
            )));
            overlay_entity = Some(
                commands
                    .spawn((
                        Mesh3d(meshes.add(terrain)),
                        MeshMaterial3d(ramp.clone()),
                        NotShadowCaster,
                        NotShadowReceiver,
                        Visibility::Hidden,
                    ))
                    .id(),
            );
            p.overlay = Some(ramp);
        } else if let Some(mut ground) = p.ground.as_ref().and_then(|g| grounds.get_mut(g)) {
            // Moved fixtures relight the unchanged ground, as a rebuilt race would.
            ground.extension.scenery_lightmap = images.add(lightmap);
            ground.extension.scenery_light.y = f32::from(lights);
            ground.extension.ground_shadows =
                images.add(reverserally_core::simple_shadows::static_texture(
                    &scene.track,
                    graphics.shadow_mode,
                ));
        }
        let shared = reverserally_core::scenery::Materials::new(&mut materials);
        for (index, scenery) in scene.objects {
            let root = commands
                .spawn((Transform::default(), Visibility::default()))
                .id();
            for entity in reverserally_core::scenery::spawn_prepared(
                &mut commands,
                &mut meshes,
                &mut materials,
                &shared,
                scenery,
            ) {
                commands.entity(entity).insert(ChildOf(root));
            }
            roots.push((index, root));
        }
    }
    state.apply(world);
    let spawned: Vec<_> = world
        .query_filtered::<Entity, Without<IsResource>>()
        .iter(world)
        .filter(|entity| !existing.contains(entity))
        .collect();
    for &entity in &spawned {
        world.entity_mut(entity).insert(RenderLayers::layer(LAYER));
    }
    let mut objects = HashSet::new();
    for &(_, root) in &roots {
        let mut pending = vec![root];
        while let Some(entity) = pending.pop() {
            objects.insert(entity);
            if let Some(children) = world.get::<Children>(entity) {
                pending.extend(children.iter());
            }
        }
    }
    for entity in spawned {
        if objects.contains(&entity) {
            p.object_entities.push(entity);
            continue;
        }
        if let Some(ground) =
            world.get::<MeshMaterial3d<reverserally_core::ground_material::GroundMaterial>>(entity)
        {
            p.ground = Some(ground.0.clone());
        }
        if world
            .get::<MeshMaterial3d<reverserally_core::water_material::WaterMaterial>>(entity)
            .is_some()
        {
            world.entity_mut(entity).insert_if_new(Visibility::Visible);
            p.waters.push(entity);
        }
        p.entities.push(entity);
    }
    if whole {
        p.waters.retain(|water| p.entities.contains(water));
        p.overlay_entity = overlay_entity;
    }
    p.scenery = roots;
    p.bounds = Some(bounds);
    // Preserve navigation across edits; reset newly opened tracks to their authored camera.
    let previous = p
        .built
        .as_ref()
        .map(|b| b.path.clone())
        .or(p.resumed.take());
    let refit = previous
        .zip(p.desired.as_ref())
        .is_none_or(|(a, b)| a != b.path);
    p.center = scene.center;
    p.radius = scene.radius;
    p.note = scene.note;
    if refit {
        p.reset_camera();
    }
    p.ready = true;
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A world with the asset stores the game's track and scenery spawns use.
    fn scene_world() -> World {
        let mut world = World::new();
        world.init_resource::<Assets<Image>>();
        world.init_resource::<Assets<Mesh>>();
        world.init_resource::<Assets<StandardMaterial>>();
        world.init_resource::<Assets<reverserally_core::ground_material::GroundMaterial>>();
        world.init_resource::<Assets<overlay::Material>>();
        world
    }

    #[test]
    fn object_edits_keep_the_ground_and_terrain_edits_rebuild_it() {
        use reverserally_editor_core::track_editor::{NewTrack, Record};
        let mut document = Document::create(&NewTrack::default()).unwrap();
        for (index, kind) in [105, 106, 107, 108, 80].into_iter().enumerate() {
            document
                .put_record(
                    Layer::Objects,
                    index,
                    &Record {
                        kind,
                        style: 1,
                        values: vec![35. + index as f32 * 16., 100., 0.],
                    },
                )
                .unwrap();
        }
        let tree = |x: f32| Record {
            kind: 74,
            style: 0,
            values: vec![x, 60., 0.],
        };
        document.put_record(Layer::Objects, 5, &tree(40.)).unwrap();
        let original = document.encode().unwrap();
        let mut world = scene_world();
        let mut p = Preview::new(None);
        let build = |p: &mut Preview, world: &mut World, document: &Document| {
            let base = p.built.as_ref().map(|b| b.document.clone());
            let request = Request {
                document: document.clone(),
                path: None,
            };
            p.sync(Some((document, None)));
            let palette = std::path::PathBuf::from(env!("GAME_ROOT"))
                .join("assets/palettes/RR/ReverseRally.pal");
            let scene = prepare(
                &request,
                palette.to_str(),
                &default_graphics(),
                base.as_ref(),
            )
            .unwrap();
            assert_eq!(
                scene.objects.iter().map(|o| o.0).collect::<Vec<_>>(),
                [0, 1, 2, 3, 4, 5]
            );
            let kept = scene.surface.is_none();
            install(world, p, scene);
            p.built = Some(request);
            kept
        };
        assert!(!build(&mut p, &mut world, &document));
        // Objects use the game's scenery materials in movable roots.
        assert_eq!(p.scenery.len(), 6);
        for &(_, root) in &p.scenery {
            assert!(!world.get::<Children>(root).unwrap().is_empty());
        }
        // Parked vehicles get the race's stand material with vehicle paint.
        let vehicles = world
            .resource::<Assets<reverserally_core::scenery::stand_lighting::StandMaterial>>()
            .iter()
            .filter(|(_, m)| m.extension.strength.y == 1.)
            .count();
        assert!(vehicles >= 4, "{vehicles} vehicle materials");
        // The ground is the race's material, and every scene entity is on the
        // editor's own render layer.
        assert_eq!(
            world
                .resource::<Assets<reverserally_core::ground_material::GroundMaterial>>()
                .len(),
            1
        );
        for &entity in &p.entities {
            assert_eq!(
                world.get::<RenderLayers>(entity),
                Some(&RenderLayers::layer(LAYER))
            );
        }
        assert!(p.ready);
        assert_eq!(
            p.built.as_ref().unwrap().document.encode().unwrap(),
            original
        );
        let ground = p.ground.clone().unwrap();
        let terrain = p.entities.clone();
        let objects = p.object_entities.clone();
        let lightmap = world
            .resource::<Assets<reverserally_core::ground_material::GroundMaterial>>()
            .get(&ground)
            .unwrap()
            .extension
            .scenery_lightmap
            .clone();
        let mut moved = document.clone();
        moved.put_record(Layer::Objects, 5, &tree(80.)).unwrap();
        assert!(
            build(&mut p, &mut world, &moved),
            "objects alone keep the ground"
        );
        assert_eq!(p.ground.as_ref(), Some(&ground));
        assert_eq!(p.entities, terrain);
        assert!(objects.iter().all(|e| world.get_entity(*e).is_err()));
        assert!(!p.object_entities.is_empty());
        assert_ne!(
            world
                .resource::<Assets<reverserally_core::ground_material::GroundMaterial>>()
                .get(&ground)
                .unwrap()
                .extension
                .scenery_lightmap,
            lightmap,
            "moved objects relight the ground"
        );
        let mut raised = moved.clone();
        raised.flatten(0.5).unwrap();
        assert!(!build(&mut p, &mut world, &raised), "terrain edits rebuild");
        assert_ne!(p.ground.as_ref(), Some(&ground));
        assert!(terrain.iter().all(|e| world.get_entity(*e).is_err()));
        assert_eq!(p.scenery.len(), 6);
    }

    #[test]
    fn new_document_clears_the_cached_identity_of_an_unsaved_track() {
        // Preparing unsaved tracks in 3D is covered by the scene tests above.
        let doc =
            Document::create(&reverserally_editor_core::track_editor::NewTrack::default()).unwrap();
        let request = Request {
            document: doc.clone(),
            path: None,
        };
        let mut preview = Preview::new(None);
        preview.built = Some(request);
        preview.sync(Some((&doc, None)));
        assert!(preview.ready);
        preview.reset_document();
        preview.sync(Some((&doc, None)));
        assert!(!preview.ready);
        assert!(preview.built.is_none());
        assert!(preview.attempted.is_none());
        assert!(preview.desired.as_ref().unwrap().path.is_none());
    }
    #[test]
    fn limiter_3d_projection_picking_and_input_isolation_preserve_document() {
        let document = Document::create(&reverserally_editor_core::track_editor::NewTrack {
            height: 0.,
            ..default()
        })
        .unwrap();
        let mut p = Preview::new(None);
        p.enabled = true;
        p.limiter_tool = true;
        p.ready = true;
        p.overlay_document = Some(document.clone());
        p.built = Some(Request {
            document: document.clone(),
            path: None,
        });
        p.target = Vec3::new(70., 0., -70.);
        p.distance = 150.;
        p.picking.terrain = vec![
            [
                Vec3::ZERO,
                Vec3::new(140., 0., 0.),
                Vec3::new(140., 0., -140.),
            ],
            [
                Vec3::ZERO,
                Vec3::new(140., 0., -140.),
                Vec3::new(0., 0., -140.),
            ],
        ];
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(512., 512.));
        assert!(p.limiter_ready());
        for point in [[60., 60.], [80., 60.], [80., 80.]] {
            let pos = p.limiter_project(rect, point).unwrap();
            let picked = p.limiter_ground(rect, pos).unwrap();
            // Markers sit 0.2 units above terrain; pressing retains this grab offset.
            assert!((picked[0] - point[0]).hypot(picked[1] - point[1]) < 0.5);
        }
        assert!(
            p.pointer_events(
                rect,
                [
                    pointer(rect.center(), true),
                    egui::Event::PointerMoved(rect.center() + egui::vec2(30., 20.)),
                    pointer(rect.center(), false)
                ]
            )
            .is_empty()
        );
        assert!(p.moving.is_none() && p.placing.is_none() && p.guide_drag.is_none());
        p.limiter_dragging = true;
        let before = p.transform();
        p.pointer_events(
            rect,
            [
                egui::Event::PointerButton {
                    pos: rect.center(),
                    button: egui::PointerButton::Secondary,
                    pressed: true,
                    modifiers: default(),
                },
                egui::Event::PointerMoved(rect.center() + egui::vec2(30., 20.)),
            ],
        );
        assert_eq!(p.transform(), before);
        assert!(p.overlay_document.as_ref().unwrap().same_content(&document));
    }

    fn pointer(pos: egui::Pos2, pressed: bool) -> egui::Event {
        egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: default(),
        }
    }

    fn document() -> (Document, PathBuf) {
        let path =
            std::path::PathBuf::from(env!("GAME_ROOT")).join("assets/tracks/RR/Aragon.track");
        (Document::open(&path).unwrap(), path)
    }

    #[test]
    fn obsolete_worker_failure_cannot_replace_the_current_document_status() {
        let (doc, path) = document();
        let mut p = Preview::new(None);
        p.attempted = Some(Request {
            document: doc.clone(),
            path: Some(path.clone()),
        });
        let mut edited = doc;
        edited
            .set_property(0, edited.property(0).wrapping_add(1))
            .unwrap();
        p.sync(Some((&edited, Some(&path))));
        let job = std::thread::spawn(|| Err(anyhow::anyhow!("old document error")));
        while !job.is_finished() {
            std::thread::yield_now();
        }
        p.job = Some(job);
        let mut world = World::new();
        world.insert_resource(p);
        update(&mut world);
        let p = world.resource::<Preview>();
        assert!(p.job.is_none());
        assert!(p.error.is_none());
        assert!(!p.ready);
        assert!(p.desired.as_ref().unwrap().document.same_content(&edited));
    }
}
