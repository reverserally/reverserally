//! Read-only data for the browser's local race screens.
use super::*;
use crate::race::{Race, format_ticks};
use reverserally_game::{car_visual::Asset, settings::HudPositions};

#[path = "../../crates/race-ui/src/hud/clock.rs"]
pub(super) mod clock;
#[path = "../../crates/race-ui/src/race_ui/finish_text.rs"]
mod finish_text;
struct Standing {
    laps: u32,
    position: usize,
}
#[path = "../../crates/core/src/fuel.rs"]
pub(super) mod fuel;
#[path = "../../crates/race-ui/src/hud/order.rs"]
mod order;
#[path = "../../crates/race-ui/src/hud/forecast/pictogram.rs"]
mod pictogram;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_name = prepareRaceScreens)]
    fn prepare_screens(json: &str);
    #[wasm_bindgen(js_name = presentCarImage)]
    fn car_image(slot: usize, kind: &str, width: u32, height: u32, pixels: &[u8]);
    #[wasm_bindgen(js_name = presentLeaderboard)]
    fn leaderboard(progress: &str, timer: &str, distance: &str, now: &str, next: &str, later: &str);
    #[wasm_bindgen(js_name = presentLeaderboardRow)]
    fn leaderboard_row(
        rank: usize,
        slot: usize,
        warning: bool,
        last: Option<String>,
        highlight: &str,
        last_highlight: &str,
        dnf: bool,
        flag: bool,
        service: &str,
        meters: &[u8],
        wet: bool,
    );
    #[wasm_bindgen(js_name = presentStartLights)]
    fn lights(count: u8);
    #[wasm_bindgen(js_name = setRaceDisplay)]
    fn set_display(hud: bool, modern: bool);
    #[wasm_bindgen(js_name = presentWeatherImage)]
    fn weather_image(label: &str, pixels: &[u8]);
}

pub(super) fn modern(game: &Game) -> bool {
    game.hud_style.resolve(game.package.launch.track.is_gr2())
        == reverserally_game::settings::HudStyle::Modern
}

pub(super) fn display(game: &Game) {
    set_display(game.hud, modern(game));
}

fn forecast(game: &Game) -> Option<[&'static str; 3]> {
    use reverserally_game::weather::Mode;
    let world = &game.run.session.world;
    if world.weather.mode == Mode::Fixed {
        return None;
    }
    let schedule = world.weather_schedule();
    let tick = game.run.frame.source_tick;
    Some(std::array::from_fn(|i| {
        let sample = if i == 0 {
            game.run.frame.weather
        } else {
            world.weather.sample(
                (tick / schedule.cycle_ticks + i as u64) * schedule.cycle_ticks,
                0.,
                schedule,
            )
        };
        pictogram::icon(sample).label()
    }))
}

fn meter_mask(game: &Game) -> [bool; 3] {
    let s = &game.run.session.world.settings;
    [
        s.tyre_wear > 0 || game.run.session.world.weather.can_wet(),
        s.damage > 0 || s.car_collision_damage > 0 || s.scenery_collision_damage > 0,
        s.fuel_use > 0,
    ]
}

pub(super) fn prepare(game: &Game, cars: &[Asset]) {
    let track = &game.package.launch.track;
    let roster = &game.run.session.metadata.roster;
    let drivers: Vec<_> = (0..cars.len())
        .map(|i| {
            json!({
                "name": finish_text::short(&roster[i].label, 19),
                "car": finish_text::short(&roster[i].car_name, 22),
                "short": roster[i].short_name, "grid":roster[i].grid_slot_or(i)
            })
        })
        .collect();
    let record = track.records.slots[0].as_ref();
    prepare_screens(&json!({"track":track.name, "drivers":drivers, "distance":finish_text::distance(&game.run.race,track),
        "local_slot":game.room.slot(), "modern":modern(game), "hud":game.hud, "meters":meter_mask(game),
        "record":record.map(|r| r.centiseconds).map(format_ticks), "record_seconds":record.map(|r| r.centiseconds).map(clock::time),
        "record_model":record.filter(|r| r.car_mesh.is_some()), "holder":record.map(|r| &r.driver), "record_car":record.and_then(|r| r.car_name.as_ref()), "date":record.and_then(|r| r.date.as_ref()), "records_available":track.records.available
    }).to_string());
    if forecast(game).is_some() {
        for preset in reverserally_game::weather::Preset::ALL {
            let icon = pictogram::texture(preset);
            weather_image(
                preset.label(),
                icon.data.as_deref().expect("CPU weather icon"),
            );
        }
    }
    for (slot, car) in cars.iter().enumerate() {
        for (kind, image) in [
            ("preview", car.preview_image()),
            ("hud", car.hud_icon_sized([64, 59]).image()),
        ] {
            car_image(
                slot,
                kind,
                image.width(),
                image.height(),
                image.data.as_deref().expect("CPU car preview"),
            );
        }
    }
}

pub(super) fn best_times(game: &Game) -> (Option<u64>, Option<u64>) {
    let racers = &game.run.race.racers;
    let records = &game.package.launch.track.records;
    let record = records
        .available
        .then(|| {
            records.slots[0]
                .as_ref()
                .map(|r| r.centiseconds)
                .filter(|t| *t > 0)
                .into_iter()
                .chain(racers.iter().filter_map(Race::best_record_lap))
                .min()
        })
        .flatten();
    (racers.iter().filter_map(Race::best_lap).min(), record)
}

pub(super) fn results(game: &Game) -> Value {
    let race = &game.run.race;
    let track = &game.package.launch.track;
    let (fastest, record) = best_times(game);
    let mut rows: Vec<_> = race
        .classification(&game.awards, None)
        .into_iter()
        .enumerate()
        .collect();
    rows.sort_by_key(|(_, r)| r.display_order);
    let rows: Vec<_> = rows.into_iter().map(|(slot,r)| {
        let best = r.best_lap_ticks;
        let highlight = if best.is_some() && best == record && best == race.racers[slot].best_record_lap() {"record"}
            else if best.is_some() && best == fastest {"fastest"} else {""};
        json!({"slot":slot,"rank":r.position, "finish":finish_text::performance(race,track,slot),
            "best":best.map(format_ticks), "lap":r.best_lap_number, "bonus":r.fastest_lap_points, "points":r.points, "highlight":highlight})
    }).collect();
    json!({"rows":rows,"distance":finish_text::distance(race,track)})
}

#[derive(PartialEq)]
pub(super) struct HudRow {
    slot: usize,
    warning: bool,
    last: Option<u64>,
    highlight: &'static str,
    last_highlight: &'static str,
    dnf: bool,
    flag: bool,
    service: &'static str,
    meters: [u8; 3],
    wet: bool,
}

#[derive(Default, PartialEq)]
pub(super) struct HudHeader {
    progress: String,
    timer: Option<String>,
    distance: Option<String>,
    forecast: Option<[&'static str; 3]>,
}

pub(super) fn race_order(game: &Game, positions: HudPositions) -> Vec<usize> {
    let race = &game.run.race;
    let roster = &game.run.session.metadata.roster;
    let standings: Vec<_> = race
        .racers
        .iter()
        .enumerate()
        .map(|(i, r)| Standing {
            laps: r.lap_ticks.len() as u32,
            position: roster[i].grid_slot_or(i) + 1,
        })
        .collect();
    order::ordered(Some(race), &standings, positions)
}

pub(super) fn update_hud(
    game: Res<Game>,
    mut previous: Local<HudHeader>,
    mut previous_rows: Local<Vec<HudRow>>,
    mut previous_lights: Local<u8>,
) {
    let lit = if !game.paused && game.countdown > 0. {
        (1. + ((2.1 - game.countdown) / 0.7).floor()).clamp(1., 3.) as u8
    } else {
        0
    };
    if *previous_lights != lit {
        lights(lit);
        *previous_lights = lit;
    }
    if !game.hud {
        return;
    }
    let race = &game.run.race;
    let (fastest, record) = best_times(&game);
    let warnings = fuel::fuel_warnings(
        Some(race),
        &game.run.frame,
        game.run.session.world.settings.fuel_use,
        game.package.launch.track.lap_length_meters,
    );
    let order = race_order(&game, HudPositions::Checkpoint);
    let rows: Vec<_> = order
        .into_iter()
        .map(|i| {
            let r = &race.racers[i];
            let c = &game.run.frame.consumables[i];
            let last = r.lap_ticks.last().copied();
            let best = r.best_lap();
            let highlight = if record.is_some() && r.best_record_lap() == record {
                "record"
            } else if best.is_some() && best == fastest {
                "fastest"
            } else {
                ""
            };
            let last_highlight = if r.complete() {
                "finished"
            } else if let Some(lap) = r.lap_ticks.len().checked_sub(1) {
                if lap > 0 && !r.boosted(lap) && record.is_some() && last == record {
                    "record"
                } else if fastest.is_some() && last == fastest {
                    "fastest"
                } else if lap > 0 && last == best {
                    "personal"
                } else {
                    ""
                }
            } else {
                ""
            };
            HudRow {
                slot: i,
                warning: warnings[i],
                last,
                highlight,
                last_highlight,
                dnf: r.dnf,
                flag: r.complete(),
                service: if game.run.frame.servicing[i] {
                    "PIT"
                } else if c.pit_limiter {
                    "LIM"
                } else {
                    ""
                },
                meters: [c.tyre_condition_raw, c.damage_raw, c.fuel_raw]
                    .map(|v| ((u32::from(v) * 100 + 32767) / 65535) as u8),
                wet: c.wet_tyres,
            }
        })
        .collect();
    for (rank, row) in rows.iter().enumerate() {
        if previous_rows.get(rank) != Some(row) {
            leaderboard_row(
                rank,
                row.slot,
                row.warning,
                row.last.map(clock::time),
                row.highlight,
                row.last_highlight,
                row.dnf,
                row.flag,
                row.service,
                &row.meters,
                row.wet,
            );
        }
    }
    *previous_rows = rows;
    let distance = race.kilometer_distance.as_ref().map(|d| {
        format!(
            "{:.1} km to go",
            f64::from(race.target_laps.saturating_sub(race.leader_laps()))
                * f64::from(d.lap_meters)
                / 1000.
        )
    });
    let header = HudHeader {
        progress: clock::progress(race),
        timer: clock::session_countdown(race),
        distance,
        forecast: forecast(&game),
    };
    if *previous != header {
        let [now, next, later] = header.forecast.unwrap_or([""; 3]);
        leaderboard(
            &header.progress,
            header.timer.as_deref().unwrap_or_default(),
            header.distance.as_deref().unwrap_or_default(),
            now,
            next,
            later,
        );
        *previous = header;
    }
}
