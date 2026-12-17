//! Offscreen 3D car preview built with the game's car meshes, car materials,
//! headlights, palette and time-of-day lighting. Presentation only; no
//! physics or session state.
use super::{CarEditor, Mode, Tool, View, views};
use bevy::{
    camera::{RenderTarget, ScalingMode, visibility::RenderLayers},
    core_pipeline::tonemapping::Tonemapping,
    ecs::system::SystemParam,
    prelude::*,
    render::render_resource::TextureFormat,
};
use bevy_egui::{EguiTextureHandle, EguiUserTextures, egui};
use reverserally_editor_core::car_editor::{Corner, Hd, Layer, Mesh as EditMesh, record};
use reverserally_engine::{
    assets::{car_hd::Model, visual::Palette},
    lighting::{Lighting, StartTime},
    physics::records::Definition,
    settings::{CarShading, WheelOverride},
};
use reverserally_visual::car_visual;
use std::{sync::Arc, thread::JoinHandle};

const FOV: f32 = 0.6;
/// The car preview's own layer, apart from the track preview and menu scenes.
const LAYER: usize = 5;
/// Preview entities other than the camera and sun.
type SceneOnly = (Without<Camera>, Without<DirectionalLight>);
/// A headlight spot of the previewed car.
type Lamp<'a> = (&'a ChildOf, &'a mut Visibility, &'a mut SpotLight);
/// The race camera looks down from (0, 55, 36).
const GAME_ANGLE: Vec3 = Vec3::new(0., 55., 36.);

#[derive(Clone)]
struct Request {
    record: Definition,
    hd: Option<Arc<Model>>,
    colors: [[u8; 3]; 2],
    palette: Arc<Palette>,
    hd_enabled: bool,
    wheels: WheelOverride,
    shading: CarShading,
}
impl PartialEq for Request {
    fn eq(&self, o: &Self) -> bool {
        self.record == o.record
            && match (&self.hd, &o.hd) {
                (Some(a), Some(b)) => {
                    Arc::ptr_eq(a, b)
                        || a.indices == b.indices
                            && a.vertices == b.vertices
                            && a.normals == b.normals
                            && a.paints == b.paints
                            && a.lights == b.lights
                            && a.wheel_style == b.wheel_style
                            && a.wheel_radius == b.wheel_radius
                            && a.wheel_width == b.wheel_width
                            && a.wheel_rim == b.wheel_rim
                            && a.head_style == b.head_style
                }
                (None, None) => true,
                _ => false,
            }
            && self.colors == o.colors
            && Arc::ptr_eq(&self.palette, &o.palette)
            && self.hd_enabled == o.hd_enabled
            && self.wheels == o.wheels
            && self.shading == o.shading
    }
}

#[derive(Resource)]
pub struct CarPreview {
    /// Drawn this frame; the camera only renders while visible.
    pub active: bool,
    pub hd: bool,
    pub wheels: WheelOverride,
    pub shading: CarShading,
    pub real_spheres: bool,
    pub hour: f32,
    pub game_camera: bool,
    pub overlay: bool,
    pub headlights: Option<bool>,
    pub brakes: bool,
    image: Handle<Image>,
    texture: Option<egui::TextureId>,
    camera: Option<Entity>,
    sun: Option<Entity>,
    ground: Option<Entity>,
    car: Option<Entity>,
    desired: Option<Request>,
    built: Option<Request>,
    job: Option<(Request, JoinHandle<anyhow::Result<car_visual::Asset>>)>,
    error: Option<String>,
    size: UVec2,
    yaw: f32,
    pitch: f32,
    distance: f32,
    target: Vec3,
    palette: Option<Arc<Palette>>,
    ground_y: f32,
}
impl Default for CarPreview {
    fn default() -> Self {
        Self {
            active: false,
            hd: false,
            wheels: WheelOverride::Off,
            shading: CarShading::Classic,
            real_spheres: false,
            hour: 12.,
            game_camera: false,
            overlay: true,
            headlights: None,
            brakes: false,
            image: Handle::default(),
            texture: None,
            camera: None,
            sun: None,
            ground: None,
            car: None,
            desired: None,
            built: None,
            job: None,
            error: None,
            size: UVec2::splat(512),
            yaw: 0.7,
            pitch: 0.45,
            distance: 7.,
            target: Vec3::new(0., 0.4, 0.),
            palette: None,
            ground_y: 0.,
        }
    }
}

impl CarPreview {
    fn eye(&self) -> Vec3 {
        if self.game_camera {
            return self.target + GAME_ANGLE.normalize() * self.distance * 4.;
        }
        self.target
            + self.distance
                * Vec3::new(
                    self.pitch.cos() * self.yaw.sin(),
                    self.pitch.sin(),
                    self.pitch.cos() * self.yaw.cos(),
                )
    }
    fn transform(&self) -> Transform {
        Transform::from_translation(self.eye()).looking_at(self.target, Vec3::Y)
    }
    fn view_projection(&self, aspect: f32) -> Mat4 {
        let view = self.transform().to_matrix().inverse();
        let projection = if self.game_camera {
            let h = self.ortho_height() / 2.;
            Mat4::orthographic_rh(-h * aspect, h * aspect, -h, h, 0.05, 400.)
        } else {
            Mat4::perspective_rh(FOV, aspect, 0.05, 400.)
        };
        projection * view
    }
    fn ortho_height(&self) -> f32 {
        self.distance * 0.75
    }
    fn project(&self, rect: egui::Rect, p: Vec3) -> Option<egui::Pos2> {
        let clip = self.view_projection(rect.aspect_ratio()) * p.extend(1.);
        if clip.w <= 0. {
            return None;
        }
        let ndc = clip.truncate() / clip.w;
        Some(egui::pos2(
            rect.center().x + ndc.x * rect.width() / 2.,
            rect.center().y - ndc.y * rect.height() / 2.,
        ))
    }
    /// The direction from display point `p` toward the camera.
    fn to_camera(&self, p: Vec3) -> Vec3 {
        if self.game_camera {
            GAME_ANGLE.normalize()
        } else {
            (self.eye() - p).normalize_or_zero()
        }
    }
    fn ray(&self, rect: egui::Rect, pos: egui::Pos2) -> (Vec3, Vec3) {
        let inverse = self.view_projection(rect.aspect_ratio()).inverse();
        let x = (pos.x - rect.center().x) / (rect.width() / 2.);
        let y = -(pos.y - rect.center().y) / (rect.height() / 2.);
        // glam's projections put the near plane at depth 0 and the far at 1.
        let near = inverse.project_point3(Vec3::new(x, y, 0.));
        let far = inverse.project_point3(Vec3::new(x, y, 1.));
        let near = if near.is_finite() { near } else { self.eye() };
        (near, (far - near).normalize_or_zero())
    }
    /// Despawn the camera, sun, ground and car for a test drive or when the
    /// editor closes. The request and camera pose stay for the next `setup`.
    pub fn teardown(&mut self, world: &mut World) {
        let entities: Vec<_> = [
            self.camera.take(),
            self.sun.take(),
            self.ground.take(),
            self.car.take(),
        ]
        .into_iter()
        .flatten()
        .collect();
        for entity in entities {
            if let Ok(entity) = world.get_entity_mut(entity) {
                entity.despawn();
            }
        }
        if self.texture.take().is_some()
            && let Some(mut textures) = world.get_resource_mut::<EguiUserTextures>()
        {
            textures.remove_image(self.image.id());
        }
        self.image = Handle::default();
        self.built = None;
        self.job = None;
    }
    fn reset(&mut self) {
        let keep = (
            self.hd,
            self.wheels,
            self.shading,
            self.real_spheres,
            self.hour,
            self.game_camera,
            self.overlay,
        );
        let defaults = Self::default();
        self.yaw = defaults.yaw;
        self.pitch = defaults.pitch;
        self.distance = defaults.distance;
        self.target = defaults.target;
        (
            self.hd,
            self.wheels,
            self.shading,
            self.real_spheres,
            self.hour,
            self.game_camera,
            self.overlay,
        ) = keep;
    }
}

pub fn setup(
    mut commands: Commands,
    mut preview: ResMut<CarPreview>,
    mut images: ResMut<Assets<Image>>,
    mut textures: ResMut<EguiUserTextures>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let image = images.add(Image::new_target_texture(
        512,
        512,
        TextureFormat::Rgba8UnormSrgb,
        None,
    ));
    preview.texture = Some(textures.add_image(EguiTextureHandle::Strong(image.clone())));
    preview.camera = Some(
        commands
            .spawn((
                Camera3d::default(),
                Camera {
                    order: -2,
                    is_active: false,
                    clear_color: Color::srgb(0.25, 0.63, 1.).into(),
                    ..default()
                },
                RenderTarget::Image(image.clone().into()),
                Projection::Perspective(PerspectiveProjection {
                    fov: FOV,
                    near: 0.05,
                    far: 400.,
                    ..default()
                }),
                Tonemapping::AcesFitted,
                Msaa::Sample4,
                AmbientLight::default(),
                preview.transform(),
                RenderLayers::layer(LAYER),
            ))
            .id(),
    );
    preview.sun = Some(
        commands
            .spawn((
                DirectionalLight {
                    illuminance: 10000.,
                    shadow_maps_enabled: true,
                    ..default()
                },
                Transform::default(),
                // Tyres and heads cast their shadows through unseen spheres.
                RenderLayers::from_layers(&[LAYER, car_visual::SHADOW_LAYER]),
            ))
            .id(),
    );
    preview.ground = Some(
        commands
            .spawn((
                Mesh3d(meshes.add(Plane3d::default().mesh().size(40., 40.))),
                MeshMaterial3d(materials.add(StandardMaterial {
                    base_color: Color::srgb_u8(96, 98, 104),
                    perceptual_roughness: 0.95,
                    reflectance: 0.05,
                    ..default()
                })),
                Transform::default(),
                Visibility::Hidden,
                RenderLayers::layer(LAYER),
            ))
            .id(),
    );
    preview.image = image;
}

/// The ground the car settles on in a race: the collision box holds it up, not
/// the wheels. While the box has no valid height, fall back to the lowest
/// wheel, else the lowest body vertex.
fn ground_y(record: &Definition) -> f32 {
    if let Some(rest) = record::rest_height(record) {
        return -rest;
    }
    let lowest = (0..4)
        .map(|i| record::wheel(record, i))
        .filter(|w| w.radius > 0.)
        .map(|w| w.position[1] - w.radius)
        .fold(f32::INFINITY, f32::min);
    if lowest.is_finite() {
        return lowest;
    }
    record::body(record)
        .vertices
        .iter()
        .map(|v| v[1])
        .fold(0., f32::min)
}

/// Corner `i` of the collision box: bits 0, 1 and 2 pick +X, +Y and +Z.
fn box_corner(half: [f32; 3], i: usize) -> Vec3 {
    Vec3::from_array(std::array::from_fn(|axis| {
        if i >> axis & 1 == 1 {
            half[axis]
        } else {
            -half[axis]
        }
    }))
}

/// The collision box over the preview, translucent with solid edges like its
/// outline in the 2D views. Drawn on top so the part below the ground stays visible.
fn draw_hitbox(painter: &egui::Painter, preview: &CarPreview, rect: egui::Rect, half: [f32; 3]) {
    const FACES: [[usize; 4]; 6] = [
        [0, 1, 3, 2],
        [4, 6, 7, 5],
        [0, 4, 5, 1],
        [2, 3, 7, 6],
        [0, 2, 6, 4],
        [1, 5, 7, 3],
    ];
    if !half.iter().all(|v| v.is_finite() && *v > 0.) {
        return;
    }
    let corners: Vec<_> = (0..8)
        .map(|i| preview.project(rect, box_corner(half, i)))
        .collect();
    let fill = egui::Color32::from_rgba_unmultiplied(42, 168, 224, 36);
    for face in FACES {
        if let Some(points) = face.iter().map(|&i| corners[i]).collect::<Option<Vec<_>>>() {
            painter.add(egui::Shape::convex_polygon(
                points,
                fill,
                egui::Stroke::NONE,
            ));
        }
    }
    let edge = egui::Stroke::new(1.5, egui::Color32::from_rgb(120, 200, 255));
    for i in 0..8 {
        for bit in [1, 2, 4] {
            if i & bit == 0
                && let (Some(a), Some(b)) = (corners[i], corners[i | bit])
            {
                painter.line_segment([a, b], edge);
            }
        }
    }
}

fn build(request: &Request) -> anyhow::Result<car_visual::Asset> {
    let player = reverserally_engine::session::Driver {
        definition: request.record.raw.to_vec(),
        car_index: 0,
        primary_color: Some(request.colors[0]),
        secondary_color: Some(request.colors[1]),
        hd_model: request.hd.as_deref().cloned(),
        ..Default::default()
    };
    let value =
        reverserally_engine::assets::visual::car(&player, &request.palette, "editor-preview")?;
    let mut asset = car_visual::Asset::from(value);
    asset.set_hd_options(request.hd_enabled, request.wheels, true);
    Ok(asset)
}

/// Asset stores the preview spawns its car and render target into.
#[derive(SystemParam)]
pub struct PreviewAssets<'w> {
    meshes: ResMut<'w, Assets<Mesh>>,
    materials: ResMut<'w, Assets<StandardMaterial>>,
    images: ResMut<'w, Assets<Image>>,
}

/// The previewed car's headlight spots and polygon lamps.
#[derive(SystemParam)]
pub struct PreviewLamps<'w, 's> {
    spots: Query<
        'w,
        's,
        Lamp<'static>,
        (
            With<reverserally_core::headlights::Headlight>,
            Without<Camera>,
        ),
    >,
    polygons: Query<
        'w,
        's,
        (
            &'static car_visual::PolygonLight,
            &'static MeshMaterial3d<reverserally_core::car_lighting::Material>,
            &'static ChildOf,
        ),
    >,
    materials: ResMut<'w, Assets<reverserally_core::car_lighting::Material>>,
}

/// The preview's camera, sun and ground.
#[derive(SystemParam)]
pub struct PreviewScene<'w, 's> {
    cameras: Query<
        'w,
        's,
        (
            &'static mut Camera,
            &'static mut Transform,
            &'static mut Projection,
            &'static mut AmbientLight,
        ),
    >,
    lights: Query<'w, 's, (&'static mut DirectionalLight, &'static mut Transform), Without<Camera>>,
    visibility: Query<
        'w,
        's,
        (&'static mut Visibility, &'static mut Transform),
        (SceneOnly, Without<reverserally_core::headlights::Headlight>),
    >,
}

pub fn update(
    mut commands: Commands,
    mut preview: ResMut<CarPreview>,
    mode: Res<Mode>,
    mut assets: PreviewAssets,
    mut lamps: PreviewLamps,
    mut scene: PreviewScene,
    mut spheres: Query<&mut car_visual::RealSpheres>,
) {
    let p = &mut *preview;
    let visible = *mode == Mode::Car && p.active;
    if let Some((request, job)) = p.job.take_if(|(_, j)| j.is_finished()) {
        match job
            .join()
            .unwrap_or_else(|_| Err(anyhow::anyhow!("Preview worker stopped")))
        {
            Ok(asset) => {
                if let Some(old) = p.car.take() {
                    commands.entity(old).despawn();
                }
                let car = car_visual::spawn(
                    &mut commands,
                    &mut assets.meshes,
                    &mut assets.materials,
                    &mut assets.images,
                    &asset,
                    (request.shading, p.real_spheres),
                );
                // The race's car body, tyre and helmet materials and headlights.
                // Without a track there is no cached fill to sample.
                reverserally_core::car_lighting::attach(&mut commands, car);
                reverserally_core::headlights::spawn(
                    &mut commands,
                    car,
                    asset.headlight_positions(),
                    true,
                );
                commands
                    .entity(car)
                    .insert_recursive::<Children>(RenderLayers::layer(LAYER));
                p.car = Some(car);
                p.ground_y = ground_y(&request.record);
                // Standard tyres sit on the preview's level ground, as in a race.
                let ground = p.ground_y;
                commands
                    .entity(car)
                    .insert(car_visual::TyreGround(Arc::new(move |_| ground)));
                p.error = None;
            }
            Err(e) => p.error = Some(format!("{e:#}")),
        }
        p.built = Some(request);
    }
    if visible
        && p.job.is_none()
        && let Some(desired) = &p.desired
        && p.built.as_ref() != Some(desired)
    {
        let request = desired.clone();
        let worker = request.clone();
        p.job = Some((request, std::thread::spawn(move || build(&worker))));
    }
    if let Some(car) = p.car
        && let Ok(mut spheres) = spheres.get_mut(car)
    {
        spheres.set_if_neq(car_visual::RealSpheres(p.real_spheres));
    }
    if let Some(car) = p.car {
        commands.entity(car).insert(if visible {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
    if let Some(ground) = p.ground
        && let Ok((mut v, mut t)) = scene.visibility.get_mut(ground)
    {
        *v = if visible {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        t.translation.y = p.ground_y - 0.002;
    }
    let sample = Lighting {
        start_time: StartTime::from_minutes(((p.hour.rem_euclid(24.)) * 60.) as u16 % 1440)
            .unwrap_or(StartTime::NOON),
        cycle_minutes: 0,
    }
    .sample(0, 0.);
    let lamp_strength = p.headlights.map_or(sample.headlights, f32::from);
    for (parent, mut visible, mut light) in &mut lamps.spots {
        if Some(parent.parent()) != p.car {
            continue;
        }
        visible.set_if_neq(if lamp_strength > 0. {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        let intensity = reverserally_core::headlights::INTENSITY * lamp_strength;
        if light.intensity != intensity {
            light.intensity = intensity;
        }
    }
    for (light, handle, parent) in &lamps.polygons {
        if Some(parent.parent()) != p.car {
            continue;
        }
        reverserally_core::car_lighting::set_polygon_emission(
            &mut lamps.materials,
            &handle.0,
            light.0,
            lamp_strength,
            p.brakes,
        );
    }
    if let Some(sun) = p.sun
        && let Ok((mut light, mut t)) = scene.lights.get_mut(sun)
    {
        light.color = Color::srgb(sample.color[0], sample.color[1], sample.color[2]);
        light.illuminance = if visible { sample.illuminance } else { 0. };
        *t = Transform::from_translation(Vec3::from_array(sample.direction))
            .looking_at(Vec3::ZERO, Vec3::Y);
    }
    if let Some(camera) = p.camera
        && let Ok((mut c, mut t, mut projection, mut ambient)) = scene.cameras.get_mut(camera)
    {
        c.is_active = visible;
        c.clear_color = Color::srgb(sample.sky[0], sample.sky[1], sample.sky[2]).into();
        ambient.color = Color::srgb(
            sample.ambient_color[0],
            sample.ambient_color[1],
            sample.ambient_color[2],
        );
        ambient.brightness = sample.ambient;
        *t = p.transform();
        *projection = if p.game_camera {
            Projection::Orthographic(OrthographicProjection {
                scaling_mode: ScalingMode::FixedVertical {
                    viewport_height: p.ortho_height(),
                },
                ..OrthographicProjection::default_3d()
            })
        } else {
            Projection::Perspective(PerspectiveProjection {
                fov: FOV,
                near: 0.05,
                far: 400.,
                ..default()
            })
        };
    }
    if visible {
        crate::editor_preview::fit_target(&mut assets.images, &p.image, p.size);
    }
    p.active = false;
}

/// A record point where the preview's car draws it (record X is mirrored).
fn shown(p: [f32; 3]) -> Vec3 {
    Vec3::from_array(car_visual::record_to_display(p))
}

/// Distance along the ray to triangle `[a, b, c]`, either side facing.
fn ray_hit(origin: Vec3, dir: Vec3, [a, b, c]: [Vec3; 3]) -> Option<f32> {
    let (e1, e2) = (b - a, c - a);
    let h = dir.cross(e2);
    let det = e1.dot(h);
    if det.abs() < 1e-9 {
        return None;
    }
    let s = origin - a;
    let u = s.dot(h) / det;
    let q = s.cross(e1);
    let v = dir.dot(q) / det;
    let d = e2.dot(q) / det;
    (u >= 0. && v >= 0. && u + v <= 1. && d > 0.).then_some(d)
}

fn corners(mesh: &EditMesh, t: usize) -> [Vec3; 3] {
    mesh.triangles[t]
        .v
        .map(|v| shown(mesh.vertices[v as usize]))
}

/// Every face under the pointer, nearest first.
fn faces_under(
    preview: &CarPreview,
    rect: egui::Rect,
    pos: egui::Pos2,
    mesh: &EditMesh,
) -> Vec<usize> {
    let (origin, dir) = preview.ray(rect, pos);
    let mut hits: Vec<(f32, usize)> = (0..mesh.triangles.len())
        .filter_map(|t| ray_hit(origin, dir, corners(mesh, t)).map(|d| (d, t)))
        .collect();
    hits.sort_by(|a, b| a.0.total_cmp(&b.0));
    hits.into_iter().map(|h| h.1).collect()
}

/// Whether no face of `mesh` hides vertex `v` from the camera. Faces closer
/// than a millimetre along the way, such as those meeting at the vertex, do
/// not count.
fn visible(preview: &CarPreview, mesh: &EditMesh, v: u32) -> bool {
    let p = shown(mesh.vertices[v as usize]);
    let dir = preview.to_camera(p);
    let far = if preview.game_camera {
        f32::INFINITY
    } else {
        (preview.eye() - p).length()
    };
    !(0..mesh.triangles.len())
        .any(|t| ray_hit(p, dir, corners(mesh, t)).is_some_and(|d| d > 1e-3 && d < far))
}

/// The visible vertex nearest the pointer within reach; the one nearest the
/// camera when several are as close.
fn hit_vertex(
    preview: &CarPreview,
    rect: egui::Rect,
    pos: egui::Pos2,
    mesh: &EditMesh,
) -> Option<u32> {
    let eye = preview.eye();
    let mut best: Option<(f32, f32, u32)> = None;
    for (i, p) in mesh.vertices.iter().enumerate() {
        let Some(at) = preview.project(rect, shown(*p)) else {
            continue;
        };
        let d = at.distance(pos);
        if d > views::HIT_PX || !visible(preview, mesh, i as u32) {
            continue;
        }
        let key = (d.round(), shown(*p).distance(eye));
        if best.is_none_or(|b| key < (b.0, b.1)) {
            best = Some((key.0, key.1, i as u32));
        }
    }
    best.map(|b| b.2)
}

/// The record direction toward the camera from the middle of `points`.
fn toward_camera(preview: &CarPreview, points: &[[f32; 3]]) -> [f32; 3] {
    let n = points.len().max(1) as f32;
    let middle = points.iter().fold(Vec3::ZERO, |m, p| m + shown(*p)) / n;
    // Display space mirrors record X; so does its inverse.
    car_visual::record_to_display(preview.to_camera(middle).to_array())
}

/// A primary click in the 3D view: as in the 2D views, but new Draw corners
/// must be existing vertices since a click here has no depth.
fn click(
    e: &mut CarEditor,
    preview: &CarPreview,
    rect: egui::Rect,
    pos: egui::Pos2,
    mesh: &EditMesh,
    shift: bool,
) {
    let cycle = e.cycle.take();
    // Vertices are pickable only while the overlay shows them.
    let editable = preview.overlay && !e.read_only_hd_layer();
    let vertex = editable
        .then(|| hit_vertex(preview, rect, pos, mesh))
        .flatten();
    match e.tool {
        Tool::Retarget { .. } | Tool::Mirror { .. } => match vertex {
            Some(v) => views::finish_vertex_pick(e, v),
            None => e.notice("Click a vertex"),
        },
        Tool::Draw => match vertex {
            Some(v) => {
                let mut points: Vec<[f32; 3]> = e
                    .draft
                    .iter()
                    .filter_map(|c| mesh.corner_position(c))
                    .collect();
                points.push(mesh.vertices[v as usize]);
                let toward = toward_camera(preview, &points);
                views::add_draft_corner(e, mesh, Corner::Vertex(v), toward);
            }
            None => e.notice(
                "In the 3D view, click existing vertices. Click empty space in a 2D view \
                 to add a new point.",
            ),
        },
        Tool::Split => e.notice("Click an edge in a 2D view to split it"),
        Tool::Paint => {
            if let Some(&t) = faces_under(preview, rect, pos, mesh).first() {
                e.paint_triangles(&[t]);
            }
        }
        Tool::Select => {
            if let Some(v) = vertex {
                return views::click_vertex(e, v, shift);
            }
            let hits = faces_under(preview, rect, pos, mesh);
            e.cycle = cycle;
            match views::face_candidate(e, views::PREVIEW_VIEW, &hits, pos, shift) {
                Some(t) => {
                    e.sel.select_triangle(t, mesh, shift);
                    e.cycle = Some((views::PREVIEW_VIEW, pos));
                }
                None => {
                    e.cycle = None;
                    if !shift {
                        e.sel.clear();
                    }
                }
            }
        }
    }
}

/// Vertex dots, the selection, hover highlights and drawn corners over the
/// 3D view.
fn overlay(
    ui: &egui::Ui,
    e: &mut CarEditor,
    preview: &CarPreview,
    rect: egui::Rect,
    mesh: &EditMesh,
    pointer: Option<egui::Pos2>,
    dragging: bool,
) {
    let painter = ui.painter_at(rect);
    let project = |p: [f32; 3]| preview.project(rect, shown(p));
    let editable = !e.read_only_hd_layer();
    let hovered = pointer
        .filter(|_| editable && !dragging)
        .and_then(|pos| hit_vertex(preview, rect, pos, mesh));
    if pointer.is_some() {
        e.hover = hovered;
    }
    for i in e.sel.triangle_list() {
        let Some(t) = mesh.triangles.get(i) else {
            continue;
        };
        let pts: Option<Vec<egui::Pos2>> =
            t.v.iter()
                .map(|&v| project(mesh.vertices[v as usize]))
                .collect();
        if let Some(pts) = pts {
            let color = if e.sel.active == Some(i) {
                egui::Color32::from_rgb(255, 150, 40)
            } else {
                egui::Color32::from_rgb(250, 220, 80)
            };
            painter.add(egui::Shape::closed_line(pts, egui::Stroke::new(2., color)));
        }
    }
    if e.tool == Tool::Select
        && !dragging
        && hovered.is_none()
        && let Some(pos) = pointer
    {
        let shift = ui.input(|i| i.modifiers.shift);
        let hits = faces_under(preview, rect, pos, mesh);
        if let Some(t) = views::face_candidate(e, views::PREVIEW_VIEW, &hits, pos, shift) {
            let pts = mesh.triangles[t]
                .v
                .iter()
                .map(|&v| project(mesh.vertices[v as usize]))
                .collect();
            views::hover_face(&painter, rect, pts, &hits, t);
        }
    }
    let dots = editable && e.tool != Tool::Paint;
    for (i, p) in mesh.vertices.iter().enumerate() {
        let i = i as u32;
        let selected = e.sel.vertices.contains(&i);
        if !(selected || dots && visible(preview, mesh, i)) {
            continue;
        }
        let Some(at) = project(*p) else { continue };
        if selected {
            painter.circle_filled(at, 3.5, egui::Color32::from_rgb(255, 225, 70));
        } else {
            painter.circle_filled(at, 2.5, egui::Color32::from_rgb(130, 200, 255));
        }
        if hovered == Some(i) {
            painter.circle_stroke(at, 6., egui::Stroke::new(1.5, egui::Color32::WHITE));
        }
    }
    if e.tool == Tool::Draw {
        let accent = egui::Color32::from_rgb(110, 220, 255);
        let mut points: Vec<egui::Pos2> = e
            .draft
            .iter()
            .filter_map(|c| mesh.corner_position(c).and_then(project))
            .collect();
        for p in &points {
            painter.circle(
                *p,
                5.,
                egui::Color32::from_rgb(20, 60, 80),
                egui::Stroke::new(2., accent),
            );
        }
        if !points.is_empty()
            && let Some(pos) = pointer
        {
            points.push(
                hovered
                    .and_then(|v| project(mesh.vertices[v as usize]))
                    .unwrap_or(pos),
            );
        }
        if points.len() >= 2 {
            painter.add(egui::Shape::line(points, egui::Stroke::new(1.5, accent)));
        }
    }
    views::typed_overlay(&painter, mesh, e, project);
}

pub fn canvas(ui: &mut egui::Ui, e: &mut CarEditor, preview: &mut CarPreview, size: egui::Vec2) {
    ui.vertical(|ui| {
        ui.set_width(size.x);
        ui.horizontal_wrapped(|ui| {
            let car = e.current();
            let has_hd = car.is_some_and(|c| c.hd.is_some());
            ui.add_enabled(has_hd, egui::Checkbox::new(&mut preview.hd, "HD"))
                .on_hover_text("Show the HD model, as with HD cars enabled in Visual options");
            egui::ComboBox::from_id_salt("preview_wheels")
                .width(90.)
                .selected_text(match preview.wheels {
                    WheelOverride::Off => "Car wheels",
                    WheelOverride::Sphere => "Sphere wheels",
                    WheelOverride::Cylinder => "Cylinder wheels",
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut preview.wheels, WheelOverride::Off, "Car wheels");
                    ui.selectable_value(
                        &mut preview.wheels,
                        WheelOverride::Sphere,
                        "Sphere wheels",
                    );
                    ui.selectable_value(
                        &mut preview.wheels,
                        WheelOverride::Cylinder,
                        "Cylinder wheels",
                    );
                })
                .response
                .on_hover_text("Visual option: Default wheel style");
            egui::ComboBox::from_id_salt("preview_shading")
                .width(70.)
                .selected_text(match preview.shading {
                    CarShading::Classic => "Classic",
                    CarShading::Simple => "Simple",
                    CarShading::Smooth => "Smooth",
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut preview.shading, CarShading::Classic, "Classic");
                    ui.selectable_value(&mut preview.shading, CarShading::Simple, "Simple");
                    ui.selectable_value(&mut preview.shading, CarShading::Smooth, "Smooth");
                })
                .response
                .on_hover_text("Visual option: Car shading.");
            ui.checkbox(&mut preview.real_spheres, "Real spheres")
                .on_hover_text(
                    "Visual option: Real spheres. Off draws standard tyres and the head \
                 flat, like the original's circles.",
                );
            ui.checkbox(&mut preview.game_camera, "Race angle");
            ui.checkbox(&mut preview.overlay, "Selection")
                .on_hover_text(
                    "Show vertices, the selection and the face under the pointer, and pick \
                     them with a click",
                );
            egui::ComboBox::from_id_salt("preview_headlights")
                .selected_text(match preview.headlights {
                    None => "Headlights: Auto",
                    Some(true) => "Headlights: On",
                    Some(false) => "Headlights: Off",
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut preview.headlights, None, "Auto (time of day)");
                    ui.selectable_value(&mut preview.headlights, Some(true), "On");
                    ui.selectable_value(&mut preview.headlights, Some(false), "Off");
                });
            ui.checkbox(&mut preview.brakes, "Braking");
            let label = format!(
                "{:02}:{:02}",
                preview.hour as u32 % 24,
                (preview.hour.fract() * 60.) as u32
            );
            ui.add(
                egui::Slider::new(&mut preview.hour, 0.0..=24.0)
                    .step_by(0.25)
                    .show_value(false)
                    .text(label),
            )
            .on_hover_text("Time of day, using the game's sun and sky model");
        });
        let size = egui::vec2(size.x, ui.available_height().max(60.));
        let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click_and_drag());
        let pixels = rect.size() * ui.ctx().pixels_per_point();
        let scale = (2048. / pixels.x.max(pixels.y).max(1.)).min(1.);
        preview.size = UVec2::new(
            (pixels.x * scale).round().max(1.) as u32,
            (pixels.y * scale).round().max(1.) as u32,
        );
        preview.active = e.view == View::Edit;
        if preview.palette.as_ref().map(|p| p.sha256.clone())
            != e.palette.as_ref().map(|p| p.sha256.clone())
        {
            preview.palette = e.palette.clone().map(Arc::new);
        }
        let Some(car) = e.current().cloned() else {
            return;
        };
        let Some(palette) = preview.palette.clone() else {
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "No palette: the 3D preview needs ReverseRally.pal",
                egui::FontId::proportional(13.),
                egui::Color32::GRAY,
            );
            return;
        };
        // An authored HD body being edited is shown even without the HD toggle.
        let hd_enabled = preview.hd || e.layer == Layer::Hd;
        preview.desired = Some(Request {
            record: car.record.clone(),
            hd: if hd_enabled { car.hd_model() } else { None },
            colors: e.colors,
            palette,
            hd_enabled,
            wheels: preview.wheels,
            shading: preview.shading,
        });
        if let Some(texture) = preview.texture {
            ui.painter().image(
                texture,
                rect,
                egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
                egui::Color32::WHITE,
            );
        }
        if let Some(error) = &preview.error {
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                error,
                egui::FontId::proportional(12.),
                egui::Color32::from_rgb(240, 120, 100),
            );
        }
        if response.dragged_by(egui::PointerButton::Primary) && !preview.game_camera {
            let d = response.drag_delta();
            preview.yaw -= d.x * 0.01;
            preview.pitch = (preview.pitch + d.y * 0.01).clamp(-0.2, 1.5);
        }
        if response.dragged_by(egui::PointerButton::Secondary)
            || response.dragged_by(egui::PointerButton::Middle)
        {
            let d = response.drag_delta() * preview.distance / rect.height().max(1.);
            let t = preview.transform();
            preview.target += t.left() * d.x + t.up() * d.y;
        }
        if response.hovered() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            preview.distance = (preview.distance * (-scroll * 0.003).exp()).clamp(1., 60.);
        }
        if response.double_clicked() {
            preview.reset();
        }
        if e.show_hitbox {
            draw_hitbox(
                &ui.painter_at(rect),
                preview,
                rect,
                record::hitbox(&car.record),
            );
        }
        let mesh = car.mesh(e.layer);
        if response.clicked_by(egui::PointerButton::Primary)
            && let (Some(pos), Some(mesh)) = (response.interact_pointer_pos(), mesh.as_ref())
        {
            let shift = ui.input(|i| i.modifiers.shift || i.modifiers.command);
            click(e, preview, rect, pos, mesh, shift);
        }
        // Clicks may have changed the mesh; draw the current one.
        let mesh = e.mesh();
        if preview.overlay
            && let Some(mesh) = mesh.as_ref()
        {
            let pointer = response.hover_pos().filter(|_| response.hovered());
            overlay(ui, e, preview, rect, mesh, pointer, response.dragged());
        }
        let note = match (&car.hd, preview.hd || e.layer == Layer::Hd) {
            (Some(Hd::Imported(_)), true) => "Imported HD GLB",
            (Some(Hd::Authored(_)), true) => "HD body",
            _ => "SD body",
        };
        ui.painter().text(
            rect.left_top() + egui::vec2(8., 6.),
            egui::Align2::LEFT_TOP,
            format!("3D · {note} · game materials"),
            egui::FontId::proportional(12.),
            egui::Color32::from_gray(230),
        );
        if response.hovered() {
            views::caption(
                ui.painter(),
                rect.left_bottom() + egui::vec2(8., -6.),
                egui::Align2::LEFT_BOTTOM,
                "Click vertices or faces · drag to orbit · right-drag to pan",
            );
        }
    });
}

#[cfg(test)]
mod pick_tests {
    use super::*;
    use reverserally_editor_core::car_editor::Triangle;

    const RECT: egui::Rect = egui::Rect {
        min: egui::pos2(0., 0.),
        max: egui::pos2(400., 400.),
    };

    /// A front quad at Z = 0.5 hiding a small triangle at Z = -0.5 from a
    /// camera ahead of the car.
    fn mesh() -> EditMesh {
        let face = |v| Triangle {
            v,
            color: 1.into(),
            light: Default::default(),
        };
        EditMesh {
            vertices: vec![
                [-1., -0.6, 0.5],
                [1., -0.6, 0.5],
                [1., 1.6, 0.5],
                [-1., 1.6, 0.5],
                [-0.2, 0.3, -0.5],
                [0.2, 0.3, -0.5],
                [0., 0.6, -0.5],
            ],
            triangles: vec![face([0, 1, 2]), face([0, 2, 3]), face([4, 5, 6])],
        }
    }
    /// Looking at the nose from 7 m ahead.
    fn ahead() -> CarPreview {
        CarPreview {
            yaw: 0.,
            pitch: 0.,
            distance: 7.,
            target: Vec3::new(0., 0.4, 0.),
            overlay: true,
            ..default()
        }
    }
    fn at(preview: &CarPreview, p: [f32; 3]) -> egui::Pos2 {
        preview.project(RECT, shown(p)).unwrap()
    }

    #[test]
    fn only_vertices_nothing_hides_are_picked_and_faces_list_nearest_first() {
        let (preview, m) = (ahead(), mesh());
        for v in 0..4 {
            assert!(visible(&preview, &m, v), "front corner {v}");
            let pos = at(&preview, m.vertices[v as usize]);
            assert_eq!(hit_vertex(&preview, RECT, pos, &m), Some(v));
        }
        for v in 4..7 {
            assert!(!visible(&preview, &m, v), "hidden corner {v}");
            let pos = at(&preview, m.vertices[v as usize]);
            assert_eq!(hit_vertex(&preview, RECT, pos, &m), None);
        }
        let middle = at(&preview, [0., 0.4, 0.]);
        let hits = faces_under(&preview, RECT, middle, &m);
        assert_eq!(hits.len(), 2);
        assert!(hits[0] < 2 && hits[1] == 2, "front quad first: {hits:?}");
        // From behind, the small triangle is in front and its corners show.
        let behind = CarPreview {
            yaw: std::f32::consts::PI,
            ..ahead()
        };
        assert!((4..7).all(|v| visible(&behind, &m, v)));
        assert_eq!(faces_under(&behind, RECT, middle, &m)[0], 2);
    }
}
