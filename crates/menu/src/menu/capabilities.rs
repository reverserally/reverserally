//! Android shares offline workflows; networking and external terrain tools stay guarded.
use super::{Action, setup::Screen};

pub const DESKTOP: bool = cfg!(not(any(target_os = "android", target_arch = "wasm32")));

pub fn allows(android: bool, action: Action) -> bool {
    if matches!(action, Action::AddAssets) {
        return android && cfg!(feature = "android-spike");
    }
    if matches!(
        action,
        Action::OpenEditor(_) | Action::OpenDiscord | Action::OpenGitHub
    ) {
        return !android && DESKTOP;
    }
    !android
        || !matches!(
            action,
            Action::Navigate(Screen::Multiplayer)
                | Action::Lan
                | Action::LanEosHost
                | Action::LanJoin
                | Action::LanPaste
                | Action::LanClose
                | Action::BrowseRaces
                | Action::BrowseRefresh
                | Action::BrowseClose
                | Action::BrowsePage(_)
                | Action::BrowseSelect(_)
                | Action::BrowseJoin
                | Action::LobbyReady
                | Action::LobbyStart
                | Action::LobbyCopy
                | Action::LobbyEdit
                | Action::LobbyApply
                | Action::LobbyLeave
                | Action::LobbyVisibility
                | Action::LobbyCars
                | Action::EditMultiplayerProfile
                | Action::AddMultiplayerSlot
        )
}
