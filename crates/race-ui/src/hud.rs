//! GeneRally-style bottom strip. All values are observations, never simulation state.
use bevy::{
    asset::RenderAssetUsages,
    image::ImageSampler,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use reverserally_core::{bridge::Consumables, race::Session, simulation::Simulation};
use reverserally_engine::{session::Driver, settings::HudPositions, track_records::Records};
pub mod floating;
pub mod forecast;
pub mod lap_split;
pub mod meters;
pub mod modern;
mod order;
pub use order::event_progress;
pub mod pit_meter;
mod rally;

use raster::Canvas;
pub use raster::Icon;
pub use reverserally_visual::car_raster as raster;

pub fn apply_palette(visual: Res<reverserally_core::car::Visual>, mut bars: Query<&mut Bar>) {
    for mut bar in &mut bars {
        bar.icons = visual
            .0
            .iter()
            .map(reverserally_core::car::Asset::hud_icon)
            .collect();
        bar.previous = None;
    }
}
pub const WHITE: [u8; 3] = [238, 246, 249];
pub const YELLOW: [u8; 3] = [255, 242, 0];
pub const GREEN: [u8; 3] = [0, 235, 0];
const BLUE: [u8; 3] = [40, 155, 255];
pub const PURPLE: [u8; 3] = [215, 140, 255];
pub const RED: [u8; 3] = [255, 24, 12];
/// Penalty tags and penalised laps share the missed-checkpoint cue's amber.
pub const PENALTY: [u8; 3] = [255, 166, 10];

/// A driver's time penalty in whole seconds, in three characters. Totals of
/// 105 s and more drop the plus sign.
pub fn penalty_tag(ticks: u64) -> String {
    match ticks / 100 {
        0 => String::new(),
        seconds @ 1..105 => format!("+{seconds}"),
        seconds => seconds.min(999).to_string(),
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Standing {
    pub position: usize,
    laps: u32,
    last_ticks: Option<u64>,
    /// The displayed lap time includes a penalised missed checkpoint.
    penalised: bool,
    timing: Timing,
    split: Option<rally::Split>,
    lap_split: Option<lap_split::Split>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Timing {
    best: Option<u64>,
    best_full: Option<u64>,
    valid: bool,
    personal_best: bool,
    record_eligible: bool,
}

impl Standing {
    fn new(
        position: usize,
        racer: Option<&reverserally_core::race::Race>,
        show_best: bool,
    ) -> Self {
        let Some(racer) = racer else {
            return Self {
                position,
                ..default()
            };
        };
        let first = racer.first_timed_lap();
        let index = if show_best {
            racer.best_lap_index()
        } else {
            racer.lap_ticks.len().checked_sub(1)
        };
        let last_ticks = index.map(|i| racer.lap_ticks[i]);
        let best = racer.best_lap();
        let best_full = racer.best_record_lap();
        Self {
            position,
            laps: racer.lap_ticks.len() as u32,
            last_ticks,
            penalised: index.is_some_and(|i| racer.penalised(i)),
            split: None,
            lap_split: None,
            timing: Timing {
                best,
                best_full,
                valid: index.zip(first).is_some_and(|(i, first)| i >= first)
                    && last_ticks.is_some_and(|t| t > 0),
                // A driver's first timed lap has no earlier personal time to compare.
                personal_best: index.zip(first).is_some_and(|(i, first)| i > first)
                    && last_ticks == best,
                // A best-time summary may also match a later full lap when times tie.
                // An AI's lap above skill 100 sets no record.
                record_eligible: if show_best {
                    last_ticks.is_some() && last_ticks == best_full
                } else {
                    index.is_some_and(|i| i > 0 && !racer.boosted(i))
                },
            },
        }
    }
}

fn lap_colors(
    standings: &[Standing],
    _qualifying: bool,
    records: Option<&Records>,
) -> Vec<[u8; 3]> {
    let fastest = standings.iter().filter_map(|s| s.timing.best).min();
    let record = record_time(standings, records);
    standings
        .iter()
        .map(|s| {
            if s.penalised {
                PENALTY
            } else if !s.timing.valid {
                WHITE
            } else if s.timing.record_eligible && record.is_some() && s.last_ticks == record {
                RED
            } else if fastest.is_some() && s.last_ticks == fastest {
                PURPLE
            } else if s.timing.personal_best {
                GREEN
            } else {
                WHITE
            }
        })
        .collect()
}

/// Record threshold includes eligible full laps already completed in this session.
fn record_time(standings: &[Standing], records: Option<&Records>) -> Option<u64> {
    if let Some(records) = records.filter(|records| records.available) {
        records
            .best()
            .map(|record| record.centiseconds)
            .filter(|&t| t > 0)
            .into_iter()
            .chain(standings.iter().filter_map(|s| s.timing.best_full))
            .min()
    } else {
        None
    }
}

/// The track record a HUD shows: the captured one until an eligible full lap
/// of this session beats it. Its threshold matches the red record highlights;
/// equal times keep the earlier holder, like the saved table.
#[derive(Clone, Debug, PartialEq, Eq)]
struct TrackRecord {
    centiseconds: u64,
    holder: String,
}

fn track_record(
    captured: &Records,
    roster: &[Driver],
    standings: &[Standing],
    records: Option<&Records>,
) -> Option<TrackRecord> {
    let held = captured
        .best()
        .filter(|record| record.centiseconds > 0)
        .map(|record| TrackRecord {
            centiseconds: record.centiseconds,
            holder: record.driver.clone(),
        });
    let session = records
        .filter(|records| records.available)
        .and_then(|_| {
            standings
                .iter()
                .enumerate()
                .filter_map(|(driver, s)| Some((s.timing.best_full.filter(|&t| t > 0)?, driver)))
                .min()
        })
        .filter(|&(time, _)| held.as_ref().is_none_or(|held| time < held.centiseconds));
    session
        .map(|(centiseconds, driver)| TrackRecord {
            centiseconds,
            holder: roster
                .get(driver)
                .map_or_else(String::new, |driver| driver.label.clone()),
        })
        .or(held)
}

fn position_colors(standings: &[Standing], records: Option<&Records>) -> Vec<Option<[u8; 3]>> {
    let fastest = standings.iter().filter_map(|s| s.timing.best).min();
    let record = record_time(standings, records);
    standings
        .iter()
        .map(|s| {
            if record.is_some() && s.timing.best_full == record {
                Some(RED)
            } else if fastest.is_some() && s.timing.best == fastest {
                Some(PURPLE)
            } else {
                None
            }
        })
        .collect()
}

/// Best-lap highlights for results; personal-best green belongs to live HUD timing.
pub fn best_lap_colors(sim: &Simulation) -> Vec<Option<Color>> {
    let Some(race) = &sim.race else {
        return vec![None; sim.current.count];
    };
    let observations: Vec<_> = race
        .racers
        .iter()
        .enumerate()
        .map(|(i, racer)| Standing::new(i + 1, Some(racer), true))
        .collect();
    lap_colors(
        &observations,
        race.qualifying,
        Some(&sim.log.launch.track.records),
    )
    .into_iter()
    .map(|rgb| matches!(rgb, RED | PURPLE).then(|| Color::srgb_u8(rgb[0], rgb[1], rgb[2])))
    .collect()
}

/// Each driver's last lap in the leaderboard's colour: red for a track
/// record, purple for the session's fastest, green for a personal best and
/// amber for a penalised lap.
pub fn last_lap_colors(sim: &Simulation) -> Vec<[u8; 3]> {
    let Some(race) = &sim.race else {
        return vec![WHITE; sim.current.count];
    };
    let observations: Vec<_> = race
        .racers
        .iter()
        .enumerate()
        .map(|(i, racer)| Standing::new(i + 1, Some(racer), false))
        .collect();
    lap_colors(
        &observations,
        race.qualifying,
        Some(&sim.log.launch.track.records),
    )
}

/// The field in the leaderboard's order, as roster indices: qualifying by
/// best lap, races by `positions` with the grid before the first lap.
/// Rally stages, whose live order depends on whose times are compared, put
/// finishers in finishing order, then drivers on the stage, then those yet
/// to start, then retirements.
pub fn running_order(race: &Session, roster: &[Driver], positions: HudPositions) -> Vec<usize> {
    if race.rally {
        let mut order: Vec<_> = (0..race.racers.len()).collect();
        order.sort_by_key(|&i| {
            let racer = &race.racers[i];
            (
                race.finish_order
                    .iter()
                    .position(|&j| j == i)
                    .unwrap_or(usize::MAX),
                racer.dnf,
                !racer.started,
                racer.start_tick,
                i,
            )
        });
        return order;
    }
    let standings: Vec<_> = race
        .racers
        .iter()
        .enumerate()
        .map(|(i, racer)| {
            let grid = roster.get(i).map_or(i, |driver| driver.grid_slot_or(i));
            Standing::new(grid + 1, Some(racer), false)
        })
        .collect();
    order::ordered(Some(race), &standings, positions)
}

/// Keep each driver's timing in their roster slot and rank the field by scored laps.
fn standings(race: &Session, roster: &[Driver]) -> Vec<Standing> {
    if race.rally {
        return race
            .racers
            .iter()
            .enumerate()
            .map(|(i, r)| {
                let mut standing = Standing::new(
                    race.finish_order
                        .iter()
                        .position(|&j| j == i)
                        .map_or(0, |p| p + 1),
                    Some(r),
                    false,
                );
                standing.last_ticks = r.started.then(|| r.stage_ticks());
                // The stage clock spans every lap of the stage.
                standing.penalised = !r.penalties.is_empty();
                standing.timing = Timing::default();
                standing.split = rally::split(race, i);
                standing.position = standing.split.as_ref().map_or(0, |s| s.position);
                standing
            })
            .collect();
    }
    if race.qualifying {
        let order = race.qualifying_order();
        return race
            .racers
            .iter()
            .enumerate()
            .map(|(i, racer)| {
                Standing::new(
                    order.iter().position(|&driver| driver == i).unwrap() + 1,
                    Some(racer),
                    true,
                )
            })
            .collect();
    }
    let mut standings: Vec<_> = race
        .racers
        .iter()
        .enumerate()
        .map(|(i, racer)| {
            let grid = roster.get(i).map_or(i, |driver| driver.grid_slot_or(i));
            Standing::new(grid + 1, Some(racer), false)
        })
        .collect();
    for (rank, i) in order::ordered(Some(race), &standings, HudPositions::Lap)
        .into_iter()
        .enumerate()
    {
        standings[i].position = rank + 1;
    }
    standings
}

fn driving_standings(sim: &Simulation) -> Vec<Standing> {
    (0..sim.current.count)
        .map(|i| {
            let observer = sim.lap_observers().get(i).map(|r| {
                let mut r = r.clone();
                r.truncate_observations(sim.current.source_tick);
                r
            });
            Standing::new(i + 1, observer.as_ref(), false)
        })
        .collect()
}

#[derive(PartialEq, Eq)]
struct EventKey {
    generation: u64,
    counts: [usize; reverserally_core::bridge::MAX_PLAYERS],
    finish: [Option<usize>; reverserally_core::bridge::MAX_PLAYERS],
    dnf: [bool; reverserally_core::bridge::MAX_PLAYERS],
}

impl EventKey {
    fn new(sim: &Simulation) -> Self {
        let race = sim.race.as_ref();
        Self {
            generation: sim.bridge.generation,
            counts: std::array::from_fn(|i| {
                sim.lap_observers().get(i).map_or(0, |r| {
                    if race.is_some() {
                        r.events.len()
                    } else {
                        r.events
                            .partition_point(|e| e.tick <= sim.current.source_tick)
                    }
                })
            }),
            finish: std::array::from_fn(|i| race.and_then(|r| r.finish_order.get(i).copied())),
            dnf: std::array::from_fn(|i| race.and_then(|r| r.racers.get(i)).is_some_and(|r| r.dnf)),
        }
    }
}

mod clock;
use clock::countdown;
use clock::distance_progress;
pub use clock::time;
pub use clock::{progress, session_countdown};

#[derive(Clone, PartialEq)]
struct Meters {
    heights: [i32; 3],
    percentages: [u32; 3],
    limiter: bool,
    wet_tyres: bool,
}
impl From<Consumables> for Meters {
    fn from(value: Consumables) -> Self {
        Self {
            heights: [
                meter(value.tyre_condition_raw),
                meter(value.damage_raw),
                meter(value.fuel_raw),
            ],
            percentages: [value.tyre_condition_raw, value.damage_raw, value.fuel_raw]
                .map(|raw| (u32::from(raw) * 100 + 32767) / 65535),
            limiter: value.pit_limiter,
            wet_tyres: value.wet_tyres,
        }
    }
}

#[derive(Clone, PartialEq)]
pub struct Snapshot {
    standings: Vec<Standing>,
    consumables: Vec<Meters>,
    servicing: Vec<bool>,
    fuel_warning: Vec<bool>,
    progress: String,
    distance: String,
    countdown: Option<String>,
    record: Option<TrackRecord>,
    lap_colors: Vec<[u8; 3]>,
    position_colors: Vec<Option<[u8; 3]>>,
    dnf: Vec<bool>,
    pub finished: Vec<bool>,
    /// Race time penalty tags; qualifying and practice only invalidate laps.
    penalties: Vec<String>,
}
impl Snapshot {
    fn new(sim: &Simulation, standings: Vec<Standing>) -> Self {
        let race = sim.race.as_ref();
        let records = (race.is_some() || sim.log.launch.metadata.launch_options.hotlap)
            .then_some(&sim.log.launch.track.records);
        Self {
            record: track_record(
                &sim.log.launch.track.records,
                &sim.log.launch.metadata.roster,
                &standings,
                records,
            ),
            lap_colors: lap_colors(&standings, race.is_some_and(|r| r.qualifying), records),
            position_colors: position_colors(&standings, records),
            standings,
            consumables: sim.current.consumables[..sim.current.count]
                .iter()
                .copied()
                .map(Meters::from)
                .collect(),
            servicing: sim.current.servicing[..sim.current.count].to_vec(),
            fuel_warning: session_fuel_warnings(sim),
            progress: race.map_or_else(
                || {
                    if sim.log.launch.metadata.launch_options.hotlap {
                        "Hotlap".into()
                    } else {
                        "Practice".into()
                    }
                },
                |race| rally::progress(sim).unwrap_or_else(|| progress(race)),
            ),
            countdown: race.and_then(|race| {
                if race.staggered_qualifying {
                    let driver = (0..sim.current.count)
                        .filter(|&i| !sim.bridge.ai[i] && !race.racers[i].ended())
                        .min_by_key(|&i| race.racers[i].start_tick)
                        .unwrap_or_else(|| sim.rally_camera_driver(0));
                    race.minutes.map(|m| {
                        countdown(
                            (u64::from(m) * 6000).saturating_sub(
                                race.elapsed_ticks
                                    .saturating_sub(race.racers[driver].start_tick),
                            ),
                        )
                    })
                } else {
                    session_countdown(race)
                }
            }),
            distance: race.map_or_else(String::new, distance_progress),
            dnf: (0..sim.current.count)
                .map(|i| race.is_some_and(|r| r.racers[i].dnf))
                .collect(),
            finished: (0..sim.current.count)
                .map(|i| race.is_some_and(|r| r.racers[i].complete()))
                .collect(),
            penalties: (0..sim.current.count)
                .map(|i| {
                    race.filter(|r| !r.qualifying)
                        .map_or_else(String::new, |r| penalty_tag(r.racers[i].penalty_ticks()))
                })
                .collect(),
        }
    }

    pub fn time_color(&self, driver: usize) -> [u8; 3] {
        if self.finished[driver] {
            YELLOW
        } else {
            self.lap_colors[driver]
        }
    }

    /// Classic's status corner: service first, then the penalty, which also
    /// replaces the chequered flag because the finish time already turns yellow.
    fn status_label(&self, driver: usize) -> (String, [u8; 3]) {
        match self.service_label(driver) {
            "" => (self.penalties[driver].clone(), PENALTY),
            service => (service.into(), WHITE),
        }
    }

    fn flags(&self) -> Vec<bool> {
        self.finished
            .iter()
            .zip(&self.penalties)
            .map(|(&finished, penalty)| finished && penalty.is_empty())
            .collect()
    }

    fn service_label(&self, driver: usize) -> &str {
        if self.finished[driver] {
            ""
        } else if self.servicing[driver] {
            "PIT"
        } else if self.consumables[driver].limiter {
            "LIM"
        } else {
            ""
        }
    }
}

pub use reverserally_core::fuel;
pub use reverserally_core::render_shared::session_fuel_warnings;

fn position_label(
    position: usize,
    fuel_warning: bool,
    highlight: Option<[u8; 3]>,
) -> (String, [u8; 3]) {
    if fuel_warning {
        ("F".into(), RED)
    } else {
        (
            if position == 0 {
                "-".into()
            } else {
                position.to_string()
            },
            highlight.unwrap_or(YELLOW),
        )
    }
}

#[derive(Component)]
pub struct Bar {
    image: Handle<Image>,
    canvas: Canvas,
    icons: Vec<Icon>,
    name: String,
    slots: Vec<Slot>,
    pub previous: Option<Snapshot>,
    event_key: Option<EventKey>,
    standings: Vec<Standing>,
}

#[derive(Clone, Copy)]
enum Field {
    Name,
    Record,
    Progress,
    Distance,
    Countdown,
    Position(usize),
    Laps(usize),
    Last(usize),
    Service(usize),
}

#[derive(Component)]
pub struct Label {
    root: Entity,
    container: Entity,
    field: Field,
    bounds: [f32; 4],
    size: f32,
}

#[derive(Component)]
pub struct LabelBox;

type LabelBoxes<'w, 's> =
    Query<'w, 's, &'static mut Node, (With<LabelBox>, Without<Bar>, Without<forecast::Panel>)>;

type LabelContent<'a> = (&'a Label, &'a mut Text, &'a mut TextFont, &'a mut TextColor);
type ClassicLabels<'w, 's> = (
    Query<'w, 's, LabelContent<'static>>,
    LabelBoxes<'w, 's>,
    meters::Ui<'w, 's>,
    forecast::Ui<'w, 's>,
);

fn label(
    commands: &mut Commands,
    parent: Entity,
    field: Field,
    bounds: [f32; 4],
    size: f32,
    justify: Justify,
) {
    let [x, y, width, height] = bounds;
    let container = commands
        .spawn((
            LabelBox,
            Node {
                position_type: PositionType::Absolute,
                left: percent(x * 100. / WIDTH as f32),
                top: percent(y * 100. / HEIGHT as f32),
                width: percent(width * 100. / WIDTH as f32),
                height: percent(height * 100. / HEIGHT as f32),
                justify_content: if justify == Justify::Right {
                    JustifyContent::End
                } else {
                    JustifyContent::Start
                },
                align_items: AlignItems::Center,
                overflow: Overflow::clip(),
                ..default()
            },
            bevy::ui::FocusPolicy::Pass,
            ChildOf(parent),
        ))
        .id();
    commands.spawn((
        Label {
            root: parent,
            container,
            field,
            bounds,
            size,
        },
        Text::default(),
        TextFont {
            font_size: FontSize::Px(size),
            ..default()
        },
        TextColor(Color::srgb_u8(WHITE[0], WHITE[1], WHITE[2])),
        TextLayout::no_wrap(),
        Node {
            flex_shrink: 0.,
            ..default()
        },
        bevy::ui::FocusPolicy::Pass,
        ChildOf(container),
    ));
}

mod classic_layout;
pub use classic_layout::height;
use classic_layout::{BLACK, HEIGHT, Slot, TEAL, WIDTH, slots};

fn classic_meter(slots: &[Slot], driver: usize, index: usize, value: &Meters) -> meters::Spec {
    let slot = slots[driver];
    // Integer column division can make neighboring slots differ by one reference pixel.
    let width_scale = slots
        .iter()
        .filter(|s| s.y_scale == slot.y_scale)
        .map(|s| s.x_scale)
        .fold(f32::INFINITY, f32::min);
    meters::Spec::vertical(
        [
            slot.x(-124.),
            slot.y(39.),
            9. * width_scale,
            21. * slot.y_scale,
        ],
        [
            2. * width_scale,
            2. * slot.y_scale,
            2. * width_scale,
            2. * slot.y_scale,
        ],
        value.heights[index] as f32 / 17.,
    )
    .in_row(index, 3, width_scale, None)
}

pub fn spawn(commands: &mut Commands, images: &mut Assets<Image>, sim: &Simulation) {
    modern::spawn(commands, images, sim);
    let canvas = Canvas::new(WIDTH, HEIGHT, TEAL);
    let mut image = Image::new(
        Extent3d {
            width: WIDTH as u32,
            height: HEIGHT as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        canvas.pixels.clone(),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::nearest();
    let image = images.add(image);
    let icons: Vec<_> = sim
        .bridge
        .ids
        .iter()
        .map(|id| {
            let asset = reverserally_core::car::Asset::from(
                sim.log.launch.visual(id).expect("launch car").clone(),
            );
            asset.hud_icon()
        })
        .collect();
    let count = icons.len();
    let slots = slots(&sim.bridge.ai[..count]);
    let root = commands
        .spawn((
            reverserally_core::render_shared::Hud,
            Bar {
                image: image.clone(),
                canvas,
                icons,
                name: sim.log.launch.track.name.clone(),
                slots: slots.clone(),
                previous: None,
                event_key: None,
                standings: Vec::new(),
            },
            // Labels use the full node width even when the HUD height is capped.
            // Stretch the texture into those same bounds instead of letterboxing it.
            ImageNode::new(image).with_mode(bevy::ui::widget::NodeImageMode::Stretch),
            GlobalZIndex(10),
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                bottom: px(0),
                width: percent(100),
                height: px(HEIGHT as f32),
                ..default()
            },
            bevy::ui::FocusPolicy::Pass,
        ))
        .id();
    meters::spawn(
        commands,
        root,
        (0..count).flat_map(|driver| (0..3).map(move |i| meters::Source::Classic(driver, i))),
    );
    forecast::spawn(commands, images, root, Some(count));
    let info_fields = if count <= 6 {
        vec![
            (
                Field::Name,
                [8., 4., if sim.race.is_some() { 212. } else { 296. }, 24.],
                20.,
                Justify::Left,
            ),
            (Field::Record, [8., 38., 176., 24.], 18., Justify::Left),
            (Field::Progress, [192., 38., 120., 24.], 18., Justify::Right),
            (Field::Distance, [192., 26., 120., 13.], 11., Justify::Right),
            (Field::Countdown, [220., 4., 92., 24.], 20., Justify::Right),
        ]
    } else {
        vec![
            (Field::Progress, [8., 28., 80., 24.], 18., Justify::Right),
            (Field::Countdown, [8., 4., 80., 24.], 18., Justify::Right),
            (Field::Distance, [8., 51., 80., 13.], 11., Justify::Right),
        ]
    };
    for (field, bounds, size, justify) in info_fields {
        label(commands, root, field, bounds, size, justify);
    }
    for (i, slot) in slots.iter().copied().enumerate() {
        let spacing = slot.x_scale;
        let panel = slot.x(-88.);
        let font = 18.
            * if count <= 12 {
                spacing.max(0.65)
            } else {
                spacing
            };
        for (field, bounds, size, justify) in [
            (
                Field::Position(i),
                [
                    panel + 6. * spacing,
                    7.,
                    if sim.race.as_ref().is_some_and(|r| r.rally) || lap_split::enabled(sim) {
                        20.
                    } else {
                        32.
                    } * spacing,
                    23.,
                ],
                font,
                Justify::Left,
            ),
            (
                Field::Laps(i),
                if sim.race.as_ref().is_some_and(|r| r.rally) || lap_split::enabled(sim) {
                    [panel + 27. * spacing, 7., 48. * spacing, 23.]
                } else {
                    [panel + 40. * spacing, 7., 32. * spacing, 23.]
                },
                font,
                Justify::Right,
            ),
            (
                Field::Last(i),
                [panel + 6. * spacing, 33., 66. * spacing, 24.],
                font,
                Justify::Right,
            ),
            (
                Field::Service(i),
                [
                    slot.left + 2. * spacing,
                    47.,
                    (panel - slot.left - 4. * spacing).max(1.),
                    14.,
                ],
                11. * slot.x_scale,
                Justify::Left,
            ),
        ] {
            let [x, y, w, h] = bounds;
            label(
                commands,
                root,
                field,
                [x, slot.y(y), w, h * slot.y_scale],
                size,
                justify,
            );
        }
    }
}

pub fn update(
    sim: NonSend<Simulation>,
    window: Single<&Window>,
    presentation: (Res<UiScale>, Option<Res<modern::Preferences>>),
    mut bars: Query<(Entity, &mut Bar, &mut Node, &meters::Widgets)>,
    mut images: ResMut<Assets<Image>>,
    labels: ClassicLabels<'_, '_>,
) {
    let (scale, preferences) = presentation;
    let (mut labels, mut boxes, mut meter_ui, mut forecast_ui) = labels;
    for (root, mut bar, mut node, widgets) in &mut bars {
        let display = if preferences
            .as_ref()
            .is_some_and(|p| p.style == reverserally_engine::settings::HudStyle::Modern)
        {
            Display::None
        } else {
            Display::Flex
        };
        if node.display != display {
            node.display = display;
        }
        let next_height = px(height(&window) / scale.0.max(0.01));
        if node.height != next_height {
            node.height = next_height;
        }
        let key = Some(EventKey::new(&sim));
        if bar.event_key != key || bar.standings.len() != sim.current.count {
            let roster = &sim.log.launch.metadata.roster;
            bar.standings = if let Some(race) = &sim.race {
                standings(race, roster)
            } else {
                let mut standings = driving_standings(&sim);
                for (i, standing) in standings.iter_mut().enumerate() {
                    if standing.laps == 0 {
                        standing.position = roster.get(i).map_or(i, |d| d.grid_slot_or(i)) + 1;
                    }
                }
                standings
            };
            lap_split::update(&sim, &mut bar.standings);
            bar.event_key = key;
        }
        let snapshot = Snapshot::new(&sim, bar.standings.clone());
        let changed = bar.previous.as_ref() != Some(&snapshot);
        let show_forecast = forecast::visible(
            &sim,
            preferences.as_ref().is_none_or(|p| p.weather_forecast),
        ) && (sim.current.count <= 6
            || snapshot.countdown.as_ref().is_none_or(String::is_empty));
        let factor = height(&window) / bar.canvas.height as f32 / scale.0.max(0.01);
        forecast_ui.draw(
            root,
            &sim,
            show_forecast,
            forecast::Layout::Classic { factor },
        );
        let meter_scale = Vec2::new(window.width() / WIDTH as f32 / scale.0.max(0.01), factor);
        for widget in &widgets.0 {
            let meters::Source::Classic(driver, index) = widget.source else {
                continue;
            };
            meter_ui.compound(widget, snapshot.consumables[driver].wet_tyres);
            meter_ui.draw(
                widget,
                Some(classic_meter(
                    &bar.slots,
                    driver,
                    index,
                    &snapshot.consumables[driver],
                )),
                meter_scale,
                scale.0.max(0.01) * window.scale_factor(),
            );
        }
        for (label, mut text, mut font, mut color) in &mut labels {
            if label.root != root {
                continue;
            }
            let mut bounds = label.bounds;
            let compact = sim.current.count > 6;
            if compact {
                let countdown = snapshot.countdown.as_ref().is_some_and(|s| !s.is_empty());
                if matches!(label.field, Field::Progress) && !countdown {
                    bounds = if show_forecast {
                        [
                            8.,
                            0.,
                            80.,
                            if snapshot.distance.is_empty() {
                                30.
                            } else {
                                20.
                            },
                        ]
                    } else {
                        [8., 16., 80., 32.]
                    };
                }
                if matches!(label.field, Field::Distance) && !countdown {
                    bounds = [
                        8.,
                        if show_forecast { 19. } else { 48. },
                        80.,
                        if show_forecast { 12. } else { 13. },
                    ];
                }
            } else if show_forecast {
                bounds = match label.field {
                    Field::Name => [8., 4., 104., 24.],
                    Field::Record => [8., 38., 104., 24.],
                    Field::Progress => [248., 38., 64., 24.],
                    Field::Distance => [248., 26., 64., 13.],
                    Field::Countdown => [248., 4., 64., 24.],
                    _ => bounds,
                };
            }
            let mut box_node = boxes.get_mut(label.container).expect("HUD label box");
            let next = (
                percent(bounds[0] * 100. / WIDTH as f32),
                percent(bounds[1] * 100. / HEIGHT as f32),
                percent(bounds[2] * 100. / WIDTH as f32),
                percent(bounds[3] * 100. / HEIGHT as f32),
            );
            if (box_node.left, box_node.top, box_node.width, box_node.height) != next {
                box_node.left = next.0;
                box_node.top = next.1;
                box_node.width = next.2;
                box_node.height = next.3;
            }
            if compact
                && matches!(label.field, Field::Progress | Field::Distance)
                && box_node.justify_content != JustifyContent::Center
            {
                box_node.justify_content = JustifyContent::Center;
            }
            if changed || sim.race.as_ref().is_some_and(|r| r.rally) {
                let (value, rgb) = match label.field {
                    Field::Name => (bar.name.clone(), WHITE),
                    Field::Record => (
                        snapshot.record.as_ref().map_or_else(
                            || "TR: --.--s".into(),
                            |record| format!("TR: {}s", time(record.centiseconds)),
                        ),
                        WHITE,
                    ),
                    Field::Progress => (snapshot.progress.clone(), WHITE),
                    Field::Distance => (snapshot.distance.clone(), WHITE),
                    Field::Countdown => (snapshot.countdown.clone().unwrap_or_default(), WHITE),
                    Field::Position(i) if snapshot.dnf[i] => ("DNF".into(), RED),
                    Field::Position(i) => position_label(
                        snapshot.standings[i].position,
                        snapshot.fuel_warning[i],
                        snapshot.position_colors[i],
                    ),
                    Field::Laps(i) if sim.race.as_ref().is_some_and(|r| r.rally) => {
                        rally::label(snapshot.standings[i].split.as_ref())
                    }
                    Field::Laps(i) if lap_split::enabled(&sim) => {
                        lap_split::label(snapshot.standings[i].lap_split.as_ref())
                    }
                    Field::Laps(i) => (snapshot.standings[i].laps.to_string(), WHITE),
                    Field::Last(i) => {
                        let last = if let Some(race) = sim.race.as_ref().filter(|r| r.rally) {
                            let r = &race.racers[i];
                            r.started.then(|| r.stage_ticks())
                        } else {
                            snapshot.standings[i].last_ticks
                        };
                        (
                            last.map_or_else(|| "--.--".into(), time),
                            snapshot.time_color(i),
                        )
                    }
                    Field::Service(i) => snapshot.status_label(i),
                };
                if text.0 != value {
                    text.0 = value;
                }
                let next = Color::srgb_u8(rgb[0], rgb[1], rgb[2]);
                if color.0 != next {
                    color.0 = next;
                }
            }
            let size = if !matches!(label.field, Field::Name) || show_forecast {
                label
                    .size
                    .min(bounds[2] / (text.0.chars().count().max(1) as f32 * 0.6))
            } else {
                label.size
            } * factor;
            if font.font_size != FontSize::Px(size) {
                font.font_size = FontSize::Px(size);
            }
        }
        if !changed {
            continue;
        }
        if bar
            .previous
            .as_ref()
            .is_none_or(|previous| previous.flags() != snapshot.flags())
        {
            bar.paint(&snapshot.flags());
            if let Some(mut image) = images.get_mut(&bar.image) {
                image
                    .data
                    .as_mut()
                    .expect("CPU HUD texture")
                    .copy_from_slice(&bar.canvas.pixels);
            }
        }
        bar.previous = Some(snapshot);
    }
}

impl Bar {
    fn paint(&mut self, flags: &[bool]) {
        classic_layout::paint(&mut self.canvas, &self.icons, &self.slots, flags);
    }
}

fn meter(raw: u16) -> i32 {
    (u32::from(raw) * 17).div_ceil(65535) as i32
}

#[doc(hidden)]
pub mod qa {
    use super::*;
    use reverserally_core::bridge::{Frame, MAX_PLAYERS, State};
    use reverserally_engine::session::observation::Consumables;
    use serde_json::json;

    pub fn test_standings(race: &Session) -> Vec<Standing> {
        super::standings(race, &[])
    }

    pub fn race(laps: u32) -> Session {
        race_direction(laps, false)
    }

    /// A three-lap race under the time-penalty rule: WIN skips the last
    /// checkpoint and takes the flag first; LAP has nine penalties on its last
    /// completed lap and is still racing. The second stage is after RUN
    /// finishes cleanly and is classified ahead of WIN.
    pub fn penalty_stages() -> [Session; 2] {
        let mut race = race(3);
        race.penalise_missed_checkpoints();
        let cross = |race: &mut Session, driver: usize, tick, before: [f64; 2], after: [f64; 2]| {
            let mut a = frame();
            let mut b = a;
            a.cars[driver].values[0] = before[0];
            a.cars[driver].values[2] = before[1];
            b.cars[driver].values[0] = after[0];
            b.cars[driver].values[2] = after[1];
            race.observe(tick, &a, &b);
            race.validate(&race.ids).unwrap();
        };
        let finish =
            |race: &mut Session, driver, tick| cross(race, driver, tick, [5., 1.], [5., 3.]);
        let lap = |race: &mut Session, driver, tick| {
            cross(race, driver, tick - 1, [5., 9.], [5., 11.]);
            finish(race, driver, tick);
        };
        for (driver, tick) in [(0, 100), (1, 110), (2, 120), (0, 200), (1, 210)] {
            lap(&mut race, driver, tick);
        }
        finish(&mut race, 2, 250);
        // Earlier misses on the same lap reach the repeat penalty.
        let lap_two = race.racers[2].penalties[0];
        race.racers[2].penalties = (0..8)
            .map(|i| reverserally_core::race::Penalty {
                tick: 130 + i * 10,
                ..lap_two
            })
            .chain([lap_two])
            .collect();
        finish(&mut race, 0, 300);
        let before = race.clone();
        lap(&mut race, 1, 320);
        [before, race]
    }

    pub fn frame() -> Frame {
        Frame {
            weather: Default::default(),
            wheel_water: Default::default(),
            ai_skills: Default::default(),
            controllers: Default::default(),
            controller_ghosts: Default::default(),
            lapping: Default::default(),
            braking: Default::default(),
            cars: [State { values: [0.; 25] }; MAX_PLAYERS],
            consumables: [Consumables::default(); MAX_PLAYERS],
            servicing: [false; MAX_PLAYERS],
            released_at: [Some(0); MAX_PLAYERS],
            wave_countdown: None,
            source_tick: 0,
            count: 3,
        }
    }

    pub fn race_direction(laps: u32, reverse: bool) -> Session {
        let frame = frame();
        Session::new(
            &reverserally_core::race::test_view(
                &json!({"world_size":1024, "reversed":reverse,"checkpoints":[[0,10,10,10],[0,2,10,2]]}),
            ),
            laps,
            &frame,
            vec!["a".into(), "b".into(), "c".into()],
        )
        .unwrap()
    }
}

#[cfg(test)]
pub mod tests {
    use super::fuel::fuel_warnings;
    pub use super::qa::*;
    use super::*;
    pub fn standings(race: &Session) -> Vec<Standing> {
        super::qa::test_standings(race)
    }
    pub fn lap(race: &mut Session, player: usize, tick: u64, fraction: f64) {
        let racer = &mut race.racers[player];
        racer.observe(tick - 1, [5., 9.], [5., 11.]);
        racer.observe(tick, [5., 1.], [5., 3.]);
        racer.events.last_mut().unwrap().crossing_fraction = fraction;
    }
    fn missed_checkpoint_stages() -> [Session; 2] {
        let mut r = race(3);
        lap(&mut r, 0, 100, 0.5);
        lap(&mut r, 1, 120, 0.5);
        // Driver 0 crosses the finish without taking the required checkpoint.
        r.racers[0].observe(200, [5., 1.], [5., 3.]);
        let before = r.clone();
        lap(&mut r, 1, 210, 0.5);
        [before, r]
    }
    use reverserally_core::bridge::{Frame, MAX_PLAYERS, State};
    use serde_json::json;

    #[test]
    fn track_record_follows_eligible_session_laps_that_beat_the_captured_one() {
        let saved = |centiseconds, driver: &str| reverserally_engine::track_records::Record {
            driver: driver.into(),
            centiseconds,
            date: None,
            car_name: None,
            car_definition: None,
            car_mesh: None,
            colors: None,
            helmet_color: None,
        };
        let mut captured = Records {
            available: true,
            ..default()
        };
        captured.slots[0] = Some(saved(2000, "Ålex Record"));
        captured.slots[1] = Some(saved(2345, "Other driver"));
        let roster: Vec<_> = ["First driver", "Second driver", "Third driver"]
            .map(|label| Driver {
                label: label.into(),
                ..default()
            })
            .into();
        let mut standings = vec![Standing::default(); 3];
        let record = |standings: &[Standing], records: Option<&Records>| {
            track_record(&captured, &roster, standings, records).map(|r| (r.centiseconds, r.holder))
        };
        let held = Some((2000, "Ålex Record".into()));
        assert_eq!(record(&standings, Some(&captured)), held);
        // A tie keeps the saved holder; a faster eligible lap takes over.
        standings[2].timing.best_full = Some(2000);
        assert_eq!(record(&standings, Some(&captured)), held);
        standings[1].timing.best_full = Some(1990);
        standings[2].timing.best_full = Some(1990);
        let live = Some((1990, "Second driver".into()));
        assert_eq!(record(&standings, Some(&captured)), live);
        // Only a faster best lap ineligible for records leaves the table alone.
        standings[0].timing.best = Some(1900);
        assert_eq!(record(&standings, Some(&captured)), live);
        // Wet sessions, practice and tracks without a table keep the captured line.
        assert_eq!(record(&standings, None), held);
        let unavailable = Records::default();
        assert_eq!(record(&standings, Some(&unavailable)), held);
        assert_eq!(
            track_record(&Records::default(), &roster, &standings, None),
            None
        );
    }

    #[test]
    fn penalties_tag_drivers_turn_their_laps_amber_and_reclassify_finishers() {
        let [before, after] = penalty_stages();
        assert_eq!(before.racers[0].penalty_ticks(), 500);
        assert_eq!(before.racers[2].penalty_ticks(), 10_500);
        assert!(before.racers[0].complete() && !before.racers[2].ended());
        let standings = super::standings(&before, &[]);
        assert!(standings[0].penalised && standings[2].penalised);
        assert!(!standings[1].penalised);
        let colors = lap_colors(&standings, false, None);
        assert_eq!((colors[0], colors[2]), (PENALTY, PENALTY));
        // The first car across the line leads until another finisher beats its penalty.
        for positions in [HudPositions::Lap, HudPositions::Checkpoint] {
            assert_eq!(
                order::ordered(Some(&before), &standings, positions),
                [0, 1, 2]
            );
        }
        assert_eq!(after.finish_order, [1, 0]);
        let standings = super::standings(&after, &[]);
        for positions in [HudPositions::Lap, HudPositions::Checkpoint] {
            assert_eq!(
                order::ordered(Some(&after), &standings, positions),
                [1, 0, 2]
            );
        }
        assert_eq!(
            standings.iter().map(|s| s.position).collect::<Vec<_>>(),
            [2, 1, 3]
        );

        let mut snapshot = Snapshot {
            standings,
            consumables: vec![Meters::from(Consumables::default()); 3],
            servicing: vec![false; 3],
            fuel_warning: vec![false; 3],
            progress: String::new(),
            distance: String::new(),
            countdown: None,
            record: None,
            lap_colors: vec![WHITE; 3],
            position_colors: vec![None; 3],
            dnf: vec![false; 3],
            finished: vec![true, true, false],
            penalties: after
                .racers
                .iter()
                .map(|r| penalty_tag(r.penalty_ticks()))
                .collect(),
        };
        assert_eq!(snapshot.penalties, ["+5", "", "105"]);
        // Classic: the penalty replaces the flag; service would replace the penalty.
        assert_eq!(snapshot.status_label(0), ("+5".into(), PENALTY));
        assert_eq!(snapshot.status_label(1), (String::new(), PENALTY));
        assert_eq!(snapshot.flags(), [false, true, false]);
        snapshot.servicing[2] = true;
        assert_eq!(snapshot.status_label(2), ("PIT".into(), WHITE));
    }

    #[test]
    fn cached_lap_timing_follows_rewind_new_laps_and_restored_histories() {
        for reverse in [false, true] {
            let mut race = race_direction(50, reverse);
            let racer = &mut race.racers[0];
            racer.lap_ticks = vec![50, 100, 80, 80].into();
            let saved = serde_json::to_value(&*racer).unwrap();
            let latest = Standing::new(1, Some(racer), false);
            let best = Standing::new(1, Some(racer), true);
            assert_eq!(best.timing.best, Some(if reverse { 80 } else { 50 }));
            assert_eq!(best.timing.best_full, Some(80));
            racer.lap_ticks.truncate(2);
            let rewound = Standing::new(1, Some(racer), false);
            assert_eq!(rewound.last_ticks, Some(100));
            assert_eq!(rewound.timing.best_full, Some(100));
            racer.lap_ticks.push(70);
            assert_eq!(
                Standing::new(1, Some(racer), false).timing.best_full,
                Some(70)
            );
            let restored: reverserally_core::race::Race = serde_json::from_value(saved).unwrap();
            let current = Standing::new(1, Some(&restored), false);
            let fastest = Standing::new(1, Some(&restored), true);
            assert_eq!(current.last_ticks, latest.last_ticks);
            assert_eq!(current.timing, latest.timing);
            assert_eq!(fastest.last_ticks, best.last_ticks);
            assert_eq!(fastest.timing, best.timing);
        }
    }

    #[test]
    fn boosted_ai_keeps_session_best_but_cannot_set_or_suppress_record_highlights() {
        for reverse in [false, true] {
            let mut race = race_direction(50, reverse);
            // The first driver is an AI above skill 100 on every lap.
            race.racers[0].set_boosts(vec![1, 301, 501]);
            for (r, times) in race.racers.iter_mut().zip([
                vec![300, 200, 50],
                vec![300, 200, 80],
                vec![300, 200, 80],
            ]) {
                r.lap_ticks = times.into();
            }
            for best in [false, true] {
                let observations: Vec<_> = race
                    .racers
                    .iter()
                    .enumerate()
                    .map(|(i, r)| Standing::new(i + 1, Some(r), best))
                    .collect();
                let records = reverserally_core::preview::test_records(true, Some(100));
                assert_eq!(
                    lap_colors(&observations, false, Some(&records)),
                    [PURPLE, RED, RED]
                );
                assert_eq!(
                    lap_colors(&observations, true, Some(&records)),
                    [PURPLE, RED, RED]
                );
            }
            // Even a tie with an eligible record cannot make the boosted driver red.
            race.racers[0].lap_ticks = vec![300, 200, 80].into();
            let observations: Vec<_> = race
                .racers
                .iter()
                .enumerate()
                .map(|(i, r)| Standing::new(i + 1, Some(r), true))
                .collect();
            assert_eq!(
                lap_colors(
                    &observations,
                    false,
                    Some(&reverserally_core::preview::test_records(true, None))
                ),
                [PURPLE, RED, RED]
            );
            // Eligibility is per lap: boosted only on its second lap, the
            // same driver's third lap is the record.
            race.racers[0].lap_ticks = vec![300, 200, 50].into();
            race.racers[0].set_boosts(vec![301]);
            let observations: Vec<_> = race
                .racers
                .iter()
                .enumerate()
                .map(|(i, r)| Standing::new(i + 1, Some(r), false))
                .collect();
            let records = reverserally_core::preview::test_records(true, Some(100));
            assert_eq!(
                lap_colors(&observations, false, Some(&records)),
                [RED, GREEN, GREEN]
            );
            assert_eq!(
                position_colors(&observations, Some(&records)),
                [Some(RED), None, None]
            );
            // Boosted on the third lap instead, its second lap still counts.
            race.racers[0].set_boosts(vec![501]);
            assert_eq!(race.racers[0].best_record_lap(), Some(200));
        }
    }

    #[test]
    fn fuel_warning_samples_own_laps_clears_after_refuelling_and_survives_replay_and_reset() {
        let mut frame = Frame {
            weather: Default::default(),
            wheel_water: Default::default(),
            ai_skills: Default::default(),
            controllers: Default::default(),
            controller_ghosts: Default::default(),
            lapping: Default::default(),
            braking: Default::default(),
            cars: [State { values: [0.; 25] }; MAX_PLAYERS],
            consumables: [Consumables {
                fuel_raw: u16::MAX,
                ..default()
            }; MAX_PLAYERS],
            servicing: [false; MAX_PLAYERS],
            released_at: [Some(0); MAX_PLAYERS],
            wave_countdown: None,
            source_tick: 0,
            count: 3,
        };
        let mut r = Session::new(
            &reverserally_core::race::test_view(
                &json!({"world_size":1024, "checkpoints":[[0,10,10,10],[0,2,10,2]]}),
            ),
            4,
            &frame,
            vec!["human".into(), "ai".into(), "other".into()],
        )
        .unwrap();
        let initial = r.clone();
        let warnings = |r: &Session, f: &Frame| fuel_warnings(Some(r), f, 20, 500);
        let step = |r: &mut Session, f: &mut Frame, slot: usize, tick, z: f64, fuel| {
            let mut before = *f;
            before.cars[slot].values[0] = 5.;
            before.cars[slot].values[2] = z - 1.;
            f.cars[slot].values[0] = 5.;
            f.cars[slot].values[2] = z + 1.;
            f.consumables[slot].fuel_raw = fuel;
            r.observe(tick, &before, f);
        };
        step(&mut r, &mut frame, 0, 99, 10., 10000);
        assert_eq!(warnings(&r, &frame), [false; 3]); // A checkpoint cannot raise F.
        let earlier: Session = serde_json::from_value(serde_json::to_value(&r).unwrap()).unwrap();
        step(&mut r, &mut frame, 0, 100, 2., 9900);
        assert_eq!(warnings(&r, &frame), [true, false, false]);
        step(&mut r, &mut frame, 1, 199, 10., 10000);
        step(&mut r, &mut frame, 1, 200, 2., 9900);
        assert_eq!(warnings(&r, &frame), [true, true, false]); // Same rule for every driver.
        assert_eq!(warnings(&earlier, &frame), [false; 3]); // Reverse playback restores the sample.
        let recorded: Session = serde_json::from_value(serde_json::to_value(&r).unwrap()).unwrap();
        assert_eq!(warnings(&recorded, &frame), [true, true, false]);
        let before = frame;
        frame.consumables[0].fuel_raw = 9000;
        r.observe(201, &before, &frame);
        assert_eq!(r.racers[0].fuel_sample.available, 9900);
        let before = frame;
        frame.consumables[0].fuel_raw = 20999;
        r.observe(202, &before, &frame);
        assert!(warnings(&r, &frame)[0]);
        let before = frame;
        frame.consumables[0].fuel_raw = 21000;
        r.observe(203, &before, &frame);
        assert_eq!(warnings(&r, &frame), [false, true, false]);
        assert_eq!(position_label(12, true, Some(PURPLE)), ("F".into(), RED));
        assert_eq!(position_label(12, false, None), ("12".into(), YELLOW));
        r.reset();
        assert_eq!(warnings(&r, &frame), warnings(&initial, &frame));
        assert_eq!(warnings(&r, &frame), [false; 3]);
    }

    #[test]
    fn progress_preserves_lap_kilometer_and_timed_race_modes() {
        let mut r = race(3);
        assert_eq!(progress(&r), "1/3");
        assert_eq!(distance_progress(&r), "");
        lap(&mut r, 1, 100, 0.5);
        assert_eq!(progress(&r), "2/3");
        r.kilometer_distance = Some(reverserally_core::race::KilometerDistance {
            kilometers: 1,
            lap_meters: 400,
        });
        assert_eq!(progress(&r), "2/3");
        assert_eq!(distance_progress(&r), "0.4/1.2km");
        r.kilometer_distance = None;
        r.minutes = Some(1);
        r.elapsed_ticks = 100;
        assert_eq!(progress(&r), "2/4");
        assert_eq!(distance_progress(&r), "");
        assert_eq!(countdown(r.time_remaining().unwrap()), "00:59");
        r.elapsed_ticks = 6000;
        r.final_lap_target = Some(3);
        assert_eq!(progress(&r), "2/4");
        assert_eq!(countdown(r.time_remaining().unwrap()), "00:00");
        r.finish_order.push(1);
        assert_eq!(progress(&r), "2/4");
    }

    #[test]
    fn missed_checkpoint_drops_stale_leader_and_rewind_restores_the_lead() {
        let [before, after] = missed_checkpoint_stages();
        assert_eq!(before.racers[0].lap_ticks.len(), 1);
        assert_eq!(before.racers[0].events.last().unwrap().tick, 100);
        for (race, positions) in [
            (&before, [1, 2, 3]),
            (&after, [2, 1, 3]),
            (&before, [1, 2, 3]),
        ] {
            let rows = standings(race);
            assert_eq!(
                rows.iter().map(|s| s.position).collect::<Vec<_>>(),
                positions
            );
            assert_eq!((rows[0].laps, rows[0].last_ticks), (1, Some(100)));
        }
    }
}
