//! Handoff between the menu and the desktop editor mode. The menu keeps its
//! state while the editor owns the window and lists saved files on return.
use super::*;
use reverserally_core::hooks::EditorHooks;

/// Which file a menu control opens in the editor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// The editor without a document.
    Blank,
    /// The course shown in Track info.
    Track,
    /// The car selected in the car picker, in its pack.
    Car,
}

impl Menu {
    /// Queue the editor for `target`; the menu transition opens it.
    pub fn open_editor(&mut self, target: Target) -> Result<()> {
        ensure!(
            self.lobby.is_none() && self.setup_mode != setup::Mode::Multiplayer,
            "Leave the multiplayer setup before opening the editor"
        );
        let request = match target {
            Target::Blank | Target::Track => reverserally_core::editor_handoff::Request::default(),
            Target::Car => {
                let car = self
                    .car
                    .and_then(|i| self.picker_cars().get(i))
                    .context("Select a car first")?;
                reverserally_core::editor_handoff::Request {
                    file: Some(car.path.clone()),
                    car: Some(car.index),
                }
            }
        };
        self.editor_request = Some(request);
        Ok(())
    }
}

/// Open a queued editor request. Runs in the menu transition.
pub fn open_requested(world: &mut World) {
    let Some(request) = world.resource_mut::<Menu>().editor_request.take() else {
        return;
    };
    let Some(editor) = EditorHooks::get(world) else {
        world
            .resource_mut::<Menu>()
            .report_error("The editor is available on desktop only");
        return;
    };
    let args = world.resource::<Menu>().preferences.clone();
    // The menu resource keeps every selection; only its page and camera go.
    reverserally_core::render_warmup::stop(world);
    let mut query = world.query_filtered::<Entity, Or<(With<Page>, With<MenuCamera>)>>();
    let entities: Vec<_> = query.iter(world).collect();
    session::despawn_scene(world, entities);
    (editor.open)(world, request, &args.expect("booted menu preferences"));
}

/// Show the menu after the editor closed. `refresh` re-reads the asset
/// folders so saved tracks and cars are listed, keeping the selection.
pub fn show(world: &mut World, refresh: bool) {
    let mut cameras = world.query_filtered::<Entity, With<MenuCamera>>();
    if cameras.iter(world).next().is_none() {
        world.spawn((Camera2d, Msaa::Off, IsDefaultUiCamera, MenuCamera));
    }
    world.insert_resource(ClearColor(PAPER));
    world.insert_resource(idle_updates());
    world.resource_mut::<ButtonInput<Key>>().reset_all();
    world.resource_mut::<ButtonInput<KeyCode>>().reset_all();
    let mut menu = world.resource_mut::<Menu>();
    if refresh && let Err(error) = asset_refresh::start(&mut menu, true) {
        menu.report_error(format!("Cannot refresh assets: {error:#}"));
    }
    menu.dirty = true;
}

/// Queue an untracked Hotlap with the editor's car on its lab track. The
/// session uses the menu's preferences and returns to the editor.
pub fn start_test_drive(
    world: &mut World,
    car: PathBuf,
    track: PathBuf,
    colors: [[u8; 3]; 2],
) -> Result<()> {
    let mut menu = world.resource_mut::<Menu>();
    ensure!(
        menu.pending.is_none() && menu.preferences.is_some(),
        "Another session is starting"
    );
    let hex = |c: [u8; 3]| format!("{:02X}{:02X}{:02X}", c[0], c[1], c[2]);
    use clap::Parser;
    let mut pending = Args::try_parse_from([
        OsString::from("reverserally-game"),
        "--test-drive".into(),
        "--hotlap".into(),
        "--car".into(),
        car.into_os_string(),
        "--car-index".into(),
        "0".into(),
        "--track".into(),
        track.into_os_string(),
        "--primary-color".into(),
        hex(colors[0]).into(),
        "--secondary-color".into(),
        hex(colors[1]).into(),
    ])?;
    pending.inherit_preferences(menu.preferences.as_ref().unwrap());
    menu.pending_season = None;
    menu.pending = Some(pending);
    Ok(())
}
