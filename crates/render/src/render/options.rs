//! Apply saved display/effect choices without advancing the native session.
use super::*;
use bevy::light::NotShadowCaster;

pub(super) fn apply_saved_options(world: &mut World) {
    if let Some(editor) = world.get_resource::<reverserally_core::options_state::Editor>()
        && let Some(args) = editor.effective.clone()
    {
        let fields = editor.changed.clone();
        apply_options(world, &args, &fields);
    }
}

pub fn apply_options(
    world: &mut World,
    args: &reverserally_core::Args,
    fields: &std::collections::HashSet<&str>,
) {
    use bevy::ecs::system::RunSystemOnce;
    if !world.contains_resource::<ViewState>() {
        return;
    }
    if fields.contains("/graphics/palette")
        && let Err(error) = super::palette::apply(world, args)
        && let Some(mut editor) =
            world.get_resource_mut::<reverserally_core::options_state::Editor>()
    {
        editor.benchmark_error(format!(
            "Could not apply palette: {error:#}. Current colours are kept."
        ));
    }
    // Only saved edits override live controls or CLI choices. Race rules
    // remain captured at session start.
    if fields.iter().any(|key| key.starts_with("/graphics/looks/")) {
        world.resource_mut::<Graphics>().looks = args.preferences.graphics.looks;
    }
    for &field in fields {
        match field {
            "/game/debug_controls" => {
                let enabled = args.preferences.game.debug_controls;
                let menu_paused = world
                    .resource::<reverserally_race_ui::race_ui::Flow>()
                    .phase
                    == reverserally_race_ui::race_ui::Phase::Paused;
                let editing = world
                    .get_non_send::<Simulation>()
                    .is_some_and(|sim| sim.debug_control_active());
                let mut view = world.resource_mut::<ViewState>();
                view.debug_controls = enabled;
                if !enabled && view.debug_paused {
                    view.debug_paused = false;
                    view.debug_control_was_paused = false;
                    view.paused = menu_paused || editing;
                }
                let mut debug =
                    world.resource_mut::<reverserally_core::particle_debug::DebugControls>();
                debug.enabled = enabled;
                debug.open = enabled;
            }
            "/effects/smoke_dust_style" => {
                world
                    .resource_mut::<reverserally_core::particle_debug::DebugControls>()
                    .smoke_dust_style = args.preferences.effects.smoke_dust_style;
            }
            "/effects/particle_size" => {
                world
                    .resource_mut::<reverserally_core::particle_debug::DebugControls>()
                    .particle_size = args.preferences.effects.particle_size;
            }
            "/graphics/headlights" => {
                world.resource_mut::<Graphics>().headlights = args.preferences.graphics.headlights;
            }
            "/graphics/scene_resolution" => {
                // sync_scene_target switches the race camera's target.
                world.resource_mut::<Graphics>().scene_resolution =
                    args.preferences.graphics.scene_resolution;
            }
            "/graphics/brake_lights" => {
                world.resource_mut::<Graphics>().brake_lights =
                    args.preferences.graphics.brake_lights;
            }
            "/sound/volume"
            | "/sound/spatial"
            | "/sound/stereo_width"
            | "/sound/distance_falloff"
            | "/sound/doppler"
            | "/sound/engine_volume"
            | "/sound/ai_volume"
            | "/sound/skid_volume"
            | "/sound/effects_volume"
            | "/sound/rain_volume"
            | "/sound/ambience_volume"
            | "/sound/passby_volume" => {
                reverserally_audio::audio::set_volumes(
                    world,
                    args.audible_volume(),
                    &args.preferences.sound,
                );
            }
            "/sound/pack" => reverserally_audio::audio::reload_pack(world, args),
            "/graphics/render_fps" => {
                let mut view = world.resource_mut::<ViewState>();
                view.frame_period = if args.render_fps == 0 {
                    Duration::ZERO
                } else {
                    Duration::from_secs_f64(1. / f64::from(args.render_fps))
                };
                view.fps_target = args.render_fps;
            }
            "/graphics/vsync" => {
                for mut window in world.query::<&mut Window>().iter_mut(world) {
                    window.present_mode =
                        reverserally_core::window_state::driving_present_mode(args.vsync);
                }
                if world.contains_non_send::<Simulation>() {
                    world.non_send_mut::<Simulation>().log.manifest["vsync_current"] =
                        serde_json::json!(args.vsync);
                }
            }
            "/graphics/show_fps" => {
                world
                    .resource_mut::<reverserally_core::particle_debug::DebugControls>()
                    .fps = args.preferences.graphics.show_fps;
            }
            "/window/pause_on_focus_loss" => {
                world
                    .resource_mut::<ViewState>()
                    .set_pause_on_focus_loss(args);
            }
            "/effects/hud" => {
                world.resource_mut::<ViewState>().hud_hidden = !args.preferences.effects.hud;
            }
            "/effects/show_replay_controls" => {
                world.resource_mut::<ViewState>().replay_controls_hidden =
                    !args.preferences.effects.show_replay_controls;
            }
            "/effects/hud_style"
            | "/effects/weather_forecast"
            | "/effects/hud_corner"
            | "/effects/hud_player_rows"
            | "/effects/hud_positions"
            | "/effects/hud_gap"
            | "/effects/hud_car_limit"
            | "/effects/hud_scale" => {
                let gr2 = world
                    .get_non_send::<Simulation>()
                    .is_some_and(|sim| sim.log.launch.track.is_gr2());
                world.insert_resource(reverserally_race_ui::hud::modern::Preferences::for_track(
                    &args.preferences.effects,
                    gr2,
                ));
            }
            "/effects/skill_estimate" => {
                world.insert_resource(reverserally_race_ui::skill_estimate::Preference(
                    args.preferences.effects.skill_estimate,
                ));
            }
            "/effects/show_ai_skills" => {
                world.insert_resource(reverserally_race_ui::skill_estimate::ShowAiSkills(
                    args.preferences.effects.show_ai_skills,
                ));
            }
            "/effects/car_name_labels" => {
                world.resource_mut::<ViewState>().car_names_hidden =
                    !args.preferences.effects.car_name_labels;
            }
            "/effects/car_hud_scale" | "/effects/car_hud_slow_motion" | "/effects/pit_meter" => {
                world.insert_resource(reverserally_race_ui::hud::floating::Preferences::from(
                    &args.preferences.effects,
                ));
            }
            "/game/start_finish_line" => {
                world.resource_mut::<crate::finish_visual::Enabled>().0 =
                    args.preferences.game.start_finish_line;
            }
            "/game/draw_starting_grid" => {
                world.resource_mut::<crate::grid_visual::Enabled>().0 =
                    args.preferences.game.draw_starting_grid;
            }
            "/camera/mode"
            | "/camera/default_preset"
            | "/camera/view_height"
            | "/camera/match_track_camera"
            | "/camera/tilt"
            | "/camera/rotation"
            | "/camera/dynamic_zoom"
            | "/camera/dynamic_pan" => {
                world
                    .resource_mut::<Rig>()
                    .update_preferences(|settings| match field {
                        "/camera/mode" => settings.mode = args.camera_mode(),
                        "/camera/default_preset" => {
                            settings.default_preset = args.preferences.camera.default_preset
                        }
                        "/camera/view_height" => settings.span = args.view_height as f32,
                        "/camera/match_track_camera" => {
                            settings.match_track_camera = args.match_track_camera
                        }
                        "/camera/tilt" => settings.tilt = args.camera_tilt as f32,
                        "/camera/rotation" => settings.rotation = args.camera_rotation as f32,
                        "/camera/dynamic_zoom" => settings.dynamic = args.dynamic_zoom,
                        "/camera/dynamic_pan" => settings.dynamic_pan = args.dynamic_pan,
                        _ => unreachable!(),
                    });
            }
            "/effects/dust/amount" => {
                world
                    .resource_mut::<reverserally_core::particle_debug::DebugControls>()
                    .dust = args.preferences.effects.dust.tuning();
            }
            "/effects/smoke/amount" => {
                world
                    .resource_mut::<reverserally_core::particle_debug::DebugControls>()
                    .smoke = args.preferences.effects.smoke.smoke_tuning();
            }
            "/effects/water/amount" => {
                world
                    .resource_mut::<reverserally_core::particle_debug::DebugControls>()
                    .water = args.preferences.effects.water.tuning();
            }
            _ => {}
        }
    }
    if fields.contains("/graphics/car_shading") {
        world.resource_mut::<Graphics>().car_shading = args.car_shading;
        world
            .run_system_once(reverserally_core::car::apply_shading)
            .unwrap();
    }
    if fields.contains("/graphics/real_spheres") {
        world.resource_mut::<Graphics>().real_spheres = args.real_spheres;
        world
            .run_system_once(reverserally_core::car::apply_spheres)
            .unwrap();
    }
    if fields.contains("/graphics/skybox") {
        world.resource_mut::<Graphics>().skybox = args.preferences.graphics.skybox;
    }
    if fields.contains("/graphics/boundary_wall") {
        let shown = args.preferences.graphics.boundary_wall;
        world.resource_mut::<Graphics>().boundary_wall = shown;
        let mut walls =
            world.query_filtered::<&mut Visibility, With<reverserally_core::track::BoundaryWall>>();
        for mut visibility in walls.iter_mut(world) {
            *visibility = reverserally_core::track::boundary_wall_visibility(shown);
        }
    }
    if fields.contains("/graphics/foliage") {
        world.resource_mut::<Graphics>().foliage = args.foliage;
        world
            .run_system_once(reverserally_core::scenery::stand_lighting::apply_foliage)
            .unwrap();
        world
            .run_system_once(reverserally_core::outside_material::apply_foliage)
            .unwrap();
    }
    if (fields.contains("/graphics/car_shading")
        || fields.contains("/graphics/real_spheres")
        || fields.contains("/graphics/foliage")
        || fields.contains("/graphics/skybox")
        || fields.contains("/graphics/boundary_wall"))
        && world.contains_non_send::<Simulation>()
    {
        let graphics = serde_json::to_value(world.resource::<Graphics>()).unwrap();
        world.non_send_mut::<Simulation>().log.manifest["graphics_current"] = graphics;
    }
    if fields.contains("/graphics/shadow_mode")
        || fields.contains("/graphics/car_shadow_mode")
        || fields.contains("/graphics/shadow_map_size")
    {
        let previous = *world.resource::<Graphics>();
        let scenery = if fields.contains("/graphics/shadow_mode") {
            args.shadow_mode
        } else {
            previous.shadow_mode
        };
        let cars = if fields.contains("/graphics/car_shadow_mode") {
            args.car_shadow_mode
        } else {
            previous.car_shadow_mode
        };
        let size = {
            let mut graphics = world.resource_mut::<Graphics>();
            graphics.shadow_mode = scenery;
            graphics.set_car_shadows(cars, args.shadow_map_size);
            graphics.shadow_map_size
        };
        world.resource_mut::<DirectionalLightShadowMap>().size = size;
        // Before setup, only update settings; setup creates the scene in this mode.
        if (previous.shadow_mode, previous.car_shadow_mode) != (scenery, cars)
            && world
                .query_filtered::<(), With<FollowCamera>>()
                .iter(world)
                .next()
                .is_some()
        {
            world.run_system_once(sync_shadow_mode).unwrap();
            world.run_system_once(sync_scenery_casters).unwrap();
            world.run_system_once(sync_outside_shade).unwrap();
            if cars == reverserally_core::graphics::ShadowMode::Simple {
                world
                    .run_system_once(reverserally_core::simple_shadows::update)
                    .unwrap();
            }
            if world.resource::<Graphics>().shadow_maps() {
                world.run_system_once(update_shadows).unwrap();
            }
        }
        if world.contains_non_send::<Simulation>() {
            let graphics = serde_json::to_value(world.resource::<Graphics>()).unwrap();
            world.non_send_mut::<Simulation>().log.manifest["graphics_current"] = graphics;
        }
    }
    if world.contains_non_send::<Simulation>() {
        let camera = world.resource::<Rig>().metadata();
        let effects = serde_json::to_value(
            world.resource::<reverserally_core::particle_debug::DebugControls>(),
        )
        .unwrap();
        let mut sim = world.non_send_mut::<Simulation>();
        sim.log.manifest["camera_current"] = camera;
        sim.log.manifest["cloud_debug"] = effects;
        if fields.contains("/sound/volume") {
            sim.log.manifest["audio"]["volume"] = serde_json::json!(args.sound_volume);
        }
        if fields.contains("/sound/spatial") {
            sim.log.manifest["audio"]["spatial"] =
                serde_json::json!(args.preferences.sound.spatial);
        }
        if fields.contains("/sound/stereo_width") {
            sim.log.manifest["audio"]["stereo_width"] =
                serde_json::json!(args.preferences.sound.stereo_width);
        }
        if fields.contains("/sound/distance_falloff") {
            sim.log.manifest["audio"]["distance_falloff"] =
                serde_json::json!(args.preferences.sound.distance_falloff);
        }
        if fields.contains("/sound/doppler") {
            sim.log.manifest["audio"]["doppler"] =
                serde_json::json!(args.preferences.sound.doppler);
        }
        for (pointer, name, volume) in [
            (
                "/sound/ai_volume",
                "ai_volume",
                args.preferences.sound.ai_volume,
            ),
            (
                "/sound/engine_volume",
                "engine_volume",
                args.preferences.sound.engine_volume,
            ),
            (
                "/sound/skid_volume",
                "skid_volume",
                args.preferences.sound.skid_volume,
            ),
            (
                "/sound/effects_volume",
                "effects_volume",
                args.preferences.sound.effects_volume,
            ),
            (
                "/sound/rain_volume",
                "rain_volume",
                args.preferences.sound.rain_volume,
            ),
            (
                "/sound/ambience_volume",
                "ambience_volume",
                args.preferences.sound.ambience_volume,
            ),
            (
                "/sound/passby_volume",
                "passby_volume",
                args.preferences.sound.passby_volume,
            ),
        ] {
            if fields.contains(pointer) {
                sim.log.manifest["audio"][name] = serde_json::json!(volume);
            }
        }
        if fields.contains("/graphics/headlights") {
            sim.log.manifest["headlights_current"] =
                serde_json::json!(args.preferences.graphics.headlights);
        }
        if fields.contains("/graphics/brake_lights") {
            sim.log.manifest["brake_lights_current"] =
                serde_json::json!(args.preferences.graphics.brake_lights);
        }
    }
    if world.contains_non_send::<Simulation>()
        && (fields.contains("/game/start_finish_line") || fields.contains("/game/draw_starting_grid"))
        // Before scene setup, only update the flags; setup creates the paint.
        && world.query_filtered::<(), With<FollowCamera>>().iter(world).next().is_some()
    {
        world.run_system_once(sync_track_markings).unwrap();
        world.run_system_once(crate::finish_visual::update).unwrap();
    }
}

/// Outside-world contact shade under trees keeps its own baked field; shadow
/// modes other than Off show it.
pub(super) fn sync_outside_shade(
    graphics: Res<Graphics>,
    handles: Query<&MeshMaterial3d<reverserally_core::outside_material::OutsideMaterial>>,
    mut materials: ResMut<Assets<reverserally_core::outside_material::OutsideMaterial>>,
) {
    for handle in &handles {
        if let Some(mut material) = materials.get_mut(&handle.0) {
            let shaded = graphics.shadow_mode != reverserally_core::graphics::ShadowMode::Off
                && material.extension.shade.is_some();
            material.extension.params.shade.w = f32::from(u8::from(shaded));
        }
    }
}

pub(super) type ShadowAssets<'w> = (
    ResMut<'w, Assets<Mesh>>,
    ResMut<'w, Assets<StandardMaterial>>,
    ResMut<'w, Assets<Image>>,
    ResMut<'w, Assets<reverserally_core::ground_material::GroundMaterial>>,
);

pub(super) fn sync_shadow_mode(
    mut commands: Commands,
    graphics: Res<Graphics>,
    scene: (
        Res<reverserally_core::track::View>,
        Res<reverserally_core::car::Visual>,
    ),
    assets: ShadowAssets<'_>,
    mut lights: Query<&mut DirectionalLight>,
    ground: Query<&MeshMaterial3d<reverserally_core::ground_material::GroundMaterial>>,
    mut patches: Query<&mut Visibility, With<reverserally_core::simple_shadows::Patch>>,
) {
    use reverserally_core::graphics::ShadowMode;
    let simple = graphics.shadow_mode == ShadowMode::Simple;
    let car_patches = graphics.car_shadow_mode == ShadowMode::Simple;
    for mut light in &mut lights {
        light.shadow_maps_enabled = graphics.shadow_maps();
    }
    let (track, visual) = scene;
    let (mut meshes, mut materials, mut images, mut grounds) = assets;
    if let Some(track) = &track.asset {
        let mut generated = None;
        for handle in &ground {
            let mut material = grounds.get_mut(&handle.0).unwrap();
            if material.extension.water_grid.w < 0. {
                continue;
            }
            if simple
                && images
                    .get(&material.extension.ground_shadows)
                    .is_some_and(|i| i.width() == 1)
            {
                // Generate only on first use. Keep the texture across mode switches,
                // without touching the surface, tyre-mark textures or their revisions.
                material.extension.ground_shadows = generated
                    .get_or_insert_with(|| {
                        images.add(reverserally_core::simple_shadows::static_texture(
                            track,
                            graphics.shadow_mode,
                        ))
                    })
                    .clone();
            }
            material.extension.strength.y = f32::from(simple);
        }
        if car_patches && patches.is_empty() {
            reverserally_core::simple_shadows::spawn(
                &mut commands,
                &mut meshes,
                &mut materials,
                track,
                &visual,
            );
        }
    }
    for mut visibility in &mut patches {
        *visibility = if car_patches {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }
}

/// Scenery casts shadow-map shadows only in Full; cars follow their own mode
/// in `display_cars`.
pub(super) fn sync_scenery_casters(
    mut commands: Commands,
    graphics: Res<Graphics>,
    scenery: Query<(Entity, Has<NotShadowCaster>), With<reverserally_core::track::SceneryCaster>>,
) {
    let cast = graphics.shadow_mode == reverserally_core::graphics::ShadowMode::Full;
    for (entity, excluded) in &scenery {
        if excluded == cast {
            if cast {
                commands.entity(entity).remove::<NotShadowCaster>();
            } else {
                commands.entity(entity).insert(NotShadowCaster);
            }
        }
    }
}

pub(super) fn sync_track_markings(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    scene: (
        Res<reverserally_core::track::View>,
        NonSend<Simulation>,
        Res<crate::finish_visual::Enabled>,
        Res<crate::grid_visual::Enabled>,
    ),
    lines: Query<(), With<crate::finish_visual::Line>>,
    mut marks: Query<&mut Visibility, With<crate::grid_visual::Mark>>,
) {
    let (track, sim, finish_line, starting_grid) = scene;
    if finish_line.0 && lines.is_empty() {
        crate::finish_visual::spawn(&mut commands, &mut materials, &sim);
    }
    if starting_grid.0
        && marks.is_empty()
        && let Some(asset) = track.asset.as_ref()
    {
        crate::grid_visual::spawn(&mut commands, &mut meshes, &mut materials, asset);
    }
    for mut visibility in &mut marks {
        *visibility = if starting_grid.0 {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }
}
