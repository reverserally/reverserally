//! Presentation-only rear warning lamps. Short staggered flashes bound the
//! simultaneous rain-light count. Brake demand holds the same light on.
use bevy::prelude::*;
use reverserally_engine::{local_water::WheelWater, session::observation::State};

const PERIOD: u64 = 70;
const ON_TICKS: u64 = 12;
const RANGE: f32 = 7.5;
const INTENSITY: f32 = 250_000.;
const INNER: f32 = 25_f32.to_radians();
const OUTER: f32 = 55_f32.to_radians();

#[derive(Component)]
pub struct RainLight {
    slot: usize,
    position: Vec3,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sample {
    pub origin: Vec3,
    pub direction: Vec3,
    pub strength: f32,
}
impl Sample {
    pub fn at(self, position: Vec3) -> f32 {
        if self.strength == 0. {
            return 0.;
        }
        let delta = position - self.origin;
        let squared = delta.length_squared();
        if squared >= RANGE * RANGE {
            return 0.;
        }
        let cosine = delta.dot(self.direction) / squared.max(0.0001).sqrt();
        let cone = ((cosine - OUTER.cos()) / (INNER.cos() - OUTER.cos())).clamp(0., 1.);
        self.strength * cone * (1. - squared / (RANGE * RANGE)).powi(2) / (1. + squared * 0.12)
    }
}

#[derive(Resource, Default)]
pub struct Samples(pub [Sample; crate::bridge::MAX_PLAYERS]);

fn flashing(tick: u64, slot: usize) -> bool {
    (tick % PERIOD + slot as u64 * 29) % PERIOD < ON_TICKS
}

fn spraying(state: &State, water: WheelWater) -> bool {
    let v = &state.values;
    v[3].hypot(v[5]) >= 6.
        && (2..4).any(|wheel| {
            v[20 + wheel] > 0.001 && water.paved[wheel] && water.wetness[wheel] >= 0.25
        })
}

pub fn spawn(commands: &mut Commands, car: Entity, slot: usize, position: Vec3) {
    commands.spawn((
        RainLight { slot, position },
        ChildOf(car),
        SpotLight {
            color: Color::srgb(1., 0.012, 0.002),
            intensity: 0.,
            range: RANGE,
            radius: 0.06,
            inner_angle: INNER,
            outer_angle: OUTER,
            shadow_maps_enabled: false,
            contact_shadows_enabled: false,
            ..default()
        },
        Transform::from_translation(position).looking_to(Vec3::new(0., -0.2, -1.), Vec3::Y),
        Visibility::Hidden,
    ));
}

pub fn update(
    graphics: Res<crate::graphics::Settings>,
    sim: NonSend<crate::simulation::Simulation>,
    cars: Query<(&crate::render_shared::Car, &Transform, &Visibility), Without<RainLight>>,
    mut lamps: Query<(&RainLight, &mut SpotLight, &mut Visibility)>,
    mut samples: ResMut<Samples>,
) {
    let mut poses = [None; crate::bridge::MAX_PLAYERS];
    for (car, pose, visibility) in &cars {
        if *visibility != Visibility::Hidden {
            poses[car.0] = Some(*pose);
        }
    }
    samples.0.fill(Sample::default());
    for (lamp, mut light, mut visible) in &mut lamps {
        let pose = poses[lamp.slot];
        let enabled = pose.is_some()
            && lamp.slot < sim.current.count
            && ((graphics.brake_lights && sim.current.braking[lamp.slot])
                || (spraying(
                    &sim.current.cars[lamp.slot],
                    sim.current.wheel_water[lamp.slot],
                ) && flashing(sim.current.source_tick, lamp.slot)));
        let strength = if enabled { 1. } else { 0. };
        visible.set_if_neq(if enabled {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        let intensity = INTENSITY * strength;
        if light.intensity != intensity {
            light.intensity = intensity;
        }
        if let Some(pose) = pose.filter(|_| enabled) {
            samples.0[lamp.slot] = Sample {
                origin: pose.transform_point(lamp.position),
                direction: pose.rotation * Vec3::new(0., -0.2, -1.).normalize(),
                strength,
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    #[test]
    fn rain_light_pose_flash_pause_and_seek_preserve_the_complete_world() {
        use bevy::ecs::system::RunSystemOnce;
        let fixture = crate::test_fixture::Fixture::new();
        let (bridge, ready) = crate::bridge::Bridge::start(
            &fixture.0,
            serde_json::json!({"roster":fixture.0.join("roster.json"), "track":fixture.0.join("test.trk"), "palette":fixture.0.join("test.pal"), "no_scenery":true}),
        ).unwrap();
        let mut sim = crate::simulation::Simulation::new(
            bridge, ready, &fixture.0.join("unused"),
            serde_json::json!({"recording":"off","points":reverserally_engine::settings::Points::default()}), None, None,
        ).unwrap();
        sim.current.cars[0].values[3] = 20.;
        sim.current.cars[0].values[22] = 1.;
        sim.current.wheel_water[0] = WheelWater {
            wetness: [0.75; 4],
            paved: [true; 4],
        };
        let before = sim.bridge.world().unwrap().fields();
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, TransformPlugin));
        app.insert_non_send(sim);
        app.insert_resource(Samples::default());
        app.insert_resource(
            crate::Args::try_parse_from(["game"])
                .unwrap()
                .graphics_settings(),
        );
        let car = app
            .world_mut()
            .spawn((
                crate::render_shared::Car(0),
                Transform::default(),
                Visibility::Inherited,
            ))
            .id();
        let position = Vec3::new(0., 0.4, -2.);
        app.world_mut()
            .run_system_once(move |mut commands: Commands| {
                spawn(&mut commands, car, 0, position);
            })
            .unwrap();
        let lamp = app.world().get::<Children>(car).unwrap()[0];
        assert!(app.world().get::<Mesh3d>(lamp).is_none());
        assert!(
            app.world()
                .get::<MeshMaterial3d<StandardMaterial>>(lamp)
                .is_none()
        );
        for (tick, on) in [(4, true), (30, false), (74, true), (4, true)] {
            let pose = Transform::from_xyz(30., 2., -40.).with_rotation(Quat::from_rotation_y(1.3));
            app.world_mut().entity_mut(car).insert(pose);
            app.world_mut()
                .non_send_mut::<crate::simulation::Simulation>()
                .current
                .source_tick = tick;
            app.world_mut().run_system_once(update).unwrap();
            app.update();
            let world = app.world_mut();
            let light = world.get::<SpotLight>(lamp).unwrap();
            assert_eq!(light.intensity > 0., on);
            assert!(!light.shadow_maps_enabled && !light.contact_shadows_enabled);
            assert_eq!(
                *world.get::<Visibility>(lamp).unwrap(),
                if on {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                }
            );
            let sample = world.resource::<Samples>().0[0];
            if on {
                assert!(sample.origin.distance(pose.transform_point(position)) < 1e-5);
                let actual = world.get::<GlobalTransform>(lamp).unwrap();
                assert!(sample.origin.distance(actual.translation()) < 1e-5);
                assert!(sample.direction.dot(*actual.forward()) > 0.999);
            }
            world.run_system_once(update).unwrap();
            assert_eq!(world.resource::<Samples>().0[0], sample);
            assert_eq!(
                world
                    .non_send::<crate::simulation::Simulation>()
                    .bridge
                    .world()
                    .unwrap()
                    .fields(),
                before
            );
            assert_eq!(world.get::<Children>(car).unwrap().len(), 1);
        }
        // Braking holds the light on without wetness, wheel load, motion or flash timing.
        for (tick, braking, option, wet, visible, on) in [
            (30, true, true, false, true, true),
            (31, true, true, false, true, true),
            (32, false, true, false, true, false),
            (33, true, false, false, true, false),
            (4, false, false, true, true, true),
            (30, true, true, true, true, true),
            (30, true, true, false, false, false),
        ] {
            let world = app.world_mut();
            world
                .resource_mut::<crate::graphics::Settings>()
                .brake_lights = option;
            *world.get_mut::<Visibility>(car).unwrap() = if visible {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            };
            {
                let mut sim = world.non_send_mut::<crate::simulation::Simulation>();
                sim.current.source_tick = tick;
                sim.current.braking[0] = braking;
                sim.current.cars[0].values = [0.; 25];
                sim.current.wheel_water[0] = WheelWater::default();
                if wet {
                    sim.current.cars[0].values[3] = 20.;
                    sim.current.cars[0].values[22] = 1.;
                    sim.current.wheel_water[0] = WheelWater {
                        wetness: [0.75; 4],
                        paved: [true; 4],
                    };
                }
            }
            world.run_system_once(update).unwrap();
            assert_eq!(world.get::<SpotLight>(lamp).unwrap().intensity > 0., on);
            assert_eq!(world.resource::<Samples>().0[0].strength > 0., on);
            assert_eq!(
                world
                    .non_send::<crate::simulation::Simulation>()
                    .bridge
                    .world()
                    .unwrap()
                    .fields(),
                before
            );
        }
    }
}
