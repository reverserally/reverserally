//! Optional leaderboard, built entirely from recorded observations.
use super::*;
use bevy::ecs::system::SystemParam;
use reverserally_core::input::ShortcutInput;
use reverserally_core::ui_theme::{self, rgb};
use reverserally_engine::settings::{
    Effects, HudCorner, HudGap, HudPlayerRows, HudPositions, HudStyle,
};

/// Layout units. The whole panel scales by one fitted factor.
const PANEL_WIDTH: usize = 214;
const SUMMARY: usize = 38;
const PINNED_ROW: usize = 16;
const PINNED_PADDING: usize = 6;
const HEADINGS: usize = 16;
const HEADER: usize = SUMMARY + PINNED_PADDING + PINNED_ROW + HEADINGS;
const ROW: usize = 28;
/// The title line across the top of the summary.
const TITLE_STRIP: f32 = 21.;
/// Width reserved after each pinned meter for its percentage.
const METER_VALUE: f32 = 32.;
/// Separate player cards: a leaderboard-style line over the meters.
const CARD_WIDTH: usize = 224;
const CARD_LINE: usize = ROW;
const CARD_METERS: usize = 16;
const CARD_GAP: f32 = 8.;
/// Width of the letter before each card meter.
const CARD_LABEL: f32 = 9.;
/// Logical window pixels between HUD panels and the window edge or each other.
const MARGIN: f32 = 12.;
pub(super) const WARNING: [u8; 3] = [255, 176, 32];
pub const DIM: [u8; 3] = ui_theme::MUTED;
pub const FAINT: [u8; 3] = [136, 145, 151];
pub const SOFT: [u8; 3] = [214, 218, 220];
pub const TIMER: [u8; 3] = [233, 238, 242];
/// Pill labels on the yellow lap pill.
const PILL_LABEL: [u8; 3] = [86, 80, 12];
pub const METERS: [[u8; 3]; 3] = [[82, 217, 138], [255, 107, 107], [255, 201, 74]];
pub const WET: [u8; 3] = [95, 178, 255];
/// Accent for UI without a driver of its own.
pub const LOCAL: [u8; 3] = [255, 180, 100];
/// Least relative luminance a name colour keeps on the dark glass.
const READABLE_LUMINANCE: f32 = 0.3;
/// Least relative luminance a stripe or tint keeps, so black paint still shows
/// on the near-black cards: black becomes a dark grey of about 64.
const VISIBLE_LUMINANCE: f32 = 0.05;

/// Each locally owned driver's accent: their car's primary colour as the HUD
/// shows it; see [livery].
fn local_accents(
    ai: &[bool],
    networked: bool,
    local_slot: Option<usize>,
    primary: impl Fn(usize) -> [u8; 3],
) -> [Option<[u8; 3]>; reverserally_core::bridge::MAX_PLAYERS] {
    let mut colors = [None; reverserally_core::bridge::MAX_PLAYERS];
    if networked {
        if let Some(slot) = local_slot.filter(|&slot| slot < ai.len()) {
            // Connection ownership survives temporary AI takeover.
            colors[slot] = Some(primary(slot));
        }
    } else {
        for (slot, _) in ai.iter().enumerate().filter(|(_, ai)| !**ai) {
            colors[slot] = Some(primary(slot));
        }
    }
    colors
}

pub fn session_accents(
    sim: &Simulation,
) -> [Option<[u8; 3]>; reverserally_core::bridge::MAX_PLAYERS] {
    local_accents(
        &sim.bridge.ai[..sim.current.count],
        sim.network.is_some() || sim.log.launch.metadata.launch_options.network_controllers,
        sim.network.as_ref().and_then(|network| network.slot()),
        |slot| livery(sim, slot)[0],
    )
}

/// A driver's car colours, primary over secondary in the split accent stripe,
/// with paint too dark to see on the HUD lifted to [VISIBLE_LUMINANCE].
fn livery(sim: &Simulation, slot: usize) -> [[u8; 3]; 2] {
    let car = sim
        .log
        .launch
        .visual(&sim.bridge.ids[slot])
        .expect("launch car");
    [car.primary_color, car.secondary_color].map(|paint| lift(paint, VISIBLE_LUMINANCE))
}

/// A driver's primary car colour, lifted as for the HUD accent, for cues the
/// world draws for that driver.
pub fn car_colour(sim: &Simulation, slot: usize) -> [u8; 3] {
    livery(sim, slot)[0]
}

pub(super) fn liveries(sim: &Simulation) -> Vec<[[u8; 3]; 2]> {
    (0..sim.bridge.ids.len())
        .map(|slot| livery(sim, slot))
        .collect()
}

/// An accent as name text, lifted until it reads on the dark glass.
pub(super) fn readable(accent: [u8; 3]) -> [u8; 3] {
    lift(accent, READABLE_LUMINANCE)
}

fn luminance([r, g, b]: [u8; 3]) -> f32 {
    use reverserally_engine::assets::car_hd::texture::linear;
    0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b)
}

/// Mixes a colour toward white in twentieths until its relative luminance
/// reaches `least`, keeping its hue; brighter colours stay unchanged.
fn lift(color: [u8; 3], least: f32) -> [u8; 3] {
    (0..=20)
        .map(|step| {
            let t = step as f32 / 20.;
            color.map(|v| (f32::from(v) + (255. - f32::from(v)) * t).round() as u8)
        })
        .find(|&lifted| luminance(lifted) >= least)
        .unwrap_or(WHITE)
}

/// Only local ownership carries an accent stripe and name colour, so a
/// player's colour never marks anyone else's car.
pub(super) fn accent(accents: &[Option<[u8; 3]>], slot: usize) -> Option<[u8; 3]> {
    accents[slot]
}

/// The viewed driver without local ownership, usually an AI, is framed in
/// yellow instead of taking a player's accent.
pub(super) fn selected(accents: &[Option<[u8; 3]>], slot: usize, viewed: usize) -> bool {
    accents[slot].is_none() && slot == viewed
}

/// The selected driver's frame, in layout units before scale.
pub(super) const SELECTED_FRAME: f32 = 1.;

pub fn pinned_count(sim: &Simulation) -> usize {
    session_accents(sim).iter().flatten().count().max(1)
}

pub fn meter_count(sim: &Simulation) -> usize {
    session_meters(sim)
        .into_iter()
        .filter(|&enabled| enabled)
        .count()
}

pub fn session_meters(sim: &Simulation) -> [bool; 3] {
    let mut meters = enabled_meters(&sim.log.launch.metadata.settings);
    meters[0] |= sim.weather.can_wet();
    meters
}

fn enabled_meters(settings: &reverserally_engine::physics::world::Settings) -> [bool; 3] {
    [
        settings.tyre_wear > 0,
        settings.damage > 0
            || settings.car_collision_damage > 0
            || settings.scenery_collision_damage > 0,
        settings.fuel_use > 0,
    ]
}

fn pinned_drivers(accents: &[Option<[u8; 3]>], player: usize) -> Vec<usize> {
    let locals: Vec<_> = accents
        .iter()
        .enumerate()
        .filter_map(|(slot, color)| color.map(|_| slot))
        .collect();
    if locals.is_empty() {
        vec![player]
    } else {
        locals
    }
}

fn header(pinned: usize) -> usize {
    SUMMARY
        + if pinned == 0 {
            0
        } else {
            PINNED_PADDING + PINNED_ROW * pinned
        }
        + HEADINGS
}

fn pinned_top(pin: usize) -> usize {
    SUMMARY + PINNED_PADDING / 2 + PINNED_ROW * pin
}

fn race_progress(race: &Session) -> String {
    if race.qualifying && race.minutes.is_some() {
        "Q".into()
    } else {
        super::progress(race)
    }
}

/// Remaining distance after the leader's completed laps, rounded for display only.
fn remaining_distance(race: &Session) -> String {
    match &race.kilometer_distance {
        Some(distance) if !(race.qualifying && race.minutes.is_some()) => {
            let remaining_laps = race.target_laps.saturating_sub(race.leader_laps());
            format!(
                "{:.1} km to go",
                f64::from(remaining_laps) * f64::from(distance.lap_meters) / 1000.
            )
        }
        _ => String::new(),
    }
}

/// Split progress into the pill's small label and its monospaced value.
fn split_progress(progress: &str) -> (String, String) {
    match progress.rsplit_once(' ') {
        Some((label, value)) if value.contains('/') => (label.to_uppercase(), value.into()),
        None if progress.contains('/') => ("LAP".into(), progress.into()),
        _ if progress.chars().count() <= 1 => (String::new(), progress.into()),
        _ => (progress.to_uppercase(), String::new()),
    }
}

fn rgba([r, g, b]: [u8; 3], alpha: f32) -> Color {
    Color::srgba(
        f32::from(r) / 255.,
        f32::from(g) / 255.,
        f32::from(b) / 255.,
        alpha,
    )
}

/// Row emphasis. Fuel warning has priority over local/viewed accents.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tint {
    Plain,
    Zebra,
    Accent([u8; 3]),
    Warning,
}
impl Tint {
    /// Flat fills over the glass, faint because linear blending brightens
    /// colour over dark glass.
    pub fn row(self) -> Color {
        match self {
            Self::Plain => Color::NONE,
            Self::Zebra => ui_theme::ZEBRA,
            Self::Accent(accent) => rgba(accent, 0.1),
            Self::Warning => rgba(WARNING, 0.2),
        }
    }

    pub fn pinned(self) -> Color {
        match self {
            Self::Accent(accent) => rgba(accent, 0.08),
            Self::Warning => rgba(WARNING, 0.17),
            Self::Plain | Self::Zebra => Color::NONE,
        }
    }

    /// A separate player card's fill: only a fuel warning tints it, and the
    /// stripe alone carries the owner's accent.
    fn card(self) -> Color {
        match self {
            Self::Warning => rgba(WARNING, 0.1),
            Self::Accent(_) | Self::Plain | Self::Zebra => Color::NONE,
        }
    }
}

/// Which half of a split accent stripe a decoration draws. The upper band
/// spans the whole stripe and the lower one covers its bottom half, so the
/// halves meet without a seam at any scale.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Band {
    Upper,
    Lower,
}
impl Band {
    fn color(self, [primary, secondary]: [[u8; 3]; 2]) -> [u8; 3] {
        match self {
            Self::Upper => primary,
            Self::Lower => secondary,
        }
    }
}

#[derive(Resource, Clone, Copy, PartialEq, Eq)]
pub struct Preferences {
    pub style: HudStyle,
    pub weather_forecast: bool,
    corner: HudCorner,
    player_rows: HudPlayerRows,
    positions: HudPositions,
    gap: HudGap,
    car_limit: u8,
    pub(super) scale: u16,
}
impl Default for Preferences {
    fn default() -> Self {
        Self::from(&Effects::default())
    }
}
impl From<&Effects> for Preferences {
    fn from(effects: &Effects) -> Self {
        Self {
            style: effects.hud_style,
            weather_forecast: effects.weather_forecast,
            corner: effects.hud_corner,
            player_rows: effects.hud_player_rows,
            positions: effects.hud_positions,
            gap: effects.hud_gap,
            car_limit: effects.hud_car_limit,
            scale: effects.hud_scale,
        }
    }
}
impl Preferences {
    pub fn for_weather(mut self, sim: &Simulation) -> Self {
        self.weather_forecast = forecast::visible(sim, self.weather_forecast);
        self
    }

    /// How the leaderboard ranks cars during a race.
    pub fn positions(self) -> HudPositions {
        self.positions
    }

    /// What this session shows now: the forecast, the gap column stages and
    /// splits require, and no separate cards in replays or while rewinding.
    fn for_session(mut self, sim: &Simulation) -> Self {
        self = self.for_weather(sim);
        if sim.race.as_ref().is_some_and(|r| r.rally) || lap_split::enabled(sim) {
            self.gap = HudGap::Leader;
        }
        if self.player_rows.cards() && (sim.playback.is_some() || sim.rewinding()) {
            self.player_rows = HudPlayerRows::Off;
        }
        self
    }

    fn rows_in_panel(self) -> bool {
        self.player_rows == HudPlayerRows::Leaderboard
    }

    /// Pinned rows inside the panel; `count` is (field, local drivers, meters).
    fn panel_pins(self, count: (usize, usize, usize)) -> usize {
        if count.2 == 0 || !self.rows_in_panel() {
            0
        } else {
            count.1
        }
    }

    fn forecast_height(self) -> usize {
        if self.weather_forecast {
            forecast::HEIGHT
        } else {
            0
        }
    }

    pub fn for_track(effects: &Effects, gr2: bool) -> Self {
        Self {
            style: effects.hud_style.resolve(gr2),
            ..Self::from(effects)
        }
    }

    pub fn is_modern(self) -> bool {
        self.style == HudStyle::Modern
    }
    pub fn occupies_bottom_right(self) -> bool {
        self.is_modern() && self.corner == HudCorner::BottomRight
    }
    pub fn occupies_bottom_corner(self, left: bool) -> bool {
        let corner = if left {
            HudCorner::BottomLeft
        } else {
            HudCorner::BottomRight
        };
        self.is_modern() && self.corner == corner
    }
    pub fn occupies_top_right(self) -> bool {
        self.is_modern() && self.corner == HudCorner::TopRight
    }
    pub fn overlay_scale(self) -> f32 {
        f32::from(self.scale) / 100.
    }
    pub fn bounds(
        self,
        window: &Window,
        ui_scale: f32,
        count: (usize, usize, usize),
        reserved_bottom: f32,
    ) -> Option<Rect> {
        self.is_modern()
            .then(|| self.panel_rect(window, ui_scale, count, reserved_bottom).0)
    }

    /// The leaderboard in logical window pixels, and its UI pixels per layout unit.
    fn panel_rect(
        self,
        window: &Window,
        ui_scale: f32,
        count: (usize, usize, usize),
        reserved_bottom: f32,
    ) -> (Rect, f32) {
        let rows = row_count(count.0, self.car_limit);
        let width = panel_width(self.gap, count.2);
        let (_, factor) = panel_layout(window, ui_scale, count, self, reserved_bottom);
        let size = Vec2::new(
            width as f32,
            (header(self.panel_pins(count)) + ROW * rows + self.forecast_height()) as f32,
        ) * factor
            * ui_scale;
        let x = if matches!(self.corner, HudCorner::TopRight | HudCorner::BottomRight) {
            window.width() - MARGIN - size.x
        } else {
            MARGIN
        };
        let y = if matches!(self.corner, HudCorner::BottomLeft | HudCorner::BottomRight) {
            window.height() - MARGIN - reserved_bottom - size.y
        } else {
            MARGIN
        };
        (
            Rect::from_corners(Vec2::new(x, y), Vec2::new(x, y) + size),
            factor,
        )
    }

    /// Separate player cards, when these preferences place them outside the panel.
    fn cards(
        self,
        window: &Window,
        ui_scale: f32,
        count: (usize, usize, usize),
        reserved_bottom: f32,
    ) -> Option<Cards> {
        if !self.is_modern() || !self.player_rows.cards() {
            return None;
        }
        let (panel, factor) = self.panel_rect(window, ui_scale, count, reserved_bottom);
        card_layout(
            Vec2::new(window.width(), window.height()),
            panel,
            self.corner,
            self.player_rows,
            factor * ui_scale,
            (count.1, count.2),
        )
    }
}

/// The separate player cards this session shows now, in logical window pixels.
pub fn card_bounds(
    sim: &Simulation,
    window: &Window,
    ui_scale: f32,
    preferences: Preferences,
) -> Option<Rect> {
    let count = (sim.current.count, pinned_count(sim), meter_count(sim));
    preferences
        .for_session(sim)
        .cards(window, ui_scale, count, 0.)
        .map(|cards| cards.bounds())
}

/// Separate player cards in logical window pixels.
#[derive(Clone, Debug, PartialEq)]
struct Cards {
    /// Top-left corner of each pinned driver's card.
    origins: Vec<Vec2>,
    /// Logical window pixels per layout unit.
    scale: f32,
    /// Card height in layout units; cards without meters lose that line.
    height: usize,
}

impl Cards {
    fn rect(&self, card: usize) -> Rect {
        Rect::from_corners(
            self.origins[card],
            self.origins[card] + Vec2::new(CARD_WIDTH as f32, self.height as f32) * self.scale,
        )
    }

    fn bounds(&self) -> Rect {
        (1..self.origins.len()).fold(self.rect(0), |bounds, card| bounds.union(self.rect(card)))
    }
}

/// One driver's lap pill label and value, counted as `clock::progress` counts the
/// leader: the lap they are on, held at the target once they finish.
fn driver_progress(race: &Session, driver: usize) -> (String, String) {
    let racer = &race.racers[driver];
    let laps = racer.lap_ticks.len() as u32;
    if race.qualifying {
        return match (laps, race.minutes) {
            (0, _) => ("OUT LAP".into(), String::new()),
            (_, Some(_)) => ("LAP".into(), laps.to_string()),
            _ => {
                let timed = racer.target_laps.saturating_sub(1);
                ("QUALI".into(), format!("{}/{timed}", laps.min(timed)))
            }
        };
    }
    let current = laps.saturating_add(1);
    let target = if race.minutes.is_some() {
        race.final_lap_target.map(|laps| laps.saturating_add(1))
    } else {
        Some(racer.target_laps)
    };
    (
        "LAP".into(),
        target.map_or_else(
            || current.to_string(),
            |target| format!("{}/{target}", current.min(target)),
        ),
    )
}

fn card_height(meters: usize) -> usize {
    CARD_LINE + if meters == 0 { 0 } else { CARD_METERS }
}

/// Place one card per pinned driver at the leaderboard's scale, smaller only
/// to fit the window; a bottom row wraps rather than shrink far. Cards never
/// cover the leaderboard: where it reaches into their place a row starts beside
/// it and a column takes the other bottom corner. `pins` is (cards, enabled
/// meters).
fn card_layout(
    window: Vec2,
    panel: Rect,
    corner: HudCorner,
    placement: HudPlayerRows,
    scale: f32,
    pins: (usize, usize),
) -> Option<Cards> {
    let (count, meters) = pins;
    if !placement.cards() || count == 0 {
        return None;
    }
    let width = CARD_WIDTH as f32;
    // Fit cards with every meter, so consumable rules only remove area.
    let fit_height = card_height(3) as f32;
    let height = card_height(meters) as f32;
    let fit = |scale: f32, span: f32, units: f32| scale.min(span / units).max(0.01);
    let panel_left = matches!(corner, HudCorner::TopLeft | HudCorner::BottomLeft);
    let floor = window.y - MARGIN;
    let step = |scale: f32| (Vec2::new(width, height) + CARD_GAP) * scale;
    let (scale, origins) = if placement == HudPlayerRows::Bottom {
        // Cards per line and the scale and left edge that many lines allow.
        let lines = |lines: usize| {
            let per = count.div_ceil(lines);
            let units = per as f32 * width + (per - 1) as f32 * CARD_GAP;
            let tall = lines as f32 * fit_height + (lines - 1) as f32 * CARD_GAP;
            let mut scale = fit(
                fit(scale, window.x - 2. * MARGIN, units),
                window.y - 2. * MARGIN,
                tall,
            );
            let (mut start, mut end) = (MARGIN, window.x - MARGIN);
            if panel.max.y > floor - tall * scale {
                if panel_left {
                    start = panel.max.x + MARGIN;
                } else {
                    end = panel.min.x - MARGIN;
                }
                scale = fit(scale, end - start, units);
            }
            (per, scale, start)
        };
        // One line unless that shrinks cards below three quarters of the
        // leaderboard's scale; then whichever wrap keeps them largest.
        let wrapped = (1..=count)
            .find(|&wrap| lines(wrap).1 >= 0.75 * scale)
            .unwrap_or_else(|| {
                (1..=count)
                    .max_by(|&a, &b| lines(a).1.total_cmp(&lines(b).1).then(b.cmp(&a)))
                    .unwrap()
            });
        let (per, scale, start) = lines(wrapped);
        let rows = count.div_ceil(per);
        let origins = (0..count)
            .map(|card| {
                let above = (rows - 1 - card / per) as f32;
                Vec2::new(
                    start + (card % per) as f32 * step(scale).x,
                    floor - height * scale - above * step(scale).y,
                )
            })
            .collect();
        (scale, origins)
    } else {
        let n = count as f32;
        let units = n * fit_height + (n - 1.) * CARD_GAP;
        let mut scale = fit(
            fit(scale, window.y - 2. * MARGIN, units),
            window.x - 2. * MARGIN,
            width,
        );
        let top = |scale: f32| floor - (n * height + (n - 1.) * CARD_GAP) * scale;
        let reaches = panel.max.y > top(scale) && panel.min.y < floor;
        // A leaderboard reaching down to the column takes its side, so the
        // column uses the other corner; a narrow window may squeeze it there.
        let chosen = placement == HudPlayerRows::BottomLeft;
        let left = if reaches { !panel_left } else { chosen };
        let (mut start, mut end) = (MARGIN, window.x - MARGIN);
        if reaches {
            if panel_left {
                start = panel.max.x + MARGIN;
            } else {
                end = panel.min.x - MARGIN;
            }
            scale = fit(scale, end - start, width);
        }
        let x = if left { start } else { end - width * scale };
        let top = top(scale);
        let origins = (0..count)
            .map(|card| Vec2::new(x, top + card as f32 * step(scale).y))
            .collect();
        (scale, origins)
    };
    Some(Cards {
        origins,
        scale,
        height: height as usize,
    })
}

/// Track-dependent adjustments last until a new session or saved HUD options.
pub fn keyboard(
    keys: Res<ButtonInput<KeyCode>>,
    window: Single<&Window>,
    flow: Res<crate::race_ui::Flow>,
    editor: Option<Res<reverserally_core::options_state::Editor>>,
    sim: NonSend<Simulation>,
    mut preferences: ResMut<Preferences>,
    mut debug: ResMut<reverserally_core::particle_debug::DebugControls>,
) {
    let hotkeys = reverserally_core::input::shortcuts(editor.as_deref());
    use crate::race_ui::Phase;
    if !window.focused
        || (!debug.open && !preferences.is_modern())
        || flow.save_dialog.is_some()
        || editor.is_some_and(|editor| editor.open)
        || sim.log.settings.benchmark.is_some()
        || sim.script.is_some()
        || !(matches!(
            flow.phase,
            Phase::Briefing | Phase::Countdown | Phase::Racing | Phase::Paused
        ) || sim.playback.is_some())
    {
        return;
    }
    let (corner, scale, minimum) = if debug.open {
        let debug = &mut *debug;
        (&mut debug.corner, &mut debug.scale, 20)
    } else {
        let preferences = &mut *preferences;
        (&mut preferences.corner, &mut preferences.scale, 80)
    };
    if hotkeys.just_pressed(&keys, "hud_corner") {
        *corner = match *corner {
            HudCorner::TopLeft => HudCorner::TopRight,
            HudCorner::TopRight => HudCorner::BottomRight,
            HudCorner::BottomRight => HudCorner::BottomLeft,
            HudCorner::BottomLeft => HudCorner::TopLeft,
        };
    }
    let smaller = hotkeys.just_pressed(&keys, "hud_smaller");
    let larger = hotkeys.just_pressed(&keys, "hud_larger");
    if smaller != larger {
        *scale = if smaller {
            scale.saturating_sub(10).max(minimum)
        } else {
            (*scale + 10).min(200)
        };
    }
}

#[derive(Component)]
pub struct Leaderboard {
    icons: Vec<Handle<Image>>,
    flag: Handle<Image>,
    names: Vec<String>,
    pub liveries: Vec<[[u8; 3]; 2]>,
    accents: [Option<[u8; 3]>; reverserally_core::bridge::MAX_PLAYERS],
    pinned: Vec<usize>,
    meters: [bool; 3],
    title: String,
    previous: Option<Snapshot>,
    pub order: Vec<usize>,
    pub player: usize,
    event_key: Option<EventKey>,
    standings: Vec<Standing>,
    pub visible: Vec<usize>,
    gaps: Vec<String>,
    preferences: Option<Preferences>,
}

/// Twice the Classic thumbnail resolution keeps silhouettes smooth when the panel scales up.
fn icon_image(asset: &reverserally_core::car::Asset) -> Image {
    asset.hud_icon_sized([64, 59]).image()
}

/// Six by four squares, sampled nearest so the pattern stays crisp at any scale.
fn flag_image() -> Image {
    let mut pixels = Vec::with_capacity(6 * 4 * 4);
    for row in 0..4 {
        for column in 0..6 {
            let [r, g, b] = if (row + column) % 2 == 0 {
                WHITE
            } else {
                [17, 17, 17]
            };
            pixels.extend([r, g, b, 255]);
        }
    }
    let mut image = Image::new(
        Extent3d {
            width: 6,
            height: 4,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::nearest();
    image
}

pub fn apply_palette(
    visual: Res<reverserally_core::car::Visual>,
    mut images: ResMut<Assets<Image>>,
    mut boards: Query<&mut Leaderboard>,
) {
    for mut board in &mut boards {
        board.icons = visual
            .0
            .iter()
            .map(|asset| images.add(icon_image(asset)))
            .collect();
        board.previous = None;
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Column {
    Position,
    Car,
    Driver,
    Last,
    Gap,
    Meter(usize),
}
impl Column {
    fn bounds(self, with_gap: bool) -> (usize, usize) {
        match self {
            Self::Position => (4, 24),
            Self::Car => (30, 30),
            Self::Driver => (64, 54),
            Self::Last => (120, 48),
            // Seven characters, such as +123.45 or LEADER, at the row size.
            Self::Gap => (172, 56),
            // The same 12-unit gutter follows the final text column.
            Self::Meter(i) => (if with_gap { 240 } else { 180 } + i * 10, 7),
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Position => "POS",
            Self::Car => "CAR",
            Self::Driver => "NAME",
            Self::Last => "LAST",
            Self::Gap => "GAP",
            Self::Meter(i) => ["T", "D", "F"][i],
        }
    }
}

/// Fira Mono's advance per character, relative to the font size. Every
/// caption uses the menus' monospaced face.
const ADVANCE: f32 = 0.6;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Content {
    Title,
    Countdown,
    ProgressLabel,
    Progress,
    RecordLabel,
    Record,
    RecordHolder,
    Distance,
    PlayerMeter(usize, usize),
    CardMeterLabel(usize, usize),
    CardPosition(usize),
    CardDriver(usize),
    CardLast(usize),
    CardLapLabel(usize),
    CardLap(usize),
    Heading(Column),
    Position(usize),
    Driver(usize),
    Last(usize),
    Service(usize),
    Penalty(usize),
    Gap(usize),
}
impl Content {
    fn row(self) -> Option<usize> {
        match self {
            Self::Position(i)
            | Self::Driver(i)
            | Self::Last(i)
            | Self::Service(i)
            | Self::Penalty(i)
            | Self::Gap(i) => Some(i),
            _ => None,
        }
    }

    /// The pinned driver a player-row caption belongs to.
    fn pin(self) -> Option<usize> {
        match self {
            Self::PlayerMeter(pin, _)
            | Self::CardMeterLabel(pin, _)
            | Self::CardPosition(pin)
            | Self::CardDriver(pin)
            | Self::CardLast(pin)
            | Self::CardLapLabel(pin)
            | Self::CardLap(pin) => Some(pin),
            _ => None,
        }
    }

    /// Captions only separate player cards show.
    fn card_only(self) -> bool {
        self.pin().is_some() && !matches!(self, Self::PlayerMeter(..))
    }

    /// The step of the type scale, before the panel's factor and fitting.
    /// A row's captions share one size, so they share a baseline.
    fn size(self) -> f32 {
        match self {
            Self::ProgressLabel
            | Self::Heading(_)
            | Self::CardLapLabel(_)
            | Self::CardMeterLabel(..)
            | Self::Service(_)
            | Self::Penalty(_) => ui_theme::FONT_LABEL,
            Self::Countdown
            | Self::Progress
            | Self::CardLap(_)
            | Self::RecordLabel
            | Self::RecordHolder
            | Self::Distance
            | Self::Record
            | Self::PlayerMeter(..) => ui_theme::FONT_SMALL,
            Self::Title
            | Self::Position(_)
            | Self::CardPosition(_)
            | Self::Driver(_)
            | Self::CardDriver(_)
            | Self::Last(_)
            | Self::CardLast(_)
            | Self::Gap(_) => ui_theme::FONT_BODY,
        }
    }

    fn justify(self) -> JustifyContent {
        match self {
            Self::Position(_) | Self::Heading(Column::Position) | Self::PlayerMeter(..) => {
                JustifyContent::End
            }
            // A card shows one position, so it centres in its space.
            Self::CardPosition(_)
            | Self::Heading(Column::Car | Column::Meter(_))
            | Self::Service(_)
            | Self::Penalty(_)
            | Self::CardMeterLabel(..) => JustifyContent::Center,
            _ => JustifyContent::Start,
        }
    }
}

#[derive(Component)]
pub struct Caption {
    root: Entity,
    pub content: Content,
}

impl Caption {
    /// The track record time or holder on the summary line.
    pub fn record(&self) -> bool {
        matches!(self.content, Content::Record | Content::RecordHolder)
    }
}

/// An absolutely placed text cell. Summary and tag text flow inside decorations instead.
#[derive(Component)]
pub struct CaptionBox {
    root: Entity,
    content: Content,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Piece {
    TitleLine,
    InfoLine,
    TimerPill,
    LapPill,
    RecordLabelBox,
    RecordHolderBox,
    Rule(usize),
    PinBackground(usize),
    PinStripe(usize, Band),
    /// Yellow frame around a pinned row or card of the selected driver.
    PinFrame(usize),
    PinIcon(usize),
    /// Opaque base of a separate player card, under its tint.
    CardBase(usize),
    CardLapPill(usize),
    RowBackground(usize),
    RowStripe(usize, Band),
    /// Yellow frame around the selected driver's row.
    RowFrame(usize),
    Icon(usize),
    Tag(usize),
    /// A race time penalty, between the short name and the last lap.
    Penalty(usize),
    Flag(usize),
    Skip,
}

/// Non-text panel parts. Built from UI nodes so they stay sharp at every scale.
#[derive(Component)]
pub struct Decoration {
    root: Entity,
    pub piece: Piece,
}

type CaptionCell = (&'static CaptionBox, &'static mut Node);
/// A caption is a text's root or, for a lap pill's value, one of its spans.
type CaptionText = (
    &'static Caption,
    Option<&'static mut Text>,
    Option<&'static mut TextSpan>,
    &'static mut TextFont,
    &'static mut TextColor,
);
type DecorationParts = (
    &'static Decoration,
    &'static mut Node,
    Option<&'static mut BackgroundColor>,
    Option<&'static mut ImageNode>,
);

#[derive(SystemParam)]
pub struct Captions<'w, 's> {
    forecast: forecast::Ui<'w, 's>,
    meters: meters::Ui<'w, 's>,
    text: Query<'w, 's, CaptionText>,
    boxes: Query<'w, 's, CaptionCell, (Without<Leaderboard>, Without<Decoration>)>,
    decorations: Query<'w, 's, DecorationParts, (Without<Leaderboard>, Without<CaptionBox>)>,
}

fn text(commands: &mut Commands, root: Entity, content: Content, parent: Entity) -> Entity {
    let on_yellow = matches!(
        content,
        Content::ProgressLabel | Content::Progress | Content::CardLapLabel(_) | Content::CardLap(_)
    );
    let mut caption = commands.spawn((
        Caption { root, content },
        Text::default(),
        TextFont {
            font_size: FontSize::Px(content.size()),
            ..default()
        },
        TextColor(rgb(WHITE)),
        TextLayout::no_wrap(),
        Node {
            flex_shrink: 0.,
            ..default()
        },
        bevy::ui::FocusPolicy::Pass,
        ChildOf(parent),
    ));
    // Text on glass carries the hard shadow; text on the yellow pills does not.
    if on_yellow {
        caption.insert(ui_theme::BadgeText);
    } else {
        caption.insert(ui_theme::SHADOW);
    }
    caption.id()
}

/// A lap pill's label and value as one text, so its layout puts the smaller
/// label on the value's baseline: separately centred, they land a pixel or
/// two apart depending on scale.
fn pill_text(
    commands: &mut Commands,
    root: Entity,
    label: Content,
    value: Content,
    parent: Entity,
) {
    let text = text(commands, root, label, parent);
    commands.spawn((
        Caption {
            root,
            content: value,
        },
        TextSpan::default(),
        TextFont {
            font_size: FontSize::Px(value.size()),
            ..default()
        },
        TextColor(rgb(ui_theme::ON_YELLOW)),
        ChildOf(text),
    ));
}

/// A lap pill's label, with the space before its value when both show.
fn pill_label(label: &str, value: &str) -> String {
    if label.is_empty() || value.is_empty() {
        label.to_owned()
    } else {
        format!("{label} ")
    }
}

fn placed(commands: &mut Commands, root: Entity, content: Content) -> Entity {
    let container = commands
        .spawn((
            CaptionBox { root, content },
            Node {
                position_type: PositionType::Absolute,
                display: Display::None,
                align_items: AlignItems::Center,
                justify_content: content.justify(),
                overflow: Overflow::clip(),
                ..default()
            },
            bevy::ui::FocusPolicy::Pass,
            ChildOf(root),
        ))
        .id();
    text(commands, root, content, container)
}

fn decorate(
    commands: &mut Commands,
    root: Entity,
    piece: Piece,
    parent: Entity,
    extra: impl Bundle,
) -> Entity {
    commands
        .spawn((
            Decoration { root, piece },
            Node {
                position_type: PositionType::Absolute,
                display: Display::None,
                ..default()
            },
            bevy::ui::FocusPolicy::Pass,
            ChildOf(parent),
            extra,
        ))
        .id()
}

pub fn spawn(commands: &mut Commands, images: &mut Assets<Image>, sim: &Simulation) {
    let count = sim.current.count;
    let icons = sim
        .bridge
        .ids
        .iter()
        .map(|id| {
            let asset = reverserally_core::car::Asset::from(
                sim.log.launch.visual(id).expect("launch car").clone(),
            );
            images.add(icon_image(&asset))
        })
        .collect();
    let names = (0..count)
        .map(|i| {
            sim.log
                .launch
                .metadata
                .roster
                .get(i)
                .map_or("???", |driver| driver.short_name.as_str())
                .to_owned()
        })
        .collect();
    let root = commands
        .spawn((
            reverserally_core::render_shared::Hud,
            Leaderboard {
                icons,
                flag: images.add(flag_image()),
                names,
                liveries: liveries(sim),
                accents: [None; reverserally_core::bridge::MAX_PLAYERS],
                pinned: Vec::new(),
                meters: session_meters(sim),
                title: sim.log.launch.track.name.clone(),
                previous: None,
                order: Vec::new(),
                player: usize::MAX,
                event_key: None,
                standings: Vec::new(),
                visible: Vec::new(),
                gaps: Vec::new(),
                preferences: None,
            },
            BackgroundColor(ui_theme::GLASS),
            GlobalZIndex(10),
            Node {
                position_type: PositionType::Absolute,
                display: Display::None,
                width: px(PANEL_WIDTH as f32),
                height: px((HEADER + ROW * count) as f32),
                ..default()
            },
            bevy::ui::FocusPolicy::Pass,
        ))
        .id();
    let pins = session_accents(sim).iter().flatten().count().max(1);
    let hairline = BackgroundColor(ui_theme::RULE);
    // Spawn order is draw order: tints, then meters and text, then tags over cars.
    for rule in 0..2 {
        decorate(commands, root, Piece::Rule(rule), root, hairline);
    }
    for pin in 0..pins {
        // Cards sit outside the panel and may overlap, so each carries darker glass.
        decorate(
            commands,
            root,
            Piece::CardBase(pin),
            root,
            BackgroundColor(ui_theme::SOLID),
        );
        decorate(
            commands,
            root,
            Piece::PinBackground(pin),
            root,
            BackgroundColor::default(),
        );
        for band in [Band::Upper, Band::Lower] {
            decorate(
                commands,
                root,
                Piece::PinStripe(pin, band),
                root,
                BackgroundColor::default(),
            );
        }
        decorate(
            commands,
            root,
            Piece::PinFrame(pin),
            root,
            BorderColor::all(rgb(ui_theme::YELLOW)),
        );
    }
    for row in 0..count {
        decorate(
            commands,
            root,
            Piece::RowBackground(row),
            root,
            BackgroundColor::default(),
        );
        for band in [Band::Upper, Band::Lower] {
            decorate(
                commands,
                root,
                Piece::RowStripe(row, band),
                root,
                BackgroundColor::default(),
            );
        }
        decorate(
            commands,
            root,
            Piece::RowFrame(row),
            root,
            BorderColor::all(rgb(ui_theme::YELLOW)),
        );
    }
    let skip = decorate(commands, root, Piece::Skip, root, ());
    for _ in 0..36 {
        commands.spawn((
            Node {
                width: percent(1.4),
                height: percent(100),
                ..default()
            },
            BackgroundColor(Color::srgba(1., 1., 1., 0.2)),
            bevy::ui::FocusPolicy::Pass,
            ChildOf(skip),
        ));
    }
    for pin in 0..pins {
        decorate(
            commands,
            root,
            Piece::PinIcon(pin),
            root,
            ImageNode::default(),
        );
    }
    for row in 0..count {
        decorate(commands, root, Piece::Icon(row), root, ImageNode::default());
    }
    meters::spawn(
        commands,
        root,
        (0..pins)
            .flat_map(|pin| (0..3).map(move |i| meters::Source::Pinned(pin, i)))
            .chain((0..count).flat_map(|row| (0..3).map(move |i| meters::Source::Row(row, i)))),
    );
    forecast::spawn(commands, images, root, None);

    let title_line = decorate(commands, root, Piece::TitleLine, root, ());
    let title = commands
        .spawn((
            Node {
                flex_grow: 1.,
                flex_shrink: 1.,
                min_width: px(0),
                overflow: Overflow::clip(),
                ..default()
            },
            bevy::ui::FocusPolicy::Pass,
            ChildOf(title_line),
        ))
        .id();
    text(commands, root, Content::Title, title);
    let timer = decorate(commands, root, Piece::TimerPill, title_line, ());
    text(commands, root, Content::Countdown, timer);
    let lap = decorate(
        commands,
        root,
        Piece::LapPill,
        title_line,
        BackgroundColor(rgb(ui_theme::YELLOW)),
    );
    pill_text(
        commands,
        root,
        Content::ProgressLabel,
        Content::Progress,
        lap,
    );
    let info = decorate(commands, root, Piece::InfoLine, root, ());
    let record = commands
        .spawn((
            Node {
                min_width: px(0),
                flex_grow: 1.,
                align_items: AlignItems::Center,
                ..default()
            },
            bevy::ui::FocusPolicy::Pass,
            ChildOf(info),
        ))
        .id();
    let label = decorate(commands, root, Piece::RecordLabelBox, record, ());
    text(commands, root, Content::RecordLabel, label);
    text(commands, root, Content::Record, record);
    let holder = decorate(commands, root, Piece::RecordHolderBox, record, ());
    text(commands, root, Content::RecordHolder, holder);
    text(commands, root, Content::Distance, info);

    for pin in 0..pins {
        for i in 0..3 {
            let value = placed(commands, root, Content::PlayerMeter(pin, i));
            let label = placed(commands, root, Content::CardMeterLabel(pin, i));
            commands
                .entity(label)
                .insert(ui_theme::SharedBaseline(value));
        }
        for content in [
            Content::CardPosition(pin),
            Content::CardDriver(pin),
            Content::CardLast(pin),
        ] {
            placed(commands, root, content);
        }
        let lap = decorate(
            commands,
            root,
            Piece::CardLapPill(pin),
            root,
            BackgroundColor(rgb(ui_theme::YELLOW)),
        );
        pill_text(
            commands,
            root,
            Content::CardLapLabel(pin),
            Content::CardLap(pin),
            lap,
        );
    }
    for column in [
        Column::Position,
        Column::Car,
        Column::Driver,
        Column::Last,
        Column::Gap,
        Column::Meter(0),
        Column::Meter(1),
        Column::Meter(2),
    ] {
        placed(commands, root, Content::Heading(column));
    }
    for row in 0..count {
        for content in [
            Content::Position(row),
            Content::Driver(row),
            Content::Last(row),
            Content::Gap(row),
        ] {
            placed(commands, root, content);
        }
        let tag = decorate(
            commands,
            root,
            Piece::Tag(row),
            root,
            (BackgroundColor(ui_theme::SOLID), BorderColor::all(rgb(DIM))),
        );
        text(commands, root, Content::Service(row), tag);
        let penalty = decorate(
            commands,
            root,
            Piece::Penalty(row),
            root,
            (
                BackgroundColor(ui_theme::SOLID),
                BorderColor::all(rgb(PENALTY)),
            ),
        );
        text(commands, root, Content::Penalty(row), penalty);
        decorate(commands, root, Piece::Flag(row), root, ImageNode::default());
    }
}

/// Unique ranks across the whole field. Equal progress uses crossing time, then grid order.
use super::order::event_progress;
pub(super) use super::order::ordered;

fn row_count(field: usize, limit: u8) -> usize {
    if limit == 0 {
        field
    } else {
        usize::from(limit.max(4)).min(field)
    }
}

/// Races keep the leader plus a contiguous neighborhood of the viewed driver.
/// Qualifying keeps the top of the order and puts the viewed driver last when
/// they rank below it, since neighbors by best lap are not nearby on track.
fn visible_drivers(order: &[usize], player: usize, limit: u8, qualifying: bool) -> Vec<usize> {
    let count = row_count(order.len(), limit);
    if count == order.len() {
        return order.to_vec();
    }
    if qualifying {
        let mut visible = order[..count].to_vec();
        if !visible.contains(&player) && order.contains(&player) {
            visible[count - 1] = player;
        }
        return visible;
    }
    let center = order.iter().position(|&i| i == player).unwrap_or(0);
    let neighbors = count - 1;
    let start = center
        .saturating_sub(neighbors / 2)
        .max(1)
        .min(order.len() - neighbors);
    std::iter::once(order[0])
        .chain(order[start..start + neighbors].iter().copied())
        .collect()
}

/// Compare matching lap/checkpoint crossings, never cars at different gates.
/// No crossing shared yet means the gap is unknown, rather than zero.
pub fn gap(race: &Session, driver: usize, reference: usize) -> Option<f64> {
    if driver == reference {
        return Some(0.);
    }
    if race.qualifying {
        return Some(
            (race.racers[driver].best_lap()? as f64 - race.racers[reference].best_lap()? as f64)
                / 100.,
        );
    }
    let a = &race.racers[driver];
    let b = &race.racers[reference];
    let target = event_progress(a.events.last()?, a.gate_count())
        .min(event_progress(b.events.last()?, b.gate_count()));
    let ea = a
        .events
        .iter()
        .rev()
        .find(|e| event_progress(e, a.gate_count()) == target)?;
    let eb = b
        .events
        .iter()
        .rev()
        .find(|e| event_progress(e, b.gate_count()) == target)?;
    // Finishers are classified with their time penalties, so compare those too.
    let penalties = if a.complete() && b.complete() {
        a.penalty_ticks() as f64 - b.penalty_ticks() as f64
    } else {
        0.
    };
    Some(
        ((ea.tick - if race.rally { a.start_tick } else { 0 }) as f64
            - (eb.tick - if race.rally { b.start_tick } else { 0 }) as f64
            + ea.crossing_fraction
            - eb.crossing_fraction
            + penalties)
            / 100.,
    )
}

fn gaps(race: Option<&Session>, order: &[usize], player: usize, mode: HudGap) -> Vec<String> {
    let mut values = vec![String::new(); order.len()];
    for (rank, &i) in order.iter().enumerate() {
        if mode == HudGap::Off {
            continue;
        }
        let reference = match mode {
            HudGap::Player => player,
            HudGap::Leader => order[0],
            HudGap::Interval => order[rank.saturating_sub(1)],
            HudGap::Off => unreachable!(),
        };
        values[i] = if i == reference {
            if mode == HudGap::Player {
                "0.00"
            } else {
                "LEADER"
            }
            .into()
        } else {
            race.and_then(|r| gap(r, i, reference))
                .map_or_else(|| "--.--".into(), gap_label)
        };
    }
    values
}

/// Hundredths up to seven characters; whole seconds from 1000 s keep the column.
pub fn gap_label(delta: f64) -> String {
    if delta.abs() >= 1000. {
        format!("{:+}", delta.trunc())
    } else {
        format!("{:+.2}", if delta.abs() < 0.005 { 0. } else { delta })
    }
}

fn panel_width(gap: HudGap, meters: usize) -> usize {
    let last = if gap == HudGap::Off {
        Column::Last
    } else {
        Column::Gap
    };
    let (x, width) = last.bounds(gap != HudGap::Off);
    if meters == 0 {
        x + width + 10
    } else {
        Column::Meter(0).bounds(gap != HudGap::Off).0 + meters * 10 + 4
    }
}

/// Pinned meters share the row; each bar is followed by its percentage.
fn player_meter(index: usize, count: usize, width: usize, y: f32, value: f32) -> meters::Spec {
    let span = width as f32 - 44. - METER_VALUE;
    meters::Spec::horizontal([34., y, span, 4.], value)
        .padding([0.; 4])
        .in_row(index, count, METER_VALUE + 10., Some(span))
}

fn row_meter(index: usize, count: usize, with_gap: bool, y: f32, value: f32) -> meters::Spec {
    let (x, _) = Column::Meter(0).bounds(with_gap);
    meters::Spec::vertical([x as f32 + 1.5, y, 4., 18.], [0.; 4], value)
        .in_row(index, count, 6., None)
}

fn panel_layout(
    window: &Window,
    ui_scale: f32,
    count: (usize, usize, usize),
    preferences: Preferences,
    reserved_bottom: f32,
) -> (Node, f32) {
    let rows = row_count(count.0, preferences.car_limit);
    // Fit the complete HUD so hiding consumables only removes area, never enlarges text or cars.
    // Player rows placed elsewhere leave the panel.
    let fit_pins = if preferences.rows_in_panel() {
        count.1
    } else {
        0
    };
    let (mut node, factor) = layout_width(
        window,
        ui_scale,
        (rows, fit_pins, preferences.forecast_height()),
        preferences.corner,
        panel_width(preferences.gap, 3),
        reserved_bottom,
        preferences.overlay_scale(),
    );
    node.width = px(panel_width(preferences.gap, count.2) as f32 * factor);
    node.height = px((header(preferences.panel_pins(count))
        + ROW * rows
        + preferences.forecast_height()) as f32
        * factor);
    (node, factor)
}

fn layout_width(
    window: &Window,
    ui_scale: f32,
    rows: (usize, usize, usize),
    corner: HudCorner,
    width: usize,
    reserved_bottom: f32,
    hud_scale: f32,
) -> (Node, f32) {
    let height = (header(rows.1) + ROW * rows.0 + rows.2) as f32;
    let fit = ((window.width() - 24.) / width as f32)
        .min((window.height() - 24. - reserved_bottom) / height)
        .max(0.01);
    let factor = (fit.min(1.) * hud_scale).clamp(0.01, fit) / ui_scale.max(0.01);
    let right = matches!(corner, HudCorner::TopRight | HudCorner::BottomRight);
    let bottom = matches!(corner, HudCorner::BottomLeft | HudCorner::BottomRight);
    (
        Node {
            position_type: PositionType::Absolute,
            width: px(width as f32 * factor),
            height: px(height * factor),
            left: if right { Val::Auto } else { px(12. / ui_scale) },
            right: if right { px(12. / ui_scale) } else { Val::Auto },
            top: if bottom {
                Val::Auto
            } else {
                px(12. / ui_scale)
            },
            bottom: if bottom {
                px((12. + reserved_bottom) / ui_scale)
            } else {
                Val::Auto
            },
            ..default()
        },
        factor,
    )
}

/// Everything the presentation needs for one panel in one frame.
struct Frame<'a> {
    board: &'a Leaderboard,
    snapshot: &'a Snapshot,
    pub player: usize,
    width: f32,
    header: usize,
    rows: usize,
    pins: usize,
    meters: [bool; 3],
    meter_count: usize,
    with_gap: bool,
    countdown: bool,
    factor: f32,
    pixel_factor: f32,
    /// One physical pixel in logical UI units.
    hairline: f32,
    /// Separate cards replace the pinned rows inside the panel.
    cards: Option<CardFrame>,
    /// Each pinned driver's lap pill label and value.
    card_laps: Vec<(String, String)>,
}

/// Card geometry in card layout units relative to the panel's corner.
struct CardFrame {
    origins: Vec<Vec2>,
    /// UI pixels per card layout unit.
    factor: f32,
    pixel_factor: f32,
    height: usize,
}

fn card_node(cards: &CardFrame, origin: Vec2, [x, y, width, height]: [f32; 4]) -> Node {
    let u = |value: f32| px(value * cards.factor);
    Node {
        position_type: PositionType::Absolute,
        left: u(origin.x + x),
        top: u(origin.y + y),
        width: u(width),
        height: u(height),
        ..default()
    }
}

/// Card meters fill the second line; a letter precedes each bar and its percentage follows.
fn card_meter(index: usize, count: usize, origin: Vec2, value: f32) -> meters::Spec {
    let x = origin.x + 10. + CARD_LABEL;
    let span = CARD_WIDTH as f32 - 16. - CARD_LABEL - METER_VALUE;
    meters::Spec::horizontal([x, origin.y + CARD_LINE as f32 + 5., span, 4.], value)
        .padding([0.; 4])
        .in_row(index, count, METER_VALUE + 10. + CARD_LABEL, Some(span))
}

impl Frame<'_> {
    /// A shown card's origin and geometry.
    fn card(&self, pin: usize) -> Option<(Vec2, &CardFrame)> {
        self.cards
            .as_ref()
            .filter(|_| pin < self.pins)
            .map(|cards| (cards.origins[pin], cards))
    }

    /// UI pixels per layout unit for a caption.
    fn caption_factor(&self, content: Content) -> f32 {
        match (&self.cards, content.pin()) {
            (Some(cards), Some(_)) => cards.factor,
            _ => self.factor,
        }
    }

    fn packed(&self, meter: usize) -> usize {
        self.meters[..meter]
            .iter()
            .filter(|&&enabled| enabled)
            .count()
    }

    fn row_tint(&self, row: usize) -> Tint {
        let driver = self.board.visible[row];
        if self.snapshot.fuel_warning[driver] {
            Tint::Warning
        } else if let Some(accent) = self.board.accent(driver) {
            Tint::Accent(accent)
        } else if row % 2 == 1 {
            Tint::Zebra
        } else {
            Tint::Plain
        }
    }

    /// A ranked row's stripe: the owner's car colours, or the fuel warning's
    /// over both halves.
    fn row_stripe(&self, row: usize) -> Option<[[u8; 3]; 2]> {
        match self.row_tint(row) {
            Tint::Warning => Some([WARNING; 2]),
            Tint::Accent(_) => Some(self.board.liveries[self.board.visible[row]]),
            Tint::Plain | Tint::Zebra => None,
        }
    }

    /// Pinned rows and cards carry no name colour, so the stripe keeps the
    /// owner's car colours under a fuel warning too; a selected driver without
    /// local ownership takes the warning's.
    fn pin_stripe(&self, pin: usize) -> Option<[[u8; 3]; 2]> {
        let driver = self.board.pinned[pin];
        if self.board.accent(driver).is_some() {
            Some(self.board.liveries[driver])
        } else {
            self.snapshot.fuel_warning[driver].then_some([WARNING; 2])
        }
    }

    fn pin_tint(&self, pin: usize) -> Tint {
        let driver = self.board.pinned[pin];
        if self.snapshot.fuel_warning[driver] {
            Tint::Warning
        } else {
            self.board.accent(driver).map_or(Tint::Plain, Tint::Accent)
        }
    }

    /// The first row after skipped positions: after the leader in races,
    /// before a qualifying driver ranked below the shown top.
    fn skip_row(&self) -> Option<usize> {
        (1..self.board.visible.len().min(self.board.order.len()))
            .find(|&row| self.board.visible[row] != self.board.order[row])
    }

    fn caption_bounds(&self, content: Content) -> Option<[f32; 4]> {
        let row_y = |row: usize| (self.header + ROW * row) as f32;
        match content {
            Content::PlayerMeter(pin, i) | Content::CardMeterLabel(pin, i) => {
                if pin >= self.pins || !self.meters[i] {
                    return None;
                }
                if let Some((origin, cards)) = self.card(pin) {
                    let (track, _) = card_meter(self.packed(i), self.meter_count, origin, 1.)
                        .pixels(Vec2::splat(cards.pixel_factor));
                    let y = origin.y + CARD_LINE as f32;
                    let height = (CARD_METERS - 2) as f32;
                    return Some(if let Content::PlayerMeter(..) = content {
                        [
                            track.max.x / cards.pixel_factor + 1.,
                            y,
                            METER_VALUE - 2.,
                            height,
                        ]
                    } else {
                        [
                            track.min.x / cards.pixel_factor - CARD_LABEL,
                            y,
                            CARD_LABEL - 1.,
                            height,
                        ]
                    });
                }
                if let Content::CardMeterLabel(..) = content {
                    return None;
                }
                let (track, _) = player_meter(
                    self.packed(i),
                    self.meter_count,
                    self.width as usize,
                    0.,
                    1.,
                )
                .pixels(Vec2::splat(self.pixel_factor));
                Some([
                    track.max.x / self.pixel_factor + 1.,
                    pinned_top(pin) as f32,
                    METER_VALUE - 2.,
                    PINNED_ROW as f32,
                ])
            }
            Content::Heading(column) => {
                let (mut x, mut width) = column.bounds(self.with_gap);
                match column {
                    Column::Gap if !self.with_gap => return None,
                    Column::Meter(i) if !self.meters[i] => return None,
                    Column::Meter(i) => {
                        let (track, _) =
                            row_meter(self.packed(i), self.meter_count, self.with_gap, 0., 1.)
                                .pixels(Vec2::splat(self.pixel_factor));
                        // Center the letter over its capsule.
                        let center = track.center().x / self.pixel_factor;
                        x = (center - 4.).round() as usize;
                        width = 8;
                    }
                    _ => {}
                }
                Some([
                    x as f32,
                    (self.header - HEADINGS + 1) as f32,
                    width as f32,
                    (HEADINGS - 1) as f32,
                ])
            }
            Content::Position(row)
            | Content::Driver(row)
            | Content::Last(row)
            | Content::Gap(row) => {
                if row >= self.rows || (matches!(content, Content::Gap(_)) && !self.with_gap) {
                    return None;
                }
                let column = match content {
                    Content::Position(_) => Column::Position,
                    Content::Driver(_) => Column::Driver,
                    Content::Last(_) => Column::Last,
                    _ => Column::Gap,
                };
                let (x, width) = column.bounds(self.with_gap);
                Some([x as f32, row_y(row), width as f32, ROW as f32])
            }
            Content::CardPosition(pin) | Content::CardDriver(pin) | Content::CardLast(pin) => {
                let (origin, _) = self.card(pin)?;
                let (x, width) = match content {
                    // Between the accent stripe and the car: the thumbnail
                    // starts at 31 and leaves a unit clear before the car.
                    Content::CardPosition(_) => (3., 29.),
                    Content::CardDriver(_) => (64., 34.),
                    _ => (100., 52.),
                };
                Some([origin.x + x, origin.y, width, CARD_LINE as f32])
            }
            _ => None,
        }
    }

    /// Square, flat parts. Returns the node and its fill.
    fn decoration(&self, piece: Piece) -> (Node, Option<Color>) {
        let factor = self.factor;
        let u = |value: f32| px(value * factor);
        let place = |x: f32, y: f32, width: f32, height: f32| Node {
            position_type: PositionType::Absolute,
            left: u(x),
            top: u(y),
            width: u(width),
            height: u(height),
            ..default()
        };
        let hidden = Node {
            position_type: PositionType::Absolute,
            display: Display::None,
            ..default()
        };
        let width = self.width;
        let row_y = |row: usize| (self.header + ROW * row) as f32;
        let pill = |shown: bool| Node {
            display: if shown { Display::Flex } else { Display::None },
            flex_shrink: 0.,
            align_items: AlignItems::Center,
            padding: UiRect::axes(u(5.), u(1.5)),
            ..default()
        };
        match piece {
            // The track name, with the timer and lap pills at its end.
            Piece::TitleLine => (
                Node {
                    position_type: PositionType::Absolute,
                    left: u(0.),
                    right: u(0.),
                    top: u(0.),
                    height: u(TITLE_STRIP),
                    padding: UiRect::new(u(10.), u(3.), u(0.), u(0.)),
                    align_items: AlignItems::Center,
                    column_gap: u(4.),
                    ..default()
                },
                None,
            ),
            Piece::InfoLine => (
                Node {
                    position_type: PositionType::Absolute,
                    left: u(10.),
                    right: u(10.),
                    top: u(TITLE_STRIP + 2.),
                    height: u(13.),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::SpaceBetween,
                    ..default()
                },
                None,
            ),
            Piece::TimerPill => (pill(self.countdown), None),
            Piece::LapPill => (pill(true), None),
            Piece::RecordHolderBox => (
                Node {
                    min_width: u(0.),
                    flex_basis: u(0.),
                    flex_grow: 1.,
                    margin: UiRect::left(u(4.)),
                    overflow: Overflow::clip(),
                    ..default()
                },
                None,
            ),
            Piece::RecordLabelBox => (
                Node {
                    align_items: AlignItems::Center,
                    padding: UiRect::right(u(3.)),
                    ..default()
                },
                None,
            ),
            Piece::Rule(rule) => {
                if rule == 1 && (self.pins == 0 || self.cards.is_some()) {
                    return (hidden, None);
                }
                let y = if rule == 0 {
                    SUMMARY
                } else {
                    self.header - HEADINGS
                };
                let mut node = place(0., y as f32, width, 0.);
                node.height = px(self.hairline);
                (node, None)
            }
            Piece::PinBackground(pin) => {
                if pin >= self.pins {
                    return (hidden, None);
                }
                if let Some((origin, cards)) = self.card(pin) {
                    let height = cards.height as f32;
                    let node = card_node(cards, origin, [0., 0., CARD_WIDTH as f32, height]);
                    return (node, Some(self.pin_tint(pin).card()));
                }
                let node = place(0., pinned_top(pin) as f32, width, PINNED_ROW as f32);
                (node, Some(self.pin_tint(pin).pinned()))
            }
            Piece::PinStripe(pin, band) => {
                let Some(colors) = (pin < self.pins).then(|| self.pin_stripe(pin)).flatten() else {
                    return (hidden, None);
                };
                let color = Some(rgb(band.color(colors)));
                let half = |top: f32, height: f32| match band {
                    Band::Upper => [0., top, 3., height],
                    Band::Lower => [0., top + height / 2., 3., height / 2.],
                };
                if let Some((origin, cards)) = self.card(pin) {
                    let node = card_node(cards, origin, half(0., cards.height as f32));
                    return (node, color);
                }
                let [x, y, w, h] = half(pinned_top(pin) as f32, PINNED_ROW as f32);
                (place(x, y, w, h), color)
            }
            Piece::CardBase(pin) => {
                let Some((origin, cards)) = self.card(pin) else {
                    return (hidden, None);
                };
                let node = card_node(
                    cards,
                    origin,
                    [0., 0., CARD_WIDTH as f32, cards.height as f32],
                );
                (node, None)
            }
            Piece::CardLapPill(pin) => {
                let Some((origin, cards)) = self.card(pin) else {
                    return (hidden, None);
                };
                let u = |value: f32| px(value * cards.factor);
                // Right-aligned in the card, so the pill grows leftwards with its text.
                let right =
                    self.width * self.factor - (origin.x + CARD_WIDTH as f32 - 7.) * cards.factor;
                (
                    Node {
                        position_type: PositionType::Absolute,
                        right: px(right),
                        top: u(origin.y + 5.5),
                        height: u(17.),
                        align_items: AlignItems::Center,
                        padding: UiRect::axes(u(5.), u(1.5)),
                        ..default()
                    },
                    None,
                )
            }
            Piece::RowBackground(row) => {
                if row >= self.rows {
                    return (hidden, None);
                }
                let node = place(0., row_y(row), width, ROW as f32);
                (node, Some(self.row_tint(row).row()))
            }
            Piece::RowStripe(row, band) => {
                let Some(colors) = (row < self.rows).then(|| self.row_stripe(row)).flatten() else {
                    return (hidden, None);
                };
                let node = match band {
                    Band::Upper => place(0., row_y(row), 3., ROW as f32),
                    Band::Lower => place(0., row_y(row) + ROW as f32 / 2., 3., ROW as f32 / 2.),
                };
                (node, Some(rgb(band.color(colors))))
            }
            Piece::PinFrame(pin) => {
                if pin >= self.pins || !self.board.selected(self.board.pinned[pin], self.player) {
                    return (hidden, None);
                }
                let (mut node, scale) = match self.card(pin) {
                    Some((origin, cards)) => (
                        card_node(
                            cards,
                            origin,
                            [0., 0., CARD_WIDTH as f32, cards.height as f32],
                        ),
                        cards.factor,
                    ),
                    None => (
                        place(0., pinned_top(pin) as f32, width, PINNED_ROW as f32),
                        factor,
                    ),
                };
                node.border = UiRect::all(px((SELECTED_FRAME * scale).max(self.hairline)));
                (node, None)
            }
            Piece::RowFrame(row) => {
                if row >= self.rows || !self.board.selected(self.board.visible[row], self.player) {
                    return (hidden, None);
                }
                let mut node = place(0., row_y(row), width, ROW as f32);
                node.border = UiRect::all(px((SELECTED_FRAME * factor).max(self.hairline)));
                (node, None)
            }
            Piece::PinIcon(pin) => {
                if pin >= self.pins {
                    return (hidden, None);
                }
                if let Some((origin, cards)) = self.card(pin) {
                    return (card_node(cards, origin, [31., 1., 28., 26.]), None);
                }
                (place(12., pinned_top(pin) as f32 + 0.5, 16., 14.75), None)
            }
            Piece::Icon(row) => {
                if row >= self.rows {
                    return (hidden, None);
                }
                (place(31., row_y(row) + 1., 28., 26.), None)
            }
            Piece::Tag(row) => {
                if row >= self.rows
                    || self
                        .snapshot
                        .service_label(self.board.visible[row])
                        .is_empty()
                {
                    return (hidden, None);
                }
                let mut node = place(33., row_y(row) + 17.5, 24., 9.5);
                node.border = UiRect::all(px(self.hairline));
                node.align_items = AlignItems::Center;
                node.justify_content = JustifyContent::Center;
                (node, None)
            }
            Piece::Penalty(row) => {
                if row >= self.rows || self.snapshot.penalties[self.board.visible[row]].is_empty() {
                    return (hidden, None);
                }
                // Three monospaced characters, right-aligned in the name column:
                // short names leave this space free, so the panel keeps its width.
                let mut node = place(93., row_y(row) + 9., 21., 10.);
                node.border = UiRect::all(px(self.hairline));
                node.align_items = AlignItems::Center;
                node.justify_content = JustifyContent::Center;
                (node, None)
            }
            Piece::Flag(row) => {
                if row >= self.rows || !self.snapshot.finished[self.board.visible[row]] {
                    return (hidden, None);
                }
                (place(37., row_y(row) + 17., 16., 10.), None)
            }
            Piece::Skip => {
                let Some(row) = self.skip_row().filter(|&row| row < self.rows) else {
                    return (hidden, None);
                };
                let mut node = place(10., row_y(row), width - 20., 0.);
                node.height = px(self.hairline);
                node.justify_content = JustifyContent::SpaceBetween;
                (node, None)
            }
        }
    }
}

pub fn update(
    sim: NonSend<Simulation>,
    window: Single<&Window>,
    presentation: (
        Res<UiScale>,
        Res<reverserally_core::render_shared::ViewState>,
        Option<Res<Preferences>>,
    ),
    mut boards: Query<(Entity, &mut Leaderboard, &mut Node, &meters::Widgets), Without<CaptionBox>>,
    mut captions: Captions<'_, '_>,
) {
    let (scale, view, preferences) = presentation;
    let preferences = preferences
        .as_deref()
        .copied()
        .unwrap_or_default()
        .for_session(&sim);
    let stage = sim.race.as_ref().is_some_and(|r| r.rally);
    let splits = lap_split::enabled(&sim);
    let accents = session_accents(&sim);
    let meters = session_meters(&sim);
    let meter_count = meters.iter().filter(|&&enabled| enabled).count();
    let full_pins = accents.iter().flatten().count().max(1);
    let count = (sim.current.count, full_pins, meter_count);
    // Cards keep their line without consumables; rows in the panel show only meters.
    let pins = if preferences.player_rows.cards() {
        full_pins
    } else {
        preferences.panel_pins(count)
    };
    let header = header(preferences.panel_pins(count));
    for (root, mut board, mut node, widgets) in &mut boards {
        let rows = row_count(sim.current.count, preferences.car_limit);
        let width = panel_width(preferences.gap, meter_count);
        let reserved_bottom = if sim.playback.is_some() || sim.rewinding() {
            180. * scale.0
        } else {
            0.
        };
        let (mut next, factor) =
            panel_layout(&window, scale.0, count, preferences, reserved_bottom);
        let density = scale.0.max(0.01) * window.scale_factor();
        let pixel_factor = factor * density;
        let cards = preferences
            .cards(&window, scale.0, count, reserved_bottom)
            .map(|cards| {
                let (panel, _) = preferences.panel_rect(&window, scale.0, count, reserved_bottom);
                let card_factor = cards.scale / scale.0.max(0.01);
                CardFrame {
                    origins: cards
                        .origins
                        .iter()
                        .map(|&origin| (origin - panel.min) / cards.scale)
                        .collect(),
                    factor: card_factor,
                    pixel_factor: card_factor * density,
                    height: cards.height,
                }
            });
        next.display = if preferences.style == HudStyle::Modern {
            Display::Flex
        } else {
            Display::None
        };
        if *node != next {
            *node = next;
        }
        if preferences.style != HudStyle::Modern {
            continue;
        }
        captions.forecast.draw(
            root,
            &sim,
            preferences.weather_forecast,
            forecast::Layout::Modern {
                width: width as f32,
                factor,
                hairline: 1. / density,
            },
        );
        let key = Some(EventKey::new(&sim));
        let viewed = view.follow_player.min(sim.current.count - 1);
        let (player, fixed) = if stage {
            rally::reference(&sim.bridge.ai[..sim.current.count], viewed)
        } else {
            (viewed, false)
        };
        let events_changed = board.event_key != key
            || board.standings.len() != sim.current.count
            || board.preferences != Some(preferences)
            || board.player != player
            || board.accents != accents;
        if events_changed {
            board.standings = if let Some(race) = sim.race.as_ref().filter(|r| r.rally) {
                standings(race, &sim.log.launch.metadata.roster)
            } else if sim.race.is_none() {
                driving_standings(&sim)
            } else {
                // Qualifying ranks by best lap, so its time column shows it.
                let best = sim.race.as_ref().is_some_and(|r| r.qualifying);
                (0..sim.current.count)
                    .map(|i| {
                        let racer = sim.race.as_ref().map(|r| &r.racers[i]);
                        Standing::new(i + 1, racer, best)
                    })
                    .collect()
            };
            for (i, standing) in board.standings.iter_mut().enumerate() {
                if standing.laps == 0 && !sim.race.as_ref().is_some_and(|r| r.qualifying || r.rally)
                {
                    standing.position = sim
                        .log
                        .launch
                        .metadata
                        .roster
                        .get(i)
                        .and_then(|driver| driver.grid_slot)
                        .map_or(i + 1, |slot| usize::from(slot) + 1);
                }
            }
            board.order = if stage {
                rally::order(sim.race.as_ref().unwrap(), player, fixed)
            } else {
                ordered(sim.race.as_ref(), &board.standings, preferences.positions)
            };
            if !fixed {
                for (rank, &i) in board.order.clone().iter().enumerate() {
                    board.standings[i].position = if stage
                        && !rally::reached_reference(sim.race.as_ref().unwrap(), i, player)
                    {
                        0
                    } else {
                        rank + 1
                    };
                }
            }
            lap_split::update(&sim, &mut board.standings);
            board.event_key = key;
        }
        let snapshot = Snapshot::new(&sim, board.standings.clone());
        let changed = board.previous.as_ref() != Some(&snapshot)
            || board.player != player
            || board.accents != accents
            || board.meters != meters
            || events_changed;
        if changed {
            board.accents = accents;
            board.meters = meters;
            board.pinned = if pins == 0 {
                Vec::new()
            } else {
                pinned_drivers(&accents, player)
            };
            board.visible = visible_drivers(
                &board.order,
                player,
                preferences.car_limit,
                sim.race.as_ref().is_some_and(|r| r.qualifying),
            );
            board.gaps = gaps(sim.race.as_ref(), &board.order, player, preferences.gap);
        }
        let progress = sim.race.as_ref().map_or_else(
            || snapshot.progress.clone(),
            |race| {
                if race.rally {
                    snapshot.progress.clone()
                } else {
                    race_progress(race)
                }
            },
        );
        let (progress_label, progress_value) = split_progress(&progress);
        let distance = sim
            .race
            .as_ref()
            .filter(|race| !race.rally)
            .map_or_else(String::new, remaining_distance);
        let countdown = snapshot.countdown.clone().filter(|text| !text.is_empty());
        for widget in &widgets.0 {
            let driver = match widget.source {
                meters::Source::Pinned(pin, _) => board.pinned.get(pin),
                meters::Source::Row(row, _) => board.visible.get(row),
                _ => None,
            };
            if let Some(&driver) = driver {
                captions
                    .meters
                    .compound(widget, snapshot.consumables[driver].wet_tyres);
            }
            let spec = match widget.source {
                meters::Source::Pinned(pin, i) if pin < pins && meters[i] => {
                    let packed = meters[..i].iter().filter(|&&enabled| enabled).count();
                    let value =
                        snapshot.consumables[board.pinned[pin]].percentages[i] as f32 / 100.;
                    Some(match &cards {
                        Some(cards) => (
                            card_meter(packed, meter_count, cards.origins[pin], value),
                            cards.factor,
                        ),
                        None => (
                            player_meter(
                                packed,
                                meter_count,
                                width,
                                pinned_top(pin) as f32 + 6.,
                                value,
                            ),
                            factor,
                        ),
                    })
                }
                meters::Source::Row(row, i) if row < rows && meters[i] => {
                    let packed = meters[..i].iter().filter(|&&enabled| enabled).count();
                    Some((
                        row_meter(
                            packed,
                            meter_count,
                            preferences.gap != HudGap::Off,
                            (header + ROW * row + 5) as f32,
                            snapshot.consumables[board.visible[row]].heights[i] as f32 / 17.,
                        ),
                        factor,
                    ))
                }
                _ => None,
            };
            let meter_scale = spec.as_ref().map_or(factor, |&(_, scale)| scale);
            captions.meters.draw(
                widget,
                spec.map(|(spec, _)| spec),
                Vec2::splat(meter_scale),
                density,
            );
        }
        // Practice and hotlaps count laps from the drivers' own observations.
        let card_laps: Vec<_> = if cards.is_some() {
            board
                .pinned
                .iter()
                .map(|&i| {
                    sim.race.as_ref().map_or_else(
                        || ("LAP".into(), (snapshot.standings[i].laps + 1).to_string()),
                        |race| driver_progress(race, i),
                    )
                })
                .collect()
        } else {
            Vec::new()
        };
        let frame = Frame {
            board: &board,
            snapshot: &snapshot,
            player,
            width: width as f32,
            header,
            rows,
            pins,
            meters,
            meter_count,
            with_gap: preferences.gap != HudGap::Off,
            countdown: countdown.is_some(),
            factor,
            pixel_factor,
            hairline: 1. / density,
            cards,
            card_laps,
        };
        for (decoration, mut node, color, image) in &mut captions.decorations {
            if decoration.root != root {
                continue;
            }
            let (next, next_color) = frame.decoration(decoration.piece);
            let shown = next.display != Display::None;
            if *node != next {
                *node = next;
            }
            if !shown {
                continue;
            }
            if let (Some(mut color), Some(next)) = (color, next_color)
                && color.0 != next
            {
                color.0 = next;
            }
            let next_image = match decoration.piece {
                Piece::PinIcon(pin) => Some(&board.icons[board.pinned[pin]]),
                Piece::Icon(row) => Some(&board.icons[board.visible[row]]),
                Piece::Flag(_) => Some(&board.flag),
                _ => None,
            };
            if let (Some(mut image), Some(next)) = (image, next_image)
                && image.image != *next
            {
                image.image = next.clone();
            }
        }
        for (bounds, mut node) in &mut captions.boxes {
            if bounds.root != root {
                continue;
            }
            let Some([x, y, w, h]) = frame.caption_bounds(bounds.content) else {
                if node.display != Display::None {
                    node.display = Display::None;
                }
                continue;
            };
            let factor = frame.caption_factor(bounds.content);
            let next = Node {
                position_type: PositionType::Absolute,
                left: px(x * factor),
                top: px(y * factor),
                width: px(w * factor),
                height: px(h * factor),
                align_items: AlignItems::Center,
                justify_content: bounds.content.justify(),
                overflow: Overflow::clip(),
                ..default()
            };
            if *node != next {
                *node = next;
            }
        }
        // Leave room for the pills so long track names shrink instead of clipping.
        let pill = |label: &str, value: &str, label_size: f32, value_size: f32| {
            10. + pill_label(label, value).chars().count() as f32 * ADVANCE * label_size
                + value.chars().count() as f32 * ADVANCE * value_size
        };
        let title_width = width as f32
            - 20.
            - 4.
            - pill(
                &progress_label,
                &progress_value,
                Content::ProgressLabel.size(),
                Content::Progress.size(),
            )
            - countdown.as_deref().map_or(0., |text| {
                4. + pill("", text, 0., Content::Countdown.size())
            });
        let position = |i: usize| -> (String, [u8; 3]) {
            (
                if snapshot.dnf[i] {
                    "DNF".into()
                } else if stage && snapshot.standings[i].position == 0 {
                    "-".into()
                } else {
                    snapshot.standings[i].position.to_string()
                },
                snapshot.position_colors[i]
                    .unwrap_or_else(|| board.driver_color(i, snapshot.fuel_warning[i])),
            )
        };
        let driver = |i: usize| -> (String, [u8; 3]) {
            (
                board.names[i].clone(),
                board.driver_color(i, snapshot.fuel_warning[i]),
            )
        };
        // Qualifying splits belong to timed laps; otherwise the column compares
        // best laps with pole, as the whole column does once qualifying is over.
        let qualifying = sim.race.as_ref().filter(|r| r.qualifying);
        let qualifying_over = qualifying.is_some_and(Session::complete);
        let best_gap = |i: usize| {
            qualifying.is_some_and(|race| {
                let racer = &race.racers[i];
                race.complete()
                    || racer.ended()
                    || racer.prequalified
                    || snapshot.standings[i].lap_split.is_none()
            })
        };
        let last = |i: usize| -> (String, [u8; 3]) {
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
        };
        for (caption, mut text, mut span, mut font, mut color) in &mut captions.text {
            let Some(current) = text
                .as_deref()
                .map(|text| text.0.clone())
                .or_else(|| span.as_deref().map(|span| span.0.clone()))
            else {
                continue;
            };
            let mut chars = current.chars().count();
            if caption.root != root {
                continue;
            }
            if caption.content.row().is_some_and(|row| row >= rows) {
                continue;
            }
            if caption.content.pin().is_some_and(|pin| pin >= pins)
                || (caption.content.card_only() && frame.cards.is_none())
            {
                continue;
            }
            if changed || stage {
                let (value, rgb) = match caption.content {
                    Content::Title => (board.title.clone(), ui_theme::TEXT),
                    Content::Countdown => (countdown.clone().unwrap_or_default(), WHITE),
                    Content::ProgressLabel => {
                        (pill_label(&progress_label, &progress_value), PILL_LABEL)
                    }
                    Content::Progress => (progress_value.clone(), ui_theme::ON_YELLOW),
                    Content::RecordLabel => ("TR".into(), DIM),
                    Content::Record => (
                        snapshot
                            .record
                            .as_ref()
                            .map_or_else(|| "--.--".into(), |r| time(r.centiseconds)),
                        WHITE,
                    ),
                    Content::RecordHolder => (
                        snapshot
                            .record
                            .as_ref()
                            .map_or_else(String::new, |r| r.holder.clone()),
                        SOFT,
                    ),
                    Content::Distance => (distance.clone(), DIM),
                    Content::Heading(Column::Last) if stage => ("TIME".into(), FAINT),
                    Content::Heading(Column::Last) if qualifying.is_some() => {
                        ("BEST".into(), FAINT)
                    }
                    Content::Heading(Column::Gap) if qualifying_over => ("GAP".into(), FAINT),
                    Content::Heading(Column::Gap) if splits => ("SPLIT".into(), FAINT),
                    Content::Heading(Column::Gap) if stage => ("DELTA".into(), FAINT),
                    Content::Heading(column) => (column.label().into(), FAINT),
                    Content::PlayerMeter(pin, i) => (
                        format!(
                            "{}%",
                            snapshot.consumables[board.pinned[pin]].percentages[i]
                        ),
                        WHITE,
                    ),
                    Content::Position(row) => position(board.visible[row]),
                    Content::CardPosition(pin) => position(board.pinned[pin]),
                    Content::Driver(row) => driver(board.visible[row]),
                    Content::CardDriver(pin) => driver(board.pinned[pin]),
                    Content::Last(row) => last(board.visible[row]),
                    Content::CardLast(pin) => last(board.pinned[pin]),
                    Content::CardLapLabel(pin) => {
                        let (label, value) = &frame.card_laps[pin];
                        (pill_label(label, value), PILL_LABEL)
                    }
                    Content::CardLap(pin) => (frame.card_laps[pin].1.clone(), ui_theme::ON_YELLOW),
                    Content::CardMeterLabel(_, i) => (Column::Meter(i).label().into(), FAINT),
                    Content::Service(row) => {
                        (snapshot.service_label(board.visible[row]).into(), WHITE)
                    }
                    Content::Penalty(row) => {
                        (snapshot.penalties[board.visible[row]].clone(), PENALTY)
                    }
                    Content::Gap(row) if stage => {
                        rally::label(snapshot.standings[board.visible[row]].split.as_ref())
                    }
                    Content::Gap(row) if splits && !best_gap(board.visible[row]) => {
                        lap_split::label(snapshot.standings[board.visible[row]].lap_split.as_ref())
                    }
                    Content::Gap(row) => (board.gaps[board.visible[row]].clone(), ui_theme::YELLOW),
                };
                // A new snapshot rewrites every caption. Unchanged text must not
                // mark the node for another shaping and layout pass.
                if current != value {
                    chars = value.chars().count();
                    if let Some(text) = text.as_mut() {
                        text.0 = value;
                    } else if let Some(span) = span.as_mut() {
                        span.0 = value;
                    }
                }
                let rgb = Color::srgb_u8(rgb[0], rgb[1], rgb[2]);
                if color.0 != rgb {
                    color.0 = rgb;
                }
            }
            let available = match caption.content {
                Content::Title => title_width,
                content => frame
                    .caption_bounds(content)
                    .map_or(f32::INFINITY, |[_, _, width, _]| width),
            };
            let size = caption
                .content
                .size()
                .min(available / (chars.max(1) as f32 * ADVANCE))
                * frame.caption_factor(caption.content);
            if font.font_size != FontSize::Px(size) {
                font.font_size = FontSize::Px(size);
            }
        }
        if changed {
            board.previous = Some(snapshot);
            board.player = player;
            board.preferences = Some(preferences);
        }
    }
}

impl Leaderboard {
    pub fn accent(&self, slot: usize) -> Option<[u8; 3]> {
        accent(&self.accents, slot)
    }

    fn selected(&self, slot: usize, player: usize) -> bool {
        selected(&self.accents, slot, player)
    }

    fn driver_color(&self, slot: usize, warning: bool) -> [u8; 3] {
        if warning {
            WHITE
        } else {
            self.accent(slot).map_or(WHITE, readable)
        }
    }
}

#[doc(hidden)]
pub mod qa {
    use super::*;

    pub fn check_finish_feedback(world: &mut World) {
        let sim = world.non_send::<Simulation>();
        let snapshot = Snapshot::new(
            sim,
            super::super::qa::test_standings(sim.race.as_ref().unwrap()),
        );
        for (label, text, color) in world.query::<(&Label, &Text, &TextColor)>().iter(world) {
            match label.field {
                Field::Last(i) => assert_eq!(
                    color.0,
                    Color::srgb_u8(
                        snapshot.time_color(i)[0],
                        snapshot.time_color(i)[1],
                        snapshot.time_color(i)[2],
                    )
                ),
                Field::Service(i) => {
                    let (label, [r, g, b]) = snapshot.status_label(i);
                    assert_eq!(text.0, label);
                    assert_eq!(color.0, Color::srgb_u8(r, g, b));
                }
                _ => {}
            }
        }
        let bar = world.query::<&Bar>().single(world).unwrap();
        // A penalty tag takes the flag's corner.
        for (driver, slot) in bar.slots.iter().enumerate() {
            if snapshot.flags()[driver] {
                let x = (slot.left + 2. * slot.x_scale).round() as usize;
                let y = slot.y(47.).round() as usize;
                assert_eq!(&bar.canvas.pixels[(y * WIDTH + x) * 4..][..3], WHITE);
            }
        }
        if !world.resource::<Preferences>().is_modern() {
            return;
        }
        let board = world.query::<&Leaderboard>().single(world).unwrap();
        let visible = board.visible.clone();
        // Modern times the last lap even in qualifying, so use its own snapshot.
        let snapshot = board.previous.clone().unwrap();
        for (caption, text, color) in world.query::<(&Caption, &Text, &TextColor)>().iter(world) {
            match caption.content {
                Content::Last(row) => {
                    let [r, g, b] = snapshot.time_color(visible[row]);
                    assert_eq!(color.0, Color::srgb_u8(r, g, b));
                }
                Content::Service(row) => {
                    assert_eq!(text.0, snapshot.service_label(visible[row]));
                }
                Content::Penalty(row) if row < visible.len() => {
                    assert_eq!(text.0, snapshot.penalties[visible[row]]);
                    assert_eq!(color.0, rgb(PENALTY));
                }
                _ => {}
            }
        }
        let board = world.query::<&Leaderboard>().single(world).unwrap();
        let visible = board.visible.clone();
        let flag = board.flag.clone();
        for (decoration, node, image) in world
            .query::<(&Decoration, &Node, Option<&ImageNode>)>()
            .iter(world)
        {
            match decoration.piece {
                Piece::Flag(row) if row < visible.len() => {
                    assert_eq!(
                        node.display == Display::Flex,
                        snapshot.finished[visible[row]]
                    );
                    if snapshot.finished[visible[row]] {
                        assert_eq!(image.unwrap().image, flag);
                    }
                }
                // The flag replaces PIT/LIM, so a finished car never shows a tag.
                Piece::Tag(row) if row < visible.len() => assert_eq!(
                    node.display == Display::Flex,
                    !snapshot.service_label(visible[row]).is_empty()
                ),
                // Modern's penalty pill has its own place beside the flag and tags.
                Piece::Penalty(row) if row < visible.len() => assert_eq!(
                    node.display == Display::Flex,
                    !snapshot.penalties[visible[row]].is_empty()
                ),
                _ => {}
            }
        }
    }

    /// Three drivers: winner, still racing on the lead lap, and a lapped finisher.
    /// Use Session::observe so the partial finish order comes from real scoring.
    pub fn final_lap_stages(mode: usize) -> [Session; 3] {
        use reverserally_core::bridge::{Frame, MAX_PLAYERS, State};
        let frame = Frame {
            weather: default(),
            wheel_water: default(),
            ai_skills: default(),
            controllers: default(),
            controller_ghosts: default(),
            lapping: default(),
            braking: default(),
            cars: [State { values: [0.; 25] }; MAX_PLAYERS],
            consumables: [Consumables::default(); MAX_PLAYERS],
            servicing: [false; MAX_PLAYERS],
            released_at: [Some(0); MAX_PLAYERS],
            wave_countdown: None,
            source_tick: 0,
            count: 3,
        };
        let track = reverserally_core::race::test_view(&serde_json::json!({"world_size":1024,
            "lap_length_meters":334, "checkpoints":[[0,10,10,10],[0,2,10,2]]}));
        let ids = vec!["winner".into(), "racing".into(), "lapped".into()];
        let mut race = match mode {
            0 => Session::new(&track, 3, &frame, ids),
            1 => Session::new_kilometers(&track, 1, &frame, ids),
            _ => Session::new_timed(&track, 1, &frame, ids),
        }
        .unwrap();
        let cross = |race: &mut Session, driver: usize, tick, before: [f64; 2], after: [f64; 2]| {
            let mut a = frame;
            let mut b = frame;
            a.cars[driver].values[0] = before[0];
            a.cars[driver].values[2] = before[1];
            b.cars[driver].values[0] = after[0];
            b.cars[driver].values[2] = after[1];
            race.observe(tick, &a, &b);
            race.validate(&race.ids).unwrap();
        };
        let lap = |race: &mut Session, driver, tick| {
            cross(race, driver, tick - 1, [5., 9.], [5., 11.]);
            cross(race, driver, tick, [5., 1.], [5., 3.]);
        };
        lap(&mut race, 0, 100);
        lap(&mut race, 1, 110);
        lap(&mut race, 2, 150);
        lap(&mut race, 0, 6200);
        lap(&mut race, 1, 6210);
        cross(&mut race, 2, 6240, [5., 9.], [5., 11.]);
        cross(&mut race, 1, 6250, [5., 9.], [5., 11.]);
        lap(&mut race, 0, 6300);
        let before = race.clone();
        cross(&mut race, 2, 6310, [5., 1.], [5., 3.]);
        let lapped = race.clone();
        cross(&mut race, 1, 6400, [5., 1.], [5., 3.]);
        [before, lapped, race]
    }
}

#[cfg(test)]
pub mod tests {
    use super::super::tests::standings;
    pub use super::qa::*;
    use super::*;

    #[test]
    fn lapped_finishers_do_not_jump_ahead_of_drivers_still_on_the_lead_lap() {
        for mode in 0..3 {
            let stages = final_lap_stages(mode);
            assert_eq!(stages[1].finish_order, [0, 2]);
            assert!(!stages[1].racers[1].ended());
            assert!(stages[1].racers[2].ended());
            assert_eq!(stages[1].racers[2].lap_ticks.len(), 2);
            assert_eq!(stages[2].finish_order, [0, 1, 2]);
            assert!(stages[2].complete());
            for positions in [HudPositions::Lap, HudPositions::Checkpoint] {
                // Check before, during and after the lapped driver's flag, then rewind.
                for race in [&stages[0], &stages[1], &stages[2], &stages[1], &stages[0]] {
                    assert_eq!(ordered(Some(race), &standings(race), positions), [0, 1, 2]);
                }
                let mut restored: Session =
                    serde_json::from_value(serde_json::to_value(&stages[1]).unwrap()).unwrap();
                assert_eq!(
                    ordered(Some(&restored), &standings(&restored), positions),
                    [0, 1, 2]
                );
                restored.racers[1].dnf = true;
                assert_eq!(
                    ordered(Some(&restored), &standings(&restored), positions),
                    [0, 2, 1]
                );
                restored.reset();
                assert_eq!(
                    ordered(Some(&restored), &standings(&restored), positions),
                    [0, 1, 2]
                );
            }
        }
    }

    #[test]
    fn checkpoint_order_and_shared_crossing_gaps_restore_on_rewind_and_reset() {
        let mut race = super::super::tests::race(4);
        let checkpoint = |race: &mut Session, driver: usize, tick: u64| {
            race.racers[driver].observe(tick, [5., 9.], [5., 11.])
        };
        assert_eq!(gap(&race, 0, 1), None);
        checkpoint(&mut race, 1, 100);
        assert_eq!(
            ordered(Some(&race), &standings(&race), HudPositions::Checkpoint),
            [1, 0, 2]
        );
        assert_eq!(
            ordered(Some(&race), &standings(&race), HudPositions::Lap),
            [0, 1, 2]
        );
        checkpoint(&mut race, 0, 150);
        assert_eq!(gap(&race, 0, 1), Some(0.5));
        assert_eq!(gap(&race, 1, 0), Some(-0.5));
        let earlier = race.clone();
        race.racers[0].observe(200, [5., 1.], [5., 3.]);
        // Driver 1 has not reached the finish: compare their shared checkpoint.
        assert_eq!(gap(&race, 0, 1), Some(0.5));
        race.racers[1].observe(230, [5., 1.], [5., 3.]);
        assert_eq!(
            ordered(Some(&race), &standings(&race), HudPositions::Checkpoint),
            [0, 1, 2]
        );
        assert_eq!(gap(&race, 0, 1), Some(-0.3));
        checkpoint(&mut race, 0, 280);
        assert_eq!(gap(&race, 0, 1), Some(-0.3));
        checkpoint(&mut race, 1, 300);
        assert_eq!(gap(&race, 0, 1), Some(-0.2));
        let recorded: Session =
            serde_json::from_value(serde_json::to_value(&race).unwrap()).unwrap();
        assert_eq!(gap(&recorded, 0, 1), gap(&race, 0, 1));
        assert_eq!(gap(&earlier, 0, 1), Some(0.5));
        race.reset();
        assert_eq!(gap(&race, 0, 1), None);
        assert_eq!(
            ordered(Some(&race), &standings(&race), HudPositions::Checkpoint),
            [0, 1, 2]
        );
    }

    #[test]
    fn finished_gaps_include_time_penalties() {
        let mut race = super::super::tests::race(2);
        race.penalise_missed_checkpoints();
        for (driver, tick) in [(0, 100), (1, 110)] {
            super::super::tests::lap(&mut race, driver, tick, 0.5);
        }
        // Driver 0 skips the checkpoint and finishes with a penalty.
        race.racers[0].observe(150, [5., 1.], [5., 3.]);
        assert_eq!(race.racers[0].penalty_ticks(), 500);
        assert!(race.racers[0].complete());
        // Until both finish, the gap compares their shared crossing only.
        assert_eq!(gap(&race, 1, 0), Some(0.1));
        super::super::tests::lap(&mut race, 1, 400, 0.5);
        assert_eq!(gap(&race, 1, 0), Some(-2.5));
        assert_eq!(gap(&race, 0, 1), Some(2.5));
    }

    #[test]
    fn leaderboard_ranks_all_drivers_after_each_lap_and_keeps_grid_order_before_it() {
        let mut race = super::super::tests::race(3);
        let mut s = standings(&race);
        s[0].position = 3;
        s[2].position = 1;
        assert_eq!(ordered(Some(&race), &s, HudPositions::Lap), [2, 1, 0]);
        super::super::tests::lap(&mut race, 1, 100, 0.8);
        super::super::tests::lap(&mut race, 0, 100, 0.2);
        assert_eq!(
            ordered(Some(&race), &standings(&race), HudPositions::Lap),
            [0, 1, 2]
        );
        super::super::tests::lap(&mut race, 1, 180, 0.5);
        assert_eq!(
            ordered(Some(&race), &standings(&race), HudPositions::Lap),
            [1, 0, 2]
        );
    }
}
