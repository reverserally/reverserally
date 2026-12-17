//! Sample race lighting and update bounded scene shadows.
use super::*;

#[derive(Component)]
#[require(ShadowCoverage)]
pub struct RaceSun;

#[derive(Component, Default)]
pub struct ShadowCoverage(Option<Bounds>);

pub fn configure_shadows(app: &mut App) {
    use bevy::light::SimulationLightSystems;
    app.add_systems(
        PostUpdate,
        stabilize_shadow_cascades
            .after(SimulationLightSystems::UpdateDirectionalLightCascades)
            .before(SimulationLightSystems::UpdateLightFrusta),
    );
}

pub(super) fn stabilize_shadow_cascades(
    map: Res<DirectionalLightShadowMap>,
    cameras: Query<Entity, With<FollowCamera>>,
    mut suns: Query<
        (
            &GlobalTransform,
            &DirectionalLight,
            &ShadowCoverage,
            &mut bevy::light::Cascades,
        ),
        With<RaceSun>,
    >,
) {
    for (transform, light, coverage, mut cascades) in &mut suns {
        if !light.shadow_maps_enabled {
            continue;
        }
        let Some(bounds) = coverage.0 else {
            continue;
        };
        let cascade = bounds.cascade(transform.rotation(), map.size);
        for camera in &cameras {
            cascades.cascades.insert(camera, vec![cascade.clone()]);
        }
    }
}

pub fn light_transform(direction: [f32; 3]) -> Transform {
    Transform::from_translation(Vec3::from_array(direction)).looking_at(Vec3::ZERO, Vec3::Y)
}

pub fn check_lighting(world: &mut World) {
    use bevy::ecs::system::RunSystemOnce;
    world.run_system_once(update_lighting).unwrap();
}

pub fn update_lighting(
    sim: NonSend<Simulation>,
    mut sun: Query<(&mut DirectionalLight, &mut Transform), With<RaceSun>>,
    mut ambient: ResMut<GlobalAmbientLight>,
    mut background: ResMut<ClearColor>,
) {
    // Source ticks survive checkpoint continuation, replay seeking and live rewind.
    // 100 Hz lighting stays fixed while paused and requires no wall-clock history.
    let sample = sim.light().weather(sim.current.weather);
    for (mut light, mut transform) in &mut sun {
        let color = Color::srgb(sample.color[0], sample.color[1], sample.color[2]);
        if light.color != color || light.illuminance != sample.illuminance {
            light.color = color;
            light.illuminance = sample.illuminance;
        }
        transform.set_if_neq(light_transform(sample.direction));
    }
    let color = Color::srgb(
        sample.ambient_color[0],
        sample.ambient_color[1],
        sample.ambient_color[2],
    );
    if ambient.color != color || ambient.brightness != sample.ambient {
        ambient.color = color;
        ambient.brightness = sample.ambient;
    }
    let color = Color::srgb(sample.sky[0], sample.sky[1], sample.sky[2]);
    if background.0 != color {
        background.0 = color;
    }
}

#[cfg(test)]
#[test]
pub fn lighting_renderer_follows_source_ticks_without_mutating_the_world() {
    use bevy::ecs::system::RunSystemOnce;
    use serde_json::json;
    let fixture = crate::test_support::Fixture::new();
    let (bridge, ready) = reverserally_core::bridge::Bridge::start(
        &fixture.0,
        json!({
            "roster":fixture.0.join("roster.json"), "track":fixture.0.join("test.trk"),
            "palette":fixture.0.join("test.pal"), "no_scenery":true
        }),
    )
    .unwrap();
    let mut sim = Simulation::new(
        bridge,
        ready,
        &fixture.0.join("unused"),
        json!({"recording":"off","points":reverserally_engine::settings::Points::default()}),
        None,
        None,
    )
    .unwrap();

    sim.lighting.cycle_minutes = 1;
    let before = sim.bridge.world().unwrap().fields();
    let mut world = World::new();
    world.insert_non_send(sim);
    world.insert_resource(GlobalAmbientLight::default());
    world.insert_resource(ClearColor(Color::BLACK));
    let sun = world
        .spawn((RaceSun, DirectionalLight::default(), Transform::default()))
        .id();
    for tick in [0, 1500, 3000, 4500, 6000, 1500, 0] {
        world.non_send_mut::<Simulation>().current.source_tick = tick;
        world.run_system_once(update_lighting).unwrap();
        let expected = world.non_send::<Simulation>().lighting.sample(tick, 0.);
        assert_eq!(
            world.get::<DirectionalLight>(sun).unwrap().illuminance,
            expected.illuminance
        );
        assert_eq!(
            *world.get::<Transform>(sun).unwrap(),
            light_transform(expected.direction)
        );
        assert_eq!(
            world.resource::<GlobalAmbientLight>().brightness,
            expected.ambient
        );
        assert_eq!(
            world
                .non_send::<Simulation>()
                .bridge
                .world()
                .unwrap()
                .fields(),
            before
        );
        let paused = *world.get::<Transform>(sun).unwrap();
        world.run_system_once(update_lighting).unwrap();
        assert_eq!(*world.get::<Transform>(sun).unwrap(), paused);
    }
}

pub fn update_shadows(
    scene: Res<ShadowScene>,
    graphics: Res<Graphics>,
    camera: Single<&Transform, With<FollowCamera>>,
    cars: Query<&Transform, With<Car>>,
    mut sun: Single<(&mut CascadeShadowConfig, &mut ShadowCoverage), With<RaceSun>>,
) {
    if !graphics.shadow_maps() {
        return;
    }
    let Some(first) = cars.iter().next() else {
        return;
    };
    let mut bounds = scene.0.map(|bounds| bounds.padded(16.)).unwrap_or(Bounds(
        first.translation - Vec3::splat(16.),
        first.translation + Vec3::splat(16.),
    ));
    for car in &cars {
        bounds.include(car.translation - Vec3::splat(4.));
        bounds.include(car.translation + Vec3::splat(4.));
    }
    // Cars inside this fixed envelope never refit the texture. Include unusual
    // airborne/outside poses without depending on playback direction or history.
    *sun.0 = bounds.shadows(&camera);
    sun.1.0 = scene.0.map(|_| bounds);
}

// Flip physics Z at the presentation boundary: +X is screen-right and +Z up.
// Mesh-local +Z is forward; positive pitch raises its nose.
