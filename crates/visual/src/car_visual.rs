//! Presentation-only car meshes shared by the game and the editor.
//! These values never enter the simulation.
use crate::assets::car_hd::{
    HeadStyle, Light, Model as HdModel, Paint, Part, RimStyle, WheelRim, WheelStyle,
};
use crate::settings::{CarShading, WheelOverride};
use bevy::prelude::*;

#[cfg(test)]
#[path = "car_visual_tests.rs"]
mod tests;

mod wheel_motion;
pub use wheel_motion::WheelMotion;

/// A custom wheel, driven only by observations.
#[derive(Component)]
pub struct SpinningWheel(pub usize);

// GeneRally 1.2d's race and preview renderers load float32 0x3e99999a
// (0.30 radius) for every visible head. Car files supply the
// head's position/visibility and each wheel's own radius, but no head radius.
pub const HEAD_RADIUS: f32 = 0.30;
/// The original draws the head flat in the second colour's base slot and
/// standard tyres flat in palette entry 0xa9 (both switch to water tints below
/// the water line, which this renderer leaves to its water surface).
pub const HEAD_SLOT: usize = 5;
pub const TYRE_ENTRY: usize = 0xa9;
/// Keep standard wheels distinct from GR2's dark asphalt without tinting
/// other parts that share the tyre palette entry.
const GR2_TYRE: [u8; 3] = [21, 24, 28];

use crate::assets::visual::lit_slot;

pub use crate::assets::visual::Wheel;

#[derive(Clone)]
pub struct Asset {
    pub name: String,
    pub vertices: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub indices: Vec<u8>,
    pub colors: Vec<u8>,
    pub palette: Vec<[u8; 3]>,
    pub wheels: Vec<Wheel>,
    pub head_position: [f32; 3],
    pub show_head: bool,
    pub hd_model: Option<HdModel>,
    /// The car's saved look, launched and recorded with it.
    pub car_style: crate::settings::CarStyle,
    pub wheel_override: WheelOverride,
    /// The driver's helmet paint; see [Asset::helmet].
    pub helmet_color: Option<[u8; 3]>,
    /// The car record's shadow polygons, mirrored like the body. HD models
    /// draw the SD record's shadow.
    pub shadow: crate::assets::visual::Shadow,
}

/// A render asset from a car presentation whose HD model, if any, is resolved.
/// Its geometry is in display space; see [record_to_display].
impl From<crate::assets::visual::Car> for Asset {
    fn from(car: crate::assets::visual::Car) -> Self {
        let mut asset = Self {
            name: car.name,
            vertices: car.vertices,
            normals: car.normals,
            indices: car.indices,
            colors: car.colors,
            palette: car.palette,
            wheels: car.wheels,
            head_position: car.head_position,
            show_head: car.show_head,
            hd_model: car.hd_model,
            car_style: car.car_style.unwrap_or_default(),
            wheel_override: WheelOverride::default(),
            helmet_color: car.helmet_color,
            shadow: car.shadow,
        };
        asset.record_to_display();
        asset
    }
}

impl Asset {
    /// Preview the mesh and paint saved with a database record.
    pub fn record_mesh_preview(
        record: &crate::track_records::Record,
        palette: crate::assets::visual::Palette,
    ) -> anyhow::Result<Image> {
        use crate::assets::visual::{Mesh, paint_slots};
        use anyhow::Context;
        let colors = record.colors.unwrap_or([
            crate::profiles::default_primary(),
            crate::profiles::default_secondary(),
        ]);
        let mesh = Mesh::decode(
            record
                .car_mesh
                .as_deref()
                .context("Record has no car model")?,
        )?;
        palette.validate()?;
        let mut painted = palette.colors;
        painted[..8].copy_from_slice(&paint_slots(colors[0], colors[1]));
        let mut asset = Self::from_mesh("Record car", &mesh, painted);
        // Records without paint keep the default livery and helmet.
        asset.helmet_color = record.colors.and(record.helmet_color);
        asset.validate_ghost()?;
        Ok(asset.preview_image())
    }

    /// A car from the SD mesh lap history kept of it, in this palette with
    /// the car's paint already in slots 0-7.
    pub fn from_mesh(
        name: &str,
        mesh: &crate::assets::visual::Mesh,
        palette: Vec<[u8; 3]>,
    ) -> Self {
        let mut asset = Self {
            name: name.into(),
            vertices: mesh.vertices.clone(),
            normals: mesh.normals.clone(),
            indices: mesh.indices.clone(),
            colors: mesh.colors.clone(),
            palette,
            wheels: mesh.wheels.clone(),
            head_position: mesh.head_position,
            show_head: mesh.show_head,
            hd_model: None,
            car_style: Default::default(),
            wheel_override: WheelOverride::default(),
            helmet_color: None,
            shadow: Default::default(),
        };
        asset.record_to_display();
        asset
    }
}

/// A car-local record point in display space. GeneRally's car records are
/// left-handed (+X is the car's right, +Y up, +Z forward), and the original
/// draws them that way; the presentation pose is a proper rotation in a
/// right-handed world, so car-local geometry negates X to keep each car's
/// right side on its right.
pub fn record_to_display([x, y, z]: [f32; 3]) -> [f32; 3] {
    [-x, y, z]
}

impl Asset {
    /// Mirror record geometry into display space. Triangle corners swap so
    /// each face keeps its outward side; per-triangle data keeps its order.
    fn record_to_display(&mut self) {
        let mirror = |points: &mut Vec<[f32; 3]>| {
            for p in points {
                *p = record_to_display(*p);
            }
        };
        mirror(&mut self.vertices);
        mirror(&mut self.normals);
        for triangle in self.indices.as_chunks_mut::<3>().0 {
            triangle.swap(1, 2);
        }
        mirror(&mut self.shadow.vertices);
        for triangle in self.shadow.indices.as_chunks_mut::<3>().0 {
            triangle.swap(1, 2);
        }
        for wheel in &mut self.wheels {
            wheel.position = record_to_display(wheel.position);
        }
        self.head_position = record_to_display(self.head_position);
        if let Some(hd) = &mut self.hd_model {
            mirror(&mut hd.vertices);
            mirror(&mut hd.normals);
            for triangle in hd.indices.as_chunks_mut::<3>().0 {
                triangle.swap(1, 2);
            }
        }
    }
}

#[derive(Resource)]
pub struct Visual(pub Vec<Asset>);
#[derive(Component)]
pub struct GhostMaterials<M: bevy::pbr::Material = StandardMaterial>(pub Vec<Handle<M>>);

/// Only the alternate normal buffer is retained; both modes share one GPU mesh.
#[derive(Component)]
pub struct BodyShading {
    pub current: CarShading,
    pub alternate: Vec<[f32; 3]>,
}

#[derive(Component)]
pub struct PolygonLight(pub Light);

/// On a car root: whether its materials draw the original palette shading.
/// SD and HD cars can, with their standard tyres, head and rims; a car showing
/// textured faces stays on Simple.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct PaintMode {
    /// Whether Classic can draw this car.
    pub palette: bool,
    pub original: bool,
}
impl PaintMode {
    pub fn new(asset: &Asset, shading: CarShading) -> Self {
        let palette = asset
            .hd_model
            .as_ref()
            .is_none_or(|m| m.textured.is_empty());
        Self {
            palette,
            original: palette && shading == CarShading::Classic,
        }
    }
}

#[derive(Component)]
pub struct TexturedBody;

/// On a car root: whether its standard sphere tyres and SD head are drawn as
/// spheres, or flat like the original's circles facing the camera.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct RealSpheres(pub bool);

/// On a car root: the ground height under a world position. Standard tyres
/// sit on it, as in the original; without it they keep their centres.
#[derive(Component, Clone)]
pub struct TyreGround(pub std::sync::Arc<dyn Fn(Vec3) -> f32 + Send + Sync>);

/// A standard sphere or cylinder tyre of this radius, drawn at least its
/// radius above its car's [TyreGround] whatever its shape.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct Tyre(pub f32);

/// The rim disc of standard cylinder wheel `.0`, a sibling of its tyre with
/// the same [Tyre] placement. Its vertex colour is the HD rim's palette paint.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct StandardRim(pub usize);

/// What a standard cylinder wheel shows beyond its drawn centre and radius.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CylinderLook {
    /// Full width along the axle, centred on the wheel point.
    pub width: f32,
    pub rim: Option<WheelRim>,
    /// The outer face: +1 is display +X, -1 is -X, 0 (a wheel on the car's
    /// centre line) both faces.
    pub outward: f32,
}

impl CylinderLook {
    /// Today's plain cylinder: as wide as its radius, without a rim.
    pub fn plain(radius: f32) -> Self {
        Self {
            width: radius,
            rim: None,
            outward: 0.,
        }
    }
}

/// A render layer no camera draws. A light that should show round parts'
/// shadows adds it to its own layers.
pub const SHADOW_LAYER: usize = 31;

/// A sphere on [SHADOW_LAYER] that casts a solid round part's shadow in both
/// shapes, where the sphere is or would be, while the part itself casts none.
#[derive(Component)]
pub struct ShadowSphere;

/// A standard sphere tyre or SD head with both of its shapes. Cylinder tyres
/// and HD parts are not round parts.
#[derive(Component, Clone, Debug)]
pub struct RoundPart {
    pub sphere: Handle<Mesh>,
    /// Its [flat_sphere_mesh], turned to the camera.
    pub flat: Handle<Mesh>,
    /// Its [ShadowSphere]; ghosts cast no shadows.
    pub shadow: Option<Entity>,
}

impl RoundPart {
    /// `color` adds the original's flat palette colour for its shading.
    pub fn tyre(meshes: &mut Assets<Mesh>, radius: f32, color: Option<[u8; 3]>) -> Self {
        Self::new(meshes, radius, color)
    }

    /// `color` adds the original's flat palette colour for its shading.
    pub fn head(meshes: &mut Assets<Mesh>, color: Option<[u8; 3]>) -> Self {
        Self::new(meshes, HEAD_RADIUS, color)
    }

    fn new(meshes: &mut Assets<Mesh>, radius: f32, color: Option<[u8; 3]>) -> Self {
        let shapes = [
            Sphere::new(radius).mesh().uv(10, 6),
            flat_sphere_mesh(radius),
        ];
        let [sphere, flat] = shapes.map(|mesh| {
            meshes.add(match color {
                Some(color) => with_flat_gr1(mesh, color),
                None => mesh,
            })
        });
        Self {
            sphere,
            flat,
            shadow: None,
        }
    }

    pub fn shape(&self, real: bool) -> Handle<Mesh> {
        if real { &self.sphere } else { &self.flat }.clone()
    }

    /// Spawn a solid car's part, with `extra` such as its [Tyre], and its
    /// [ShadowSphere] beside it.
    pub fn spawn<M: bevy::pbr::Material>(
        mut self,
        car: &mut bevy::ecs::hierarchy::ChildSpawnerCommands,
        material: Handle<M>,
        at: Vec3,
        real: bool,
        extra: impl Bundle,
    ) {
        use bevy::light::NotShadowCaster;
        let transform = Transform::from_translation(at);
        self.shadow = Some(
            car.spawn((
                Mesh3d(self.sphere.clone()),
                MeshMaterial3d(material.clone()),
                transform,
                ShadowSphere,
                bevy::camera::visibility::RenderLayers::layer(SHADOW_LAYER),
            ))
            .id(),
        );
        let mut part = car.spawn((
            Mesh3d(self.shape(real)),
            self,
            MeshMaterial3d(material),
            transform,
            NotShadowCaster,
            extra,
        ));
        if !real {
            part.insert(bevy::light::NotShadowReceiver);
        }
    }
}

/// Draws round parts as spheres or flat discs, turning discs to the camera
/// that renders them, and keeps standard tyres on the ground, every frame.
pub struct StandardPartsPlugin;

impl Plugin for StandardPartsPlugin {
    fn build(&self, app: &mut App) {
        use bevy::camera::visibility::VisibilitySystems;
        use bevy::transform::TransformSystems;
        app.add_systems(
            PostUpdate,
            (
                switch_round_parts.before(TransformSystems::Propagate),
                (place_standard_parts, keep_shadow_spheres_unseen)
                    .after(TransformSystems::Propagate)
                    .before(VisibilitySystems::CheckVisibility),
            ),
        );
    }
}

/// Swap each changed car's round parts to the shape its [RealSpheres] asks for.
/// A solid car's disc receives no shadows, as its own shadow sphere would
/// darken it; ghosts never receive them.
pub fn switch_round_parts(
    mut commands: Commands,
    cars: Query<(&RealSpheres, &Children), Changed<RealSpheres>>,
    mut parts: Query<(&RoundPart, &mut Mesh3d)>,
) {
    for (real, children) in &cars {
        for &child in children {
            let Ok((part, mut mesh)) = parts.get_mut(child) else {
                continue;
            };
            let shape = part.shape(real.0);
            if mesh.0 == shape {
                continue;
            }
            mesh.0 = shape;
            if part.shadow.is_none() {
                continue;
            }
            if real.0 {
                commands
                    .entity(child)
                    .remove::<bevy::light::NotShadowReceiver>();
            } else {
                commands
                    .entity(child)
                    .insert(bevy::light::NotShadowReceiver);
            }
        }
    }
}

/// Spawned or inserted render layers never let a camera see a shadow sphere.
pub fn keep_shadow_spheres_unseen(
    mut spheres: Query<
        &mut bevy::camera::visibility::RenderLayers,
        (
            With<ShadowSphere>,
            Changed<bevy::camera::visibility::RenderLayers>,
        ),
    >,
) {
    for mut layers in &mut spheres {
        layers.set_if_neq(bevy::camera::visibility::RenderLayers::layer(SHADOW_LAYER));
    }
}

/// Places standard tyres and SD heads from their car's pose every frame, after
/// transform propagation and before visibility; it changes only world poses.
/// As in GeneRally, a tyre's centre first rises to at least its radius above
/// the ground under it, whatever its shape,
/// and a round part's shadow sphere follows it. GeneRally then draws sphere
/// tyres and the head as filled circles. Flat shapes face the
/// highest-order active camera that sees them from their centre: they shade
/// as circles while the body and ground hide them where they hide the sphere,
/// so a tyre never shows through its car.
#[expect(clippy::type_complexity, reason = "inline Bevy query filters")]
pub fn place_standard_parts(
    cameras: Query<
        (
            &Camera,
            &GlobalTransform,
            Option<&bevy::camera::visibility::RenderLayers>,
        ),
        (
            With<Camera3d>,
            Without<RoundPart>,
            Without<Tyre>,
            Without<ShadowSphere>,
        ),
    >,
    mut parts: Query<
        (
            Option<&RoundPart>,
            Option<&Tyre>,
            &Mesh3d,
            &ChildOf,
            &Transform,
            &mut GlobalTransform,
            Option<&bevy::camera::visibility::RenderLayers>,
        ),
        Or<(With<RoundPart>, With<Tyre>)>,
    >,
    mut shadows: Query<
        &mut GlobalTransform,
        (With<ShadowSphere>, Without<RoundPart>, Without<Tyre>),
    >,
    cars: Query<
        (&GlobalTransform, Option<&TyreGround>),
        (Without<RoundPart>, Without<Tyre>, Without<ShadowSphere>),
    >,
) {
    for (part, tyre, mesh, parent, local, mut global, layers) in &mut parts {
        // From the car each frame: a stationary car's parts are not propagated
        // again, and keep what this wrote last frame.
        let Ok((car, ground)) = cars.get(parent.parent()) else {
            continue;
        };
        let (scale, mut rotation, mut translation) =
            car.mul_transform(*local).to_scale_rotation_translation();
        if let (Some(&Tyre(radius)), Some(ground)) = (tyre, ground) {
            translation.y = translation.y.max(ground.0(translation) + radius * scale.y);
        }
        if let Some(part) = part {
            if let Some(mut shadow) = part.shadow.and_then(|e| shadows.get_mut(e).ok()) {
                shadow.set_if_neq(GlobalTransform::from(Transform {
                    translation,
                    rotation,
                    scale,
                }));
            }
            let layers = layers.unwrap_or_default();
            if mesh.0 == part.flat
                && let Some((_, view, _)) = cameras
                    .iter()
                    .filter(|(camera, _, seen)| {
                        camera.is_active && seen.unwrap_or_default().intersects(layers)
                    })
                    .max_by_key(|(camera, ..)| camera.order)
            {
                rotation = view.rotation();
            }
        }
        global.set_if_neq(GlobalTransform::from(Transform {
            translation,
            rotation,
            scale,
        }));
    }
}

/// A sphere whose normals all face +Z, with its poles on ±Z. Turned to the
/// camera it shades as a flat circle, its 32-segment equator, while ground
/// and body in front of its surface hide it as they hide the sphere. Only
/// cameras see it; its [ShadowSphere] casts its shadow.
pub fn flat_sphere_mesh(radius: f32) -> Mesh {
    let mut mesh = Sphere::new(radius)
        .mesh()
        .uv(32, 16)
        .rotated_by(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2));
    let count = mesh.count_vertices();
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0., 0., 1.]; count]);
    mesh
}

/// Unit-bright emission for plain preview materials. The race's hue-preserving
/// tone curve can scale this up without washing red lamps out to white.
pub fn light_emission(light: Light, headlights: f32, braking: bool) -> LinearRgba {
    match light {
        Light::Headlight => LinearRgba::rgb(1., 0.95, 0.8) * headlights,
        Light::BrakeLight if braking => LinearRgba::rgb(1., 0.012, 0.002),
        _ => LinearRgba::BLACK,
    }
}

impl Asset {
    /// Resolve the same authored geometry and driver paint used by car pickers.
    pub fn from_definition(
        car: &crate::assets::car::Car,
        palette: &crate::assets::visual::Palette,
        index: u32,
        livery: crate::assets::visual::Livery,
    ) -> anyhow::Result<Self> {
        let player = crate::session::Driver {
            definition: car.definition.raw.to_vec(),
            hd_model: car.hd.clone(),
            car_index: index as usize,
            primary_color: Some(livery.primary),
            secondary_color: Some(livery.secondary),
            helmet_color: livery.helmet,
            ..Default::default()
        };
        Ok(crate::assets::visual::car(&player, palette, "preview")?.into())
    }

    /// The helmet as drawn: the driver's helmet paint, otherwise palette
    /// slot 5, the secondary colour, as in the original.
    pub fn helmet(&self) -> [u8; 3] {
        self.helmet_color.unwrap_or(self.palette[HEAD_SLOT])
    }

    /// Wheel `i` as drawn: with the shown HD model's radius for that wheel,
    /// its hub raised to keep the tyre's bottom on the SD contact plane.
    /// Without HD (or an HD radius) it is the SD wheel.
    pub fn drawn_wheel(&self, i: usize) -> Wheel {
        self.wheels[i].with_custom_radius(self.hd_model.as_ref().and_then(|m| m.wheel_radius(i)))
    }
    /// How wheel `i`'s standard cylinder looks when drawn: the shown HD model's
    /// width (else as wide as the drawn radius) and rim. SD cars and HD off
    /// draw the plain cylinder.
    pub fn cylinder_look(&self, i: usize) -> CylinderLook {
        let wheel = self.drawn_wheel(i);
        let hd = self.hd_model.as_ref();
        CylinderLook {
            width: hd.and_then(|m| m.wheel_width(i)).unwrap_or(wheel.radius),
            rim: hd.and_then(|m| m.wheel_rim),
            outward: if wheel.position[0] > 0. {
                1.
            } else if wheel.position[0] < 0. {
                -1.
            } else {
                0.
            },
        }
    }
    /// The HD rim's palette paint as linear RGBA, as HD faces paint it.
    pub fn rim_color(&self, rim: &WheelRim) -> [f32; 4] {
        self.hd_color(&Paint::Palette(rim.color))
    }
    /// The rim's Classic ramp: flat, like tyres and the head, in the colour
    /// Simple shows.
    pub fn rim_ramp(&self, rim: &WheelRim) -> [u32; 4] {
        [pack_rgb(self.palette[usize::from(lit_slot(rim.color))]); 4]
    }
    /// Applies the viewer's options wherever the car has no saved choice.
    pub fn apply_style(&mut self, defaults: crate::settings::CarStyleChoice) {
        self.apply_choice(self.car_style.resolve(defaults));
    }
    /// Applies a resolved look, including whether the HD model keeps its texture.
    pub fn apply_choice(
        &mut self,
        (enabled, wheels, head, textures): crate::settings::CarStyleChoice,
    ) {
        self.set_hd_options(enabled, wheels, head);
        if !textures && let Some(model) = &mut self.hd_model {
            model.remove_texture();
        }
    }
    pub fn set_hd_options(&mut self, enabled: bool, wheels: WheelOverride, head: bool) {
        self.wheel_override = wheels;
        if !enabled {
            self.hd_model = None;
        } else if let Some(model) = &mut self.hd_model {
            model.wheel_style = wheels.resolve(model.wheel_style);
            model.select_parts(true, head);
        }
    }
    /// The generated sphere or cylinder wheels to draw, at their drawn radii.
    pub fn legacy_wheels(&self) -> Vec<Wheel> {
        if self.wheel_style() == WheelStyle::Custom {
            vec![]
        } else {
            (0..self.wheels.len())
                .map(|i| self.drawn_wheel(i))
                .collect()
        }
    }
    pub fn legacy_head(&self) -> bool {
        self.show_head
            && !self
                .hd_model
                .as_ref()
                .is_some_and(|m| m.effective_head_style(true) == HeadStyle::Custom)
    }
    pub fn wheel_style(&self) -> WheelStyle {
        self.wheel_override.resolve(
            self.hd_model
                .as_ref()
                .map_or(WheelStyle::Sphere, |m| m.effective_wheel_style(true)),
        )
    }
    pub fn hd_color(&self, paint: &Paint) -> [f32; 4] {
        match paint {
            Paint::Palette(i) => color(self.palette[usize::from(lit_slot(*i))])
                .to_linear()
                .to_f32_array(),
            Paint::Linear([r, g, b]) => [*r, *g, *b, 1.],
        }
    }
    /// An HD face's Classic ramp. Driver entries (0..7) take the driver's own
    /// four shades, as SD faces do. Any other paint takes the [derived_ramp]
    /// of its own colour, which Simple shows at its second step: the RR
    /// palette holds no ramps above the driver entries.
    pub fn hd_ramp(&self, paint: &Paint) -> [u32; 4] {
        match paint {
            Paint::Palette(i) if *i < 8 => gr1_ramp(&self.palette, *i),
            Paint::Palette(i) => derived_ramp(self.palette[usize::from(*i)]),
            Paint::Linear([r, g, b]) => {
                let srgb = Color::linear_rgb(*r, *g, *b).to_srgba();
                derived_ramp(
                    [srgb.red, srgb.green, srgb.blue]
                        .map(|v| (v.clamp(0., 1.) * 255.).round() as u8),
                )
            }
        }
    }
    pub fn apply_palette(&mut self, colors: &[[u8; 3]]) {
        // The first eight entries are the driver's two paint ramps.
        self.palette[8..].copy_from_slice(&colors[8..]);
    }
    pub fn body_bounds(&self) -> (Vec3, Vec3) {
        let mut min = Vec3::splat(f32::INFINITY);
        let mut max = Vec3::splat(f32::NEG_INFINITY);
        for &index in &self.indices {
            let point = Vec3::from_array(self.vertices[index as usize]);
            min = min.min(point);
            max = max.max(point);
        }
        if self.indices.is_empty() {
            min = Vec3::new(-0.5, 0., -1.);
            max = Vec3::new(0.5, 0.5, 1.);
        }
        (min, max)
    }
    /// Imported meshes face local +Z, the same basis used by the race car pose.
    pub fn headlight_positions(&self) -> [Vec3; 2] {
        let (min, max) = self.body_bounds();
        let inset = (max.x - min.x) * 0.2;
        let height = min.y + (max.y - min.y) * 0.4;
        [min.x + inset, max.x - inset].map(|x| Vec3::new(x, height, max.z + 0.08))
    }

    pub fn rain_light_position(&self) -> Vec3 {
        let (min, max) = self.body_bounds();
        Vec3::new(
            (min.x + max.x) * 0.5,
            min.y + (max.y - min.y) * 0.4,
            min.z - 0.12,
        )
    }

    /// The triangles simple car shadows draw, in display space: the car
    /// record's shadow, otherwise the drawn body's footprint seen from above.
    /// A record keeps at most ten shadow triangles; invalid ones are skipped.
    pub fn shadow_triangles(&self) -> Vec<[Vec3; 3]> {
        let shadow = &self.shadow;
        let point = |i: u8| shadow.vertices.get(usize::from(i)).copied().map(Vec3::from);
        let triangles: Vec<_> = shadow
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .take(10)
            .filter_map(|t| Some([point(t[0])?, point(t[1])?, point(t[2])?]))
            .filter(|t| t.iter().all(|p| p.is_finite()))
            .collect();
        if !triangles.is_empty() {
            return triangles;
        }
        let body = self
            .hd_model
            .as_ref()
            .map_or(&self.vertices, |hd| &hd.vertices);
        let (mut lo, mut hi) = body
            .iter()
            .map(|p| Vec2::new(p[0], p[2]))
            .filter(|p| p.is_finite())
            .fold((Vec2::INFINITY, Vec2::NEG_INFINITY), |(lo, hi), p| {
                (lo.min(p), hi.max(p))
            });
        if !lo.cmplt(hi).all() {
            (lo, hi) = (Vec2::new(-0.5, -1.), Vec2::new(0.5, 1.));
        }
        let at = |x: f32, z: f32| Vec3::new(x, 0., z);
        let [a, b, c, d] = [
            at(lo.x, lo.y),
            at(hi.x, lo.y),
            at(hi.x, hi.y),
            at(lo.x, hi.y),
        ];
        vec![[a, b, c], [a, c, d]]
    }
    /// The round shadows of each drawn wheel and a shown head in display
    /// space: centre and radius. Simple car shadows add them to
    /// [Asset::shadow_triangles], which leave hanging wheels out on a jump.
    pub fn shadow_discs(&self) -> Vec<(Vec3, f32)> {
        let wheels = (0..self.wheels.len())
            .map(|i| self.drawn_wheel(i))
            .map(|w| (Vec3::from(w.position), w.radius));
        let head = self
            .show_head
            .then(|| (Vec3::from(self.head_position), HEAD_RADIUS));
        wheels
            .chain(head)
            .filter(|(centre, radius)| centre.is_finite() && *radius > 0.)
            .collect()
    }
    pub fn validate_ghost(&self) -> anyhow::Result<()> {
        if let Some(hd) = &self.hd_model {
            hd.validate()?;
            anyhow::ensure!(
                hd.paints.iter().all(|p| match p {
                    Paint::Palette(i) => (*i as usize) < self.palette.len(),
                    _ => true,
                }),
                "HD palette index outside palette"
            );
        }
        anyhow::ensure!(
            self.vertices.len() <= 256
                && self.normals.len() == self.vertices.len()
                && self.indices.len() <= 768
                && self.indices.len().is_multiple_of(3)
                && self.colors.len() >= self.indices.len() / 3
                && self.palette.len() <= 256
                && self.wheels.len() <= 4
                && self
                    .indices
                    .iter()
                    .all(|i| (*i as usize) < self.vertices.len())
                && self
                    .colors
                    .iter()
                    .take(self.indices.len() / 3)
                    .all(|i| (*i as usize) < self.palette.len())
                && self
                    .vertices
                    .iter()
                    .chain(&self.normals)
                    .chain([&self.head_position])
                    .flatten()
                    .all(|v| v.is_finite())
                && self.wheels.iter().all(|w| w.radius.is_finite()
                    && (0. ..=100.).contains(&w.radius)
                    && w.position.iter().all(|v| v.is_finite())),
            "Invalid stored ghost visual"
        );
        Ok(())
    }
    /// Full-size isometric editor view; colors come from the same imported palette.
    pub fn preview_image(&self) -> Image {
        self.preview_image_sized([256, 256])
    }

    /// The same software raster at a caller-bounded output resolution.
    pub fn preview_image_sized(&self, size: [usize; 2]) -> Image {
        if self.hd_model.is_some() || self.wheel_style() == WheelStyle::Cylinder {
            let (mut vertices, mut indices, mut colors) = if let Some(hd) = &self.hd_model {
                let colors = hd
                    .paints
                    .iter()
                    .map(|p| {
                        let [r, g, b, _] = self.hd_color(p);
                        let c = Color::linear_rgb(r, g, b).to_srgba();
                        [c.red, c.green, c.blue].map(|v| (v * 255.).round() as u8)
                    })
                    .collect::<Vec<_>>();
                (hd.vertices.clone(), hd.indices.clone(), colors)
            } else {
                (
                    self.vertices.clone(),
                    self.indices.iter().map(|&i| u32::from(i)).collect(),
                    self.colors
                        .iter()
                        .map(|&i| self.palette[usize::from(lit_slot(i))])
                        .collect(),
                )
            };
            let cylinder = self.wheel_style() == WheelStyle::Cylinder;
            if cylinder {
                use bevy::mesh::VertexAttributeValues;
                for (i, wheel) in self.legacy_wheels().iter().enumerate() {
                    if wheel.radius <= 0. {
                        continue;
                    }
                    let look = self.cylinder_look(i);
                    let (tyre, rim) = standard_cylinder(wheel.radius, &look);
                    let rim_color = look.rim.map(|r| {
                        let [r, g, b, _] = self.rim_color(&r);
                        let c = Color::linear_rgb(r, g, b).to_srgba();
                        [c.red, c.green, c.blue].map(|v| (v * 255.).round() as u8)
                    });
                    for (mesh, color) in [
                        (Some(tyre), [5, 6, 7]),
                        (rim, rim_color.unwrap_or_default()),
                    ] {
                        let Some(mesh) = mesh else { continue };
                        let Some(VertexAttributeValues::Float32x3(points)) =
                            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
                        else {
                            unreachable!()
                        };
                        let offset = vertices.len() as u32;
                        vertices.extend(
                            points
                                .iter()
                                .map(|p| (Vec3::from(*p) + Vec3::from(wheel.position)).to_array()),
                        );
                        let triangles = mesh
                            .indices()
                            .unwrap()
                            .iter()
                            .map(|i| offset + i as u32)
                            .collect::<Vec<_>>();
                        colors.extend(vec![color; triangles.len() / 3]);
                        indices.extend(triangles);
                    }
                }
            }
            return crate::car_raster::Icon::sized_rgb(
                &vertices,
                &indices,
                &colors,
                &self
                    .legacy_wheels()
                    .iter()
                    .filter(|_| !cylinder)
                    .map(|w| (w.position, w.radius))
                    .collect::<Vec<_>>(),
                self.legacy_head()
                    .then_some((self.head_position, self.helmet())),
                size,
                self.hd_model.as_ref().and_then(|hd| {
                    hd.texture
                        .as_ref()
                        .map(|texture| (texture, hd.texcoords.as_slice(), &hd.textured))
                }),
            )
            .image();
        }
        crate::car_raster::Icon::sized(
            &self.vertices,
            &self.indices,
            &self.colors,
            &self.palette,
            &self
                .wheels
                .iter()
                .map(|w| (w.position, w.radius))
                .collect::<Vec<_>>(),
            self.show_head
                .then_some((self.head_position, self.helmet())),
            size,
        )
        .image()
    }

    /// Read-only geometry for the HUD thumbnail, using the same paint as the world mesh.
    pub fn hud_icon(&self) -> crate::car_raster::Icon {
        crate::car_raster::Icon::new(
            &self.vertices,
            &self.indices,
            &self.colors,
            &self.palette,
            &self
                .wheels
                .iter()
                .map(|w| (w.position, w.radius))
                .collect::<Vec<_>>(),
            self.show_head
                .then_some((self.head_position, self.helmet())),
        )
    }

    /// The same thumbnail at another resolution, such as the Modern leaderboard's.
    pub fn hud_icon_sized(&self, size: [usize; 2]) -> crate::car_raster::Icon {
        crate::car_raster::Icon::sized(
            &self.vertices,
            &self.indices,
            &self.colors,
            &self.palette,
            &self
                .wheels
                .iter()
                .map(|w| (w.position, w.radius))
                .collect::<Vec<_>>(),
            self.show_head
                .then_some((self.head_position, self.helmet())),
            size,
        )
    }
}

pub fn color(rgb: [u8; 3]) -> Color {
    Color::srgb_u8(rgb[0], rgb[1], rgb[2])
}

/// Standard tyres use the drawn wheel's centre and radius (the SD record's,
/// or the shown HD model's). A plain cylinder is one radius wide, with the axle
/// along car-local X; see [standard_cylinder] for HD widths and rims. This never
/// changes contact geometry.
pub fn standard_wheel_mesh(radius: f32, style: WheelStyle) -> Mesh {
    if style == WheelStyle::Cylinder {
        standard_cylinder(radius, &CylinderLook::plain(radius)).0
    } else {
        Sphere::new(radius).mesh().uv(10, 6)
    }
}

/// Sides of a standard cylinder wheel.
pub const CYLINDER_SIDES: u32 = 12;

/// A standard cylinder tyre of `radius`, `look.width` wide and centred on its
/// wheel point, with its axle along car-local X, and the rim the look asks
/// for. A rim splits the outer face: the tyre keeps the ring outside
/// `size * radius` and the returned rim mesh fills the disc inside it, sharing
/// that ring's vertices, so the two never overlap or fight for depth. A hole
/// gives the disc's middle, inside `hole * radius`, back to the tyre the same
/// way. Without a rim this is the plain 12-sided cylinder.
pub fn standard_cylinder(radius: f32, look: &CylinderLook) -> (Mesh, Option<Mesh>) {
    let axle = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
    let builder = Cylinder::new(radius, look.width)
        .mesh()
        .resolution(CYLINDER_SIDES);
    let Some(rim) = look.rim.filter(|r| r.style != RimStyle::None) else {
        return (builder.build().rotated_by(axle), None);
    };
    // Built along +Y as Bevy builds it, then turned onto X: the rotation maps
    // +Y to -X, so the -Y cap is the +X face.
    let mut tyre = builder.without_caps().build();
    let mut disc = Shape::default();
    let mut caps = Shape::default();
    let half = look.width * 0.5;
    let ring = |r: f32, y: f32| -> Vec<Vec3> {
        let step = std::f32::consts::TAU / CYLINDER_SIDES as f32;
        (0..CYLINDER_SIDES)
            .map(|i| {
                let (sin, cos) = bevy::math::ops::sin_cos(i as f32 * step);
                Vec3::new(cos * r, y, sin * r)
            })
            .collect()
    };
    for (y, outer) in [(half, look.outward <= 0.), (-half, look.outward >= 0.)] {
        let normal = Vec3::Y * y.signum();
        let outside = ring(radius, y);
        if !outer {
            caps.fan(&outside, normal);
            continue;
        }
        let inside = if rim.size < 1. {
            let inside = ring(radius * rim.size, y);
            caps.annulus(&outside, &inside, normal);
            inside
        } else {
            outside
        };
        if let Some(hole) = rim.hole {
            let hole = ring(radius * hole, y);
            disc.annulus(&inside, &hole, normal);
            caps.fan(&hole, normal);
        } else {
            disc.fan(&inside, normal);
        }
    }
    caps.append_to(&mut tyre);
    (tyre.rotated_by(axle), Some(disc.mesh().rotated_by(axle)))
}

/// Flat triangles for [standard_cylinder]'s faces, each wound to face its normal.
#[derive(Default)]
struct Shape {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    indices: Vec<u32>,
}

impl Shape {
    fn triangle(&mut self, mut corners: [Vec3; 3], normal: Vec3) {
        if (corners[1] - corners[0])
            .cross(corners[2] - corners[0])
            .dot(normal)
            < 0.
        {
            corners.swap(1, 2);
        }
        for p in corners {
            self.indices.push(self.positions.len() as u32);
            self.positions.push(p.to_array());
            self.normals.push(normal.to_array());
        }
    }
    fn fan(&mut self, ring: &[Vec3], normal: Vec3) {
        for i in 1..ring.len() - 1 {
            self.triangle([ring[0], ring[i], ring[i + 1]], normal);
        }
    }
    fn annulus(&mut self, outside: &[Vec3], inside: &[Vec3], normal: Vec3) {
        let n = outside.len();
        for i in 0..n {
            let j = (i + 1) % n;
            self.triangle([outside[i], outside[j], inside[i]], normal);
            self.triangle([inside[i], outside[j], inside[j]], normal);
        }
    }
    /// Extend a Bevy-built mesh with these faces. UVs, unused by tyres, are zero.
    fn append_to(self, mesh: &mut Mesh) {
        use bevy::mesh::{Indices, VertexAttributeValues};
        let base = mesh.count_vertices() as u32;
        let count = self.positions.len();
        if let Some(VertexAttributeValues::Float32x3(p)) =
            mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION)
        {
            p.extend(self.positions);
        }
        if let Some(VertexAttributeValues::Float32x3(n)) =
            mesh.attribute_mut(Mesh::ATTRIBUTE_NORMAL)
        {
            n.extend(self.normals);
        }
        if let Some(VertexAttributeValues::Float32x2(uv)) = mesh.attribute_mut(Mesh::ATTRIBUTE_UV_0)
        {
            uv.extend(std::iter::repeat_n([0.; 2], count));
        }
        if let Some(Indices::U32(indices)) = mesh.indices_mut() {
            indices.extend(self.indices.iter().map(|i| base + i));
        }
    }
    fn mesh(self) -> Mesh {
        Mesh::new(
            bevy::mesh::PrimitiveTopology::TriangleList,
            bevy::asset::RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
        .with_inserted_indices(bevy::mesh::Indices::U32(self.indices))
    }
}

/// A standard rim's mesh painted in its HD palette colour, for the car paint
/// material; [StandardRim] entities keep it in step with palette edits.
pub fn painted_rim(mut mesh: Mesh, color: [f32; 4]) -> Mesh {
    let count = mesh.count_vertices();
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, vec![color; count]);
    mesh
}

/// Pack an sRGB palette colour as `0x00RRGGBB` for [visual_mesh::ATTRIBUTE_GR1_RAMP].
///
/// [visual_mesh::ATTRIBUTE_GR1_RAMP]: crate::visual_mesh::ATTRIBUTE_GR1_RAMP
pub fn pack_rgb([r, g, b]: [u8; 3]) -> u32 {
    u32::from(r) << 16 | u32::from(g) << 8 | u32::from(b)
}

/// The four palette entries a face's paint slot can show in the original: the
/// slot and up to three lifts (three only below water). Driver slots stay
/// within the car's eight slots; fixed colours walk the palette's own ramps.
pub fn gr1_ramp(palette: &[[u8; 3]], slot: u8) -> [u32; 4] {
    let start = usize::from(slot);
    let last = if slot < 8 { 7 } else { palette.len() - 1 };
    std::array::from_fn(|k| pack_rgb(palette[(start + k).min(last)]))
}

/// The Classic ramp of a colour that is not a driver entry: the dark shade
/// and water tint [paint_slots] gives a driver colour, the colour itself
/// second, then the colour an eighth brighter. The driver ramp's light shade
/// adds 64 to every channel, which turns dark glass grey and red pink; fixed
/// colours lift along the palette's own ramps instead, about an eighth a step.
///
/// [paint_slots]: crate::assets::visual::paint_slots
pub fn derived_ramp(rgb: [u8; 3]) -> [u32; 4] {
    let [dark, _, _, water] = crate::assets::visual::paint_ramp(rgb);
    let light = rgb.map(|v| v.saturating_add(v / 8));
    [dark, rgb, light, water].map(pack_rgb)
}

/// Flat original colour for standard tyres, the head and rims: no authored
/// normal, so no lift.
fn with_flat_gr1(mesh: Mesh, color: [u8; 3]) -> Mesh {
    with_flat_ramp(mesh, [pack_rgb(color); 4])
}

fn with_flat_ramp(mut mesh: Mesh, ramp: [u32; 4]) -> Mesh {
    let count = mesh.count_vertices();
    mesh.insert_attribute(
        crate::visual_mesh::ATTRIBUTE_GR1_NORMAL,
        vec![[0.; 3]; count],
    );
    mesh.insert_attribute(crate::visual_mesh::ATTRIBUTE_GR1_RAMP, vec![ramp; count]);
    mesh
}

pub fn body_mesh(asset: &Asset, shading: CarShading) -> (Mesh, BodyShading) {
    if let Some(hd) = &asset.hd_model {
        return mesh_from_parts(
            &hd.vertices,
            &hd.normals,
            &hd.indices,
            &hd.paints
                .iter()
                .map(|p| asset.hd_color(p))
                .collect::<Vec<_>>(),
            shading,
            None,
            crate::visual_mesh::CarFaces::Hd(
                &hd.paints
                    .iter()
                    .map(|p| asset.hd_ramp(p))
                    .collect::<Vec<_>>(),
            ),
        );
    }
    mesh_from_parts(
        &asset.vertices,
        &asset.normals,
        &asset
            .indices
            .iter()
            .map(|&i| u32::from(i))
            .collect::<Vec<_>>(),
        &asset
            .colors
            .iter()
            .map(|&i| {
                color(asset.palette[usize::from(lit_slot(i))])
                    .to_linear()
                    .to_f32_array()
            })
            .collect::<Vec<_>>(),
        shading,
        None,
        crate::visual_mesh::CarFaces::Sd(
            &asset
                .colors
                .iter()
                .map(|&i| gr1_ramp(&asset.palette, i))
                .collect::<Vec<_>>(),
        ),
    )
}

/// One material group, also used when a live palette edit replaces its colours.
pub fn body_mesh_for_light(
    asset: &Asset,
    shading: CarShading,
    light: Light,
    textured: bool,
) -> Option<(Mesh, BodyShading)> {
    part_mesh_for_light(asset, shading, light, textured, None)
}

/// Assign existing wheel tags to the nearest authored axle. No asset schema or
/// physics definition is changed; models without usable axles remain static.
fn triangle_wheel(asset: &Asset, triangle: usize) -> Option<usize> {
    let hd = asset.hd_model.as_ref()?;
    if hd.parts[triangle] != Part::Wheels {
        return None;
    }
    let centre = hd.indices[triangle * 3..triangle * 3 + 3]
        .iter()
        .map(|&i| Vec3::from(hd.vertices[i as usize]))
        .sum::<Vec3>()
        / 3.;
    asset
        .wheels
        .iter()
        .take(4)
        .enumerate()
        .filter(|(_, w)| w.radius > 0.)
        .min_by(|(_, a), (_, b)| {
            centre
                .distance_squared(Vec3::from(a.position))
                .total_cmp(&centre.distance_squared(Vec3::from(b.position)))
        })
        .map(|(i, _)| i)
}

pub fn part_mesh_for_light(
    asset: &Asset,
    shading: CarShading,
    light: Light,
    textured: bool,
    wheel: Option<usize>,
) -> Option<(Mesh, BodyShading)> {
    let Some(hd) = &asset.hd_model else {
        return (wheel.is_none() && light == Light::None && !textured && !asset.indices.is_empty())
            .then(|| body_mesh(asset, shading));
    };
    let selected: Vec<_> = (0..hd.paints.len())
        .filter(|i| hd.lights.get(i).copied().unwrap_or_default() == light)
        .filter(|i| hd.textured.contains(i) == textured)
        .filter(|&i| triangle_wheel(asset, i) == wheel)
        .collect();
    if selected.is_empty() {
        return None;
    }
    let (mut mesh, normals) = mesh_from_parts(
        &hd.vertices,
        &hd.normals,
        &selected
            .iter()
            .flat_map(|&i| hd.indices[i * 3..i * 3 + 3].iter().copied())
            .collect::<Vec<_>>(),
        &selected
            .iter()
            .map(|&i| asset.hd_color(&hd.paints[i]))
            .collect::<Vec<_>>(),
        shading,
        textured.then_some(hd.texcoords.as_slice()),
        crate::visual_mesh::CarFaces::Hd(
            &selected
                .iter()
                .map(|&i| asset.hd_ramp(&hd.paints[i]))
                .collect::<Vec<_>>(),
        ),
    );
    if let Some(i) = wheel {
        mesh = mesh.translated_by(-Vec3::from(asset.drawn_wheel(i).position));
    }
    Some((mesh, normals))
}

fn mesh_from_parts(
    vertices: &[[f32; 3]],
    authored_normals: &[[f32; 3]],
    triangles: &[u32],
    paints: &[[f32; 4]],
    shading: CarShading,
    texcoords: Option<&[[f32; 2]]>,
    faces: crate::visual_mesh::CarFaces,
) -> (Mesh, BodyShading) {
    let shading = shading.normals();
    let (mesh, alternate) = crate::visual_mesh::car_mesh(
        vertices,
        authored_normals,
        triangles,
        paints,
        shading,
        texcoords,
        faces,
    );
    (
        mesh,
        BodyShading {
            current: shading,
            alternate,
        },
    )
}

fn texture_image(
    images: &mut Assets<Image>,
    texture: &crate::assets::car_hd::texture::Texture,
) -> Handle<Image> {
    use bevy::{
        asset::RenderAssetUsages,
        image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
        render::render_resource::{Extent3d, TextureDimension, TextureFormat},
    };
    let address = |mode| match mode {
        33071 => ImageAddressMode::ClampToEdge,
        33648 => ImageAddressMode::MirrorRepeat,
        _ => ImageAddressMode::Repeat,
    };
    let sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: address(texture.sampler.wrap_s),
        address_mode_v: address(texture.sampler.wrap_t),
        mag_filter: if texture.sampler.mag_filter == 9728 {
            ImageFilterMode::Nearest
        } else {
            ImageFilterMode::Linear
        },
        min_filter: if matches!(texture.sampler.min_filter, 9728 | 9984 | 9986) {
            ImageFilterMode::Nearest
        } else {
            ImageFilterMode::Linear
        },
        mipmap_filter: if matches!(texture.sampler.min_filter, 9986 | 9987) {
            ImageFilterMode::Linear
        } else {
            ImageFilterMode::Nearest
        },
        lod_max_clamp: if texture.sampler.min_filter < 9984 {
            0.
        } else {
            32.
        },
        ..default()
    });
    // Reuse immutable atlases across the field and preview rebuilds. Assets owns
    // their lifetime; no scene-specific resource or physics state is involved.
    let existing = images
        .iter()
        .find(|(_, image)| {
            image.width() == texture.width
                && image.height() == texture.height
                && image.texture_descriptor.format == TextureFormat::Rgba8UnormSrgb
                && image.texture_descriptor.mip_level_count == texture.mip_count()
                && image.sampler == sampler
                && image.data.as_ref() == Some(&texture.pixels)
        })
        .map(|(id, _)| id);
    if let Some(id) = existing {
        return images.get_strong_handle(id).unwrap();
    }
    let mut image = Image::new_uninit(
        Extent3d {
            width: texture.width,
            height: texture.height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    image.data = Some(texture.pixels.clone());
    image.texture_descriptor.mip_level_count = texture.mip_count();
    image.sampler = sampler;
    images.add(image)
}

pub struct CarLook {
    pub shading: CarShading,
    pub real_spheres: bool,
    pub gr2: bool,
}

/// Standalone previews use the car palette, without a track override.
pub fn spawn(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    images: &mut Assets<Image>,
    asset: &Asset,
    (shading, real_spheres): (CarShading, bool),
) -> Entity {
    spawn_with_material(
        commands,
        meshes,
        materials,
        images,
        asset,
        CarLook {
            shading,
            real_spheres,
            gr2: false,
        },
        |material| material,
    )
}

/// A single translucent material for every part, with no physics or shadow tags.
pub fn spawn_ghost(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    asset: &Asset,
    material: Handle<StandardMaterial>,
    (shading, real_spheres): (CarShading, bool),
) -> (Entity, Vec<Handle<Mesh>>) {
    use bevy::light::{NotShadowCaster, NotShadowReceiver};
    let mut handles = Vec::new();
    let (mut body, body_shading) = body_mesh(asset, shading);
    body.remove_attribute(Mesh::ATTRIBUTE_COLOR);
    let root = commands
        .spawn((
            Transform::default(),
            Visibility::Hidden,
            RealSpheres(real_spheres),
        ))
        .with_children(|car| {
            let mesh = meshes.add(body);
            handles.push(mesh.clone());
            car.spawn((
                Mesh3d(mesh),
                body_shading,
                MeshMaterial3d(material.clone()),
                NotShadowCaster,
                NotShadowReceiver,
            ));
            for (i, wheel) in asset.legacy_wheels().into_iter().enumerate() {
                if wheel.radius == 0. {
                    continue;
                }
                let at = Transform::from_translation(Vec3::from(wheel.position));
                let mut entity = car.spawn((
                    MeshMaterial3d(material.clone()),
                    at,
                    Tyre(wheel.radius),
                    NotShadowCaster,
                    NotShadowReceiver,
                ));
                if asset.wheel_style() == WheelStyle::Sphere {
                    let part = RoundPart::tyre(meshes, wheel.radius, None);
                    handles.extend([part.sphere.clone(), part.flat.clone()]);
                    entity.insert((Mesh3d(part.shape(real_spheres)), part));
                } else {
                    // One colour: the rim shows only as the same outline.
                    let (tyre, rim) = standard_cylinder(wheel.radius, &asset.cylinder_look(i));
                    let mesh = meshes.add(tyre);
                    handles.push(mesh.clone());
                    entity.insert(Mesh3d(mesh));
                    if let Some(rim) = rim {
                        let mesh = meshes.add(rim);
                        handles.push(mesh.clone());
                        car.spawn((
                            Mesh3d(mesh),
                            MeshMaterial3d(material.clone()),
                            at,
                            Tyre(wheel.radius),
                            StandardRim(i),
                            NotShadowCaster,
                            NotShadowReceiver,
                        ));
                    }
                }
            }
            if asset.legacy_head() {
                let part = RoundPart::head(meshes, None);
                handles.extend([part.sphere.clone(), part.flat.clone()]);
                car.spawn((
                    Mesh3d(part.shape(real_spheres)),
                    part,
                    MeshMaterial3d(material),
                    Transform::from_translation(Vec3::from(asset.head_position)),
                    NotShadowCaster,
                    NotShadowReceiver,
                ));
            }
        })
        .id();
    (root, handles)
}

pub fn spawn_with_material<M: bevy::pbr::Material>(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<M>,
    images: &mut Assets<Image>,
    asset: &Asset,
    look: CarLook,
    material: impl Fn(StandardMaterial) -> M,
) -> Entity {
    let CarLook {
        shading,
        real_spheres,
        gr2,
    } = look;
    let texture = asset
        .hd_model
        .as_ref()
        .filter(|hd| !hd.textured.is_empty())
        .and_then(|hd| hd.texture.as_ref())
        .map(|texture| texture_image(images, texture));
    let mut bodies = Vec::new();
    for light in [Light::None, Light::Headlight, Light::BrakeLight] {
        for textured in [false, true] {
            let parts: Vec<_> = std::iter::once(None)
                .chain((0..asset.wheels.len().min(4)).map(Some))
                .filter_map(|wheel| {
                    part_mesh_for_light(asset, shading, light, textured, wheel)
                        .map(|(mesh, normals)| (mesh, normals, wheel))
                })
                .collect();
            if parts.is_empty() {
                continue;
            }
            let mut paint = crate::visual_mesh::car_material();
            if asset.hd_model.is_none() {
                // SD bodies are wound for back-face culling, like the original.
                paint.cull_mode = Some(bevy::render::render_resource::Face::Back);
            }
            if textured {
                paint.base_color_texture = texture.clone();
            }
            let paint = materials.add(material(paint));
            for (mesh, normals, wheel) in parts {
                bodies.push((
                    meshes.add(mesh),
                    normals,
                    paint.clone(),
                    light,
                    textured,
                    wheel,
                ));
            }
        }
    }
    // Both the lit material and Classic's flat mesh colour use the same rubber.
    let tyre = if gr2 {
        GR2_TYRE
    } else {
        asset.palette[TYRE_ENTRY]
    };
    let tire = materials.add(material(StandardMaterial {
        base_color: color(tyre),
        perceptual_roughness: 0.9,
        reflectance: 0.3,
        ..default()
    }));
    let helmet = materials.add(material(StandardMaterial {
        base_color: color(asset.helmet()),
        perceptual_roughness: 0.9,
        reflectance: 0.3,
        ..default()
    }));
    // Standard rims take palette paint like HD faces, on the car paint material.
    let rims = asset.wheel_style() == WheelStyle::Cylinder
        && asset
            .hd_model
            .as_ref()
            .is_some_and(|m| m.wheel_rim.is_some());
    let rim_paint = rims.then(|| materials.add(material(crate::visual_mesh::car_material())));
    let mut handles: Vec<_> = bodies
        .iter()
        .map(|(_, _, paint, _, _, _)| paint.clone())
        .collect();
    handles.dedup();
    handles.extend([tire.clone(), helmet.clone()]);
    handles.extend(rim_paint.clone());
    commands
        .spawn((
            Transform::default(),
            Visibility::default(),
            GhostMaterials(handles),
            PaintMode::new(asset, shading),
            RealSpheres(real_spheres),
        ))
        .with_children(|car| {
            for (body, body_shading, paint, light, textured, wheel) in bodies {
                let mut entity = car.spawn((Mesh3d(body), MeshMaterial3d(paint), body_shading));
                if let Some(i) = wheel {
                    entity.insert((
                        SpinningWheel(i),
                        Transform::from_translation(Vec3::from(asset.drawn_wheel(i).position)),
                    ));
                }
                if textured {
                    entity.insert(TexturedBody);
                }
                if light != Light::None {
                    entity.insert(PolygonLight(light));
                }
            }
            for (i, wheel) in asset.legacy_wheels().into_iter().enumerate() {
                if wheel.radius == 0.0 {
                    continue;
                }
                // Both standard shapes use the drawn centres/radii.
                // This mesh is presentation-only; contact geometry stays in physics.
                let at = Vec3::from(wheel.position);
                if asset.wheel_style() == WheelStyle::Sphere {
                    RoundPart::tyre(meshes, wheel.radius, Some(tyre)).spawn(
                        car,
                        tire.clone(),
                        at,
                        real_spheres,
                        Tyre(wheel.radius),
                    );
                } else {
                    let look = asset.cylinder_look(i);
                    let (mesh, rim) = standard_cylinder(wheel.radius, &look);
                    car.spawn((
                        Mesh3d(meshes.add(with_flat_gr1(mesh, tyre))),
                        MeshMaterial3d(tire.clone()),
                        Transform::from_translation(at),
                        Tyre(wheel.radius),
                    ));
                    if let (Some(mesh), Some(rim), Some(paint)) = (rim, look.rim, &rim_paint) {
                        let mesh = with_flat_ramp(
                            painted_rim(mesh, asset.rim_color(&rim)),
                            asset.rim_ramp(&rim),
                        );
                        car.spawn((
                            Mesh3d(meshes.add(mesh)),
                            MeshMaterial3d(paint.clone()),
                            Transform::from_translation(at),
                            Tyre(wheel.radius),
                            StandardRim(i),
                        ));
                    }
                }
            }
            if asset.legacy_head() {
                let color = Some(asset.helmet());
                RoundPart::head(meshes, color).spawn(
                    car,
                    helmet,
                    Vec3::from(asset.head_position),
                    real_spheres,
                    (),
                );
            }
        })
        .id()
}
