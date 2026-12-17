//! Android activity admission and visible pre-session errors.
use bevy::prelude::*;
#[cfg(target_os = "android")]
use {
    super::{app_configuration, seed_asset},
    crate::Args,
    anyhow::{Context, Result, ensure},
};

#[cfg(target_os = "android")]
pub(crate) fn launch() -> Result<()> {
    let prepared = std::panic::catch_unwind(prepare_android).unwrap_or_else(|panic| {
        Err(anyhow::anyhow!(
            "Startup panicked: {}",
            panic
                .downcast_ref::<String>()
                .map(String::as_str)
                .or_else(|| panic.downcast_ref::<&str>().copied())
                .unwrap_or("unknown panic")
        ))
    });
    match prepared {
        Ok(args) => crate::run(args),
        Err(error) => show_startup_error(format!("{error:#}")),
    }
}

#[cfg(target_os = "android")]
fn prepare_android() -> Result<Args> {
    use bevy::android::android_activity::WindowManagerFlags;
    let app = bevy::android::ANDROID_APP
        .get()
        .context("Missing Android activity")?;
    app.set_window_flags(
        WindowManagerFlags::KEEP_SCREEN_ON,
        WindowManagerFlags::empty(),
    );
    let data = app
        .internal_data_path()
        .context("Missing private app directory")?;
    let manager = app.asset_manager();
    use reverserally_game::android_bundle::{Bundle, MANIFEST, MAX_MANIFEST_BYTES, asset_name};
    let inventory_name = std::ffi::CString::new(MANIFEST)?;
    let mut inventory = manager
        .open(&inventory_name)
        .context("APK asset inventory is missing")?;
    ensure!(
        inventory.length() <= MAX_MANIFEST_BYTES,
        "Oversized APK asset inventory"
    );
    let bundle = Bundle::parse(inventory.buffer()?)?;
    for (index, entry) in bundle.files.iter().enumerate() {
        let name = std::ffi::CString::new(asset_name(index))?;
        let mut asset = manager
            .open(&name)
            .with_context(|| format!("APK is missing {}", entry.path))?;
        ensure!(
            asset.length() as u64 == entry.bytes,
            "Bundled asset size differs: {}",
            entry.path
        );
        let bytes = asset.buffer()?;
        seed_asset(&data, entry, bytes)?;
    }
    #[cfg(feature = "ai-profile")]
    if let Some(spec) = super::documents::launch_args_json()? {
        let external = super::documents::external_files_dir()?;
        return super::profile_configuration(data, external, &spec)
            .context("Prepare Android profiling launch");
    }
    app_configuration(data).context("Prepare offline Android menus")
}

#[derive(Resource)]
#[cfg(any(target_os = "android", test))]
pub(super) struct StartupError(pub(super) String);

/// Startup failures must remain readable even when settings cannot be created.
#[cfg(target_os = "android")]
fn show_startup_error(message: String) -> Result<()> {
    let mut app = App::new();
    app.add_plugins(reverserally_game::graphics_plugins::GraphicsPlugins.set(
        bevy::window::WindowPlugin {
            primary_window: Some(Window {
                title: "ReverseRally".into(),
                ..default()
            }),
            ..default()
        },
    ));
    reverserally_core::ui_font::configure(&mut app);
    app.insert_resource(StartupError(message));
    app.add_systems(Startup, startup_error_view);
    app.run();
    Ok(())
}

#[cfg(any(target_os = "android", test))]
pub(super) fn startup_error_view(mut commands: Commands, error: Res<StartupError>) {
    commands.spawn((Camera2d, Msaa::Off));
    commands
        .spawn((
            Node {
                width: percent(100),
                height: percent(100),
                padding: UiRect::all(px(24)),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                row_gap: px(16),
                ..default()
            },
            BackgroundColor(Color::srgb_u8(16, 28, 38)),
        ))
        .with_children(|ui| {
            ui.spawn((
                Text::new("ReverseRally could not start"),
                TextFont {
                    font_size: 26.0.into(),
                    ..default()
                },
            ));
            ui.spawn((
                Text::new(error.0.chars().take(16_384).collect::<String>()),
                TextFont {
                    font_size: 18.0.into(),
                    ..default()
                },
                Node {
                    max_width: percent(90),
                    ..default()
                },
            ));
        });
}
