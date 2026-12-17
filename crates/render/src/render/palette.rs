//! Replace presentation colours only; the native world and recording stay untouched.
use super::*;
use anyhow::Context;
use bevy::ecs::system::RunSystemOnce;
use reverserally_engine::assets::{palettes, visual};

pub(super) fn apply_initial(world: &mut World, args: &reverserally_core::Args) -> Result<()> {
    if let Some(selected) = args.preferences.graphics.palette.as_deref() {
        let mut display = args.clone();
        if display.palette.is_none() {
            let base = args
                .settings_file
                .as_ref()
                .and_then(|p| p.parent())
                .unwrap_or(std::path::Path::new("."));
            display.palette = Some(reverserally_engine::settings::relative(selected, base));
        }
        apply(world, &display)?;
    }
    Ok(())
}

pub(super) fn apply(world: &mut World, args: &reverserally_core::Args) -> Result<()> {
    let path = args
        .palette
        .as_deref()
        .context("Cannot find the selected palette")?;
    let palette = palettes::load(path)?;
    let gr2 = world
        .get_resource::<reverserally_core::track::View>()
        .is_some_and(|view| {
            view.asset.as_ref().is_some_and(|asset| {
                asset.landmap.len() == reverserally_engine::terrain_data::MAX_SURFACE_CELLS
            })
        });
    let (land, runtime, marks) = visual::terrain_colors(&palette, gr2)?;
    if let Some(mut track) = world.get_resource_mut::<reverserally_core::track::View>()
        && let Some(asset) = &mut track.asset
    {
        asset.land_colors = land;
        asset.runtime_colors = runtime;
        asset.runtime_mark_colors = marks;
        // A ground prepared on the loading worker used the old colours.
        asset.race_surface = None;
        asset.water_color = palette.colors[122];
        if let Some(scenery) = &mut asset.scenery {
            scenery.apply_palette(&palette.colors);
        }
        if let Some(outside) = &mut asset.surroundings {
            outside.apply_palette(&palette.colors);
        }
    }
    if let Some(mut cars) = world.get_resource_mut::<reverserally_core::car::Visual>() {
        for car in &mut cars.0 {
            car.apply_palette(&palette.colors);
        }
    }
    // Before setup, only update resources. Setup consumes the chosen colours.
    if world
        .query_filtered::<(), With<FollowCamera>>()
        .iter(world)
        .next()
        .is_some()
    {
        world.run_system_once(rebuild_track).unwrap();
        world
            .run_system_once(reverserally_core::track::update_surface)
            .unwrap();
        world
            .run_system_once(reverserally_core::car::apply_palette)
            .unwrap();
        world
            .run_system_once(reverserally_race_ui::hud::apply_palette)
            .unwrap();
        world
            .run_system_once(reverserally_race_ui::hud::modern::apply_palette)
            .unwrap();
    }
    if world.contains_non_send::<Simulation>() {
        world.non_send_mut::<Simulation>().log.manifest["palette_current"] =
            serde_json::json!({"source":palette.source,"sha256":palette.sha256});
    }
    Ok(())
}

fn rebuild_track(
    mut commands: Commands,
    track: Res<reverserally_core::track::View>,
    graphics: Res<Graphics>,
    sim: NonSend<Simulation>,
    assets: options::ShadowAssets<'_>,
    old: Query<Entity, With<reverserally_core::track::PaletteGeometry>>,
) {
    let Some(asset) = &track.asset else {
        return;
    };
    for entity in &old {
        commands.entity(entity).despawn();
    }
    let (mut meshes, mut materials, mut images, mut grounds) = assets;
    reverserally_core::track::spawn(
        &mut commands,
        reverserally_core::track::TrackAssets {
            meshes: &mut meshes,
            materials: &mut materials,
            images: &mut images,
            grounds: &mut grounds,
        },
        asset,
        &graphics,
        reverserally_core::track::GroundSource {
            terrain: sim.bridge.terrain.as_ref(),
            pristine: track.pristine.as_deref(),
            ..Default::default()
        },
    );
}
