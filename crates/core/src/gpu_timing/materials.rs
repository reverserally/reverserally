//! Time Bevy's existing material systems without changing their work or order.
use bevy::{
    ecs::{schedule::ScheduleCleanupPolicy, system::StaticSystemParam},
    pbr::{
        FallbackBindlessResources, MaterialBindGroupAllocators, prepare_material_bind_groups,
        write_material_bind_group_buffers,
    },
    prelude::*,
    render::{
        Render, RenderApp, RenderStartup, RenderSystems,
        erased_render_asset::{
            ErasedRenderAsset, ErasedRenderAssets, ExtractedAssets, PrepareNextFrameAssets,
            prepare_erased_assets,
        },
        render_asset::RenderAssetBytesPerFrameLimiter,
        render_resource::PipelineCache,
        renderer::{RenderDevice, RenderQueue},
        texture::FallbackImage,
    },
};
use reverserally_engine::ai_profile::RenderScope;
type Clouds = MeshMaterial3d<crate::cloud_material::CloudMaterial>;
type Sprites = MeshMaterial3d<crate::cloud_material::sprites::SpriteMaterial>;

pub(super) fn register(app: &mut App) {
    app.get_sub_app_mut(RenderApp)
        .expect("Material profiling requires the render app")
        .add_systems(RenderStartup, install);
}

#[derive(Resource)]
struct Installed;

fn install(world: &mut World) {
    // RenderStartup can run again after device recovery, but the wrappers stay
    // in the Render schedule. Install them only once.
    if world.contains_resource::<Installed>() {
        return;
    }
    let mut schedule = world.resource_mut::<Schedules>().remove(Render).unwrap();
    // Material plugins register during finish. PipelinedRenderingPlugin moves
    // RenderApp out of the main app during cleanup, so a later cleanup hook
    // silently misses it. RenderStartup runs in the owning render world after
    // registration and survives that handoff. These systems have only the
    // set/chain edges below in Bevy 0.19.1; parameters and work are unchanged.
    assert_eq!(
        schedule
            .remove_systems_in_set(
                prepare_erased_assets::<Clouds>,
                world,
                ScheduleCleanupPolicy::RemoveSystemsOnly
            )
            .unwrap(),
        1
    );
    assert_eq!(
        schedule
            .remove_systems_in_set(
                prepare_erased_assets::<Sprites>,
                world,
                ScheduleCleanupPolicy::RemoveSystemsOnly
            )
            .unwrap(),
        1
    );
    assert_eq!(
        schedule
            .remove_systems_in_set(
                prepare_material_bind_groups,
                world,
                ScheduleCleanupPolicy::RemoveSystemsOnly
            )
            .unwrap(),
        1
    );
    assert_eq!(
        schedule
            .remove_systems_in_set(
                write_material_bind_group_buffers,
                world,
                ScheduleCleanupPolicy::RemoveSystemsOnly
            )
            .unwrap(),
        1
    );
    schedule.add_systems(clouds.in_set(RenderSystems::PrepareAssets));
    schedule.add_systems(sprites.in_set(RenderSystems::PrepareAssets));
    schedule.add_systems(
        (bindings, buffers)
            .chain()
            .in_set(RenderSystems::PrepareBindGroups),
    );
    world.resource_mut::<Schedules>().insert(schedule);
    world.insert_resource(Installed);
}

fn clouds(
    extracted: ResMut<ExtractedAssets<Clouds>>,
    assets: ResMut<ErasedRenderAssets<<Clouds as ErasedRenderAsset>::ErasedAsset>>,
    next: ResMut<PrepareNextFrameAssets<Clouds>>,
    param: StaticSystemParam<<Clouds as ErasedRenderAsset>::Param>,
    limiter: Res<RenderAssetBytesPerFrameLimiter>,
) {
    let _scope = RenderScope::new("cloud_material_prepare", Some(extracted.extracted.len()));
    prepare_erased_assets::<Clouds>(extracted, assets, next, param, limiter);
}
fn bindings(
    allocators: ResMut<MaterialBindGroupAllocators>,
    device: Res<RenderDevice>,
    cache: Res<PipelineCache>,
    image: Res<FallbackImage>,
    resources: Res<FallbackBindlessResources>,
) {
    let _scope = RenderScope::new("material_bind_groups", None);
    prepare_material_bind_groups(allocators, device, cache, image, resources);
}
fn sprites(
    extracted: ResMut<ExtractedAssets<Sprites>>,
    assets: ResMut<ErasedRenderAssets<<Sprites as ErasedRenderAsset>::ErasedAsset>>,
    next: ResMut<PrepareNextFrameAssets<Sprites>>,
    param: StaticSystemParam<<Sprites as ErasedRenderAsset>::Param>,
    limiter: Res<RenderAssetBytesPerFrameLimiter>,
) {
    let _scope = RenderScope::new("sprite_material_prepare", Some(extracted.extracted.len()));
    prepare_erased_assets::<Sprites>(extracted, assets, next, param, limiter);
}
fn buffers(
    allocators: ResMut<MaterialBindGroupAllocators>,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
) {
    let _scope = RenderScope::new("material_buffer_upload", None);
    write_material_bind_group_buffers(allocators, device, queue);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn material_timers_install_after_render_app_handoff_and_survive_restart() {
        let mut app = App::new();
        app.insert_sub_app(RenderApp, SubApp::new());
        register(&mut app);
        // Emulate the material plugin's later finish registration.
        let render = app.get_sub_app_mut(RenderApp).unwrap();
        render.add_systems(
            Render,
            prepare_erased_assets::<Sprites>.in_set(RenderSystems::PrepareAssets),
        );
        render.add_systems(
            Render,
            prepare_erased_assets::<Clouds>.in_set(RenderSystems::PrepareAssets),
        );
        render.add_systems(
            Render,
            (
                prepare_material_bind_groups,
                write_material_bind_group_buffers,
            )
                .chain()
                .in_set(RenderSystems::PrepareBindGroups),
        );
        // Pipelined rendering owns the sub-app by the time startup runs.
        let mut render = app.remove_sub_app(RenderApp).unwrap();
        assert!(app.get_sub_app(RenderApp).is_none());
        render.world_mut().run_schedule(RenderStartup);
        render.world_mut().run_schedule(RenderStartup);
        assert!(render.world().contains_resource::<Installed>());
        {
            let world = render.world_mut();
            let mut schedule = world.resource_mut::<Schedules>().remove(Render).unwrap();
            schedule.initialize(world).unwrap();
            assert_eq!(schedule.systems().unwrap().count(), 4);
            assert_eq!(
                schedule
                    .remove_systems_in_set(sprites, world, ScheduleCleanupPolicy::RemoveSystemsOnly)
                    .unwrap(),
                1
            );
            assert_eq!(
                schedule
                    .remove_systems_in_set(clouds, world, ScheduleCleanupPolicy::RemoveSystemsOnly)
                    .unwrap(),
                1
            );
            assert_eq!(
                schedule
                    .remove_systems_in_set(
                        bindings,
                        world,
                        ScheduleCleanupPolicy::RemoveSystemsOnly
                    )
                    .unwrap(),
                1
            );
            assert_eq!(
                schedule
                    .remove_systems_in_set(buffers, world, ScheduleCleanupPolicy::RemoveSystemsOnly)
                    .unwrap(),
                1
            );
        }
    }
}
