//! Rendering and tests for the shared typed collision-scene observations.
pub use reverserally_engine::session::scene::Scene;
#[cfg(test)]
use serde_json::Value;

#[cfg(feature = "graphics")]
pub mod render {
    use super::*;
    use bevy::prelude::*;

    fn crew_mesh() -> Mesh {
        let mut person = Mesh::from(Capsule3d::new(0.3, 0.8));
        // Separate crown and body colours while retaining smooth normals.
        person.duplicate_vertices();
        let colors: Vec<_> = person
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .unwrap()
            .as_float3()
            .unwrap()
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|triangle| {
                let color = if triangle.iter().all(|p| p[1] >= 0.6) {
                    Color::srgb(0.58, 0.60, 0.)
                } else {
                    Color::srgb(0.08, 0.08, 0.08)
                }
                .to_linear()
                .to_f32_array();
                [color; 3]
            })
            .collect();
        person.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
        // Match the GR1 crew's apparent size while retaining capsule proportions.
        // Native member centres sit 0.7 above their foot points.
        let scale = 1.33;
        person
            .scaled_by(Vec3::splat(scale))
            .translated_by(Vec3::Y * (0.7 * (scale - 1.)))
    }

    #[derive(Component, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
    pub enum Moving {
        Object(usize),
        Crew(usize, usize),
        Effect(usize),
    }

    impl Moving {
        pub fn rotation(&self, scene: &Scene, previous: Option<&Scene>, alpha: f32) -> Quat {
            let Self::Object(id) = self else {
                return Quat::IDENTITY;
            };
            let Some(o) = scene
                .objects
                .iter()
                .find(|o| o.id == *id && matches!(o.kind, 174 | 178))
            else {
                return Quat::IDENTITY;
            };
            let before = previous
                .filter(|p| p.generation == scene.generation && p.tick < scene.tick)
                .and_then(|p| p.objects.iter().find(|b| b.id == *id && b.kind == o.kind));
            let alpha = alpha.clamp(0., 1.);
            if o.kind == 174 {
                // Reflected world Z. A zero tilt also covers older upright
                // blue cones. Slerp across the wrap at +/- pi.
                let tumble = |[x, angle, z]: [f64; 3]| {
                    Quat::from_scaled_axis(Vec3::new((-z * angle) as f32, 0., (-x * angle) as f32))
                };
                let now = tumble(o.axis);
                return before.map_or(now, |b| tumble(b.axis).slerp(now, alpha));
            }
            let mut bend = o.axis;
            if let Some(before) = before {
                for i in [0, 2] {
                    bend[i] = before.axis[i] + (bend[i] - before.axis[i]) * f64::from(alpha);
                }
            }
            Quat::from_scaled_axis(Vec3::new(-bend[2] as f32, 0., -bend[0] as f32))
        }

        fn position(&self, scene: &Scene, track: Option<&crate::track::Asset>) -> Option<[f64; 3]> {
            match self {
                Self::Object(id) => scene.objects.iter().find(|o| o.id == *id).map(|o| {
                    let mut position = o.position;
                    if o.kind == 36 {
                        // Native cones settle onto terrain on the first physics tick.
                        // Display their ground height before GO without editing the world.
                        if scene.tick == 0
                            && let Some(track) = track
                        {
                            position[1] =
                                f64::from(track.height(position[0] as f32, position[2] as f32));
                        }
                        position[1] += 0.85;
                    }
                    position
                }),
                Self::Crew(id, member) => scene
                    .pits
                    .iter()
                    .find(|p| p.id == *id)
                    .and_then(|p| p.members.get(*member).copied()),
                Self::Effect(id) => scene
                    .effects
                    .iter()
                    .find(|e| e.id == *id)
                    .map(|e| e.position),
            }
        }

        pub fn translation(
            &self,
            scene: &Scene,
            previous: Option<&Scene>,
            alpha: f32,
            track: Option<&crate::track::Asset>,
        ) -> Option<Vec3> {
            let mut position = self.position(scene, track)?;
            // Ring slots can be reused: effects retain their exact current snapshot.
            if !matches!(self, Self::Effect(_))
                && let Some(previous) = previous
                && previous.generation == scene.generation
                && previous.tick < scene.tick
                && let Some(before) = self.position(previous, track)
            {
                let alpha = alpha.clamp(0., 1.) as f64;
                for i in 0..3 {
                    position[i] = before[i] + (position[i] - before[i]) * alpha;
                }
            }
            Some(Vec3::new(
                position[0] as f32,
                position[1] as f32,
                -position[2] as f32,
            ))
        }
    }

    pub fn spawn(
        commands: &mut Commands,
        meshes: &mut Assets<Mesh>,
        materials: &mut Assets<StandardMaterial>,
        scene: &Scene,
        track: &crate::track::Asset,
    ) {
        let person = meshes.add(crew_mesh());
        let effect = meshes.add(Sphere::new(0.13));
        let mut cones = Vec::new();
        let mut gr2_moving = Vec::new();
        let crew = materials.add(StandardMaterial {
            reflectance: 0.,
            perceptual_roughness: 1.,
            ..default()
        });
        let particle = materials.add(Color::srgb(0.7, 0.7, 0.75));
        let mut gr2_meshes = std::collections::BTreeMap::new();
        let style_of = |o: &reverserally_engine::session::scene::Object| {
            if o.kind == 174 {
                track
                    .objects
                    .get(o.id)
                    .filter(|p| p.kind == 174 && p.auxiliary < 4)
                    .map_or(3, |p| p.auxiliary)
            } else {
                0
            }
        };
        for o in scene.objects.iter().filter(|o| matches!(o.kind, 174 | 178)) {
            let kind = o.kind;
            let style = style_of(o);
            if gr2_meshes.contains_key(&(kind, style)) {
                continue;
            }
            let mut primitives = Vec::new();
            reverserally_engine::gr2_objects::generate(
                &reverserally_engine::scenery_native::Object {
                    kind,
                    style,
                    position: [0.; 3],
                    axis: [0., 0., 1.],
                },
                &mut primitives,
            )
            .expect("GR2 moving scenery recipe");
            gr2_meshes.insert(
                (kind, style),
                // These moving GR2 recipes use explicit RGB paints only.
                meshes.add(crate::scenery::gallery_mesh(primitives, &[[0; 3]; 256])),
            );
        }
        for o in &scene.objects {
            if o.kind == 36 {
                let mesh = {
                    let style = track.gr1_moving_styles.get(&o.id).copied().unwrap_or(0);
                    let mut primitives = reverserally_engine::scenery_native::generate(
                        &reverserally_engine::scenery_native::Terrain {
                            world_size: 200.,
                            heights: vec![0; 4096],
                            water_level: 0.,
                        },
                        &[reverserally_engine::scenery_native::Object {
                            kind: 36,
                            style,
                            position: [100., 0., 100.],
                            axis: o.axis.map(|v| v as f32),
                        }],
                    )
                    .expect("GR1 moving cone recipe");
                    for p in &mut primitives {
                        let n = if p.shape == "box" { 1 } else { p.points.len() };
                        for v in &mut p.points[..n] {
                            v[0] -= 100.;
                            v[1] -= 0.85;
                            v[2] -= 100.;
                        }
                    }
                    let fallback = [[128; 3]; 256];
                    let palette = track
                        .scenery
                        .as_ref()
                        .map_or(fallback.as_slice(), |s| s.palette());
                    meshes.add(crate::scenery::gallery_mesh(primitives, palette))
                };
                cones.push(
                    commands
                        .spawn((
                            Mesh3d(mesh),
                            Transform::from_translation(
                                Moving::Object(o.id)
                                    .translation(scene, None, 1., Some(track))
                                    .unwrap(),
                            ),
                            Moving::Object(o.id),
                            Visibility::Inherited,
                        ))
                        .id(),
                );
            } else if let Some(mesh) = gr2_meshes.get(&(o.kind, style_of(o))) {
                gr2_moving.push(
                    commands
                        .spawn((
                            Mesh3d(mesh.clone()),
                            Transform::default(),
                            Moving::Object(o.id),
                        ))
                        .id(),
                );
            }
        }
        // Moving cones share the static cones' colour-preserving paint.
        crate::scenery::stand_lighting::insert_paint(
            commands,
            crate::scenery::scenery_material(false),
            cones,
        );
        crate::scenery::stand_lighting::insert_paint(
            commands,
            StandardMaterial {
                cull_mode: None,
                ..default()
            },
            gr2_moving,
        );
        for p in &scene.pits {
            for member in 0..8 {
                commands.spawn((
                    Mesh3d(person.clone()),
                    MeshMaterial3d(crew.clone()),
                    Transform::default(),
                    Moving::Crew(p.id, member),
                ));
            }
        }
        for id in 0..256 {
            commands.spawn((
                Mesh3d(effect.clone()),
                MeshMaterial3d(particle.clone()),
                Transform::default(),
                Visibility::Hidden,
                Moving::Effect(id),
            ));
        }
    }
    pub fn update(
        sim: NonSend<crate::simulation::Simulation>,
        view: Res<crate::render_shared::ViewState>,
        track: Res<crate::track::View>,
        mut entities: Query<(&Moving, &mut Transform, &mut Visibility)>,
    ) {
        #[cfg(feature = "ai-profile")]
        let _profile = reverserally_engine::ai_profile::CpuScope::new("scene_transforms");
        let predicted = sim.network.as_ref().and_then(|n| n.predicted_scenes());
        for (entity, mut transform, mut visible) in &mut entities {
            // Native effect slots retain authoritative lifetime/identity;
            // only persistent movable objects use the predicted scene pair.
            let predicted = predicted.filter(|_| !matches!(entity, Moving::Effect(_)));
            let Some(scene) = predicted.map(|p| p.0).or(sim.bridge.scene.as_ref()) else {
                continue;
            };
            let position = entity.translation(
                scene,
                predicted
                    .map(|p| p.1)
                    .or(sim.bridge.scene_previous.as_ref()),
                view.render_alpha(&sim),
                track.asset.as_ref(),
            );
            *visible = if position.is_some() {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            };
            if let Some(position) = position {
                transform.rotation = entity.rotation(
                    scene,
                    predicted
                        .map(|p| p.1)
                        .or(sim.bridge.scene_previous.as_ref()),
                    view.render_alpha(&sim),
                );
                if let Moving::Object(id) = entity
                    && let Some(p) = track.asset.as_ref().and_then(|t| t.objects.get(*id))
                    && p.kind == 174
                {
                    transform.rotation *=
                        Quat::from_rotation_y(p.heading - std::f32::consts::FRAC_PI_2);
                }
                transform.translation = sim
                    .network
                    .as_ref()
                    .filter(|_| predicted.is_some())
                    .map_or(position, |n| n.visual_scene_position(entity, position));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample(tick: u64, x: f64) -> Value {
        json!({"schema":"collision-scene-v1","generation":2,"tick":tick,
            "objects":[{"id":6,"kind":36,"position":[x,2,3],"axis":[1,0,0]}],
            "pits":[{"id":0,"members":vec![[x,4.,5.];8]}],
            "effects":[{"id":0,"position":[x,6,7],"lifetime":20}]})
    }

    #[test]
    fn interpolation_pair_requires_last_tick_and_same_identities() {
        let scene = Scene::parse(&sample(20, 10.), 2, 20).unwrap();
        assert!(scene.previous(&sample(19, 9.)).is_ok());
        assert!(scene.previous(&sample(12, 2.)).is_err());
        let mut previous = sample(19, 9.);
        previous["generation"] = json!(1);
        assert!(scene.previous(&previous).is_err());
        previous = sample(19, 9.);
        previous["objects"][0]["id"] = json!(7);
        assert!(scene.previous(&previous).is_err());
        let initial = Scene::parse(&sample(0, 10.), 2, 0).unwrap();
        assert!(initial.previous(&sample(0, 10.)).is_ok());
    }

    #[cfg(feature = "graphics")]
    #[test]
    fn cone_tumble_interpolates_across_pi_and_older_poses_stay_upright() {
        use bevy::prelude::Vec3;
        let mut value = sample(20, 10.);
        value["objects"][0]["kind"] = json!(174);
        value["objects"][0]["axis"] = json!([0., -3., 1.]);
        let scene = Scene::parse(&value, 2, 20).unwrap();
        let marker = render::Moving::Object(6);
        let mut previous = scene.clone();
        previous.tick = 19;
        previous.objects[0].axis[1] = 3.;
        let tip = marker.rotation(&scene, Some(&previous), 0.5) * Vec3::Y;
        assert!(tip.distance(-Vec3::Y) < 1e-5);
        previous.objects[0].axis = [0.6, 0., 0.8];
        assert_eq!(marker.rotation(&previous, None, 1.) * Vec3::Y, Vec3::Y);
        previous.generation = 1;
        assert_eq!(
            marker.rotation(&scene, Some(&previous), 0.),
            marker.rotation(&scene, None, 1.)
        );
    }

    #[cfg(feature = "graphics")]
    #[test]
    fn bollard_rotation_interpolates_at_its_fixed_root_and_resets_on_seek() {
        use bevy::prelude::Vec3;
        let mut value = sample(20, 10.);
        value["objects"][0]["kind"] = json!(178);
        value["objects"][0]["axis"] = json!([0., 0., 1.4]);
        let scene = Scene::parse(&value, 2, 20).unwrap();
        let mut previous = scene.clone();
        previous.tick = 19;
        previous.objects[0].axis = [0.; 3];
        let marker = render::Moving::Object(6);
        for alpha in [0., 0.25, 0.5, 1.] {
            assert_eq!(
                marker.translation(&scene, Some(&previous), alpha, None),
                Some(Vec3::new(10., 2., -3.))
            );
            let tip = marker.rotation(&scene, Some(&previous), alpha) * Vec3::Y;
            let angle = 1.4 * alpha;
            assert!((tip - Vec3::new(0., angle.cos(), -angle.sin())).length() < 1e-6);
        }
        previous.generation = 1;
        assert_eq!(
            marker.rotation(&scene, Some(&previous), 0.),
            marker.rotation(&scene, None, 1.)
        );
    }

    #[cfg(feature = "graphics")]
    #[test]
    fn moving_entities_interpolate_without_mutating_scene_or_blending_effect_slots() {
        use bevy::prelude::Vec3;
        use render::Moving;
        let scene = Scene::parse(&sample(20, 10.), 2, 20).unwrap();
        let mut previous = scene.previous(&sample(19, 6.)).unwrap();
        let before = serde_json::to_value(&scene).unwrap();
        for alpha in [0., 0.25, 0.5, 1.] {
            assert_eq!(
                Moving::Object(6).translation(&scene, Some(&previous), alpha, None),
                Some(Vec3::new(6. + 4. * alpha, 2.85, -3.))
            );
            assert_eq!(
                Moving::Crew(0, 7).translation(&scene, Some(&previous), alpha, None),
                Some(Vec3::new(6. + 4. * alpha, 4., -5.))
            );
            assert_eq!(
                Moving::Effect(0).translation(&scene, Some(&previous), alpha, None),
                Some(Vec3::new(10., 6., -7.))
            );
        }
        previous.generation = 1;
        assert_eq!(
            Moving::Object(6).translation(&scene, Some(&previous), 0., None),
            Some(Vec3::new(10., 2.85, -3.))
        );
        assert_eq!(
            Moving::Effect(1).translation(&scene, Some(&previous), 0., None),
            None
        );
        assert_eq!(before, serde_json::to_value(&scene).unwrap());
    }
    #[cfg(feature = "graphics")]
    #[test]
    fn sparse_network_scenes_interpolate_crew_and_cones_but_not_reused_effect_slots() {
        use bevy::prelude::Vec3;
        use render::Moving;
        let scene = Scene::parse(&sample(24, 10.), 2, 24).unwrap();
        let previous = Scene::parse(&sample(20, 6.), 2, 20).unwrap();
        assert_eq!(
            Moving::Crew(0, 0).translation(&scene, Some(&previous), 0.5, None),
            Some(Vec3::new(8., 4., -5.))
        );
        assert_eq!(
            Moving::Object(6).translation(&scene, Some(&previous), 0.5, None),
            Some(Vec3::new(8., 2.85, -3.))
        );
        assert_eq!(
            Moving::Effect(0).translation(&scene, Some(&previous), 0.5, None),
            Some(Vec3::new(10., 6., -7.))
        );
    }
    #[test]
    fn scene_checks_generation_identity_and_complete_members() {
        let value = json!({"schema":"collision-scene-v1","generation":2,"tick":10,
            "objects":[{"id":6,"kind":36,"position":[1,2,3],"axis":[1,0,0]}],"pits":[],"effects":[]});
        let mut scene = Scene::parse(&value, 2, 10).unwrap();
        assert!(Scene::parse(&value, 1, 10).is_err());
        let mut next = value.clone();
        next["tick"] = json!(11);
        next["objects"][0]["id"] = json!(7);
        assert!(scene.apply(&next, 11).is_err());
        next["objects"][0]["id"] = json!(6);
        scene.apply(&next, 11).unwrap();
        next["pits"] = json!([{"id":0,"members":[[0,0,0]]}]);
        assert!(Scene::parse(&next, 2, 11).is_err());
    }
}
