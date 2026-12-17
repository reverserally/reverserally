//! Mobile field groups and labels over the shared race settings.
use super::*;

pub fn fields(menu: &Menu, section: ComponentFocus) -> Vec<usize> {
    let pointers: Vec<&str> = match section.touch_section() {
        ComponentFocus::Settings => RACE_SETTINGS.iter().map(|(p, _)| *p).collect(),
        // Season rounds capture object style; seasons leave track display to race setup.
        ComponentFocus::Rules => rule_fields(menu)
            .chain(SEASON)
            .chain(
                TRACK_DISPLAY
                    .iter()
                    .filter(|_| menu.setup_mode != Mode::Season),
            )
            .map(|(p, _)| *p)
            .collect(),
        // Cards have room for the separate settings the desktop Skill row combines.
        ComponentFocus::Ai => vec![
            "/game/ai_skill_mode",
            "/game/ai_dynamic_baseline_mode",
            "/game/ai_dynamic_baseline",
            "/game/ai_challenge",
            "/game/ai_race_adjustment",
            "/game/ai_dynamic_range",
            "/game/ai_skill_randomisation",
            "/game/ai_catch_up",
            "/game/ai_consistency_override",
            "/game/ai_aggression_override",
        ],
        ComponentFocus::Conditions => vec![
            "/game/lighting/start_time",
            "/game/lighting/cycle_minutes",
            "/game/weather/mode",
            "/game/weather/preset",
            "/game/weather/scenario",
            "/game/weather/cycle_minutes",
            "/game/weather/variability",
            "/game/use_track_weather",
            "/game/weather/rain_chance",
        ],
        _ => Vec::new(),
    };
    let config = settings(menu);
    pointers
        .into_iter()
        .filter_map(|p| RACE.iter().position(|f| f.pointer == p))
        .filter(|&i| RACE[i].visible(&config))
        .collect()
}
pub fn value(menu: &Menu, index: usize) -> (String, bool) {
    let field = RACE[index];
    let config = settings(menu);
    let doc = serde_json::to_value(&config).unwrap();
    let forced = menu.race_length() == 0
        && menu.hotlap
        && (field.pointer.starts_with("/consumables/")
            || matches!(
                field.pointer,
                "/game/rolling_start" | "/game/slipstream" | "/game/blue_flags"
            ));
    if forced {
        return ("Off in Hotlap".into(), false);
    }
    if multiplayer_only(menu, field.pointer) {
        return ("On in multiplayer".into(), false);
    }
    if seasons_only(menu, field.pointer) {
        return ("Seasons only".into(), false);
    }
    if dynamic_only(menu, field.pointer) {
        return ("Dynamic only".into(), false);
    }
    if reverserally_engine::settings::condition_override(field.pointer)
        .is_some_and(|p| doc.pointer(p).and_then(Value::as_bool) == Some(true))
    {
        return ("Track".into(), true);
    }
    let value = field.value(&doc);
    if field.pointer == "/consumables/fuel_use" {
        return (fuel_use_label(menu, value.as_u64().unwrap_or(0)), true);
    }
    (crate::options::value_label(field, &value), true)
}
