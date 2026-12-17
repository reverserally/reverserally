//! Public race browser; assets are verified after connecting to their host.
use super::*;
use reverserally_net::eos::discovery::{Browser, REFRESH, Selection};
use std::time::Instant;

pub struct Screen {
    browser: Option<Browser>,
    loaded: bool,
    results: Vec<Selection>,
    selected: Option<usize>,
    page: usize,
    message: String,
    updated: Instant,
}
pub fn suspend(menu: &mut Menu) {
    if let Some(screen) = &mut menu.discovery {
        screen.browser = None;
        if !screen.loaded {
            screen.loaded = true;
            screen.message = "Search cancelled. Refresh to find public races.".into();
        }
    }
}
impl Screen {
    fn selection(&self) -> Result<&Selection> {
        ensure!(self.loaded, "Wait for public races to load");
        let row = self
            .results
            .get(self.selected.context("Select a race")?)
            .context("Refresh public races")?;
        row.setup.validate()?;
        if let Some(reason) = row.unavailable(&reverserally_core::multiplayer::build()) {
            anyhow::bail!("{reason}");
        }
        Ok(row)
    }
}
fn args(menu: &Menu) -> Result<Args> {
    let mut args = menu
        .preferences
        .clone()
        .context("Menu preferences not loaded")?;
    args.eos_host = false;
    args.eos_public = false;
    args.eos_join = None;
    args.eos_discovery = None;
    args.lan_join = None;
    args.lan_host = None;
    args.lan_private = false;
    args.eos_invite_out = None;
    args.eos_local_host = None;
    args.lan_invite_out = None;
    args.no_menu = true;
    args.menu = false;
    args.watch = None;
    args.scenario = None;
    args.resume_checkpoint = None;
    Ok(args)
}
pub fn action(menu: &mut Menu, action: Action) -> Result<()> {
    match action {
        Action::BrowseRaces => {
            ensure!(
                menu.lobby.is_none(),
                "Leave the current lobby before browsing"
            );
            menu.discovery = Some(Screen {
                browser: None,
                loaded: false,
                results: Vec::new(),
                selected: None,
                page: 0,
                message: "Choose Refresh to find public races.".into(),
                updated: Instant::now(),
            });
            menu.modals.lan_open = false;
            if menu
                .modals
                .search_at
                .is_none_or(|at| at.elapsed() >= REFRESH)
            {
                refresh(menu)?;
            }
        }
        Action::BrowseRefresh => refresh(menu)?,
        Action::BrowseClose => {
            menu.discovery = None;
        }
        Action::BrowsePage(delta) => {
            let s = menu.discovery.as_mut().context("Browser closed")?;
            s.page = (s.page as i32 + delta)
                .clamp(0, (s.results.len().saturating_sub(1) / 5) as i32)
                as usize;
        }
        Action::BrowseSelect(index) => {
            let s = menu.discovery.as_mut().context("Browser closed")?;
            s.selected = Some(index);
            s.message = match s.selection() {
                Ok(_) => String::new(),
                Err(error) => format!("{error:#}"),
            };
        }
        Action::BrowseJoin => {
            let mut args = args(menu)?;
            let s = menu.discovery.as_ref().context("Browser closed")?;
            let row = s.selection()?.clone();
            args.eos_join = Some(row.invitation.clone());
            args.eos_discovery = Some(row);
            // Drop search ownership before requesting the lobby SDK platform.
            suspend(menu);
            let browser = menu.discovery.take();
            if let Err(error) = lobby::join(menu, args) {
                menu.discovery = browser;
                return Err(error);
            }
        }
        _ => unreachable!(),
    }
    menu.dirty = true;
    Ok(())
}
fn refresh(menu: &mut Menu) -> Result<()> {
    ensure!(
        menu.modals
            .search_at
            .is_none_or(|at| at.elapsed() >= REFRESH),
        "Wait five seconds between searches"
    );
    let options = args(menu)?.eos_options(
        &reverserally_engine::paths::data_directory(
            menu.preferences
                .as_ref()
                .and_then(|a| a.data_dir.as_deref()),
        )?
        .join("lobby"),
    )?;
    let s = menu.discovery.as_mut().context("Browser closed")?;
    ensure!(s.browser.is_none() || s.loaded, "Search is already running");
    s.browser = None;
    s.loaded = false;
    s.results.clear();
    s.selected = None;
    s.page = 0;
    s.browser = Some(Browser::open(options)?);
    menu.modals.search_at = Some(Instant::now());
    s.message = "Searching public races… Back cancels.".into();
    Ok(())
}
pub fn tick(mut menu: ResMut<Menu>) {
    let Some(s) = menu.discovery.as_mut() else {
        return;
    };
    let result = s.browser.as_ref().and_then(|b| {
        let v = b.view.lock().unwrap();
        v.complete.then(|| v.clone())
    });
    if let Some(view) = result {
        if !view.probing || view.error.is_some() {
            s.browser = None;
        }
        s.results = view.results;
        if !s.loaded || view.error.is_some() {
            s.message = view.error.unwrap_or_else(|| {
                if s.results.is_empty() {
                    "No public races found. Refresh to try again.".into()
                } else {
                    String::new()
                }
            });
            s.loaded = true;
            s.updated = Instant::now() - Duration::from_secs(1);
        }
    }
    if s.updated.elapsed() >= Duration::from_secs(1) {
        s.updated = Instant::now();
        menu.dirty = true;
    }
}
pub fn draw(commands: &mut Commands, root: Entity, menu: &Menu) {
    let s = menu.discovery.as_ref().unwrap();
    label(commands, root, "Join race", 35., 20., 28., RED);
    button(
        commands,
        root,
        "Refresh",
        [540., 20., 160., 40.],
        ((s.browser.is_none() || s.loaded)
            && menu
                .modals
                .search_at
                .is_none_or(|at| at.elapsed() >= REFRESH))
        .then_some(Action::BrowseRefresh),
        false,
        true,
    );
    button(
        commands,
        root,
        "Join private race",
        [720., 20., 270., 40.],
        Some(Action::Lan),
        false,
        true,
    );
    for (index, row) in s.results.iter().enumerate().skip(s.page * 5).take(5) {
        let y = 110. + (index % 5) as f32 * 78.;
        let drivers = row.setup.drivers.len();
        let reason = row
            .unavailable(&reverserally_core::multiplayer::build())
            .map(str::to_owned)
            .unwrap_or_else(|| {
                if row.setup.starting {
                    "Racing · Rejoin / spectate".into()
                } else {
                    format!("Waiting · {} open", row.open_slots())
                }
            });
        button(
            commands,
            root,
            format!(
                "{} · {}",
                row.name().chars().take(25).collect::<String>(),
                row.setup.track.chars().take(25).collect::<String>()
            ),
            [35., y, 650., 36.],
            Some(Action::BrowseSelect(index)),
            s.selected == Some(index),
            true,
        );
        label(commands, root, reason, 710., y + 6., 16., BLUE);
        label(commands, root, row.ping.label(), 710., y + 40., 14., INK);
        label(
            commands,
            root,
            format!(
                "{drivers} drivers · {}",
                row.setup.rules.chars().take(58).collect::<String>()
            ),
            45.,
            y + 40.,
            14.,
            INK,
        );
    }
    for (i, chunk) in s
        .message
        .chars()
        .take(210)
        .collect::<Vec<_>>()
        .chunks(90)
        .enumerate()
    {
        label(
            commands,
            root,
            chunk.iter().collect::<String>(),
            35.,
            530. + i as f32 * 22.,
            16.,
            INK,
        );
    }
    if s.results.len() > 5 {
        button(
            commands,
            root,
            "Previous",
            [35., 610., 160., 36.],
            (s.page > 0).then_some(Action::BrowsePage(-1)),
            false,
            true,
        );
        button(
            commands,
            root,
            "Next",
            [210., 610., 160., 36.],
            ((s.page + 1) * 5 < s.results.len()).then_some(Action::BrowsePage(1)),
            false,
            true,
        );
    }
    button(
        commands,
        root,
        "Back",
        [35., 680., 210., 42.],
        Some(Action::BrowseClose),
        false,
        true,
    );
    button(
        commands,
        root,
        "Join selected",
        [760., 680., 230., 42.],
        s.selection().is_ok().then_some(Action::BrowseJoin),
        false,
        true,
    );
}

#[cfg(test)]
pub fn fixture_menu(count: usize) -> Menu {
    let mut menu = tests::menu();
    let screen = menu.discovery.as_mut().unwrap();
    let row = screen.results[0].clone();
    screen.results = (0..count).map(|_| row.clone()).collect();
    menu.dirty = true;
    menu
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;
    use reverserally_net::{eos, lan};

    pub fn menu() -> Menu {
        let directory = std::env::temp_dir().join(reverserally_engine::profiles::new_id());
        let mut args = Args::parse_from(["game"]);
        args.data_dir = Some(directory.clone());
        args.cars_dir = directory.join("cars");
        args.tracks_dir = directory.join("tracks");
        let row = Selection {
            ping_socket: None,
            ping: Default::default(),
            invitation: eos::Invitation {
                lobby: Some("lobby".into()),
                host: "1".repeat(32),
                socket: "a".repeat(32),
            },
            members: 1,
            available: 3,
            setup: eos::roster::Setup {
                version: 4,
                revision: 1,
                build: reverserally_core::multiplayer::build(),
                track: "Monza".into(),
                rules: "3 laps".into(),
                assets: ["tracks", "car-packs"]
                    .map(|kind| lan::Asset {
                        kind: kind.into(),
                        name: kind.into(),
                        sha256: "a".repeat(64),
                        reversed: false,
                    })
                    .into(),
                cars: vec![eos::roster::Car {
                    name: "Car".into(),
                    index: 0,
                    sha256: "b".repeat(64),
                }],
                drivers: (0..2)
                    .map(|i| eos::roster::Driver {
                        id: format!("driver-{i}"),
                        name: format!("Driver {i}"),
                        car: "Car".into(),
                        profile: None,
                        car_index: 0,
                        primary_color: [255, 110, 26],
                        secondary_color: [230, 235, 240],
                        helmet_color: None,
                        member: (i == 0).then(|| "1".repeat(32)),
                    })
                    .collect(),
                starting: false,
                editing: false,
                reconnecting: Vec::new(),
                series: None,
            },
        };
        Menu {
            preferences: Some(args),
            discovery: Some(Screen {
                browser: None,
                loaded: true,
                results: vec![row],
                selected: None,
                page: 0,
                message: String::new(),
                updated: Instant::now(),
            }),
            ..Default::default()
        }
    }

    #[test]
    fn public_race_selection_allows_missing_tracks_and_cars_before_connecting() {
        let mut menu = menu();
        let screen = menu.discovery.as_ref().unwrap();
        assert!(screen.selection().is_err());
        let args = menu.preferences.as_ref().unwrap();
        // Both assets are absent. Selection must still enable the same Join
        // gate used by the button and action, so lobby preparation can fetch them.
        assert!(lobby::check_assets(args, &screen.results[0].setup, &Default::default()).is_err());
        action(&mut menu, Action::BrowseSelect(0)).unwrap();
        let screen = menu.discovery.as_ref().unwrap();
        assert_eq!(screen.selection().unwrap().setup.track, "Monza");
        assert!(screen.message.is_empty());
        assert!(
            !menu
                .preferences
                .as_ref()
                .unwrap()
                .data_dir
                .as_ref()
                .unwrap()
                .exists()
        );
        assert!(menu.lobby.is_none());
    }

    #[test]
    fn public_race_join_still_rejects_unavailable_or_invalid_advertisements() {
        let mut menu = menu();
        action(&mut menu, Action::BrowseSelect(0)).unwrap();
        let screen = menu.discovery.as_mut().unwrap();
        screen.results[0].setup.build = "incompatible".into();
        assert!(
            screen
                .selection()
                .unwrap_err()
                .to_string()
                .contains("Different game build")
        );
        screen.results[0].setup.build = reverserally_core::multiplayer::build();
        screen.results[0].setup.editing = true;
        assert!(
            screen
                .selection()
                .unwrap_err()
                .to_string()
                .contains("editing")
        );
        screen.results[0].setup.editing = false;
        screen.results[0].available = 0;
        assert!(screen.selection().unwrap_err().to_string().contains("full"));
        screen.results[0].available = 3;
        screen.results[0].setup.assets[0].sha256.clear();
        assert!(screen.selection().is_err());
    }
}
