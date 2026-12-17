//! Browser adapter for the desktop's bounded, tick-aged smoke and dust renderer.
use super::*;
use crate::{
    cloud_material::{
        CloudMaterial,
        sprites::{SharedSprites, SpriteMaterial},
    },
    particle_debug::DebugControls,
    particle_render::{self, CloudTextures},
    tyre_trails::{self, GroundHeight},
};
use bevy::{
    camera::visibility::NoFrustumCulling,
    light::{NotShadowCaster, NotShadowReceiver},
    mesh::MeshTag,
    render::storage::ShaderBuffer,
};

#[derive(Resource)]
pub(super) struct Ground {
    heights: Vec<u8>,
    size: f32,
}
/// The asset collections the ribbons and cloud sprites are created in.
#[derive(bevy::ecs::system::SystemParam)]
pub(super) struct EffectAssets<'w> {
    meshes: ResMut<'w, Assets<Mesh>>,
    trails: ResMut<'w, Assets<CloudMaterial>>,
    sprites: ResMut<'w, Assets<SpriteMaterial>>,
    buffers: ResMut<'w, Assets<ShaderBuffer>>,
    images: ResMut<'w, Assets<Image>>,
}

pub(super) fn setup(
    mut commands: Commands,
    assets: EffectAssets,
    textures: Res<CloudTextures>,
    mut game: ResMut<Game>,
) {
    let EffectAssets {
        mut meshes,
        mut trails,
        mut sprites,
        mut buffers,
        mut images,
    } = assets;
    let heights = game.package.payload.heights.clone();
    let heights = reverserally_game::terrain_data::validate_heights(&heights).map(|_| heights);
    match heights {
        Ok(heights) => commands.insert_resource(Ground {
            heights,
            size: game.run.session.world.drawing.size,
        }),
        Err(error) => {
            game.error = Some(format!("Prepare effect terrain: {error}"));
            return;
        }
    }
    tyre_trails::spawn(
        &mut commands,
        &mut meshes,
        &mut trails,
        &mut images,
        game.run.frame.count,
    );
    particle_render::spawn(
        &mut commands,
        &mut meshes,
        &mut sprites,
        &mut buffers,
        &textures,
    );
}
#[derive(Component)]
pub(super) struct Preparing;
// Queue the exact cloud/ribbon specializations before the loading overlay ends.
// The zero-alpha sprite and degenerate ribbon draw no pixels and own no assets.
pub(super) fn warmup(
    mut commands: Commands,
    ribbons: Query<(&Mesh3d, &MeshMaterial3d<CloudMaterial>), With<tyre_trails::Ribbon>>,
    sprites: Query<
        (&Mesh3d, &MeshMaterial3d<SpriteMaterial>),
        With<particle_render::ParticleSprite>,
    >,
) {
    if let Some((mesh, material)) = ribbons.iter().next() {
        commands.spawn((
            Preparing,
            mesh.clone(),
            material.clone(),
            NoFrustumCulling,
            NotShadowCaster,
            NotShadowReceiver,
        ));
    }
    if let Some((mesh, material)) = sprites.iter().next() {
        commands.spawn((
            Preparing,
            mesh.clone(),
            material.clone(),
            MeshTag(0),
            NotShadowCaster,
            NotShadowReceiver,
            NoFrustumCulling,
        ));
    }
}
type CameraOnly = (
    With<Camera>,
    Without<Car>,
    Without<particle_render::ParticleSprite>,
);
type Cars = (
    With<Car>,
    Without<Camera>,
    Without<particle_render::ParticleSprite>,
);
type Ribbons<'w, 's> = Query<'w, 's, tyre_trails::Ribbons<'static>>;
type Sprites<'w, 's> =
    Query<'w, 's, particle_render::SpriteData<'static>, particle_render::SpriteFilter>;
/// The session, terrain, camera and car poses the effects are drawn from.
#[derive(bevy::ecs::system::SystemParam)]
pub(super) struct Sources<'w, 's> {
    game: Res<'w, Game>,
    ground: Option<Res<'w, Ground>>,
    camera: Single<
        'w,
        's,
        (
            &'static Transform,
            &'static Projection,
            &'static bevy::camera::Camera,
        ),
        CameraOnly,
    >,
    cars: Query<'w, 's, (&'static Car, &'static Transform), Cars>,
}

/// The effect controls and the trail node buffers reused between frames.
#[derive(bevy::ecs::system::SystemParam)]
pub(super) struct Controls<'w, 's> {
    settings: ResMut<'w, DebugControls>,
    node_buffers: Local<'s, tyre_trails::NodeBuffers>,
}

/// The collections both adapters pass to the shared desktop draw functions.
#[derive(bevy::ecs::system::SystemParam)]
pub(super) struct DrawStores<'w> {
    meshes: ResMut<'w, Assets<Mesh>>,
    trails: ResMut<'w, Assets<CloudMaterial>>,
    shared: ResMut<'w, SharedSprites>,
    geometry: ResMut<'w, particle_render::classic::Geometry>,
    buffers: ResMut<'w, Assets<ShaderBuffer>>,
}

/// The warmup draws and the presented-frame count that retires them.
#[derive(bevy::ecs::system::SystemParam)]
pub(super) struct Warmup<'w, 's> {
    ready: Res<'w, GraphicsReady>,
    preparing: Query<'w, 's, Entity, With<Preparing>>,
}

pub(super) fn update(
    mut commands: Commands,
    sources: Sources,
    controls: Controls,
    mut shapes: ParamSet<(Ribbons, Sprites)>,
    stores: DrawStores,
    warmup: Warmup,
) {
    let Sources {
        game,
        ground,
        camera,
        cars,
    } = sources;
    let Controls {
        mut settings,
        mut node_buffers,
    } = controls;
    let DrawStores {
        mut meshes,
        mut trails,
        mut shared,
        mut geometry,
        mut buffers,
    } = stores;
    let Warmup { ready, preparing } = warmup;
    let Some(ground) = ground else { return };
    let (camera, projection, info) = *camera;
    let Some(viewport) = info.logical_viewport_size() else {
        return;
    };
    let cars: smallvec::SmallVec<[_; crate::bridge::MAX_PLAYERS]> =
        cars.iter().map(|(car, pose)| (car.0, *pose)).collect();
    let ai = game.run.frame.ai_skills.map(|skill| skill.is_some());
    let view = tyre_trails::View {
        tick: game.run.session.tick,
        alpha: 1.,
        camera,
        projection,
        viewport,
        cars: &cars,
        ai: &ai,
        ground: Some(GroundHeight {
            heights: &ground.heights,
            size: ground.size,
        }),
    };
    tyre_trails::draw(
        &game.run.trails,
        &view,
        &mut settings,
        &mut node_buffers,
        &mut shapes.p0(),
        &mut meshes,
        &mut trails,
    );
    particle_render::draw(
        &game.run.clouds,
        &view,
        (
            game.run.frame.weather.wetness,
            Some(&game.run.session.world.local_water),
        ),
        &mut settings,
        &mut shapes.p1(),
        (&mut shared, &mut geometry, &mut buffers, &mut meshes),
    );
    if game.qa
        && let Some(element) = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.get_element_by_id("state"))
    {
        let mut smoke = 0;
        let mut dust = 0;
        for (_, mesh, material, visibility) in shapes.p0().iter() {
            if *visibility == Visibility::Hidden {
                continue;
            }
            let segments = meshes
                .get(&mesh.0)
                .and_then(|m| m.indices())
                .map_or(0, |i| i.len() / 6);
            if trails
                .get(&material.0)
                .is_some_and(|m| m.extension.clearance.stream.z == 3.)
            {
                smoke += segments;
            } else {
                dust += segments;
            }
        }
        let _ = element.set_attribute("data-smoke-segments", &smoke.to_string());
        let _ = element.set_attribute("data-dust-segments", &dust.to_string());
        let _ = element.set_attribute("data-clouds", &settings.drawn.to_string());
        let _ = element.set_attribute(
            "data-preparing-effects",
            &preparing.iter().count().to_string(),
        );
    }
    if ready.frames.load(Ordering::Relaxed) >= 3 {
        for entity in &preparing {
            commands.entity(entity).despawn();
        }
    }
}
