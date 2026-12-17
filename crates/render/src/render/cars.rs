//! Interpolate car poses and presentation-only visibility/materials.
use super::*;
use bevy::light::NotShadowCaster;
#[cfg(test)]
use reverserally_core::bridge::State;
#[cfg(test)]
pub use reverserally_core::render_shared::pose;
pub use reverserally_core::render_shared::{
    CarPaint, ai_driven, car_appearance, displayed_pose, shown_before_passing,
};

pub type CarDisplayQuery<'w, 's> = Query<
    'w,
    's,
    (
        &'static Car,
        &'static mut Transform,
        &'static mut Visibility,
        Option<
            &'static reverserally_core::car::GhostMaterials<
                reverserally_core::car_lighting::Material,
            >,
        >,
        Option<&'static Children>,
    ),
>;

/// Car meshes whose shadow tag follows the car's fade. Sphere tyres and SD
/// heads are left out: their shadow spheres cast for them.
type FadingCasters<'w, 's> = Query<
    'w,
    's,
    Has<NotShadowCaster>,
    (
        With<MeshMaterial3d<reverserally_core::car_lighting::Material>>,
        Without<reverserally_core::car::RoundPart>,
    ),
>;

/// Rendering alone decides visibility; collision flags and physics stay intact.
pub fn display_cars(
    mut commands: Commands,
    sim: NonSend<Simulation>,
    view: Res<ViewState>,
    mut cars: CarDisplayQuery<'_, '_>,
    mut standard: ResMut<Assets<reverserally_core::car_lighting::Material>>,
    shadow_casters: FadingCasters<'_, '_>,
    graphics: Option<Res<Graphics>>,
) {
    // Cars cast shadow-map shadows only with Full car shadows, whatever the
    // scenery's mode asks of the sun.
    let cast =
        graphics.is_none_or(|g| g.car_shadow_mode == reverserally_core::graphics::ShadowMode::Full);
    #[cfg(feature = "ai-profile")]
    let _profile = reverserally_engine::ai_profile::CpuScope::new("car_transforms");
    let alpha = view.render_alpha(&sim);
    let poses: [Transform; reverserally_core::bridge::MAX_PLAYERS] = std::array::from_fn(|i| {
        if i >= sim.current.count {
            return Transform::default();
        }
        displayed_pose(&sim, i, alpha)
    });
    for (car, mut transform, mut visibility, handles, children) in &mut cars {
        let nearest_human = (0..sim.current.count)
            .filter(|&i| !sim.bridge.ai[i] && sim.current.controllers[i] == 0)
            .map(|i| poses[car.0].translation.distance(poses[i].translation))
            .fold(f32::INFINITY, f32::min);
        let (opacity, paint) = car_appearance(&sim, car.0, nearest_human, true);
        let alpha_mode = if paint == CarPaint::Opaque {
            AlphaMode::Opaque
        } else {
            AlphaMode::Blend
        };
        let write_ghost_depth = paint == CarPaint::Blended;
        *visibility = if opacity == 0. {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
        // Shadow maps discard blended casters at a fixed alpha threshold.
        // Match lap ghosts instead, and restore casting when collisions return.
        // Lamp meshes already own their shadow tags and are left alone, as are
        // tyres and heads: their shadow spheres cast for them.
        for child in children.into_iter().flat_map(|c| c.iter()) {
            let no_shadow = alpha_mode == AlphaMode::Blend || !cast;
            if let Ok(excluded) = shadow_casters.get(child)
                && excluded != no_shadow
            {
                if no_shadow {
                    commands.entity(child).insert(NotShadowCaster);
                } else {
                    commands.entity(child).remove::<NotShadowCaster>();
                }
            }
        }
        // A mutable asset dereference emits Modified even without a value change.
        // Check first so steady opacity does not rebuild GPU material bindings.
        for handle in handles.into_iter().flat_map(|h| &h.0) {
            if standard.get(handle).is_some_and(|m| {
                m.base.base_color.alpha() != opacity
                    || m.base.alpha_mode != alpha_mode
                    || m.extension.write_ghost_depth != write_ghost_depth
            }) && let Some(mut material) = standard.get_mut(handle)
            {
                material.base.base_color = material.base.base_color.with_alpha(opacity);
                material.base.alpha_mode = alpha_mode;
                material.extension.write_ghost_depth = write_ghost_depth;
            }
        }
        *transform = poses[car.0];
    }
}

pub fn spin_wheels(
    sim: NonSend<Simulation>,
    view: Res<ViewState>,
    cars: Query<&Car>,
    mut wheels: Query<(
        &reverserally_core::car::SpinningWheel,
        &ChildOf,
        &mut Transform,
    )>,
) {
    let alpha = if sim.previous.source_tick == sim.current.source_tick {
        1.
    } else {
        view.render_alpha(&sim)
    };
    for (wheel, parent, mut transform) in &mut wheels {
        let Ok(car) = cars.get(parent.parent()) else {
            continue;
        };
        let Some(history) = sim.trails.get(car.0) else {
            continue;
        };
        let rotation = Quat::from_rotation_x(history.wheel_motion.angle(wheel.0, alpha));
        if transform.rotation != rotation {
            transform.rotation = rotation;
        }
    }
}

pub fn update_polygon_lights(
    sim: NonSend<Simulation>,
    graphics: Res<Graphics>,
    cars: Query<(&Car, &Children)>,
    lamps: Query<(
        &reverserally_visual::car_visual::PolygonLight,
        &MeshMaterial3d<reverserally_core::car_lighting::Material>,
    )>,
    mut materials: ResMut<Assets<reverserally_core::car_lighting::Material>>,
) {
    let headlights = if graphics.headlights {
        sim.light().headlights
    } else {
        0.
    };
    for (car, children) in &cars {
        for child in children.iter() {
            let Ok((light, handle)) = lamps.get(child) else {
                continue;
            };
            reverserally_core::car_lighting::set_polygon_emission(
                &mut materials,
                &handle.0,
                light.0,
                headlights,
                graphics.brake_lights && sim.current.braking[car.0],
            );
        }
    }
}

/// Standard tyres sit on the drawn terrain under each wheel, as GeneRally's sit
/// on the ground its physics found there. Observations carry no wheel heights,
/// so replays match; scenery decks and ramps are not sampled.
pub fn ground_tyres(
    mut commands: Commands,
    view: Option<Res<reverserally_core::track::View>>,
    cars: Query<
        Entity,
        (
            With<reverserally_core::car::RealSpheres>,
            Without<reverserally_core::car::TyreGround>,
        ),
    >,
) {
    if cars.is_empty() {
        return;
    }
    let Some(asset) = view.as_ref().and_then(|view| view.asset.as_ref()) else {
        return;
    };
    let heights: std::sync::Arc<[u8]> = asset.heights.clone().into();
    let size = asset.world_size;
    let ground = reverserally_core::car::TyreGround(std::sync::Arc::new(move |p: Vec3| {
        reverserally_core::tyre_trails::GroundHeight {
            heights: &heights,
            size,
        }
        .height(p.x, -p.z)
    }));
    for car in &cars {
        commands.entity(car).insert(ground.clone());
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// HD wheel radii, widths and rims are appearance: sessions from packs
    /// that differ only in them integrate identical worlds, and each launch
    /// carries its values.
    #[test]
    fn hd_wheel_radii_leave_physics_bit_identical_and_travel_with_the_launch() {
        use reverserally_editor_core::car_editor::{Document, pack};
        use reverserally_engine::assets::car_hd::{WheelRadius, WheelRim, WheelWidth};
        let fixture = crate::test_support::Fixture::new();
        let assets = std::path::PathBuf::from(env!("GAME_ROOT")).join("assets");
        let palette = assets.join("palettes/RR/ReverseRally.pal");
        let colors = reverserally_engine::assets::visual::Palette::load(palette.to_str(), &[])
            .unwrap()
            .colors;
        let doc = pack::read(include_bytes!(
            "../../../../assets/cars/RR/ReverseRally.car"
        ))
        .unwrap();
        let hammer = doc.cars.iter().find(|c| c.name() == "Hammer").unwrap();
        let authored = hammer.hd_model().unwrap();
        let sd: [Option<f32>; 4] = std::array::from_fn(|w| {
            Some(reverserally_editor_core::car_editor::record::wheel(&hammer.record, w).radius)
        });
        let cases = [
            None,
            Some([Some(0.55), Some(0.55), Some(0.5), None]),
            Some([None; 4]),
            None,
        ];
        let expected = [
            Some(WheelRadius::All(0.51)),
            Some(WheelRadius::Each([Some(0.55), Some(0.55), Some(0.5), None])),
            // Clearing an imported GLB's radius draws the SD radii.
            Some(WheelRadius::Each(sd)),
            Some(WheelRadius::All(0.51)),
        ];
        let widths = [Some(0.3), Some(0.3), Some(0.35), Some(0.35)];
        let rim = WheelRim {
            color: 29,
            ..WheelRim::default()
        };
        let mut worlds = vec![];
        for (i, (radii, expected)) in cases.into_iter().zip(expected).enumerate() {
            let mut car = hammer.clone();
            if let Some(radii) = radii {
                car.set_hd_wheel_radii(radii).unwrap();
            }
            let styled = i == 3;
            if styled {
                car.set_hd_wheel_widths(widths).unwrap();
                car.set_hd_wheel_rim(Some(rim)).unwrap();
            }
            let path = fixture.0.join(format!("radii-{i}.car"));
            let document = Document {
                cars: vec![car],
                trailer: None,
            };
            std::fs::write(&path, pack::write(&document, &colors).unwrap()).unwrap();
            let (bridge, ready) = reverserally_core::bridge::Bridge::start(
                &fixture.0,
                serde_json::json!({"car":path,"car_index":0,"track":fixture.0.join("test.trk"),
                    "palette":palette,"no_scenery":true}),
            )
            .unwrap();
            let models = &ready.metadata.hd_models;
            assert_eq!(models.len(), 1);
            let model = models.values().next().unwrap();
            assert_eq!(model.wheel_radius, expected);
            assert_eq!(
                (model.wheel_width, model.wheel_rim),
                if styled {
                    (Some(WheelWidth::Each(widths)), Some(rim))
                } else {
                    (authored.wheel_width, authored.wheel_rim)
                }
            );
            let mut sim = Simulation::new(
                bridge,
                ready,
                &fixture.0.join("unused"),
                serde_json::json!({"recording":"off","points":reverserally_engine::settings::Points::default()}),
                None,
                None,
            )
            .unwrap();
            let mut trace = vec![];
            for _ in 0..30 {
                sim.advance(10, [[1, 0, 0, 0]; reverserally_core::bridge::MAX_PLAYERS])
                    .unwrap();
                trace.push(sim.bridge.world().unwrap().fields());
            }
            worlds.push(trace);
        }
        assert_ne!(worlds[0][0], worlds[0][29], "the car drove");
        assert_eq!(worlds[0], worlds[1]);
        assert_eq!(worlds[0], worlds[2]);
        assert_eq!(worlds[0], worlds[3]);
    }

    #[test]
    pub fn physical_pose_preserves_height_and_roll_without_changing_simulation_basis() {
        let mut values = [0.; 25];
        let angle: f64 = 0.25;
        values[..3].copy_from_slice(&[15., 7.2, 25.]);
        values[9..18].copy_from_slice(&[
            0.,
            angle.sin(),
            -angle.cos(),
            0.,
            angle.cos(),
            angle.sin(),
            0.999,
            0.,
            0.,
        ]);
        let state = State { values };
        let transform = pose(&state);
        assert_eq!(transform.translation, Vec3::new(15., 7.2, -25.));
        assert!((transform.rotation * Vec3::Z - Vec3::X).length() < 1e-6);
        assert!(
            (transform.rotation * Vec3::Y - Vec3::new(0., angle.cos() as f32, -angle.sin() as f32))
                .length()
                < 1e-6
        );
        assert_eq!(state.values()[15], 0.999);
    }
}
