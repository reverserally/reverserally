//! Advisory conflicts between bindings that can be active together.
use super::*;
use crate::profiles::Driver;

/// Activation contexts, independent of the settings page's display categories.
/// Drone flight replaces normal camera controls and pauses live driving.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Context {
    Menu,
    Race,
    Results,
    Replay,
    Drone,
}
impl Context {
    pub fn label(self) -> &'static str {
        match self {
            Self::Menu => "menus",
            Self::Race => "in-race",
            Self::Results => "results",
            Self::Replay => "replay",
            Self::Drone => "drone",
        }
    }
}

pub fn warning_text(conflicts: &[String]) -> String {
    if conflicts.is_empty() {
        return String::new();
    }
    let shown = conflicts
        .iter()
        .take(2)
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join("; ");
    let more = if conflicts.len() > 2 {
        format!(" and {} more", conflicts.len() - 2)
    } else {
        String::new()
    };
    format!("Warning: also used by {shown}{more}.")
}

fn same_key(a: &str, b: &str) -> bool {
    a == b || super::modifier_keys(a).contains(&b) || super::modifier_keys(b).contains(&a)
}

/// Profile controls read raw physical inputs, including components of shortcuts.
fn profile_overlap(profile: &str, shortcut: &str) -> bool {
    binding_parts(shortcut)
        .iter()
        .any(|part| same_key(profile, part))
}

fn shortcut_overlap(a: &str, b: &str) -> bool {
    let a = binding_parts(a);
    let b = binding_parts(b);
    // Modifier-free keyboard shortcuts do not fire with extra modifiers.
    // Controller chord prefixes suppress their shorter standalone action.
    a.len() == b.len() && a.iter().all(|a| b.iter().any(|b| same_key(a, b)))
}

fn shared_contexts(a: &[Context], b: &[Context]) -> String {
    a.iter()
        .filter(|c| b.contains(c))
        .map(|c| c.label())
        .collect::<Vec<_>>()
        .join(", ")
}

impl Keybinds {
    fn shortcut_conflicts(
        &self,
        contexts: &[Context],
        bindings: &[String],
        exclude: Option<&str>,
        overlap: fn(&str, &str) -> bool,
    ) -> Vec<String> {
        SHORTCUTS
            .iter()
            .filter_map(|action| {
                let shared = shared_contexts(contexts, action.contexts);
                if Some(action.id) == exclude || shared.is_empty() {
                    return None;
                }
                let hit = bindings.iter().any(|binding| {
                    let source = crate::profiles::gamepad_binding(binding_parts(binding)[0])
                        .map_or(&*self.0, |(slot, _)| self.controller(slot));
                    source[action.id]
                        .iter()
                        .any(|other| overlap(binding, other))
                });
                hit.then(|| format!("{} ({shared})", action.label))
            })
            .collect()
    }

    pub fn profile_conflicts(&self, profile: &Driver) -> Vec<String> {
        if profile.controller != "human" {
            return Vec::new();
        }
        self.driving_conflicts(&profile.bindings, profile.recovery_binding.as_ref())
    }

    pub fn driving_conflicts(
        &self,
        driving: &[String; 4],
        recovery: Option<&String>,
    ) -> Vec<String> {
        let bindings: Vec<_> = driving.iter().chain(recovery).cloned().collect();
        self.shortcut_conflicts(&[Context::Race], &bindings, None, profile_overlap)
    }

    /// Includes both shortcut alternatives and all supplied human profile controls.
    /// Conflicts are advisory; they do not invalidate existing settings or profiles.
    pub fn binding_conflicts<'a>(
        &self,
        action: &str,
        bindings: &[String],
        profiles: impl IntoIterator<Item = &'a Driver>,
    ) -> Vec<String> {
        let action = SHORTCUTS.iter().find(|a| a.id == action).unwrap();
        let mut conflicts =
            self.shortcut_conflicts(action.contexts, bindings, Some(action.id), shortcut_overlap);
        if action.contexts.contains(&Context::Race) {
            for profile in profiles.into_iter().filter(|p| p.controller == "human") {
                for (label, key) in ["Accelerate", "Brake", "Steer left", "Steer right"]
                    .into_iter()
                    .zip(&profile.bindings)
                    .chain(
                        profile
                            .recovery_binding
                            .as_ref()
                            .map(|key| ("Recovery", key)),
                    )
                {
                    if bindings.iter().any(|binding| profile_overlap(key, binding)) {
                        let message = format!("{}: {label} (in-race)", profile.name);
                        if !conflicts.contains(&message) {
                            conflicts.push(message);
                        }
                    }
                }
            }
        }
        conflicts
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_contexts_allow_intentional_reuse_on_keyboard_and_controllers() {
        let keys = Keybinds::default();
        let profiles = crate::profiles::defaults().unwrap();
        for action in SHORTCUTS {
            for bindings in [&*keys.0, keys.controller(0)] {
                let conflicts = keys.binding_conflicts(action.id, &bindings[action.id], &profiles);
                assert!(conflicts.is_empty(), "{}: {conflicts:?}", action.id);
            }
        }
        for profile in &profiles {
            assert!(keys.profile_conflicts(profile).is_empty());
        }
    }

    #[test]
    fn profile_controls_share_race_context_but_not_menu_or_drone_contexts() {
        let mut keys = Keybinds::default();
        let mut player = crate::profiles::defaults().unwrap().remove(0);
        player.recovery_binding = Some("KeyV".into());
        assert_eq!(
            keys.profile_conflicts(&player),
            ["Toggle race HUD (in-race)"]
        );
        player.recovery_binding = Some("KeyP".into());
        assert!(keys.profile_conflicts(&player).is_empty());
        player.bindings[0] = "KeyW".into();
        assert!(keys.profile_conflicts(&player).is_empty());
        // Use the actual edited shortcuts, not their default keys.
        std::sync::Arc::make_mut(&mut keys.0).insert("hud".into(), vec!["KeyP".into()]);
        assert_eq!(
            keys.profile_conflicts(&player),
            ["Toggle race HUD (in-race)"]
        );
    }

    #[test]
    fn shortcut_edits_check_other_actions_alternatives_and_human_profiles() {
        let keys = Keybinds::default();
        let profiles = crate::profiles::defaults().unwrap();
        let conflicts = keys.binding_conflicts("hud", &["KeyB".into(), "KeyT".into()], &profiles);
        assert!(
            conflicts
                .iter()
                .any(|c| c.starts_with("Toggle car name labels"))
        );
        assert!(conflicts.iter().any(|c| c == "Player: Recovery (in-race)"));
        assert!(
            keys.binding_conflicts("previous_page", &["KeyT".into()], &profiles)
                .is_empty()
        );
        assert!(
            keys.binding_conflicts("hud", &["KeyV".into()], &profiles)
                .is_empty()
        );
    }

    #[test]
    fn chords_account_for_raw_profile_keys_modifiers_axes_and_controller_slots() {
        assert!(!shortcut_overlap("Digit1", "Ctrl+Digit1"));
        assert!(shortcut_overlap("ControlLeft+KeyB", "Ctrl+KeyB"));
        assert!(shortcut_overlap("Shift+Ctrl+KeyB", "Ctrl+Shift+KeyB"));
        assert!(!shortcut_overlap(
            "Pad1:South",
            "Pad1:LeftTrigger+Pad1:South"
        ));
        assert!(profile_overlap("Digit1", "Ctrl+Digit1"));
        assert!(profile_overlap("ControlRight", "Ctrl+Digit1"));
        assert!(!profile_overlap("ControlRight", "ControlLeft+Digit1"));
        assert!(profile_overlap(
            "Pad1:LeftStickX+",
            "Pad1:LeftTrigger+Pad1:LeftStickX+"
        ));
        assert!(!profile_overlap("Pad2:South", "Pad1:South"));
        let mut keys = Keybinds::default();
        let mut pad = controller_defaults(0);
        pad.insert("hud".into(), vec!["Pad1:South".into()]);
        std::sync::Arc::make_mut(&mut keys.1).insert(1, pad);
        let mut player = crate::profiles::defaults().unwrap().remove(0);
        player.bindings = crate::profiles::gamepad_bindings(0);
        player.recovery_binding = Some("Pad1:South".into());
        assert_eq!(
            keys.profile_conflicts(&player),
            ["Toggle race HUD (in-race)"]
        );
        player.recovery_binding = Some("Pad2:South".into());
        assert!(keys.profile_conflicts(&player).is_empty());
    }
}
