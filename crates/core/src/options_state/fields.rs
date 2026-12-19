//! Options editor field tables: every page, its rows and their settings
//! pointers. The menu draws them; the shared model saves and validates them.
use super::{AssetChoice, Editor, Field, KeybindFocus, Kind};
#[cfg(feature = "android-spike")]
use anyhow::Context;
use anyhow::Result;
use reverserally_engine::{paths, settings};
use serde_json::json;
use std::time::Instant;

macro_rules! field {
    ($name:literal, $pointer:expr, $kind:expr, $help:literal) => {
        Field {
            name: $name,
            pointer: $pointer,
            kind: $kind,
            help: $help,
        }
    };
}
pub const FORCE_OBJECT_STYLE: Field = field!(
    "Force object style",
    "/game/force_object_style",
    Kind::Choice(&["off", "gr1", "gr2"]),
    "Default follows the track. GR1 or GR2 swaps object models and collision sizes in .track files; .trk files stay GR1. Applies next session."
);
pub const AI_SKILL_MODE: Field = field!(
    "AI skill mode",
    "/game/ai_skill_mode",
    Kind::Choice(&["fixed", "dynamic"]),
    "Fixed uses each driver's profile skill, 0-200. Dynamic derives skills from a shared baseline, Range and each driver's pace rating. Above 100, AI get physics help and cannot set track records."
);
pub const AI_BASELINE_MODE: Field = field!(
    "Dynamic baseline mode",
    "/game/ai_dynamic_baseline_mode",
    Kind::Choice(&["auto", "manual"]),
    "Auto sets the baseline before each round from your saved lap times on that track and car. Manual uses the number you set."
);
pub const AI_BASELINE: Field = field!(
    "Dynamic baseline",
    "/game/ai_dynamic_baseline",
    Kind::Integer(0, 200, 1),
    "Middle skill for Dynamic AI, 0-200. Range spreads drivers around it. Above 100, AI get physics help and cannot set track records."
);
pub const AI_RANGE: Field = field!(
    "Dynamic range",
    "/game/ai_dynamic_range",
    Kind::Choice(&["none", "low", "medium", "high"]),
    "How far Dynamic AI skills spread around the baseline: Low 5, Medium 10, High 20 points either way. Higher pace ratings start higher."
);
pub const AI_CHALLENGE: Field = field!(
    "AI challenge",
    "/game/ai_challenge",
    Kind::Choice(&["relaxed", "balanced", "challenging"]),
    "Makes the Auto baseline aim for a more relaxed or a more challenging race."
);
pub const AI_RACE_ADJUSTMENT: Field = field!(
    "In-race adjustment",
    "/game/ai_race_adjustment",
    Kind::Choice(&["none", "low", "medium", "high"]),
    "Moves all AI skills together during the race to match your sector times, corrected for tyres, rain and traffic. Your position and gaps don't count. Higher settings adjust further and faster."
);
pub const AI_CATCH_UP: Field = field!(
    "Catch-up",
    "/game/ai_catch_up",
    Kind::Choice(&["none", "low", "medium", "high"]),
    "Slows AI ahead of you and speeds up AI behind, from the gaps at each checkpoint. Higher settings are stronger. Small gaps are ignored and the effect fades near the end. Races only."
);
pub const AI_CONSISTENCY: Field = field!(
    "AI consistency override",
    "/game/ai_consistency_override",
    Kind::OptionalInteger(0, 10, 10),
    "Sets every GR2 AI's mistake rating for this session: 0 makes the most mistakes, 10 none. Use profiles keeps each driver's own rating. GR1 AI are unaffected."
);
pub const AI_AGGRESSION: Field = field!(
    "AI aggression override",
    "/game/ai_aggression_override",
    Kind::OptionalInteger(1, 10, 5),
    "Sets how hard every GR2 AI races for this session: 1 waits for clear passes, 10 dives for gaps and accepts contact, 5 is balanced. Use profiles keeps each driver's own rating. GR1 AI are unaffected."
);
pub const AI_SKILL_RANDOMNESS: Field = field!(
    "Skill randomness",
    "/game/ai_skill_randomisation",
    Kind::NumericChoice(&[0, 5, 10, 20]),
    "Varies each AI's skill at the start and every 30-60 seconds. Low, Medium and High allow up to 1, 2 or 3 pace levels, or 5, 10 or 20 skill points with Fixed skills or no Range."
);
pub const GR2_AI_PLANNING: Field = field!(
    "GR2 AI planning",
    "/game/gr2_ai_planning",
    Kind::Choice(&["full", "economy"]),
    "Full gives GR2 AI more planning time. Economy plans less when several cars drive, which can change how they drive and pass. Applies next session."
);
pub const REWIND: Field = field!(
    "Rewind",
    "/game/rewind",
    Kind::Boolean,
    "Rewind up to 30 seconds. Applies next session."
);
pub const MISSED_CHECKPOINTS: Field = field!(
    "Missed checkpoints",
    "/game/missed_checkpoints",
    Kind::Choice(&["off", "warn", "time_penalty"]),
    "Off and Warn make the car drive back through a missed checkpoint before later ones count; Warn also flashes it with a sound. Time penalty lets the lap go on: 5 s per miss, 15 s after the third, and the lap sets no best time or record. Applies next session."
);
pub const BLUE_FLAGS: Field = field!(
    "Blue flags",
    "/game/blue_flags",
    Kind::Boolean,
    "Cars half a lap or more apart drive through each other, so leaders lap slower cars without contact and a lapped car can neither block nor wreck them. A blue dot marks a car about to be lapped. Always on in multiplayer. Applies next session."
);
pub const START_FINISH_LINE: Field = field!(
    "Draw finish line",
    "/game/start_finish_line",
    Kind::Boolean,
    "Draw the finish line. It turns chequered on the leader's final lap."
);
pub const STARTING_GRID: Field = field!(
    "Draw starting grid",
    "/game/draw_starting_grid",
    Kind::Boolean,
    "Paint white markers at each starting position."
);
pub const SLIPSTREAM: Field = field!(
    "Slipstream",
    "/game/slipstream",
    Kind::Choice(&["off", "low", "moderate", "high"]),
    "Following closely at speed reduces drag. Higher settings are stronger and reach farther. Off in Hotlap and qualifying."
);
/// Every field race setup can edit. Actions refer to these by position.
pub const RACE: &[Field] = &[
    SLIPSTREAM,
    REWIND,
    MISSED_CHECKPOINTS,
    BLUE_FLAGS,
    field!(
        "Weather mode",
        "/game/weather/mode",
        Kind::Choice(&["fixed", "scenario", "random"]),
        "Fixed keeps the chosen sky and rain, though the track can still get wetter or dry out. Scenario starts with your weather, then follows the forecast. Random picks the start and changes with Rain chance and Weather variability."
    ),
    field!(
        "Weather",
        "/game/weather/preset",
        Kind::Choice(&[
            "default",
            "clear",
            "partly_cloudy",
            "overcast",
            "foggy",
            "light_rain",
            "moderate_rain",
            "heavy_rain",
            "random",
        ]),
        "Starting weather. Light, Moderate and Heavy rain start with 20%, 50% and 80% surface water. Default uses the track's sky, or Clear. Random picks one each session; Restart keeps it."
    ),
    field!(
        "Forecast",
        "/game/weather/scenario",
        Kind::Choice(&[
            "clearing",
            "passing_rain",
            "rain",
            "showers",
            "cloudy",
            "random"
        ]),
        "Clearing: skies clear. Passing rain: one shower, then dry. Rain: stays wet. Showers: rain with dry breaks. Cloudy: clouds, occasional light rain. Random: uses Rain chance and Weather variability."
    ),
    field!(
        "Use track weather",
        "/game/use_track_weather",
        Kind::Boolean,
        "In Random weather, use the track's own rain chance when it has one instead of Rain chance."
    ),
    field!(
        "Weather cycle",
        "/game/weather/cycle_minutes",
        Kind::NumericChoice(&[0, 1, 2, 3, 5, 10]),
        "How often the weather can change. Auto splits the race into ten cycles of at least 30 seconds. Ignored in Fixed weather."
    ),
    field!(
        "Weather variability",
        "/game/weather/variability",
        Kind::Choice(&["low", "medium", "high"]),
        "How far Random weather can move each cycle along Clear, Partly cloudy, Overcast and Light, Moderate and Heavy rain. Low moves one step, Medium two, High anywhere. Lower settings give longer dry and wet spells."
    ),
    field!(
        "Rain chance (%)",
        "/game/weather/rain_chance",
        Kind::Integer(0, 100, 10),
        "Chance of any rain during the race with Random weather or forecast. It doesn't set how long it rains."
    ),
    field!(
        "Use track time",
        "/game/use_track_time",
        Kind::Boolean,
        "Use the track's starting time when it has one, otherwise Noon. A chosen Starting time overrides it."
    ),
    field!(
        "Starting time",
        "/game/lighting/start_time",
        Kind::Integer(0, 1439, 1),
        "Default uses the track's time, or Noon. Morning is 08:00, Afternoon 16:00, Evening 18:00 and Night 00:00. Random picks any time, Random day 08:00-18:00; Restart keeps it."
    ),
    field!(
        "Day/night cycle",
        "/game/lighting/cycle_minutes",
        Kind::Integer(0, 60, 1),
        "Length of a full day in minutes, 1-60. Off keeps the starting time. Applies next session."
    ),
    field!(
        "Tyre wear",
        "/consumables/tyre_wear",
        Kind::Integer(0, 100, 1),
        "How fast tyres wear, 0-100%. Rain grip and tyre choice still matter at 0. Off in Hotlap."
    ),
    field!(
        "Fuel use",
        "/consumables/fuel_use",
        Kind::Integer(0, 100, 1),
        "How fast fuel burns, 0-100%. Off in Hotlap."
    ),
    field!(
        "Fuel mass",
        "/consumables/fuel_mass",
        Kind::Integer(0, 200, 1),
        "Weight of a full tank in kg, 0-200. Cars get lighter as fuel burns. Off in Hotlap."
    ),
    field!(
        "Damage",
        "/consumables/damage",
        Kind::Integer(0, 100, 1),
        "Impact damage rate, 0-100%. Car and Scenery damage can override it. Off in Hotlap."
    ),
    field!(
        "Car collision damage",
        "/consumables/car_collision_damage",
        Kind::Integer(-1, 100, 1),
        "Damage from hitting other cars. Use damage follows Damage; 1-100% sets its own rate. Off in Hotlap."
    ),
    field!(
        "Scenery collision damage",
        "/consumables/scenery_collision_damage",
        Kind::Integer(-1, 100, 1),
        "Damage from hitting scenery. Use damage follows Damage; 1-100% sets its own rate. Off in Hotlap."
    ),
    field!(
        "Terminal damage",
        "/consumables/terminal_damage",
        Kind::Boolean,
        "A car that reaches 100% damage or runs out of fuel stops where it is and retires: DNF, no points. Off in Hotlap and practice."
    ),
    field!(
        "Season starting order",
        "/game/starting_order",
        Kind::Choice(&["points", "points_reversed", "random"]),
        "Grid order when qualifying times are tied or missing. Points puts the championship leaders first, Points reversed last. Each season round keeps its order."
    ),
    field!(
        "Driver form",
        "/game/driver_form",
        Kind::Choice(&["off", "results", "random"]),
        "Season AI pace by form. Results: AI gain pace after strong finishes and lose it after weak ones; a win is worth about 1% of lap time, a last place costs as much, and form halves every round, so a winner does not run away. Random: every qualifying and race draws each AI a new form of up to 2% either way. Either way the field as a whole stays as fast. The briefing marks form with + and -."
    ),
    field!(
        "Car recovery",
        "/game/recovery",
        Kind::Boolean,
        "Humans recover stranded cars with their recovery control; AI recover automatically. Applies next session."
    ),
    field!(
        "Extended starting grid",
        "/game/extended_starting_grid",
        Kind::Boolean,
        "Up to 24 cars, wave starts and simultaneous pit service. Applies next session."
    ),
    field!(
        "Rolling start",
        "/game/rolling_start",
        Kind::Boolean,
        "Cars start single file on the racing line, held to 18 m/s until one crosses the line. Uses a standing start if the queue doesn't fit. Off in Hotlap."
    ),
    field!(
        "Extended grid wave time",
        "/game/extended_grid_wave_time",
        Kind::AutoDecimal(0., 3., 0.1, 2.1),
        "Auto times each race's waves as it loads: AI drive the start in advance, and every later wave goes as soon as the slowest wave has cleared the grid. Otherwise the seconds between waves; 0 starts them together. Applies next session."
    ),
    field!(
        "Qualifying start",
        "/game/qualifying/start",
        Kind::Choice(&["flying", "staggered", "solo"]),
        "Flying: all cars together, 100 m before the line. Staggered: slots 1 and 2 alternate in grid order. Solo: AI set their times before humans drive. Cars never collide."
    ),
    field!(
        "Collision penalty",
        "/game/qualifying/contact_penalty",
        Kind::Choice(&["off", "human_only", "on"]),
        "A damaging scenery hit in qualifying or Hotlap caps speed at 54 km/h, longer for harder hits, up to 2.5 seconds at the limit. Human only applies it to human drivers."
    ),
    field!(
        "Individual start gap",
        "/game/rally/start_interval",
        Kind::Decimal(1., 20., 1.),
        "Seconds between individual starts in rally stages and staggered qualifying. Applies next session."
    ),
    AI_SKILL_MODE,
    AI_BASELINE_MODE,
    AI_BASELINE,
    AI_CHALLENGE,
    AI_RACE_ADJUSTMENT,
    AI_RANGE,
    AI_CATCH_UP,
    AI_CONSISTENCY,
    AI_AGGRESSION,
    AI_SKILL_RANDOMNESS,
    FORCE_OBJECT_STYLE,
    START_FINISH_LINE,
    STARTING_GRID,
];
pub const GRAPHICS: &[Field] = &[
    field!(
        "Window mode",
        "/window/mode",
        Kind::Choice(&["windowed", "windowed_fullscreen", "fullscreen"]),
        "Windowed, Borderless or exclusive Fullscreen at the display's own resolution. Applies immediately."
    ),
    field!(
        "Window resolution",
        "/window/resolution",
        Kind::Resolution,
        "Window size in logical pixels, used when Windowed and not maximised."
    ),
    field!(
        "Start maximised",
        "/window/maximized",
        Kind::Boolean,
        "Open the game maximised. Restart required."
    ),
    field!(
        "Pause on focus loss",
        "/window/pause_on_focus_loss",
        Kind::Boolean,
        "Pause the race, countdown, replay and sound when another window takes focus. Off keeps them running; input still stops. Online races always hand your car to the AI."
    ),
    field!(
        "Frame rate limit",
        "/graphics/render_fps",
        Kind::Integer(0, 360, 1),
        "Cap rendered frames per second, or Unlimited. VSync can still cap at the refresh rate."
    ),
    field!(
        "VSync",
        "/graphics/vsync",
        Kind::Boolean,
        "Sync to the screen's refresh rate to reduce tearing."
    ),
    #[cfg(target_os = "windows")]
    field!(
        "Graphics API",
        "/graphics/windows_backend",
        Kind::Choice(&["auto", "dx12", "vulkan"]),
        "Auto uses Vulkan, the faster API on NVIDIA and AMD. An API that finds no GPU switches to the other. Restart the game to apply."
    ),
    field!(
        "3D resolution",
        "/graphics/scene_resolution",
        Kind::NumericChoice(&[0, 480, 540, 720, 900, 1080, 1440]),
        "Draw the track and cars with at most this many lines along the screen's shorter edge, then stretch them to fill it. Lower is faster and softer. The HUD, menus and text stay sharp. Native draws every pixel. Applies immediately."
    ),
    field!(
        "Antialiasing",
        "/graphics/antialiasing",
        Kind::Choice(&["off", "fxaa", "msaa2", "msaa4", "msaa8"]),
        "Smooth jagged edges with FXAA or MSAA. Applies next session."
    ),
    field!(
        "Scenery shadows",
        "/graphics/shadow_mode",
        Kind::Choice(&["off", "simple", "full"]),
        "Shadows of trees, buildings and terrain: off, simple soft shade on the ground, or full real-time shadows."
    ),
    field!(
        "Car shadows",
        "/graphics/car_shadow_mode",
        Kind::Choice(&["off", "simple", "full"]),
        "Shadows of cars: off, simple sharp shapes from each car file drawn on the ground, or full real-time shadows."
    ),
    field!(
        "Shadow resolution",
        "/graphics/shadow_map_size",
        Kind::NumericChoice(&[512, 1024, 2048, 4096]),
        "Sharper Full shadows at a higher rendering cost."
    ),
    field!(
        "Anisotropic filtering",
        "/graphics/anisotropy",
        Kind::NumericChoice(&[1, 2, 4, 8, 16]),
        "Sharpen textures seen at an angle. Applies next session."
    ),
    field!(
        "Skybox",
        "/graphics/skybox",
        Kind::Choice(&["classic", "enhanced"]),
        "Classic fills the background with one colour. Enhanced adds sunlit skies, drifting clouds and stars. Most visible with Outside world off."
    ),
    GR2_AI_PLANNING,
];
pub const VISUAL: &[Field] = &[
    field!(
        "Palette",
        "/graphics/palette",
        Kind::Palette,
        "Colours for tracks and cars."
    ),
    field!(
        "GR1 terrain",
        "/graphics/terrain_filter",
        Kind::Choice(&["classic", "textured", "smooth", "nearest"]),
        "GR1 terrain look. Classic: GR1 dithering. Textured: light filtering. Smooth: soft. Nearest: sharp pixels. GR2 uses Smooth. Applies next session."
    ),
    field!(
        "GR1 reconstruction",
        "/graphics/terrain_reconstruction",
        Kind::Boolean,
        "Sharper GR1 surface edges. A track's first load runs a one-time GPU upscale. GR2 terrain is already sharp. Applies next session."
    ),
    field!(
        "Foliage",
        "/graphics/foliage",
        Kind::Choice(&["classic", "simple"]),
        "Classic speckles trees, bushes and wooden scenery in two shades like GeneRally. Simple uses flat colours."
    ),
    field!(
        "Outside world",
        "/graphics/outside_world",
        Kind::Boolean,
        "Fill the area beyond the track edge with matching land, trees and water. Applies to previews and the next session."
    ),
    field!(
        "Boundary wall",
        "/graphics/boundary_wall",
        Kind::Boolean,
        "Draw the wall around the track edge. Off hides it; cars still stop at the edge."
    ),
    START_FINISH_LINE,
    STARTING_GRID,
    field!(
        "Headlights",
        "/graphics/headlights",
        Kind::Boolean,
        "Light the road at dusk and night."
    ),
    field!(
        "Brake lights",
        "/graphics/brake_lights",
        Kind::Boolean,
        "Light the road behind braking cars."
    ),
    field!(
        "Car shading",
        "/graphics/car_shading",
        Kind::Choice(&["classic", "simple", "smooth"]),
        "Classic: GeneRally's banded shading. Simple: flat-lit faces. Smooth: the model's own shading."
    ),
    field!(
        "Real spheres",
        "/graphics/real_spheres",
        Kind::Boolean,
        "Draw tyres and the driver's head as spheres. Off draws flat circles like GeneRally."
    ),
    field!(
        "HD car models",
        "/graphics/hd_cars",
        Kind::Boolean,
        "Use detailed models where available, unless the car picker overrides it. Handling is unchanged. Applies to previews and the next race or replay."
    ),
    field!(
        "Default wheel style",
        "/graphics/default_wheel_style",
        Kind::Choice(&["off", "sphere", "cylinder"]),
        "Off keeps each model's wheels. Sphere or Cylinder replaces them, unless the car picker overrides it. Applies to previews and the next race or replay."
    ),
    field!(
        "Default SD head",
        "/graphics/default_sd_head",
        Kind::Boolean,
        "Use the original head sphere, also on HD models, unless the car picker overrides it. Applies to previews and the next race or replay."
    ),
    field!(
        "HD car textures",
        "/graphics/hd_car_textures",
        Kind::Boolean,
        "Draw HD model textures, unless the car picker overrides it. Off gives each face one flat colour. Applies to previews and the next race or replay."
    ),
    field!(
        "Particle style",
        "/effects/smoke_dust_style",
        Kind::Choice(&["modern", "classic"]),
        "Modern: soft clouds and trails. Classic: small particles."
    ),
    field!(
        "Particle size (%)",
        "/effects/particle_size",
        Kind::Integer(0, 200, 10),
        "Size of Classic smoke, dust and water particles. 0 hides them."
    ),
    field!(
        "Dust amount",
        "/effects/dust/amount",
        Kind::Decimal(0., settings::MAX_EFFECT_AMOUNT as f64, 0.1),
        "Amount of dust and grit. 0 is off."
    ),
    field!(
        "Smoke amount",
        "/effects/smoke/amount",
        Kind::Decimal(0., settings::MAX_EFFECT_AMOUNT as f64, 0.1),
        "Amount of tyre smoke. 0 is off."
    ),
    field!(
        "Water spray amount",
        "/effects/water/amount",
        Kind::Decimal(0., settings::MAX_EFFECT_AMOUNT as f64, 0.1),
        "Amount of water spray. 0 is off."
    ),
];
pub const DISPLAY: &[Field] = &[
    field!(
        "Show replay controls",
        "/effects/show_replay_controls",
        Kind::Boolean,
        "Show replay and rewind controls. The replay-controls key toggles them while driving."
    ),
    field!(
        "Show FPS",
        "/graphics/show_fps",
        Kind::Choice(&["off", "number", "graph"]),
        "Show the frame rate as a number or graph, top right."
    ),
    field!(
        "HUD",
        "/effects/hud",
        Kind::Boolean,
        "Show driving information and race positions."
    ),
    field!(
        "HUD style",
        "/effects/hud_style",
        Kind::Choice(&["automatic", "classic", "modern"]),
        "Automatic uses Classic on GR1 tracks and Modern on GR2 tracks."
    ),
    field!(
        "Weather forecast",
        "/effects/weather_forecast",
        Kind::Boolean,
        "Show the current weather and the next two cycles. Hidden in Fixed weather."
    ),
    field!(
        "Car name labels",
        "/effects/car_name_labels",
        Kind::Boolean,
        "Show position and three-letter driver names above cars."
    ),
    field!(
        "Show pit meter",
        "/effects/pit_meter",
        Kind::Boolean,
        "Show fuel, tyre and damage meters beside your car in the pits. The DRY/WET choice always shows."
    ),
    field!(
        "Car HUD scale",
        "/effects/car_hud_scale",
        Kind::NumericChoice(&[
            80, 90, 100, 110, 120, 130, 140, 150, 160, 170, 180, 190, 200
        ]),
        "Size of labels and status boxes above cars."
    ),
    field!(
        "Car HUD slow motion",
        "/effects/car_hud_slow_motion",
        Kind::Boolean,
        "Slow driving to 0.25x while a car HUD key is held."
    ),
    field!(
        "AI skill estimate",
        "/effects/skill_estimate",
        Kind::Choice(&["off", "pre_post", "always"]),
        "Show the Auto baseline's estimate of your skill before and after races. Always also shows it while driving, with F lit while the AI are still finding your pace."
    ),
    field!(
        "AI skills",
        "/effects/show_ai_skills",
        Kind::Boolean,
        "Show each AI's skill for the race beside its car on the briefing and results screens, as 84 + 2 when season driver form adds two points. Randomness, the in-race adjustment and catch-up still move it while driving."
    ),
    field!(
        "Debug controls",
        "/game/debug_controls",
        Kind::Boolean,
        "Debug pause, debug HUD and car editing. Applies immediately."
    ),
    field!(
        "HUD corner",
        "/effects/hud_corner",
        Kind::Choice(&["top_left", "top_right", "bottom_left", "bottom_right"]),
        "Screen corner for the modern leaderboard."
    ),
    field!(
        "HUD player rows",
        "/effects/hud_player_rows",
        Kind::Choice(&[
            "leaderboard",
            "bottom",
            "bottom_left",
            "bottom_right",
            "off"
        ]),
        "Show local drivers in the leaderboard, or as cards along the bottom or in a bottom corner. Replays show no cards."
    ),
    field!(
        "HUD positions",
        "/effects/hud_positions",
        Kind::Choice(&["lap", "checkpoint"]),
        "Update leaderboard positions every lap or every checkpoint."
    ),
    field!(
        "HUD timing gap",
        "/effects/hud_gap",
        Kind::Choice(&["off", "player", "leader", "interval"]),
        "Show gaps to you, the leader or the car ahead."
    ),
    field!(
        "HUD car limit",
        "/effects/hud_car_limit",
        Kind::NumericChoice(&[
            0, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24
        ]),
        "Most cars shown on the leaderboard. The leader always shows."
    ),
    field!(
        "HUD scale",
        "/effects/hud_scale",
        Kind::NumericChoice(&[
            80, 90, 100, 110, 120, 130, 140, 150, 160, 170, 180, 190, 200
        ]),
        "Size of the modern leaderboard."
    ),
];
pub const SOUND: &[Field] = &[
    field!(
        "Sound pack",
        "/sound/pack",
        Kind::SoundPack,
        "Set of sounds to use. Applies next session."
    ),
    field!(
        "Master volume",
        "/sound/volume",
        Kind::Integer(0, 100, 1),
        "Overall volume. 0 mutes."
    ),
    field!(
        "3D sound",
        "/sound/spatial",
        Kind::Boolean,
        "Hear cars from the viewed car: quieter with distance, panned left or right, with Doppler. Off plays every car at one level."
    ),
    field!(
        "Stereo width",
        "/sound/stereo_width",
        Kind::Integer(0, 100, 5),
        "How far 3D sound pans cars left or right. 0 keeps them centred."
    ),
    field!(
        "Distance falloff",
        "/sound/distance_falloff",
        Kind::Integer(25, 200, 25),
        "How quickly cars get quieter with distance. 200 sounds twice as far, 50 half as far."
    ),
    field!(
        "Doppler effect",
        "/sound/doppler",
        Kind::Integer(0, 100, 10),
        "How much pitch rises as cars approach and drops as they leave. 0 is off."
    ),
    field!(
        "Engine volume",
        "/sound/engine_volume",
        Kind::Integer(0, 100, 1),
        "Engine volume, relative to master. 0 mutes."
    ),
    field!(
        "AI car volume",
        "/sound/ai_volume",
        Kind::Integer(0, 100, 1),
        "AI engine and skid volume. Impacts use Effects volume."
    ),
    field!(
        "Skid volume",
        "/sound/skid_volume",
        Kind::Integer(0, 100, 1),
        "Tyre skid volume, relative to master. 0 mutes."
    ),
    field!(
        "Effects volume",
        "/sound/effects_volume",
        Kind::Integer(0, 100, 1),
        "Impacts, countdown, lap and checkpoint cues and cheers."
    ),
    field!(
        "Rain volume",
        "/sound/rain_volume",
        Kind::Integer(0, 100, 1),
        "Rain volume, relative to master. 0 mutes."
    ),
    field!(
        "Ambience volume",
        "/sound/ambience_volume",
        Kind::Integer(0, 100, 1),
        "Crowds in the stands, birds, insects, leaves and water. 0 mutes."
    ),
    field!(
        "Pass-by volume",
        "/sound/passby_volume",
        Kind::Integer(0, 100, 1),
        "The rush of air as you pass walls, trees and bridges, or a car passes the replay camera. 0 mutes."
    ),
];
pub const CAMERA: &[Field] = &[
    field!(
        "Camera mode",
        "/camera/mode",
        Kind::Choice(&["track", "follow", "custom", "preset"]),
        "Driving camera. Follow needs at most one human. Custom remembers a view per track. Preset uses saved positions shared by all tracks."
    ),
    field!(
        "Default preset",
        "/camera/default_preset",
        Kind::Integer(1, 9, 1),
        "Preset slot used at the start and when resetting the camera."
    ),
    field!(
        "View height",
        "/camera/view_height",
        Kind::Integer(6, 200, 1),
        "How much of the track the follow camera shows."
    ),
    field!(
        "Match track camera",
        "/camera/match_track_camera",
        Kind::Boolean,
        "Use the track's tilt and rotation. Changes to these angles last until you reset the camera or change tracks."
    ),
    field!(
        "Tilt",
        "/camera/tilt",
        Kind::Integer(15, 90, 1),
        "Follow camera angle above the ground, in degrees."
    ),
    field!(
        "Rotation",
        "/camera/rotation",
        Kind::Integer(0, 359, 1),
        "Follow camera heading, in degrees."
    ),
    field!(
        "Dynamic zoom",
        "/camera/dynamic_zoom",
        Kind::Boolean,
        "Zoom out on straights and in before bends."
    ),
    field!(
        "Dynamic pan",
        "/camera/dynamic_pan",
        Kind::Boolean,
        "Look further ahead as speed rises."
    ),
    field!(
        "Remember camera adjustments",
        "/camera/remember_adjustments",
        Kind::Boolean,
        "Keep in-race changes to zoom, pan and manual angles for the next race. Turn off to start each race with your saved settings."
    ),
];
pub const DATA_MODE: Field = field!(
    "Data path",
    "/data/mode",
    Kind::Choice(&["local", "global", "custom"]),
    "Where settings and saves are stored. Restart required."
);
pub const CUSTOM_DATA_FOLDER: Field = field!(
    "Custom data folder",
    "/data/custom_path",
    Kind::Path,
    "Folder for settings and saves in Custom mode. Restart required."
);
pub const FILES: &[Field] = &[
    DATA_MODE,
    CUSTOM_DATA_FOLDER,
    field!(
        "Extra assets folder",
        "/assets/root",
        Kind::Path,
        "Another folder of cars, tracks and palettes. Restart required."
    ),
    field!(
        "Keep every replay",
        "/replay/auto_save",
        Kind::Boolean,
        "Keep every replay instead of replacing autosave.rrr. Applies next session."
    ),
    field!(
        "Write rr.log",
        "/log_to_file",
        Kind::Boolean,
        "Write console output to rr.log in the data folder, replaced each launch. Restart required."
    ),
    field!(
        "Check for updates",
        "/check_for_updates",
        Kind::Boolean,
        "Check for updates when the main menu opens. Applies next launch."
    ),
];
pub const POINTS: &[Field] = &[
    field!(
        "1st place",
        "/points/positions/0",
        Kind::Integer(0, 100, 1),
        "Points for winning a race. Applies next session."
    ),
    field!(
        "2nd place",
        "/points/positions/1",
        Kind::Integer(0, 100, 1),
        "Points for finishing second. Applies next session."
    ),
    field!(
        "3rd place",
        "/points/positions/2",
        Kind::Integer(0, 100, 1),
        "Points for finishing third. Applies next session."
    ),
    field!(
        "4th place",
        "/points/positions/3",
        Kind::Integer(0, 100, 1),
        "Points for finishing fourth. Applies next session."
    ),
    field!(
        "5th place",
        "/points/positions/4",
        Kind::Integer(0, 100, 1),
        "Points for finishing fifth. Applies next session."
    ),
    field!(
        "6th place",
        "/points/positions/5",
        Kind::Integer(0, 100, 1),
        "Points for finishing sixth. Applies next session."
    ),
    field!(
        "7th place",
        "/points/positions/6",
        Kind::Integer(0, 100, 1),
        "Points for finishing seventh. Applies next session."
    ),
    field!(
        "8th place",
        "/points/positions/7",
        Kind::Integer(0, 100, 1),
        "Points for finishing eighth. Applies next session."
    ),
    field!(
        "9th place",
        "/points/positions/8",
        Kind::Integer(0, 100, 1),
        "Points for finishing ninth. Applies next session."
    ),
    field!(
        "10th place",
        "/points/positions/9",
        Kind::Integer(0, 100, 1),
        "Points for finishing tenth. Applies next session."
    ),
    field!(
        "11th place",
        "/points/positions/10",
        Kind::Integer(0, 100, 1),
        "Points for finishing eleventh. Applies next session."
    ),
    field!(
        "12th place",
        "/points/positions/11",
        Kind::Integer(0, 100, 1),
        "Points for finishing twelfth. Applies next session."
    ),
    field!(
        "13th place",
        "/points/positions/12",
        Kind::Integer(0, 100, 1),
        "Points for finishing thirteenth. Applies next session."
    ),
    field!(
        "14th place",
        "/points/positions/13",
        Kind::Integer(0, 100, 1),
        "Points for finishing fourteenth. Applies next session."
    ),
    field!(
        "15th place",
        "/points/positions/14",
        Kind::Integer(0, 100, 1),
        "Points for finishing fifteenth. Applies next session."
    ),
    field!(
        "16th place",
        "/points/positions/15",
        Kind::Integer(0, 100, 1),
        "Points for finishing sixteenth. Applies next session."
    ),
    field!(
        "17th place",
        "/points/positions/16",
        Kind::Integer(0, 100, 1),
        "Points for finishing seventeenth. Applies next session."
    ),
    field!(
        "18th place",
        "/points/positions/17",
        Kind::Integer(0, 100, 1),
        "Points for finishing eighteenth. Applies next session."
    ),
    field!(
        "19th place",
        "/points/positions/18",
        Kind::Integer(0, 100, 1),
        "Points for finishing nineteenth. Applies next session."
    ),
    field!(
        "20th place",
        "/points/positions/19",
        Kind::Integer(0, 100, 1),
        "Points for finishing twentieth. Applies next session."
    ),
    field!(
        "21st place",
        "/points/positions/20",
        Kind::Integer(0, 100, 1),
        "Points for finishing twenty-first. Applies next session."
    ),
    field!(
        "22nd place",
        "/points/positions/21",
        Kind::Integer(0, 100, 1),
        "Points for finishing twenty-second. Applies next session."
    ),
    field!(
        "23rd place",
        "/points/positions/22",
        Kind::Integer(0, 100, 1),
        "Points for finishing twenty-third. Applies next session."
    ),
    field!(
        "24th place",
        "/points/positions/23",
        Kind::Integer(0, 100, 1),
        "Points for finishing twenty-fourth. Applies next session."
    ),
    field!(
        "Fastest lap",
        "/points/fastest_lap",
        Kind::Integer(0, 100, 1),
        "Bonus for the fastest lap, to each tied driver. 0 is off. Applies next session."
    ),
    field!(
        "Lead a lap",
        "/points/lead_lap",
        Kind::Integer(0, 100, 1),
        "Bonus for leading any lap and finishing. 0 is off. Applies next session."
    ),
    field!(
        "Most laps led",
        "/points/most_laps_led",
        Kind::Integer(0, 100, 1),
        "Bonus for leading the most laps; ties go to the better finisher. 0 is off. Applies next session."
    ),
    field!(
        "Pole position",
        "/points/pole",
        Kind::Integer(0, 100, 1),
        "Bonus for starting on pole and finishing. 0 is off. Applies next session."
    ),
];
pub const KEYBINDS_PER_PAGE: usize = 14;
pub const KEYBIND_GROUPS: &[&str] = &[
    "Menus", "Driving", "Race", "HUD", "Replay", "Camera", "Drone", "Debug",
];

/// Keep display order independent of the order used to dispatch shortcuts.
pub struct KeybindPage {
    pub category: &'static str,
    pub start: usize,
    pub total: usize,
    pub fields: Vec<Field>,
}

pub static KEYBIND_PAGES: std::sync::LazyLock<Vec<KeybindPage>> = std::sync::LazyLock::new(|| {
    use reverserally_engine::keybinds::SHORTCUTS;
    let mut pages = Vec::new();
    for &category in KEYBIND_GROUPS {
        let mut shortcuts: Vec<_> = SHORTCUTS
            .iter()
            .zip(KEYBINDS)
            .filter(|(s, _)| s.category == category)
            .collect();
        if category == "Menus" {
            // Put navigation and both page alternatives together on the first page.
            shortcuts.sort_by_key(|(s, _)| match s.id {
                "select" => 0,
                "confirm" => 1,
                "back" => 2,
                "pause_menu" => 3,
                "focus" | "focus_previous" | "previous_page" | "next_page"
                | "previous_pack_page" | "next_pack_page" => 4,
                _ => 5,
            });
        }
        let total = shortcuts.len();
        let mut start = 0;
        while start < total {
            // Keep the camera preset pairs together on fresh pages.
            let limit = (start + KEYBINDS_PER_PAGE).min(total);
            let end = (start + 1..limit)
                .find(|&i| shortcuts[i].0.id == "camera_preset_1")
                .unwrap_or(limit);
            pages.push(KeybindPage {
                category,
                start,
                total,
                fields: shortcuts[start..end].iter().map(|(_, f)| **f).collect(),
            });
            start = end;
        }
    }
    pages
});
pub const CONTROLLERS: Field = Field {
    name: "Controller bindings",
    pointer: "/keybinds/controllers",
    kind: Kind::Keybind,
    help: "",
};
pub const STICK_DEADZONE: Field = field!(
    "Stick deadzone",
    "/stick_deadzone",
    Kind::Integer(0, settings::MAX_STICK_DEADZONE as i64, 1),
    "Ignore small stick movements near the centre on all controllers."
);
pub fn all_fields() -> impl Iterator<Item = &'static Field> {
    TABS.iter()
        .flat_map(|(_, fields)| *fields)
        .chain([&CONTROLLERS, &STICK_DEADZONE])
}
pub const KEYBINDS: &[Field] = &{
    use reverserally_engine::keybinds::SHORTCUTS;
    let mut fields = [Field {
        name: "",
        pointer: "",
        kind: Kind::Keybind,
        help: "Hold a key or chord, then release it. Add alternate keeps the current binding; Clear disables the action.",
    }; SHORTCUTS.len()];
    let mut i = 0;
    while i < fields.len() {
        fields[i].name = SHORTCUTS[i].label;
        fields[i].pointer = SHORTCUTS[i].pointer;
        i += 1;
    }
    fields
};
pub const TABS: &[(&str, &[Field])] = &[
    ("Graphics", GRAPHICS),
    ("Visual", VISUAL),
    ("Display", DISPLAY),
    ("Sound", SOUND),
    ("Camera", CAMERA),
    ("Files", FILES),
    ("Points", POINTS),
    ("Ghosts", GHOSTS),
    ("Effects", EFFECTS),
    ("Keybinds", KEYBINDS),
];
pub const GHOSTS: &[Field] = &[
    field!(
        "Qualifying best (SB)",
        "/ghosts/qualifying_best",
        Kind::Boolean,
        "Purple ghost of this session's best qualifying lap."
    ),
    field!(
        "Track record (TR)",
        "/ghosts/track_record",
        Kind::Boolean,
        "Red ghost of the track record, when available."
    ),
    field!(
        "Personal best (PB)",
        "/ghosts/personal_best",
        Kind::Boolean,
        "Cyan ghost of your best lap on this track with any car."
    ),
    field!(
        "Best with car (TCR)",
        "/ghosts/car_best",
        Kind::Boolean,
        "Orange ghost of the best lap with your current car."
    ),
    field!(
        "Personal best with car (PCR)",
        "/ghosts/personal_car_best",
        Kind::Boolean,
        "White ghost of your best lap with your current car."
    ),
    field!(
        "Personal session best (PSB)",
        "/ghosts/personal_session_best",
        Kind::Boolean,
        "Green ghost of your best lap in this session."
    ),
    field!(
        "Opacity",
        "/ghosts/opacity",
        Kind::Integer(0, 100, 1),
        "Ghost opacity. Ghosts fade near real cars."
    ),
];
pub const RESOLUTIONS: &[[u32; 2]] = &[
    [1024, 768],
    [1280, 720],
    [1280, 800],
    [1280, 900],
    [1600, 900],
    [1920, 1080],
    [2560, 1440],
    [3440, 1440],
    [3840, 2160],
];

pub fn all_pointers() -> Vec<&'static str> {
    all_fields().map(|f| f.pointer).collect()
}

pub const EFFECTS: &[Field] = &[
    field!(
        "God rays",
        "/graphics/looks/god_rays",
        Kind::Boolean,
        "Sun shafts through trees and buildings. Needs Full shadows and clear sunlight."
    ),
    field!(
        "Bloom",
        "/graphics/looks/bloom",
        Kind::Boolean,
        "Spread light from bright surfaces and lamps into their surroundings."
    ),
    field!(
        "Sun glare",
        "/graphics/looks/sun_glare",
        Kind::Boolean,
        "A warm wash from the edge of the frame when looking into low sunlight."
    ),
    field!(
        "Lens flare",
        "/graphics/looks/lens_flare",
        Kind::Boolean,
        "Coloured lens ghosts, a halo and fine streaks when looking towards the sun."
    ),
    field!(
        "Anamorphic flare",
        "/graphics/looks/light_streaks",
        Kind::Boolean,
        "Stretch bright lamps and highlights into fine horizontal streaks."
    ),
    field!(
        "Ambient occlusion",
        "/graphics/looks/occlusion",
        Kind::Boolean,
        "Deepen contact shadows under cars and at corners using nearby scene depth."
    ),
    field!(
        "Water reflections",
        "/graphics/looks/water_reflections",
        Kind::Boolean,
        "Rippled reflections of visible shorelines, scenery and vehicles on standing water."
    ),
    field!(
        "Wet reflections",
        "/graphics/looks/wet_reflections",
        Kind::Boolean,
        "Give wet pavement a soft sheen with reflections of nearby cars, lights and scenery."
    ),
    field!(
        "Reflective paint",
        "/graphics/looks/car_reflections",
        Kind::Boolean,
        "Move sky and sun highlights across car paint and glass as each car turns."
    ),
    field!(
        "Headlight beams",
        "/graphics/looks/headlight_beams",
        Kind::Boolean,
        "Light the air in front of visible cars after dusk. Requires headlights."
    ),
    field!(
        "Rain splashes",
        "/graphics/looks/splashes",
        Kind::Boolean,
        "Animate tiny impacts and expanding rings where rain hits the track."
    ),
    field!(
        "Ground mist",
        "/graphics/looks/ground_mist",
        Kind::Boolean,
        "Let shallow banks of mist drift through low ground, especially at dawn."
    ),
    field!(
        "Wind in trees",
        "/graphics/looks/wind",
        Kind::Boolean,
        "Sway leaf clusters and bushes in a breeze, leaving solid scenery fixed."
    ),
    field!(
        "Airborne dust",
        "/graphics/looks/particles",
        Kind::Boolean,
        "Catch small flecks of dust and pollen in direct sunlight."
    ),
    field!(
        "Heat haze",
        "/graphics/looks/heat_haze",
        Kind::Boolean,
        "Shimmer above hot, dry ground under the midday sun."
    ),
    field!(
        "Lightning",
        "/graphics/looks/lightning",
        Kind::Boolean,
        "Brief double flashes during heavy rain. Off by default."
    ),
    field!(
        "Colour grade",
        "/graphics/looks/grade",
        Kind::Choice(&["classic", "cinematic", "vibrant", "warm", "vintage"]),
        "Change the palette of the race camera. Classic preserves the source colours."
    ),
    field!(
        "Vignette",
        "/graphics/looks/vignette",
        Kind::Boolean,
        "Gently darken the edges of the race view."
    ),
    field!(
        "Tilt-shift",
        "/graphics/looks/tilt_shift",
        Kind::Boolean,
        "Keep a strip through the watched car sharp and blur the rest for a miniature look."
    ),
    field!(
        "Depth of field",
        "/graphics/looks/depth_of_field",
        Kind::Boolean,
        "Focus on the followed car and blur objects nearer or farther from the camera."
    ),
    field!(
        "Motion blur",
        "/graphics/looks/motion_blur",
        Kind::Boolean,
        "In Chase view, streak passing scenery at speed while keeping the watched car clear."
    ),
    field!(
        "Sharpening",
        "/graphics/looks/sharpen",
        Kind::Boolean,
        "Bring out fine track texture and car edges."
    ),
    field!(
        "Film grain",
        "/graphics/looks/film_grain",
        Kind::Boolean,
        "Layer fine monochrome grain over the race. The HUD stays sharp."
    ),
];

#[derive(Clone, Copy)]
pub enum Preset {
    Classic,
    Enhanced,
    Cinematic,
    Diorama,
}

impl Preset {
    pub fn looks(self) -> settings::VisualEffects {
        use settings::{Grade, VisualEffects};
        let enhanced = VisualEffects {
            god_rays: true,
            bloom: true,
            wet_reflections: true,
            water_reflections: true,
            car_reflections: true,
            headlight_beams: true,
            occlusion: true,
            wind: true,
            splashes: true,
            ..Default::default()
        };
        match self {
            Self::Classic => VisualEffects::default(),
            Self::Enhanced => enhanced,
            Self::Cinematic => VisualEffects {
                grade: Grade::Cinematic,
                sun_glare: true,
                lens_flare: true,
                light_streaks: true,
                ground_mist: true,
                particles: true,
                vignette: true,
                ..enhanced
            },
            Self::Diorama => VisualEffects {
                grade: Grade::Vibrant,
                tilt_shift: true,
                vignette: true,
                ..enhanced
            },
        }
    }
}

impl Editor {
    /// Draft a preset's effects, marking only fields that differ from the saved file.
    pub fn apply_preset(&mut self, preset: Preset) {
        let saved = json!(self.saved.graphics.looks);
        self.draft.graphics.looks = preset.looks();
        let draft = json!(self.draft.graphics.looks);
        // Keep autosave's per-field rebase and CLI override semantics.
        for field in EFFECTS {
            let key = field.pointer.rsplit('/').next().unwrap();
            if saved[key] == draft[key] {
                self.pending.remove(field.pointer);
            } else {
                self.pending.insert(field.pointer);
            }
        }
        self.updated_at = Some(Instant::now());
        self.status.clear();
    }
}

/// Touch screens hide desktop-only paths, windows and effects.
pub fn android_allows(field: Field) -> bool {
    !matches!(field.kind, Kind::Path | Kind::Resolution | Kind::Keybind)
        && !field.pointer.starts_with("/graphics/looks/")
        && !field.pointer.starts_with("/window/")
        && !field.pointer.starts_with("/data/")
        // Reconstruction needs the desktop's external upscaling tool.
        && !matches!(
            field.pointer,
            "/graphics/windows_backend" | "/graphics/terrain_reconstruction"
        )
}

impl Editor {
    /// The selected row's field.
    pub fn field(&self) -> Field {
        self.fields()[self.row]
    }
    pub fn fields(&self) -> &'static [Field] {
        let fields = TABS[self.tab].1;
        if TABS[self.tab].0 == "Keybinds" {
            &KEYBIND_PAGES[self.keybind_page].fields
        } else {
            fields
        }
    }
    pub fn row_visible(&self, row: usize) -> bool {
        if self.keybind_focus == KeybindFocus::Driving && TABS[self.tab].0 == "Keybinds" {
            return false;
        }
        let Some(field) = self.fields().get(row) else {
            return false;
        };
        #[cfg(feature = "android-spike")]
        if self.android_app() && !android_allows(*field) {
            return false;
        }
        match field.pointer {
            "/graphics/default_wheel_style" | "/graphics/default_sd_head" => false,
            "/graphics/hd_car_textures" => reverserally_engine::assets::car_hd::TEXTURES,
            "/graphics/shadow_map_size" => [
                self.draft.graphics.shadow_mode,
                self.draft.graphics.car_shadow_mode,
            ]
            .contains(&settings::ShadowMode::Full),
            "/effects/particle_size" => {
                self.draft.effects.smoke_dust_style == settings::SmokeDustStyle::Classic
            }
            "/sound/stereo_width" | "/sound/distance_falloff" | "/sound/doppler" => {
                self.draft.sound.spatial
            }
            "/camera/default_preset" => self.draft.camera.mode == settings::CameraMode::Preset,
            "/camera/tilt" | "/camera/rotation" => {
                self.draft.camera.mode == settings::CameraMode::Follow
                    && !self.draft.camera.match_track_camera
            }
            "/camera/view_height"
            | "/camera/match_track_camera"
            | "/camera/remember_adjustments"
            | "/camera/dynamic_zoom"
            | "/camera/dynamic_pan" => self.draft.camera.mode == settings::CameraMode::Follow,
            "/data/custom_path" => self.draft.data.mode == paths::DataMode::Custom,
            #[cfg(not(target_os = "android"))]
            "/check_for_updates" => {
                !self.android_app() && reverserally_visual::updater::configured()
            }
            #[cfg(target_os = "android")]
            "/check_for_updates" => false,
            _ => true,
        }
    }
    pub fn visible_rows(&self) -> Vec<usize> {
        (0..self.fields().len())
            .filter(|&row| self.row_visible(row))
            .collect()
    }
    pub fn first_visible_row(&self) -> usize {
        self.visible_rows()
            .into_iter()
            .next()
            .expect("settings page has a visible row")
    }
    pub fn refresh_assets(&mut self) -> Result<()> {
        let Some(args) = &self.effective else {
            return Ok(());
        };
        let sound = matches!(self.field().kind, Kind::SoundPack);
        let base = self
            .path
            .as_ref()
            .and_then(|p| p.parent())
            .unwrap_or(std::path::Path::new("."));
        let selected = if sound {
            Some(match self.draft.sound.pack.as_deref() {
                Some(path) => settings::relative(path, base),
                None => std::path::absolute(&args.sounds_dir)?,
            })
        } else {
            self.draft
                .graphics
                .palette
                .as_deref()
                .or(args.palette.as_deref())
                .map(|p| settings::relative(p, base))
        };
        self.asset_choices = if sound {
            #[cfg(feature = "android-spike")]
            if args.android_app {
                self.asset_choices = reverserally_engine::assets::sounds::discover_nested(
                    &args
                        .asset_root
                        .as_ref()
                        .context("Missing private asset root")?
                        .join("sounds"),
                )?
                .into_iter()
                .map(|e| AssetChoice {
                    path: e.path,
                    name: e.name,
                })
                .collect();
                return Ok(());
            }
            reverserally_engine::assets::sounds::discover(
                &args.sound_pack_roots()?,
                selected.as_deref(),
            )?
            .into_iter()
            .map(|e| AssetChoice {
                path: e.path,
                name: e.name,
            })
            .collect()
        } else {
            reverserally_engine::assets::palettes::discover(
                &args.palette_directories()?,
                selected.as_deref(),
            )?
            .into_iter()
            .map(|e| AssetChoice {
                path: e.path,
                name: e.name,
            })
            .collect()
        };
        Ok(())
    }
}
