//! The adaptive AI's live estimate of the player's skill, as base + track +
//! car, read from lap history and recomputed from this session's laps after
//! each one. A calibration session also says when its laps are enough.
//!
//! Presentation only: lap history is read on a worker, and the round's
//! captured baseline, its AI and its physics never see the estimate.
use crate::race_ui::{Flow, Phase};
use bevy::prelude::*;
use reverserally_core::simulation::Simulation;
use reverserally_engine::{
    ai_pace::{self, Breakdown},
    ai_skills::Challenge,
    settings::SkillEstimate,
};
use std::sync::Arc;

/// When to show the estimate, from Display settings.
#[derive(Resource, Clone, Copy)]
pub struct Preference(pub SkillEstimate);

/// Whether the briefing and results show each AI's captured skill, from
/// Display settings.
#[derive(Resource, Clone, Copy)]
pub struct ShowAiSkills(pub bool);

/// Whose skill is read, and where.
#[derive(Clone)]
struct Target {
    slot: usize,
    profile: String,
    car: String,
    track: String,
    configured: u8,
    challenge: Challenge,
}

impl Target {
    /// The roster's first human with a profile, in an adaptive Auto round of
    /// a live session with lap storage.
    fn of(sim: &Simulation) -> Option<(Self, std::path::PathBuf)> {
        let settings = &sim.log.settings;
        if sim.playback.is_some()
            || sim.script.is_some()
            || settings.mode != reverserally_core::simulation::RunMode::Interactive
        {
            return None;
        }
        let physics = &sim.log.launch.metadata;
        let assignment = &physics.ai_skill_assignment;
        let adaptive = assignment.adaptive.as_ref()?;
        let target = assignment.target()?;
        let roster = &physics.roster;
        let slot = roster.iter().enumerate().position(|(slot, entry)| {
            reverserally_engine::ai_skills::identity(entry, slot).is_ok_and(|id| id == target)
        })?;
        let entry = &roster[slot];
        let database = settings.lap_database_path.clone()?;
        Some((
            Self {
                slot,
                profile: entry.profile_id.clone()?,
                car: entry.definition_sha256.clone(),
                track: sim.log.launch.track.course_sha256.clone(),
                configured: adaptive.configured_baseline,
                challenge: adaptive.challenge,
            },
            database,
        ))
    }

    fn breakdown(&self, laps: &[ai_pace::Lap]) -> Breakdown {
        ai_pace::breakdown(
            laps,
            &ai_pace::Query {
                track: &self.track,
                car: &self.car,
                configured_baseline: self.configured,
                challenge: self.challenge,
            },
        )
    }
}

#[derive(Resource, Default)]
pub struct Estimate {
    started: bool,
    /// The session these belong to; a restart is a new one.
    session: Option<String>,
    target: Option<Target>,
    calibration: bool,
    history: Option<Arc<Vec<ai_pace::Lap>>>,
    loading: Option<reverserally_core::loading::Task<Vec<ai_pace::Lap>>>,
    /// The session laps the running computation includes.
    computing: Option<(usize, reverserally_core::loading::Task<Breakdown>)>,
    computed: Option<usize>,
    failed: bool,
    /// Before this session's laps, and with all of them so far.
    initial: Option<Breakdown>,
    current: Option<Breakdown>,
    /// Calibration laps within `ai_pace::CONSISTENT` of each other, and how
    /// many session laps that counted.
    consistent: usize,
    scored: Option<usize>,
}

impl Estimate {
    /// The calibration session has enough consistent laps.
    pub fn complete(&self) -> bool {
        self.calibration && self.consistent >= ai_pace::CALIBRATION_LAPS
    }

    #[cfg(feature = "android-spike")]
    pub fn complete_for_test() -> Self {
        Self {
            calibration: true,
            consistent: ai_pace::CALIBRATION_LAPS,
            ..default()
        }
    }

    fn start(sim: &Simulation, session: Option<String>) -> Self {
        let calibration = sim.log.launch.metadata.launch_options.calibration;
        let mut estimate = Self {
            started: true,
            session: session.clone(),
            calibration,
            ..default()
        };
        let Some((target, database)) = Target::of(sim) else {
            return estimate;
        };
        let profile = target.profile.clone();
        // This session's stored laps arrive from the lap collector instead.
        estimate.loading = reverserally_core::loading::Task::spawn(move || {
            let mut laps = ai_pace::load(&database, &profile)?;
            laps.retain(|lap| Some(&lap.session) != session.as_ref());
            Ok(laps)
        })
        .ok();
        estimate.failed = estimate.loading.is_none();
        estimate.target = Some(target);
        estimate
    }
}

pub fn update(sim: NonSend<Simulation>, mut estimate: ResMut<Estimate>) {
    let session = sim.log.settings.session_id.clone();
    if !estimate.started || estimate.session != session {
        *estimate = Estimate::start(&sim, session);
    }
    let estimate = &mut *estimate;
    if let Some(result) = estimate.loading.as_ref().and_then(|task| task.poll()) {
        estimate.loading = None;
        match result {
            Ok(laps) => estimate.history = Some(Arc::new(laps)),
            Err(error) => {
                eprintln!("AI skill estimate unavailable: {error:#}");
                estimate.failed = true;
            }
        }
    }
    if let Some(result) = estimate
        .computing
        .as_ref()
        .and_then(|(_, task)| task.poll())
    {
        let (used, _) = estimate.computing.take().unwrap();
        match result {
            Ok(breakdown) => {
                if used == 0 && estimate.initial.is_none() {
                    estimate.initial = Some(breakdown);
                }
                estimate.current = Some(breakdown);
                estimate.computed = Some(used);
            }
            Err(error) => {
                eprintln!("AI skill estimate failed: {error:#}");
                estimate.failed = true;
            }
        }
    }
    let (Some(target), Some(history)) = (&estimate.target, &estimate.history) else {
        return;
    };
    let laps: Vec<&ai_pace::Lap> = sim
        .lap_evidence()
        .into_iter()
        .flat_map(|evidence| &evidence.laps)
        .filter(|(_, slot, _)| *slot == target.slot)
        .map(|(_, _, lap)| lap)
        .collect();
    if estimate.calibration && estimate.scored != Some(laps.len()) {
        estimate.scored = Some(laps.len());
        let ticks: Vec<u32> = laps
            .iter()
            .filter(|lap| !lap.damaged && !lap.opening)
            .map(|lap| lap.ticks)
            .collect();
        estimate.consistent = ai_pace::consistent_laps(&ticks);
    }
    // The first estimate is the one this session started from.
    let wanted = if estimate.initial.is_none() {
        0
    } else {
        laps.len()
    };
    if estimate.failed || estimate.computing.is_some() || estimate.computed == Some(wanted) {
        return;
    }
    let (target, history) = (target.clone(), Arc::clone(history));
    let session: Vec<ai_pace::Lap> = laps[..wanted].iter().map(|lap| (*lap).clone()).collect();
    match reverserally_core::loading::Task::spawn(move || {
        let mut laps = Vec::with_capacity(history.len() + session.len());
        laps.extend_from_slice(&history);
        laps.extend(session);
        Ok(target.breakdown(&laps))
    }) {
        Ok(task) => estimate.computing = Some((wanted, task)),
        Err(_) => estimate.failed = true,
    }
}

/// What the race screens and the corner widget show, rounded once.
#[derive(Clone, Debug, PartialEq)]
pub struct Summary {
    pub skill: i32,
    /// Base, track and car, adding up to `skill`.
    pub parts: [i32; 3],
    /// One standard deviation in skill points.
    pub sigma: i32,
    /// How certain the estimate is, 0 to 100.
    pub certainty: u8,
    /// Since this session started.
    pub change: i32,
    /// Changes to the displayed base, track and car since this session started.
    pub part_changes: [i32; 3],
    /// Consistent laps so far in a calibration session.
    pub calibration: Option<usize>,
    /// The same as lap times, which is what is shown where the course was
    /// probed in this car: skill points say little of what they are worth
    /// on a course.
    pub times: Option<LapTimes>,
}

/// The estimate as lap times in hundredths of a second: the clean lap it
/// stands for, the base level's lap and what the course and the car add to
/// it, one standard deviation, and their changes since the session started.
#[derive(Clone, Debug, PartialEq)]
pub struct LapTimes {
    pub lap: i32,
    pub parts: [i32; 3],
    pub sigma: i32,
    pub change: i32,
    pub part_changes: [i32; 3],
}

impl Summary {
    /// The level: the expected clean lap, or the skill.
    pub fn value_text(&self) -> String {
        match &self.times {
            Some(times) => ai_pace::lap_text(f64::from(times.lap)),
            None => self.skill.to_string(),
        }
    }

    /// One standard deviation of it: `+/-0.15`, or `+/-7`.
    pub fn spread_text(&self) -> String {
        match &self.times {
            Some(times) => format!("+/-{}", &ai_pace::delta_text(f64::from(times.sigma))[1..]),
            None => format!("+/-{}", self.sigma),
        }
    }

    /// Its change since the session started, where there is one.
    pub fn change_text(&self) -> Option<String> {
        match &self.times {
            Some(times) => {
                (times.change != 0).then(|| ai_pace::delta_text(f64::from(times.change)))
            }
            None => (self.change != 0).then(|| format!("{:+}", self.change)),
        }
    }

    /// The base, track and car parts with their changes: `Base 24.83`,
    /// `Track -0.32`, `Car +0.10`, each with `(-0.05)` and the like.
    pub fn part_texts(&self) -> [(String, String); 3] {
        let labels = ["Base", "Track", "Car"];
        match &self.times {
            Some(times) => std::array::from_fn(|part| {
                let value = f64::from(times.parts[part]);
                (
                    format!(
                        "{} {}",
                        labels[part],
                        if part == 0 {
                            ai_pace::lap_text(value)
                        } else {
                            ai_pace::delta_text(value)
                        }
                    ),
                    format!(
                        "({})",
                        ai_pace::delta_text(f64::from(times.part_changes[part]))
                    ),
                )
            }),
            None => std::array::from_fn(|part| {
                let value = self.parts[part];
                (
                    if part == 0 {
                        format!("Base {value}")
                    } else {
                        format!("{} {value:+}", labels[part])
                    },
                    format!("({:+})", self.part_changes[part]),
                )
            }),
        }
    }

    /// `Base 24.83 + Track -0.32 + Car +0.10`, or `Base 87 + Track +3 + Car -1`.
    pub fn parts_text(&self) -> String {
        let [base, track, car] = self.part_texts();
        format!("{} + {} + {}", base.0, track.0, car.0)
    }
}

impl Estimate {
    pub fn summary(&self) -> Option<Summary> {
        self.target.as_ref()?;
        let current = self.current?;
        let [base, track, car, skill] = current.rounded();
        let [initial_base, initial_track, initial_car, initial_skill] =
            self.initial.unwrap_or(current).rounded();
        let times = current.times.map(|now| {
            let was = self
                .initial
                .and_then(|initial| initial.times)
                .unwrap_or(now);
            let parts = |times: ai_pace::Times| {
                [times.base, times.track, times.car].map(|ticks| ticks.round() as i32)
            };
            let (lap, initial_lap) = (now.lap.round() as i32, was.lap.round() as i32);
            LapTimes {
                lap,
                parts: parts(now),
                sigma: now.sigma.ceil() as i32,
                change: lap - initial_lap,
                part_changes: std::array::from_fn(|part| parts(now)[part] - parts(was)[part]),
            }
        });
        Some(Summary {
            skill,
            parts: [base, track, car],
            sigma: current.sigma.ceil() as i32,
            certainty: current.certainty(),
            change: skill - initial_skill,
            part_changes: [
                base - initial_base,
                track - initial_track,
                car - initial_car,
            ],
            calibration: self.calibration.then_some(self.consistent),
            times,
        })
    }

    /// The briefing and results screens include the estimate.
    pub fn on_screens(&self, preference: Option<&Preference>) -> Option<Summary> {
        let preference = preference.map_or(SkillEstimate::default(), |p| p.0);
        (self.calibration || preference != SkillEstimate::Off)
            .then(|| self.summary())
            .flatten()
    }
}

/// Keep the corner widget on the race view, including under its pause menu
/// but not under the standings.
fn on_race_view(preference: SkillEstimate, calibration: bool, flow: &Flow) -> bool {
    flow.unpaused_phase() == Phase::Racing
        && flow.standings.is_none()
        && (calibration || preference == SkillEstimate::Always)
}

/// The calibration notice's place in the notice stack, with the confirm key
/// it was built for.
#[derive(Component)]
pub struct Root(Option<String>);
#[derive(Component)]
pub struct Corner;
#[derive(Component)]
pub struct Stripe;
/// The corner widget's padded column, sized with the HUD scale.
#[derive(Component)]
pub struct Body;
/// The part of a cell's text with a colour of its own: a change this session
/// or the mark of an adjustment still finding the player.
#[derive(Component)]
pub struct Detail(Cell);

/// One text of the corner widget's single line.
#[derive(Component, Clone, Copy, PartialEq)]
pub enum Cell {
    Skill,
    Track,
    Car,
    Certainty,
    Calibration,
}

impl Cell {
    const ALL: [Self; 5] = [
        Self::Skill,
        Self::Track,
        Self::Car,
        Self::Certainty,
        Self::Calibration,
    ];
    const SIZE: f32 = reverserally_core::ui_theme::FONT_SMALL;

    fn color(self) -> [u8; 3] {
        match self {
            Self::Skill => crate::hud::modern::TIMER,
            _ => crate::hud::modern::DIM,
        }
    }
}

/// The calibration prompt joins the race's top-centre `notices` stack.
pub fn spawn(commands: &mut Commands, notices: Entity) {
    commands.spawn((
        Root(None),
        Node {
            display: Display::None,
            ..default()
        },
        ChildOf(notices),
    ));
    commands
        .spawn((
            Corner,
            Node {
                display: Display::None,
                position_type: PositionType::Absolute,
                ..default()
            },
            BackgroundColor(reverserally_core::ui_theme::GLASS),
            GlobalZIndex(16),
        ))
        .with_children(|corner| {
            corner.spawn((
                Stripe,
                Node::default(),
                BackgroundColor(reverserally_core::ui_theme::rgb(crate::hud::modern::LOCAL)),
            ));
            corner.spawn((Body, Node::default())).with_children(|body| {
                for cell in Cell::ALL {
                    body.spawn((
                        cell,
                        Text::default(),
                        TextFont {
                            font_size: FontSize::Px(Cell::SIZE),
                            ..default()
                        },
                        TextColor(reverserally_core::ui_theme::rgb(cell.color())),
                        reverserally_core::ui_theme::SHADOW,
                        TextLayout::no_wrap(),
                        Node::default(),
                    ))
                    .with_child((
                        Detail(cell),
                        TextSpan::default(),
                        TextFont {
                            font_size: FontSize::Px(Cell::SIZE),
                            ..default()
                        },
                        TextColor(reverserally_core::ui_theme::rgb(crate::hud::modern::DIM)),
                    ));
                }
            });
        });
}

/// `L: 24.61 -0.12  T: -0.32  C: +0.10  +/-0.15 F`, and calibration laps:
/// each cell's text, then its detail and the detail's colour. The expected
/// lap's detail is its change this session, green where the level rose and
/// red where it fell; what the track and the car add to the lap take that
/// colour from their own change. On a course never probed in this car the
/// same is shown in skill points: `S: 89 +3  T: +3  C: -1  76%`. `finding`
/// where the race has an in-race adjustment: its `F` is white while the
/// adjustment is still finding the player's pace, which is also while
/// catch-up assists, and grey after.
fn cell_text(cell: Cell, summary: &Summary, finding: Option<bool>) -> (String, String, [u8; 3]) {
    use crate::hud::modern::{DIM, TIMER};
    // A faster lap is a higher level, as more skill points are.
    let (changes, sign) = match &summary.times {
        Some(times) => (
            [times.change, times.part_changes[1], times.part_changes[2]],
            -1,
        ),
        None => (
            [
                summary.change,
                summary.part_changes[1],
                summary.part_changes[2],
            ],
            1,
        ),
    };
    let moved = |change: i32| match (change * sign).cmp(&0) {
        std::cmp::Ordering::Greater => crate::hud::GREEN,
        std::cmp::Ordering::Less => crate::hud::RED,
        std::cmp::Ordering::Equal => DIM,
    };
    let [_, track, car] = summary.part_texts().map(|part| part.0);
    // `Track -0.32` as `T: ` and `-0.32`.
    let short = |part: String| {
        let (label, value) = part.split_once(' ').unwrap_or_default();
        (format!("{}: ", &label[..1]), value.to_owned())
    };
    match cell {
        Cell::Skill => (
            format!(
                "{}: {}",
                if summary.times.is_some() { 'L' } else { 'S' },
                summary.value_text()
            ),
            summary
                .change_text()
                .map_or_else(String::new, |change| format!(" {change}")),
            moved(changes[0]),
        ),
        Cell::Track => {
            let (label, value) = short(track);
            (label, value, moved(changes[1]))
        }
        Cell::Car => {
            let (label, value) = short(car);
            (label, value, moved(changes[2]))
        }
        Cell::Certainty => (
            match &summary.times {
                Some(_) => summary.spread_text(),
                None => format!("{}%", summary.certainty),
            },
            finding.map_or_else(String::new, |_| " F".into()),
            if finding == Some(true) { TIMER } else { DIM },
        ),
        Cell::Calibration => (
            summary.calibration.map_or_else(String::new, |laps| {
                format!(
                    "{}/{}",
                    laps.min(ai_pace::CALIBRATION_LAPS),
                    ai_pace::CALIBRATION_LAPS
                )
            }),
            String::new(),
            DIM,
        ),
    }
}

/// Corner widget placement at one scale factor: the bottom corner the modern
/// leaderboard leaves free, above the classic strip when that shows. Separate
/// player cards (logical window pixels) take the other free corner, or lift it.
fn corner_node(
    window: &Window,
    ui_scale: f32,
    hud: crate::hud::modern::Preferences,
    cards: Option<Rect>,
) -> (Node, f32) {
    let ui_scale = ui_scale.max(0.01);
    let factor = 1.15 * hud.overlay_scale() / ui_scale;
    let mut bottom = if hud.is_modern() {
        12.
    } else {
        crate::hud::height(window) + 12.
    };
    let half = window.width() / 2.;
    let covered = |left: bool| {
        cards.is_some_and(|cards| {
            if left {
                cards.min.x < half
            } else {
                cards.max.x > half
            }
        })
    };
    let mut left = hud.occupies_bottom_right();
    if covered(left) && !covered(!left) && !hud.occupies_bottom_corner(!left) {
        left = !left;
    }
    if let Some(cards) = cards.filter(|_| covered(left)) {
        bottom = bottom.max(window.height() - cards.min.y + 12.);
    }
    let margin = px(12. / ui_scale);
    (
        Node {
            position_type: PositionType::Absolute,
            left: if left { margin } else { Val::Auto },
            right: if left { Val::Auto } else { margin },
            bottom: px(bottom / ui_scale),
            overflow: Overflow::clip(),
            ..default()
        },
        factor,
    )
}

type RootNode<'a> = (Entity, &'a mut Root, &'a mut Visibility, &'a mut Node);
type CornerNode<'a> = (&'a mut Node, &'a mut Visibility);
type CellText<'a> = (&'a Cell, &'a mut Text, &'a mut TextFont, &'a mut Node);
type DetailText<'a> = (
    &'a Detail,
    &'a mut TextSpan,
    &'a mut TextFont,
    &'a mut TextColor,
);
/// Marked parts other than `T`, so every query below stays disjoint.
type Only<T, A, B, C, D> = (With<T>, Without<A>, Without<B>, Without<C>, Without<D>);
type OnlyRoot = Only<Root, Corner, Stripe, Body, Cell>;
type OnlyCorner = Only<Corner, Root, Stripe, Body, Cell>;
type OnlyStripe = Only<Stripe, Root, Corner, Body, Cell>;
type OnlyBody = Only<Body, Root, Corner, Stripe, Cell>;
type OnlyCells = Only<Cell, Root, Corner, Stripe, Body>;

/// The overlay's parts, each queried apart from the others, and commands to
/// rebuild the calibration notice.
#[derive(bevy::ecs::system::SystemParam)]
pub struct Nodes<'w, 's> {
    commands: Commands<'w, 's>,
    root: Single<'w, 's, RootNode<'static>, OnlyRoot>,
    corner: Single<'w, 's, CornerNode<'static>, OnlyCorner>,
    stripe: Single<'w, 's, &'static mut Node, OnlyStripe>,
    body: Single<'w, 's, &'static mut Node, OnlyBody>,
    cells: Query<'w, 's, CellText<'static>, OnlyCells>,
    details: Query<'w, 's, DetailText<'static>, (With<Detail>, Without<Cell>)>,
}

type Inputs<'w> = (
    Option<Res<'w, Preference>>,
    Option<Res<'w, reverserally_core::options_state::Editor>>,
    Option<Res<'w, reverserally_core::input::PromptDevice>>,
    Option<Res<'w, crate::hud::modern::Preferences>>,
    Res<'w, UiScale>,
);

pub fn paint(
    sim: NonSend<Simulation>,
    estimate: Res<Estimate>,
    flow: Res<Flow>,
    view: Res<reverserally_core::render_shared::ViewState>,
    window: Single<&Window>,
    input: Inputs,
    nodes: Nodes,
) {
    let (preference, options, device, hud, ui_scale) = input;
    let Nodes {
        mut commands,
        mut root,
        mut corner,
        mut stripe,
        mut body,
        mut cells,
        mut details,
    } = nodes;
    let preference = preference.map_or(SkillEstimate::default(), |p| p.0);
    let hidden = view.hud_hidden
        || sim.playback.is_some()
        || options.as_ref().is_some_and(|editor| editor.open)
        || (sim.rewinding() && !sim.rewind_resume_pending());
    let visibility = if hidden {
        Visibility::Hidden
    } else {
        Visibility::Inherited
    };
    if *root.2 != visibility {
        *root.2 = visibility;
    }
    if *corner.1 != visibility {
        *corner.1 = visibility;
    }
    let complete = estimate.complete() && flow.phase == Phase::Racing;
    // The confirm key shown, empty where touch has none; rebuilt when it changes.
    let key = complete.then(|| {
        if flow.android_app {
            String::new()
        } else {
            reverserally_core::input::action_label(
                &reverserally_core::input::shortcuts(options.as_deref()),
                "confirm",
                device.as_ref().and_then(|d| d.0),
            )
        }
    });
    let display = |on: bool| if on { Display::Flex } else { Display::None };
    // The prompt leaves the notice stack while hidden, so others move up.
    if root.3.display != display(complete && !hidden) {
        root.3.display = display(complete && !hidden);
    }
    if root.1.0 != key {
        commands.entity(root.0).despawn_related::<Children>();
        if let Some(key) = &key {
            use reverserally_core::ui_theme::Part;
            let line = if key.is_empty() {
                Vec::new()
            } else {
                vec![
                    Part::Text("Press"),
                    Part::Key(key),
                    Part::Text("to continue"),
                ]
            };
            reverserally_core::ui_theme::notice(
                &mut commands,
                root.0,
                Some("Calibration complete"),
                &line,
            );
        }
        root.1.0 = key;
    }
    let summary = estimate
        .summary()
        .filter(|_| on_race_view(preference, estimate.calibration, &flow));
    let Some(summary) = summary else {
        if corner.0.display != Display::None {
            corner.0.display = Display::None;
        }
        return;
    };
    let hud = hud.as_deref().copied().unwrap_or_default();
    let cards = crate::hud::modern::card_bounds(&sim, &window, ui_scale.0, hud);
    let (mut next, factor) = corner_node(&window, ui_scale.0, hud, cards);
    next.display = Display::Flex;
    if *corner.0 != next {
        *corner.0 = next;
    }
    let bar = Node {
        width: px(2. * factor),
        ..default()
    };
    if **stripe != bar {
        **stripe = bar;
    }
    let padded = Node {
        align_items: AlignItems::Baseline,
        column_gap: px(8. * factor),
        padding: UiRect::axes(px(7. * factor), px(4. * factor)),
        ..default()
    };
    if **body != padded {
        **body = padded;
    }
    let finding = sim
        .bridge
        .world()
        .ok()
        .map(|world| &world.skill_randomisation.trim)
        .filter(|trim| trim.enabled())
        .map(|trim| trim.finding());
    let size = FontSize::Px(Cell::SIZE * factor);
    for (detail, mut span, mut font, mut color) in &mut details {
        let (_, value, rgb) = cell_text(detail.0, &summary, finding);
        if font.font_size != size {
            font.font_size = size;
        }
        if span.0 != value {
            span.0 = value;
        }
        let rgb = reverserally_core::ui_theme::rgb(rgb);
        if color.0 != rgb {
            color.0 = rgb;
        }
    }
    for (cell, mut text, mut font, mut node) in &mut cells {
        let (value, _, _) = cell_text(*cell, &summary, finding);
        if font.font_size != size {
            font.font_size = size;
        }
        let shown = display(!value.is_empty());
        if node.display != shown {
            node.display = shown;
        }
        if text.0 != value {
            text.0 = value;
        }
    }
}

/// Enter (or the confirm binding) at the calibration prompt leaves the
/// session, as Leave does.
pub fn confirmed(estimate: Option<&Estimate>, flow: &Flow, enter: bool) -> bool {
    enter && flow.phase == Phase::Racing && estimate.is_some_and(Estimate::complete)
}
