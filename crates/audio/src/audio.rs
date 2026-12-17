//! WAV playback of native observations, heard from the viewed car or the
//! replay drone, among the track's own crowds, woods and water.
//! Observations never write to the native world or RNG.
use anyhow::{Context, Result};
use bevy::{
    audio::{AddAudioSource, AudioSinkPlayback, Decodable, Volume},
    camera::ScalingMode,
    prelude::*,
};
use reverserally_core::{
    race_flow::{Flow, Phase},
    render_shared::ViewState,
    simulation::Simulation,
};
use rodio::Source;
use std::{
    io::Cursor,
    path::Path,
    sync::Arc,
    time::{Duration, Instant},
};

use reverserally_engine::assets::sounds::sample_limit;
pub use reverserally_engine::assets::sounds::{NAMES, RAIN, REQUIRED_NAMES, THUNDER, TRACKSIDE};
pub const MAX_EFFECTS: usize = 16;
/// A firework is half as loud 70 m away and heard across any track.
const POP_RANGE: [f32; 2] = [70., 600.];
pub const POP_GAIN: f32 = 0.7;
/// How loud the cheer at a start is beside its stand.
const START_CHEER: f32 = 0.8;
/// An impact at least this loud makes the crowd that saw it gasp, at most
/// once in this many ticks.
const GASP_IMPACT: f32 = 0.2;
const GASP_GAP: u64 = 250;
const TICKS_PER_SECOND: f32 = 100.;
/// Crowds, wildlife and water are set against what the viewed car's engine
/// masks, third-octave band by band. A crowd talking beside the grid is a
/// few dB above an idling engine's mask and under a racing one's; a stand
/// cheering a car past is a few dB above the racing mask. Wildlife beside
/// the road is heard over an idling engine only. That mix is the default
/// Ambience volume of 70, so these gains leave room above it. The pass-by
/// rush is an event and plays at its own gain.
pub const CROWD_GAIN: f32 = 2.;
pub const NATURE_GAIN: f32 = 2.5;
pub const RUSH_GAIN: f32 = 1.5;
/// The engine, skid and impact samples come from cars, so they are placed.
pub const PLACED: usize = 3;
pub const DAMAGE: usize = 2;
/// The original mix plays every AI engine at this fixed level.
pub const UNPLACED_AI_ENGINE: f32 = 0.4467;
/// Placed AI engines together play no louder than one car at the microphone,
/// so a field stacked on one spot does not roar.
const PLACED_AI_ENGINES: f32 = 1.;
/// Frames per span of a placed voice whose speed never changes.
const STEADY_SPAN: usize = 8192;
const FASTEST_LAP: usize = 6;
const WIN: usize = 7;
const PIT: usize = 8;
const FINISH: usize = 9;
const PIT_RELEASE: usize = 10;
pub const FIRST_POSITION: usize = 11;
const FINAL_LAP: usize = 35;
/// `laps-left-2.wav`; the calls up to `laps-left-10.wav` follow.
const LAPS_LEFT: usize = 36;
const MOST_LAPS_LEFT: usize = 10;
const PENALTY: usize = 45;
const REPEAT_PENALTY: usize = 46;
const QUALIFYING_OVER: usize = 47;
// Original: exact stored f32 speed multipliers.
const COUNTDOWN_PITCH: f32 = f32::from_bits(0x3f8b51da); // 24000 / 22050
const GO_PITCH: f32 = f32::from_bits(0x3fb9c278); // 32000 / 22050
pub const WARNING_PITCH: f32 = 0.65;

/// Cues and weather play as authored. Engines, skids and impacts are mixed to
/// mono and placed in the stereo field, one asset per voice.
#[derive(Asset, TypePath)]
pub enum Sound {
    Plain(AudioSource),
    Placed {
        pcm: Pcm,
        placement: Arc<Placement>,
        looping: bool,
        span: usize,
    },
}

impl Sound {
    /// A placed voice with its own stereo placement.
    fn placed(pcm: &Pcm, channels: [f32; 2], looping: bool, span: usize) -> (Self, Stereo) {
        let placement = Placement::new(channels);
        (
            Self::Placed {
                pcm: pcm.clone(),
                placement: placement.clone(),
                looping,
                span,
            },
            Stereo(placement),
        )
    }
}

pub enum SoundDecoder {
    Plain(<AudioSource as Decodable>::Decoder),
    Placed(placed::Voice),
}

impl Decodable for Sound {
    type Decoder = SoundDecoder;

    fn decoder(&self) -> Self::Decoder {
        match self {
            Self::Plain(source) => SoundDecoder::Plain(source.decoder()),
            Self::Placed {
                pcm,
                placement,
                looping,
                span,
            } => SoundDecoder::Placed(pcm.voice(placement.clone(), *looping, *span)),
        }
    }
}

impl Iterator for SoundDecoder {
    type Item = f32;

    fn next(&mut self) -> Option<Self::Item> {
        match self {
            Self::Plain(source) => source.next(),
            Self::Placed(voice) => voice.next(),
        }
    }
}

impl Source for SoundDecoder {
    fn current_span_len(&self) -> Option<usize> {
        match self {
            Self::Plain(source) => source.current_span_len(),
            Self::Placed(voice) => voice.current_span_len(),
        }
    }

    fn channels(&self) -> rodio::ChannelCount {
        match self {
            Self::Plain(source) => source.channels(),
            Self::Placed(voice) => voice.channels(),
        }
    }

    fn sample_rate(&self) -> rodio::SampleRate {
        match self {
            Self::Plain(source) => source.sample_rate(),
            Self::Placed(voice) => voice.sample_rate(),
        }
    }

    fn total_duration(&self) -> Option<Duration> {
        match self {
            Self::Plain(source) => source.total_duration(),
            Self::Placed(voice) => voice.total_duration(),
        }
    }
}

pub fn configure(app: &mut App) {
    app.add_audio_source::<Sound>().init_resource::<Playback>();
}

#[derive(Clone)]
pub struct Sample {
    pub handle: Handle<Sound>,
    pub seconds: f32,
    /// Decoded frames of a placed sample, for voices with their own placement.
    pub pcm: Option<Pcm>,
}

#[derive(Component, Clone, Copy)]
pub enum Voice {
    Rain,
    HeavyRain,
    Thunder,
    Engine(usize),
    Skid,
    Pit,
    Effect {
        expires: Instant,
        gain: f32,
    },
    /// One of the trackside loops.
    Bed(Bed),
    /// Air rushing past something close.
    Rush,
    /// A crowd's gasp, horn or cheer at a start.
    Crowd {
        expires: Instant,
        gain: f32,
    },
}

/// Left and right amplitudes of a placed voice.
#[derive(Component)]
pub struct Stereo(pub Arc<Placement>);

#[derive(Default)]
pub struct Mix {
    /// Only the offline sink advances the presentation clock by samples.
    offline_time: Option<Instant>,
    pub master: f32,
    engine: f32,
    ai: f32,
    skid: f32,
    effects: f32,
    rain: f32,
    ambience: f32,
    passby: f32,
    /// Hear cars from the viewed car instead of all at one level.
    spatial: bool,
    /// The stereo width, distance falloff and Doppler strength the player chose.
    taste: Taste,
}

impl Mix {
    fn now(&self) -> Instant {
        self.offline_time.unwrap_or_else(Instant::now)
    }

    pub fn new(master: u8, sound: &reverserally_engine::settings::Sound) -> Self {
        Self {
            offline_time: None,
            master: f32::from(master) / 100.,
            engine: f32::from(sound.engine_volume) / 100.,
            ai: f32::from(sound.ai_volume) / 100.,
            skid: f32::from(sound.skid_volume) / 100.,
            effects: f32::from(sound.effects_volume) / 100.,
            rain: f32::from(sound.rain_volume) / 100.,
            ambience: f32::from(sound.ambience_volume) / 100.,
            passby: f32::from(sound.passby_volume) / 100.,
            spatial: sound.spatial,
            taste: Taste {
                width: f32::from(sound.stereo_width) / 100.,
                falloff: f32::from(sound.distance_falloff) / 100.,
                doppler: f32::from(sound.doppler) / 100.,
            },
        }
    }

    /// Left and right skid amplitudes from each car's energy, roster kind and
    /// placement. Energies add per ear before the square root, as in the
    /// unplaced mix, so a distant skid adds little to a near one.
    fn placed_skid(&self, cars: impl Iterator<Item = (f32, bool, [f32; 2])>) -> [f32; 2] {
        let mut energy = [0.; 2];
        for (car, ai, channels) in cars {
            let level = if ai { self.ai } else { 1. };
            for (ear, gain) in energy.iter_mut().zip(channels) {
                *ear += car.min(1e8) * (level * gain).powi(2);
            }
        }
        energy.map(|ear| if ear > 0. { effect_gain(ear) } else { 0. })
    }

    pub fn gain(&self, voice: Voice) -> f32 {
        self.master
            * match voice {
                Voice::Engine(_) => self.engine,
                Voice::Skid => self.skid,
                Voice::Pit | Voice::Effect { .. } => self.effects,
                Voice::Rain | Voice::HeavyRain | Voice::Thunder => self.rain,
                Voice::Bed(Bed::Murmur | Bed::Cheer) | Voice::Crowd { .. } => {
                    CROWD_GAIN * self.ambience
                }
                Voice::Bed(_) => NATURE_GAIN * self.ambience,
                Voice::Rush => RUSH_GAIN * self.passby,
            }
    }

    fn skid_gain(&self, [human, ai]: [f32; 2]) -> f32 {
        // Energy becomes amplitude through a square root. Square the AI volume
        // so the slider scales amplitude, including when AI skids saturate.
        let energy = human.min(1e8) + ai.min(1e8) * self.ai * self.ai;
        if energy > 0. { effect_gain(energy) } else { 0. }
    }
}

#[derive(Resource)]
pub struct Playback {
    pub samples: [Option<Sample>; NAMES.len()],
    /// The pack folders the samples came from.
    pub directories: Vec<std::path::PathBuf>,
    pub mix: Mix,
    generation: u64,
    tick: u64,
    pub impact: f32,
    /// Each car's velocity at `tick`, to find where a later impact happened.
    velocities: Vec<Vec3>,
    pub laps: Vec<usize>,
    /// Each car's missed-checkpoint penalties.
    penalties: Vec<usize>,
    /// Which cars have completed their session.
    completions: Vec<bool>,
    checkpoint_warnings: Vec<u64>,
    fuel_warnings: Vec<bool>,
    /// A timed session's remaining ticks.
    clock: Option<u64>,
    /// Each slot's last position call since the last reset or seek.
    pub called_positions: [Option<usize>; reverserally_core::bridge::MAX_PLAYERS],
    finishers: usize,
    servicing: [bool; reverserally_core::bridge::MAX_PLAYERS],
    pub phase: Option<Phase>,
    lights: u32,
    wave_lights: Option<reverserally_core::wave_start::Lights>,
    wave_release: Option<reverserally_core::wave_start::Lights>,
    /// The trackside mix, for a session with a track to hear.
    pub ambience: Option<Ambience>,
    /// A crowd's gasp, placed at the stand that saw a crash.
    pub gasp: Option<Pcm>,
    /// The tick of the last gasp.
    pub gasped: Option<u64>,
    /// An air horn in a stand.
    pub horn: Option<Pcm>,
    /// The stands' cheer as a field is released.
    pub yeah: Option<Pcm>,
    /// When the trackside was last heard, to time the wait for the start.
    heard_at: Option<Instant>,
    /// A firework's burst.
    pop: Option<Pcm>,
    /// Lap calls and warning dings waiting their turn.
    pub announcer: Announcer,
}

/// A call waiting longer than this is no longer news and is dropped.
const STALE_CALL: Duration = Duration::from_secs(3);
/// Silence between two calls.
const CALL_GAP: Duration = Duration::from_millis(120);

/// Lap calls and warning dings play one at a time, in the order they
/// happened, so two never talk over each other.
#[derive(Default)]
pub struct Announcer {
    /// Each call's sample, pitch and when it was made.
    queue: std::collections::VecDeque<(usize, f32, Instant)>,
    /// When the call playing now ends.
    pub busy_until: Option<Instant>,
}

impl Announcer {
    fn push(&mut self, sample: usize, pitch: f32, now: Instant) {
        self.queue.push_back((sample, pitch, now));
    }

    fn clear(&mut self) {
        self.queue.clear();
        self.busy_until = None;
    }

    /// Plays the next fresh call once the one before has ended.
    fn play(
        &mut self,
        commands: &mut Commands,
        samples: &[Option<Sample>],
        mix: &Mix,
        effects: &mut usize,
        now: Instant,
    ) {
        if self.busy_until.is_some_and(|until| now < until) {
            return;
        }
        while let Some((index, pitch, at)) = self.queue.pop_front() {
            let Some(sample) = &samples[index] else {
                continue;
            };
            if now.duration_since(at) > STALE_CALL {
                continue;
            }
            cue(commands, &samples[index], pitch, 1., mix, effects);
            self.busy_until =
                Some(now + Duration::from_secs_f32(sample.seconds / pitch) + CALL_GAP);
            return;
        }
    }
}

impl Default for Playback {
    fn default() -> Self {
        Self {
            samples: [const { None }; NAMES.len()],
            directories: Vec::new(),
            mix: Mix::default(),
            generation: 0,
            tick: 0,
            impact: 0.,
            velocities: Vec::new(),
            laps: Vec::new(),
            penalties: Vec::new(),
            completions: Vec::new(),
            checkpoint_warnings: Vec::new(),
            fuel_warnings: Vec::new(),
            clock: None,
            called_positions: [None; reverserally_core::bridge::MAX_PLAYERS],
            finishers: 0,
            servicing: [false; reverserally_core::bridge::MAX_PLAYERS],
            phase: None,
            lights: 0,
            wave_lights: None,
            wave_release: None,
            ambience: None,
            gasp: None,
            gasped: None,
            horn: None,
            yeah: None,
            heard_at: None,
            pop: None,
            announcer: Announcer::default(),
        }
    }
}

fn wave_cue(
    playback: &Playback,
    lights: Option<reverserally_core::wave_start::Lights>,
    release: Option<reverserally_core::wave_start::Lights>,
) -> Option<f32> {
    if release.is_some() && playback.wave_release != release {
        Some(GO_PITCH)
    } else if lights.is_some_and(|l| !l.go)
        && playback.wave_lights != lights
        && playback.phase != Some(Phase::Countdown)
    {
        Some(COUNTDOWN_PITCH)
    } else {
        None
    }
}

pub fn validate_pack(path: &Path) -> Result<()> {
    for (index, name) in NAMES.into_iter().enumerate() {
        let file = path.join(format!("{name}.wav"));
        if index >= REQUIRED_NAMES.len() && !file.try_exists()? {
            continue;
        }
        read_sample(&file, index).with_context(|| format!("Invalid sound {}", file.display()))?;
    }
    Ok(())
}

fn read_sample(path: &Path, index: usize) -> Result<(AudioSource, f32)> {
    let bytes = reverserally_engine::assets::records::read_bounded(path, sample_limit(index))?;
    // Validate before giving bytes to Bevy: its AudioSource decoder unwraps.
    let seconds = reverserally_engine::assets::sounds::validate_sample(&bytes)?;
    Ok((
        AudioSource {
            bytes: bytes.into(),
        },
        seconds,
    ))
}

pub fn stop(world: &mut World) {
    let entities: Vec<_> = world
        .query_filtered::<Entity, With<Voice>>()
        .iter(world)
        .collect();
    for entity in entities {
        world.despawn(entity);
    }
    world.insert_resource(Playback::default());
}

pub fn set_volumes(world: &mut World, master: u8, sound: &reverserally_engine::settings::Sound) {
    if let Some(mut playback) = world.get_resource_mut::<Playback>() {
        playback.mix = Mix::new(master, sound);
    }
}

/// Swap in another pack mid-session. Voices restart from the new samples;
/// cue tracking and the trackside mix carry on, so nothing replays.
pub fn reload_pack(world: &mut World, args: &reverserally_core::Args) {
    let Some(old) = world.remove_resource::<Playback>() else {
        return;
    };
    if old.directories == args.sound_directories() || !world.contains_non_send::<Simulation>() {
        world.insert_resource(old);
        return;
    }
    initialize(world, args);
    let mut playback = world.resource_mut::<Playback>();
    let fresh = std::mem::replace(&mut *playback, old);
    playback.samples = fresh.samples;
    playback.directories = fresh.directories;
    playback.mix = fresh.mix;
    playback.gasp = fresh.gasp;
    playback.horn = fresh.horn;
    playback.yeah = fresh.yeah;
}

pub fn initialize(world: &mut World, args: &reverserally_core::Args) {
    stop(world);
    world.init_resource::<Assets<Sound>>();
    let mut playback = Playback {
        mix: Mix::new(args.audible_volume(), &args.preferences.sound),
        pop: Some(Pcm::decode(&pop_source())),
        ..default()
    };
    let directories = args.sound_directories();
    playback.directories = directories.clone();
    // Keep samples ready even when muted so Options can unmute this session.
    // Replays play with the viewer's pack too: they carry no samples.
    // Trackside sounds load below, only those the track has sources for.
    for (index, name) in NAMES.iter().enumerate().take(TRACKSIDE) {
        let path = reverserally_engine::recording::sound_sample_path(&directories, name);
        let optional = index >= REQUIRED_NAMES.len();
        if optional && path.try_exists().is_ok_and(|exists| !exists) {
            continue;
        }
        match read_sample(&path, index) {
            Ok((source, seconds)) => {
                let pcm = (index < PLACED).then(|| Pcm::decode(&source));
                // A placed sample's own handle plays it once, unplaced.
                let sound = match &pcm {
                    Some(pcm) => Sound::placed(pcm, [1.; 2], false, STEADY_SPAN).0,
                    None => Sound::Plain(source),
                };
                let handle = world.resource_mut::<Assets<Sound>>().add(sound);
                playback.samples[index] = Some(Sample {
                    handle,
                    seconds,
                    pcm,
                });
            }
            Err(error) => eprintln!("Sound unavailable ({}): {error:#}", path.display()),
        }
    }
    let sim = world.non_send::<Simulation>();
    playback.generation = sim.bridge.generation;
    playback.tick = sim.bridge.tick;
    playback.impact = sim.bridge.sound_world().map_or(0., |w| w.impact);
    playback.velocities = velocities(sim);
    playback.laps = lap_counts(sim);
    playback.penalties = penalty_counts(sim);
    playback.completions = completions(sim);
    playback.checkpoint_warnings = checkpoint_counts(sim);
    playback.fuel_warnings = reverserally_core::render_shared::session_fuel_warnings(sim);
    playback.clock = session_clock(sim);
    playback.finishers = finisher_count(sim);
    playback.servicing = sim.current.servicing;
    playback.wave_lights = reverserally_core::wave_start::lights(sim);
    playback.wave_release = reverserally_core::wave_start::release(sim);
    let count = sim.current.count;
    let available: Vec<_> = NAMES
        .iter()
        .enumerate()
        .filter_map(|(i, name)| playback.samples[i].as_ref().map(|_| *name))
        .collect();
    world.non_send_mut::<Simulation>().log.manifest["audio"] = serde_json::json!({
        "model":"placed-wav-v1", "sounds_dir":args.sounds_dir, "sound_directories":directories,
        "volume":args.sound_volume,
        "muted":args.muted(),
        "spatial":args.preferences.sound.spatial,
        "stereo_width":args.preferences.sound.stereo_width,
        "distance_falloff":args.preferences.sound.distance_falloff,
        "doppler":args.preferences.sound.doppler,
        "engine_volume":args.preferences.sound.engine_volume,
        "ai_volume":args.preferences.sound.ai_volume,
        "skid_volume":args.preferences.sound.skid_volume,
        "effects_volume":args.preferences.sound.effects_volume,
        "rain_volume":args.preferences.sound.rain_volume,
        "ambience_volume":args.preferences.sound.ambience_volume,
        "passby_volume":args.preferences.sound.passby_volume,
        "available":available
    });
    // Placed loops repeat themselves; Bevy's loop mode would buffer the first
    // pass together with the placement it was heard at.
    let engine = playback.samples[0].as_ref().and_then(|s| s.pcm.clone());
    for slot in 0..count {
        if let Some(pcm) = &engine {
            let (sound, stereo) = Sound::placed(pcm, [1.; 2], true, pcm.prompt_span());
            let handle = world.resource_mut::<Assets<Sound>>().add(sound);
            world.spawn((
                Voice::Engine(slot),
                stereo,
                AudioPlayer::<Sound>(handle),
                PlaybackSettings::ONCE.paused(),
            ));
        }
    }
    if let Some(pcm) = playback.samples[1].as_ref().and_then(|s| s.pcm.clone()) {
        let (sound, stereo) = Sound::placed(&pcm, [1.; 2], true, STEADY_SPAN);
        let handle = world.resource_mut::<Assets<Sound>>().add(sound);
        world.spawn((
            Voice::Skid,
            stereo,
            AudioPlayer::<Sound>(handle),
            PlaybackSettings::ONCE.paused(),
        ));
    }
    // Rain and thunder come from the pack too; a pack without them storms
    // silently.
    for (voice, index) in [
        (Voice::Rain, RAIN),
        (Voice::HeavyRain, RAIN + 1),
        (Voice::Thunder, THUNDER),
    ] {
        if let Some(sample) = &playback.samples[index] {
            world.spawn((
                voice,
                AudioPlayer::<Sound>(sample.handle.clone()),
                PlaybackSettings::LOOP.paused(),
            ));
        }
    }
    if let Some(sample) = &playback.samples[PIT] {
        world.spawn((
            Voice::Pit,
            AudioPlayer::<Sound>(sample.handle.clone()),
            PlaybackSettings::LOOP.paused(),
        ));
    }
    // The track's own sounds come from the pack like any optional cue, and
    // are silent until the first update places them.
    playback.ambience = world
        .get_resource::<reverserally_core::track::View>()
        .and_then(|view| view.asset.as_ref())
        .map(|track| Ambience::new(Soundscape::new(track, count), horn_seed()));
    if let Some(ambience) = &playback.ambience {
        let mut loaded = Vec::new();
        let mut load = |sound: Trackside| {
            let pcm = trackside_pcm(&directories, sound);
            if pcm.is_some() {
                loaded.push(NAMES[sound.index()]);
            }
            pcm
        };
        let mut spawn = |voice: Voice, pcm: Pcm, span: usize| {
            let (sound, stereo) = Sound::placed(&pcm, [0.; 2], true, span);
            let handle = world.resource_mut::<Assets<Sound>>().add(sound);
            world.spawn((
                voice,
                stereo,
                AudioPlayer::<Sound>(handle),
                PlaybackSettings::ONCE.paused(),
            ));
        };
        let mut beds = Vec::new();
        for bed in Bed::ALL {
            if ambience.has(bed)
                && let Some(pcm) = load(Trackside::Bed(bed))
            {
                // A crowd or a wood is heard from all around.
                spawn(Voice::Bed(bed), pcm.wide(), STEADY_SPAN);
                beds.push(format!("{bed:?}").to_lowercase());
            }
        }
        if let Some(rush) = load(Trackside::Rush) {
            let span = rush.prompt_span();
            spawn(Voice::Rush, rush, span);
        }
        if ambience.has(Bed::Murmur) {
            playback.gasp = load(Trackside::Gasp);
            playback.horn = load(Trackside::Horn);
            playback.yeah = load(Trackside::Yeah);
        }
        let audio = &mut world.non_send_mut::<Simulation>().log.manifest["audio"];
        audio["trackside"] = serde_json::json!(beds);
        if let Some(available) = audio["available"].as_array_mut() {
            available.extend(loaded.into_iter().map(Into::into));
        }
    }
    world.insert_resource(playback);
}

pub mod ambience;
mod observation;
pub mod offline;
pub mod placed;
pub mod soundscape;
pub mod spatial;
use ambience::{Ambience, Mixed, Moment};
use observation::{Surface, effect_gain, engine_pitch, skid_energy};
pub use placed::{Pcm, Placement};
pub use soundscape::Bed;
use soundscape::Soundscape;
use spatial::{Emitter, Heard, Lens, Listener, Picture, Taste};

/// A car as the microphone hears it, in renderer coordinates. Replay speed
/// scales how fast the scene moves, backwards included.
pub fn emitter(state: &reverserally_core::bridge::State, time_scale: f32) -> Emitter {
    let v = &state.values;
    Emitter {
        position: Vec3::new(v[0] as f32, v[1] as f32, -v[2] as f32),
        velocity: Vec3::new(v[3] as f32, v[4] as f32, -v[5] as f32) * time_scale,
    }
}

fn velocities(sim: &Simulation) -> Vec<Vec3> {
    sim.current.cars[..sim.current.count]
        .iter()
        .map(|car| emitter(car, 1.).velocity)
        .collect()
}

fn lap_counts(sim: &Simulation) -> Vec<usize> {
    sim.race.as_ref().map_or_else(Vec::new, |race| {
        race.racers.iter().map(|r| r.lap_ticks.len()).collect()
    })
}

fn finisher_count(sim: &Simulation) -> usize {
    sim.race.as_ref().map_or(0, |race| race.finish_order.len())
}

fn checkpoint_counts(sim: &Simulation) -> Vec<u64> {
    sim.race.as_ref().map_or_else(Vec::new, |race| {
        race.racers
            .iter()
            .map(|r| r.checkpoint_feedback.count)
            .collect()
    })
}

fn checkpoint_cue(
    race: &reverserally_core::race::Session,
    previous: &[u64],
    local_human: impl Fn(usize) -> bool,
) -> bool {
    race.racers
        .iter()
        .zip(previous)
        .enumerate()
        .any(|(slot, (racer, &before))| {
            local_human(slot) && racer.checkpoint_feedback.count > before
        })
}

fn session_clock(sim: &Simulation) -> Option<u64> {
    sim.race
        .as_ref()
        .and_then(reverserally_core::race::Session::time_remaining)
}

/// What a timed session's clock plays as it runs out: a ding as it shows
/// each of the last three seconds and the warning's low ding at zero.
fn clock_cue(before: Option<u64>, now: Option<u64>) -> Option<f32> {
    let (before, now) = (before?, now?);
    let shown = |ticks: u64| ticks.div_ceil(100);
    match shown(now) {
        0 if before > 0 => Some(WARNING_PITCH),
        1..=3 if shown(now) < shown(before) => Some(1.),
        _ => None,
    }
}

fn race_cues(
    race: &reverserally_core::race::Session,
    previous_laps: &[usize],
    previous_finishers: usize,
) -> (bool, bool) {
    let ding = race.finish_order.is_empty()
        && race
            .racers
            .iter()
            .zip(previous_laps)
            .any(|(racer, &before)| {
                racer.target_laps > 0
                    && before < racer.target_laps as usize - 1
                    && racer.lap_ticks.len() >= racer.target_laps as usize - 1
            });
    let cheer = previous_finishers == 0 && !race.finish_order.is_empty();
    (ding, cheer)
}

/// The lap callouts of one audio update. `has` tells which samples the pack
/// supplies; a fuel warning sounding in this update, `fuel_cue`, takes
/// priority over fastest lap and position calls.
fn lap_cues(
    race: &reverserally_core::race::Session,
    previous_laps: &[usize],
    local_human: impl Fn(usize) -> bool,
    has: impl Fn(usize) -> bool,
    fuel_cue: bool,
    called_positions: &mut [Option<usize>],
    mut emit: impl FnMut(usize),
) {
    if race.rally || race.qualifying {
        return;
    }
    for (slot, (racer, &before)) in race.racers.iter().zip(previous_laps).enumerate() {
        if !local_human(slot) || racer.lap_ticks.len() <= before {
            continue;
        }
        let gate_count = racer.gate_count();
        let first = racer
            .events
            .partition_point(|event| event.completed_laps as usize <= before);
        for crossing in racer.events[first..]
            .iter()
            .filter(|event| event.gate == gate_count)
        {
            let (fastest, position) = crossing_pace(race, slot, crossing, has(FASTEST_LAP));
            let completed = crossing.completed_laps as usize;
            let finished = completed == racer.lap_ticks.len() && race.finish_order.contains(&slot);
            let laps_left = laps_left_call(racer.target_laps, completed).filter(|&call| has(call));
            if finished {
                if fastest {
                    emit(FASTEST_LAP);
                }
                emit(if has(WIN) && race.finish_order.first() == Some(&slot) {
                    WIN
                } else {
                    FINISH
                });
            } else if let Some(call) = laps_left {
                // The laps left take the crossing, after any fuel warning.
                emit(call);
            } else if fuel_cue {
                // The fuel warning is the one call at this crossing.
            } else if fastest {
                emit(FASTEST_LAP);
            } else if called_positions[slot] != Some(position) {
                called_positions[slot] = Some(position);
                emit(FIRST_POSITION + position - 1);
            }
        }
    }
}

/// The call for a driver starting a lap with `completed` of `target` laps
/// done: the final lap or two to ten laps left.
fn laps_left_call(target: u32, completed: usize) -> Option<usize> {
    match (target as usize).checked_sub(completed)? {
        1 => Some(FINAL_LAP),
        left @ 2..=MOST_LAPS_LEFT => Some(LAPS_LEFT + left - 2),
        _ => None,
    }
}

fn penalty_counts(sim: &Simulation) -> Vec<usize> {
    sim.race.as_ref().map_or_else(Vec::new, |race| {
        race.racers.iter().map(|r| r.penalties.len()).collect()
    })
}

fn completions(sim: &Simulation) -> Vec<bool> {
    sim.race.as_ref().map_or_else(Vec::new, |race| {
        race.racers
            .iter()
            .map(reverserally_core::race::Race::complete)
            .collect()
    })
}

/// Calls for local drivers outside lap crossings: each missed-checkpoint
/// penalty by its length, and the end of a qualifying run.
fn driver_calls(
    race: &reverserally_core::race::Session,
    previous_penalties: &[usize],
    previous_completions: &[bool],
    local_human: impl Fn(usize) -> bool,
    mut emit: impl FnMut(usize),
) {
    for (slot, racer) in race.racers.iter().enumerate() {
        if !local_human(slot) {
            continue;
        }
        let before = previous_penalties
            .get(slot)
            .copied()
            .unwrap_or(racer.penalties.len());
        for count in before..racer.penalties.len() {
            emit(
                if count < reverserally_core::race::PENALTIES_BEFORE_REPEAT {
                    PENALTY
                } else {
                    REPEAT_PENALTY
                },
            );
        }
        if race.qualifying && racer.complete() && previous_completions.get(slot) == Some(&false) {
            emit(QUALIFYING_OVER);
        }
    }
}

fn crossing_pace(
    race: &reverserally_core::race::Session,
    slot: usize,
    crossing: &reverserally_core::race::GateEvent,
    check_fastest: bool,
) -> (bool, usize) {
    let completed = crossing.completed_laps as usize;
    let driver = &race.racers[slot];
    let ticks = driver.lap_ticks[completed - 1];
    let mut fastest = check_fastest
        && driver.best_lap_through(completed) == Some(ticks)
        && driver
            .best_lap_through(completed - 1)
            .is_none_or(|best| ticks < best);
    let mut position = 1;
    for (other_slot, other) in race.racers.iter().enumerate() {
        if other_slot == slot || other.dnf {
            continue;
        }
        let gates = other.events.partition_point(|event| {
            event
                .tick
                .cmp(&crossing.tick)
                .then_with(|| {
                    event
                        .crossing_fraction
                        .total_cmp(&crossing.crossing_fraction)
                })
                .then(other_slot.cmp(&slot))
                .is_lt()
        });
        let laps = gates
            .checked_sub(1)
            .map_or(0, |i| other.events[i].completed_laps as usize);
        // Lap-based HUD order breaks equal lap counts by the earlier crossing.
        position += usize::from(laps >= completed);
        fastest = fastest && other.best_lap_through(laps).is_none_or(|best| ticks < best);
    }
    (fastest, position)
}

pub fn cue(
    commands: &mut Commands,
    sample: &Option<Sample>,
    speed: f32,
    gain: f32,
    mix: &Mix,
    count: &mut usize,
) {
    let Some(sample) = sample else {
        return;
    };
    let voice = Voice::Effect {
        expires: mix.now() + Duration::from_secs_f32(sample.seconds / speed + 0.5),
        gain,
    };
    let volume = gain * mix.gain(voice);
    if volume <= 0. || *count >= MAX_EFFECTS {
        return;
    }
    commands.spawn((
        voice,
        AudioPlayer::<Sound>(sample.handle.clone()),
        PlaybackSettings::DESPAWN
            .with_speed(speed)
            .with_volume(Volume::Linear(volume)),
    ));
    *count += 1;
}

/// A field is released: every crowd is on its feet, and the stand heard
/// best answers with one great cheer from where it sits.
fn start_cheer(
    commands: &mut Commands,
    playback: &mut Playback,
    listener: Option<&Listener>,
    effects: &mut usize,
) {
    let Some(ambience) = &mut playback.ambience else {
        return;
    };
    ambience.roar();
    if let Some(listener) = listener
        && let Some(place) = ambience.loudest(listener)
    {
        let heard = listener.hear_place(place, Bed::Cheer.reach());
        placed_cue(
            commands,
            playback.yeah.as_ref(),
            [START_CHEER, 1.],
            true,
            heard.channels(),
            &playback.mix,
            effects,
        );
    }
}

/// An impact, or a crowd's gasp, horn or cheer, heard at `channels` at a
/// level and a playback speed. It is short, so its placement stays where it
/// happened.
pub fn placed_cue(
    commands: &mut Commands,
    pcm: Option<&Pcm>,
    [gain, speed]: [f32; 2],
    crowd: bool,
    channels: [f32; 2],
    mix: &Mix,
    count: &mut usize,
) {
    let Some(pcm) = pcm else {
        return;
    };
    let expires = mix.now() + Duration::from_secs_f32(pcm.seconds() / speed + 0.5);
    let voice = if crowd {
        Voice::Crowd { expires, gain }
    } else {
        Voice::Effect { expires, gain }
    };
    let volume = gain * mix.gain(voice);
    if volume <= 0. || *count >= MAX_EFFECTS {
        return;
    }
    let (sound, stereo) = Sound::placed(pcm, channels, false, STEADY_SPAN);
    let settings = PlaybackSettings::DESPAWN
        .with_volume(Volume::Linear(volume))
        .with_speed(speed);
    commands.queue(move |world: &mut World| {
        let handle = world.resource_mut::<Assets<Sound>>().add(sound);
        world.spawn((voice, stereo, AudioPlayer::<Sound>(handle), settings));
    });
    *count += 1;
}

/// What the camera shows, for the microphone's direction and range.
fn picture(camera: &Transform, projection: &Projection, aspect: f32) -> Picture {
    let lens = match projection {
        Projection::Perspective(lens) => Lens::Spreading(2. * (0.5 * lens.fov).tan()),
        Projection::Orthographic(lens) => Lens::Parallel(match lens.scaling_mode {
            ScalingMode::FixedVertical { viewport_height } => viewport_height * lens.scale,
            _ => lens.area.height(),
        }),
        Projection::Custom(_) => Picture::CHASE.lens,
    };
    Picture {
        eye: camera.translation,
        right: *camera.right(),
        aspect,
        lens,
    }
}

/// What scales placed engines with these levels so their summed power stays
/// within that of one engine at the microphone.
fn crowd_scale(gains: impl Iterator<Item = f32>) -> f32 {
    let power: f32 = gains
        .filter(|gain| gain.is_finite())
        .map(|gain| gain * gain)
        .sum();
    if power > PLACED_AI_ENGINES * PLACED_AI_ENGINES {
        PLACED_AI_ENGINES / power.sqrt()
    } else {
        1.
    }
}

/// The cars that carry a microphone. Drivers sharing a screen each carry
/// one, so all of them hear their own car. Otherwise it rides on the viewed
/// car.
fn riders(
    sim: &Simulation,
    viewed: usize,
    local_human: impl Fn(usize) -> bool,
    time_scale: f32,
) -> Vec<Emitter> {
    let count = sim.current.count;
    let mut slots: Vec<_> = (0..count)
        .filter(|&slot| {
            local_human(slot) && !sim.current.consumables[slot].waiting && !sim.left_track(slot)
        })
        .collect();
    if slots.len() < 2 {
        slots = vec![viewed.min(count.saturating_sub(1))];
    }
    slots
        .into_iter()
        .map(|slot| emitter(&sim.current.cars[slot], time_scale))
        .collect()
}

type Voices<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static Voice,
        &'static mut PlaybackSettings,
        Option<&'static mut AudioSink>,
        Option<&'static Stereo>,
    ),
>;

type Scene<'w, 's> = (
    Single<'w, 's, &'static Window>,
    Query<
        'w,
        's,
        (&'static Transform, &'static Projection),
        With<reverserally_core::render_shared::FollowCamera>,
    >,
    Option<Res<'w, reverserally_core::free_camera::FreeCamera>>,
    Option<Res<'w, reverserally_core::track::View>>,
    Option<Res<'w, reverserally_core::weather::Precipitation>>,
    Option<ResMut<'w, reverserally_core::particle_render::fireworks::Show>>,
);

pub fn update(
    mut commands: Commands,
    sim: NonSend<Simulation>,
    view: Res<ViewState>,
    presentation: (
        Res<Flow>,
        Res<reverserally_core::render_shared::CheckpointVisualEnabled>,
        Option<Res<reverserally_core::quit::Prompt>>,
    ),
    scene: Scene,
    mut playback: ResMut<Playback>,
    mut voices: Voices,
) {
    let (flow, checkpoint_feedback, quit) = presentation;
    let (window, camera, free, track, precipitation, fireworks) = scene;
    // Taken every update, so bursts and the cheer under a pause are not
    // heard late.
    let (pops, cheer) = fireworks.map_or_else(
        || (Vec::new(), false),
        |mut show| (show.take_pops(), show.take_cheer()),
    );
    // Snow falls silently: no rain hiss or thunder.
    let rain = if precipitation.is_some_and(|p| p.snow) {
        0.
    } else {
        sim.current.weather.rain
    };
    let (cars, water, impact, cell, material) = if let Some(w) = sim
        .bridge
        .sound_world()
        .filter(|_| !sim.rewinding() || sim.bridge.recorded_sound.is_none())
    {
        (
            &w.cars,
            w.water,
            w.impact,
            w.drawing.cell,
            Surface::Paged(&w.material),
        )
    } else if let (Some(w), Some(t)) = (&sim.bridge.recorded_sound, &sim.bridge.terrain) {
        (&w.cars, w.water, w.impact, w.cell, Surface::Flat(&t.cells))
    } else {
        return;
    };
    let time_scale = sim.playback.as_ref().map_or(1., |p| p.speed as f32);
    let replay_speed = time_scale.abs();
    let fuel_warnings = reverserally_core::render_shared::session_fuel_warnings(&sim);
    let reset = playback.generation != sim.bridge.generation
        || sim.bridge.tick < playback.tick
        || sim.bridge.tick > playback.tick + 16;
    if reset {
        playback.generation = sim.bridge.generation;
        playback.tick = sim.bridge.tick;
        playback.impact = impact;
        playback.velocities = velocities(&sim);
        playback.laps = lap_counts(&sim);
        playback.penalties = penalty_counts(&sim);
        playback.completions = completions(&sim);
        playback.checkpoint_warnings = checkpoint_counts(&sim);
        playback.fuel_warnings.clone_from(&fuel_warnings);
        playback.clock = session_clock(&sim);
        playback.called_positions = [None; reverserally_core::bridge::MAX_PLAYERS];
        playback.announcer.clear();
        playback.finishers = finisher_count(&sim);
        if flow.phase != Phase::Countdown
            && !(flow.phase == Phase::Racing && playback.phase == Some(Phase::Preparing))
        {
            playback.phase = None;
            playback.lights = 0;
        }
    }
    // Forward playback can auto-pause on the same frame as its last crossing.
    // A manual seek aligns the previous and current observations instead.
    let replay_ended = sim.playback.as_ref().is_some_and(|p| {
        p.paused
            && p.speed > 0.
            && p.reader.tick == p.reader.ticks
            && sim.previous.source_tick < sim.current.source_tick
            && !sim.replay_seeking()
    });
    let sound_paused = flow.race_skip.is_some()
        || (view.sound_paused() && !flow.phase.pre_race() && !replay_ended)
        || quit.as_ref().is_some_and(|prompt| prompt.blocking());
    let attended = view.attended(&window);
    let paused = !attended
        || view.debug_paused
        || sound_paused
        || replay_ended
        || sim.failed
        || sim.finished
        || (sim.playback.is_none() && !flow.phase.pre_race() && flow.phase != Phase::Racing);
    let cancel_effects = reset
        || view.debug_paused
        || !attended
        || sound_paused
        || sim.failed
        || (sim.playback.is_none() && matches!(flow.phase, Phase::Briefing | Phase::Paused));
    let local_human = |slot| sim.local_human(slot);
    let pit_active = !sim.reverse_playback()
        && !sim.replay_seeking()
        && (0..sim.current.count).any(|slot| local_human(slot) && sim.current.servicing[slot]);
    // The camera turns the stereo field and sets how far the microphones
    // hear; last frame's pose is close enough. The replay drone carries a
    // microphone of its own, heard more the lower it flies.
    let aspect = window.width() / window.height().max(1.);
    let picture = camera
        .iter()
        .next()
        .map_or(Picture::CHASE, |(camera, lens)| {
            picture(camera, lens, aspect)
        });
    let mut drone_height = 0.;
    let listener = playback.mix.spatial.then(|| {
        let taste = playback.mix.taste;
        let cars = riders(&sim, view.follow_player, local_human, time_scale);
        let Some(velocity) = free.and_then(|free| free.velocity()) else {
            return Listener::riding(cars, &picture, taste);
        };
        let eye = picture.eye;
        let ground = track
            .and_then(|track| track.asset.as_ref().map(|a| a.height(eye.x, -eye.z)))
            .or(cars.first().map(|car| car.position.y))
            .unwrap_or(eye.y);
        drone_height = eye.y - ground;
        Listener::flying(cars, &picture, velocity, drone_height, taste)
    });
    // Without 3D sound the trackside is still heard from the viewed car, in
    // the middle and at the distances as designed.
    let centred = (listener.is_none() && playback.ambience.is_some()).then(|| {
        let cars = riders(&sim, view.follow_player, local_human, time_scale);
        let taste = Taste {
            width: 0.,
            falloff: 1.,
            doppler: 0.,
        };
        Listener::riding(cars, &picture, taste)
    });
    // Crowds and the ear follow session time, so pause, seek and replay
    // speed carry them along. A reset has already aligned the ticks.
    let moment = if paused {
        0.
    } else {
        sim.bridge.tick.saturating_sub(playback.tick) as f32 / TICKS_PER_SECOND
    };
    // No session time passes while a field waits for its start, so the
    // stands rise to its lights by the clock on the wall.
    let now = playback.mix.now();
    let since = playback
        .heard_at
        .replace(now)
        .map_or(0., |then| now.duration_since(then).as_secs_f32().min(0.25));
    let waiting = if !paused && moment == 0. && flow.phase.pre_race() {
        since
    } else {
        0.
    };
    let mixed = match (
        &mut playback.ambience,
        listener.as_ref().or(centred.as_ref()),
    ) {
        (Some(ambience), Some(listener)) => {
            if reset {
                ambience.reset();
            }
            let driving: Vec<_> = (0..sim.current.count)
                .filter(|&slot| !sim.current.consumables[slot].waiting && !sim.left_track(slot))
                .map(|slot| emitter(&sim.current.cars[slot], time_scale))
                .collect();
            ambience.hear(&Moment {
                listener,
                cars: &driving,
                drone_height,
                seconds: moment,
                waiting,
                held: flow.phase.pre_race(),
                rain: sim.current.weather.rain,
                night: sim.light().headlights,
                lights: if flow.phase == Phase::Countdown {
                    flow.lit_lights() > 0
                } else {
                    reverserally_core::wave_start::lights(&sim)
                        .is_some_and(|lights| lights.lit > 0 && !lights.go)
                },
            })
        }
        _ => Mixed::default(),
    };
    let heard: [Heard; reverserally_core::bridge::MAX_PLAYERS] = std::array::from_fn(|slot| {
        listener.as_ref().map_or(Heard::DIRECT, |listener| {
            listener.hear(emitter(&sim.current.cars[slot], time_scale))
        })
    });
    let ai_engines = crowd_scale(
        (0..sim.current.count.min(cars.len()))
            .filter(|&slot| {
                sim.bridge.ai[slot]
                    && !sim.current.consumables[slot].waiting
                    && !sim.left_track(slot)
            })
            .map(|slot| heard[slot].gain),
    );
    let skid_energies = cars
        .iter()
        .enumerate()
        .filter(|(slot, _)| !sim.left_track(*slot))
        .map(|(slot, car)| {
            let energy = skid_energy(
                car,
                &sim.previous.cars[slot].values,
                cars.len(),
                cell,
                material,
            );
            (slot, energy)
        });
    // Placed skids carry their level per ear; the unplaced mix keeps one level.
    let (skid, skid_channels) = if listener.is_some() {
        let channels = playback.mix.placed_skid(
            skid_energies
                .map(|(slot, energy)| (energy, sim.bridge.ai[slot], heard[slot].channels())),
        );
        (1., channels)
    } else {
        let energy = skid_energies.fold([0.; 2], |mut energy, (slot, car)| {
            energy[usize::from(sim.bridge.ai[slot])] += car;
            energy
        });
        (playback.mix.skid_gain(energy), [1.; 2])
    };
    let mut effects = 0;
    for (entity, voice, mut settings, sink, stereo) in &mut voices {
        let paused = paused || (matches!(voice, Voice::Pit) && !pit_active);
        let mut channels = [1.; 2];
        let (speed, volume) = match *voice {
            Voice::Rain => (1., rain_layers(rain)[0]),
            Voice::HeavyRain => (1., rain_layers(rain)[1]),
            Voice::Thunder => (1., thunder_gain(rain)),
            Voice::Effect { expires, gain } | Voice::Crowd { expires, gain } => {
                if cancel_effects || now >= expires {
                    commands.entity(entity).despawn();
                    continue;
                }
                effects += 1;
                settings.volume = Volume::Linear(gain * playback.mix.gain(*voice));
                if let Some(mut sink) = sink {
                    sink.set_volume(settings.volume);
                }
                continue;
            }
            Voice::Engine(slot) => {
                let car = &cars[slot];
                let heard = heard[slot];
                channels = heard.channels();
                // GR1 observes the start of the tick,
                // before throttle/braking, tyre forces and position integration.
                (
                    engine_pitch(
                        sim.previous.cars[slot].values()[18] as f32,
                        car.param(0xa8),
                        (sim.previous.cars[slot].values()[1] as f32) < water,
                    ) * replay_speed
                        * heard.pitch,
                    if sim.current.consumables[slot].waiting || sim.left_track(slot) {
                        0.
                    } else if !sim.bridge.ai[slot] {
                        1.
                    } else if listener.is_some() {
                        // Distance sets an AI car's level once it is placed.
                        ai_engines * playback.mix.ai
                    } else {
                        UNPLACED_AI_ENGINE * playback.mix.ai
                    },
                )
            }
            Voice::Skid => {
                channels = skid_channels;
                (1., if sim.bridge.tick == 0 { 0. } else { skid })
            }
            Voice::Pit => (1., 1.),
            Voice::Bed(bed) => {
                channels = mixed.beds[bed as usize];
                (1., 1.)
            }
            Voice::Rush => {
                channels = mixed.rush;
                (mixed.rush_speed, 1.)
            }
        };
        if let Some(stereo) = stereo {
            stereo.0.set(channels);
        }
        settings.speed = speed;
        settings.volume = Volume::Linear(volume * playback.mix.gain(*voice));
        settings.paused = paused;
        if let Some(mut sink) = sink {
            sink.set_speed(speed);
            sink.set_volume(settings.volume);
            if paused {
                sink.pause();
            } else {
                sink.play();
            }
        }
    }
    if attended && !view.debug_paused && !sound_paused && !sim.failed {
        // An air horn in a stand within earshot, from where it sits.
        if let (Some((place, loud, pitch)), Some(listener)) =
            (mixed.horn, listener.as_ref().or(centred.as_ref()))
        {
            let heard = listener.hear_place(place, Bed::Cheer.reach());
            placed_cue(
                &mut commands,
                playback.horn.as_ref(),
                [loud, pitch],
                true,
                heard.channels(),
                &playback.mix,
                &mut effects,
            );
        }
        // A champion's fireworks open with a cheer, and each firework pops
        // where it bursts, carrying across the track.
        if !cancel_effects {
            if cheer {
                cue(
                    &mut commands,
                    &playback.samples[4],
                    1.,
                    1.,
                    &playback.mix,
                    &mut effects,
                );
            }
            for pop in pops {
                let channels = listener
                    .as_ref()
                    .or(centred.as_ref())
                    .map_or([1.; 2], |listener| {
                        listener.hear_place(pop.position, POP_RANGE).channels()
                    });
                placed_cue(
                    &mut commands,
                    playback.pop.as_ref(),
                    [POP_GAIN, pop.pitch],
                    false,
                    channels,
                    &playback.mix,
                    &mut effects,
                );
            }
        }
        let new_confirmed_tick = sim.bridge.tick > playback.tick && !sim.reverse_playback();
        if new_confirmed_tick
            && !paused
            && (0..sim.current.count).any(|slot| {
                local_human(slot)
                    && playback.servicing[slot]
                    && !sim.current.servicing[slot]
                    && !sim
                        .race
                        .as_ref()
                        .is_some_and(|race| race.racers[slot].ended())
            })
        {
            cue(
                &mut commands,
                &playback.samples[PIT_RELEASE],
                1.,
                1.,
                &playback.mix,
                &mut effects,
            );
        }
        let lights = flow.lit_lights();
        if flow.phase == Phase::Countdown && lights > playback.lights {
            cue(
                &mut commands,
                &playback.samples[3],
                COUNTDOWN_PITCH,
                1.,
                &playback.mix,
                &mut effects,
            );
        }
        if matches!(playback.phase, Some(Phase::Countdown | Phase::Preparing))
            && flow.phase == Phase::Racing
        {
            start_cheer(
                &mut commands,
                &mut playback,
                listener.as_ref().or(centred.as_ref()),
                &mut effects,
            );
            cue(
                &mut commands,
                &playback.samples[3],
                GO_PITCH,
                1.,
                &playback.mix,
                &mut effects,
            );
        }
        if sim.bridge.tick != playback.tick && !reset {
            if flow.phase == Phase::Racing {
                let lights = reverserally_core::wave_start::lights(&sim);
                let release = reverserally_core::wave_start::release(&sim);
                if let Some(pitch) = wave_cue(&playback, lights, release) {
                    if pitch == GO_PITCH {
                        start_cheer(
                            &mut commands,
                            &mut playback,
                            listener.as_ref().or(centred.as_ref()),
                            &mut effects,
                        );
                    }
                    cue(
                        &mut commands,
                        &playback.samples[3],
                        pitch,
                        1.,
                        &playback.mix,
                        &mut effects,
                    );
                }
            }
            let impact_delta = (impact - playback.impact).max(0.);
            if impact_delta > 1. {
                let gain = effect_gain(impact_delta);
                let position = spatial::impact_position(
                    playback
                        .velocities
                        .iter()
                        .copied()
                        .zip(sim.current.cars.iter().map(|car| emitter(car, 1.))),
                    sim.bridge.tick - playback.tick,
                );
                // The crowd that saw a hard hit gasps, from where it sits.
                let Playback {
                    ambience,
                    gasp,
                    gasped,
                    mix,
                    ..
                } = &mut *playback;
                if gain >= GASP_IMPACT
                    && gasped.is_none_or(|last| sim.bridge.tick.abs_diff(last) >= GASP_GAP)
                    && let (Some(ambience), Some(listener), Some(position)) =
                        (ambience, listener.as_ref().or(centred.as_ref()), position)
                    && let Some((place, loud)) = ambience.gasp(position)
                {
                    *gasped = Some(sim.bridge.tick);
                    let heard = listener.hear_place(place, Bed::Cheer.reach());
                    placed_cue(
                        &mut commands,
                        gasp.as_ref(),
                        [loud * (0.5 + 0.5 * gain), 1.],
                        true,
                        heard.channels(),
                        mix,
                        &mut effects,
                    );
                }
                if let Some(listener) = &listener {
                    let heard = position.map_or(Heard::DIRECT, |position| {
                        listener.hear(Emitter {
                            position,
                            velocity: Vec3::ZERO,
                        })
                    });
                    placed_cue(
                        &mut commands,
                        playback.samples[DAMAGE]
                            .as_ref()
                            .and_then(|sample| sample.pcm.as_ref()),
                        [gain, 1.],
                        false,
                        heard.channels(),
                        &playback.mix,
                        &mut effects,
                    );
                } else {
                    cue(
                        &mut commands,
                        &playback.samples[DAMAGE],
                        1.,
                        gain,
                        &playback.mix,
                        &mut effects,
                    );
                }
            }
            if let Some(race) = &sim.race {
                let fuel_cue = fuel_warnings
                    .iter()
                    .zip(&playback.fuel_warnings)
                    .enumerate()
                    .any(|(slot, (&warning, &before))| local_human(slot) && warning && !before);
                if fuel_cue {
                    let (sample, pitch) = if playback.samples[5].is_some() {
                        (5, 1.)
                    } else {
                        (3, WARNING_PITCH)
                    };
                    playback.announcer.push(sample, pitch, now);
                }
                let mut penalty_called = false;
                if new_confirmed_tick {
                    let Playback {
                        penalties,
                        completions,
                        announcer,
                        samples,
                        ..
                    } = &mut *playback;
                    driver_calls(race, penalties, completions, local_human, |sample| {
                        if samples[sample].is_some() {
                            penalty_called |= matches!(sample, PENALTY | REPEAT_PENALTY);
                            announcer.push(sample, 1., now);
                        }
                    });
                }
                // A penalty call says what the missed-checkpoint ding would.
                if checkpoint_feedback.0
                    && !penalty_called
                    && checkpoint_cue(race, &playback.checkpoint_warnings, local_human)
                    && (!fuel_cue || playback.samples[5].is_some())
                {
                    playback.announcer.push(3, WARNING_PITCH, now);
                }
                if let Some(pitch) = clock_cue(playback.clock, race.time_remaining()) {
                    cue(
                        &mut commands,
                        &playback.samples[3],
                        pitch,
                        1.,
                        &playback.mix,
                        &mut effects,
                    );
                }
                let (ding, cheer) = race_cues(race, &playback.laps, playback.finishers);
                // A pack crossing the line together would otherwise ding
                // for seconds; overlapping dings are fine.
                if ding {
                    cue(
                        &mut commands,
                        &playback.samples[3],
                        1.,
                        1.,
                        &playback.mix,
                        &mut effects,
                    );
                }
                if cheer {
                    if let Some(ambience) = &mut playback.ambience {
                        ambience.roar();
                    }
                    cue(
                        &mut commands,
                        &playback.samples[4],
                        1.,
                        1.,
                        &playback.mix,
                        &mut effects,
                    );
                }
                if new_confirmed_tick {
                    let Playback {
                        laps,
                        called_positions,
                        announcer,
                        samples,
                        ..
                    } = &mut *playback;
                    lap_cues(
                        race,
                        laps,
                        local_human,
                        |sample| samples[sample].is_some(),
                        fuel_cue,
                        called_positions,
                        |sample| announcer.push(sample, 1., now),
                    );
                }
                let Playback {
                    announcer,
                    samples,
                    mix,
                    ..
                } = &mut *playback;
                announcer.play(&mut commands, samples, mix, &mut effects, now);
            }
        }
    }
    playback.phase = Some(flow.phase);
    playback.lights = flow.lit_lights();
    if flow.phase == Phase::Racing {
        playback.wave_lights = reverserally_core::wave_start::lights(&sim);
        playback.wave_release = reverserally_core::wave_start::release(&sim);
    }
    playback.laps = lap_counts(&sim);
    playback.penalties = penalty_counts(&sim);
    playback.completions = completions(&sim);
    playback.checkpoint_warnings = checkpoint_counts(&sim);
    playback.fuel_warnings = fuel_warnings;
    playback.clock = session_clock(&sim);
    playback.finishers = finisher_count(&sim);
    playback.servicing = sim.current.servicing;
    playback.tick = sim.bridge.tick;
    playback.impact = impact;
    playback.velocities = velocities(&sim);
}

/// A trackside sound, which the pack supplies like any optional cue; see
/// assets/sounds/README.md.
#[derive(Clone, Copy)]
pub enum Trackside {
    Bed(Bed),
    Rush,
    Gasp,
    Horn,
    Yeah,
}

impl Trackside {
    /// Its sample's index in `NAMES`.
    pub fn index(self) -> usize {
        TRACKSIDE
            + match self {
                Self::Bed(bed) => bed as usize,
                Self::Rush => Bed::ALL.len(),
                Self::Gasp => Bed::ALL.len() + 1,
                Self::Horn => Bed::ALL.len() + 2,
                Self::Yeah => Bed::ALL.len() + 3,
            }
    }
}

/// The pack's sample for a trackside sound, decoded once for the session.
/// A pack without it leaves that sound silent.
fn trackside_pcm(directories: &[std::path::PathBuf], sound: Trackside) -> Option<Pcm> {
    let index = sound.index();
    let path = reverserally_engine::recording::sound_sample_path(directories, NAMES[index]);
    if path.try_exists().is_ok_and(|exists| !exists) {
        return None;
    }
    match read_sample(&path, index) {
        Ok((source, _)) => Some(Pcm::decode(&source)),
        Err(error) => {
            eprintln!("Sound unavailable ({}): {error:#}", path.display());
            None
        }
    }
}

/// What makes this session's horns its own. Tests hear the same ones.
fn horn_seed() -> u64 {
    if reverserally_engine::test_mode::enabled() {
        return 0;
    }
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_nanos() as u64)
}

fn rain_gain(rain: f32) -> f32 {
    rain * (0.45 + rain * 0.5)
}

fn rain_layers(rain: f32) -> [f32; 2] {
    let heavy = ((rain - 0.55) / 0.45).clamp(0., 1.);
    // The two rain loops are mastered at different levels (assets/sounds/RR/README.md).
    [
        8. * rain_gain(rain) * (1. - heavy).sqrt(),
        3.2 * rain_gain(rain) * heavy.sqrt(),
    ]
}

fn thunder_gain(rain: f32) -> f32 {
    // Fade distant thunder in only at storm intensity, without a preset switch.
    ((rain - 0.7) / 0.3).clamp(0., 1.) * 0.85
}

fn noise(seed: &mut u32) -> f32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 17;
    *seed ^= *seed << 5;
    *seed as f32 / u32::MAX as f32 * 2. - 1.
}

fn generated_source(seconds: u32, mut sample: impl FnMut(f32) -> f32) -> AudioSource {
    let mut bytes = Cursor::new(Vec::new());
    {
        let mut wav = hound::WavWriter::new(
            &mut bytes,
            hound::WavSpec {
                channels: 1,
                sample_rate: 22050,
                bits_per_sample: 16,
                sample_format: hound::SampleFormat::Int,
            },
        )
        .expect("valid generated WAV format");
        for i in 0..seconds * 22050 {
            wav.write_sample((sample(i as f32 / 22050.).clamp(-0.98, 0.98) * 32767.) as i16)
                .unwrap();
        }
        wav.finalize().unwrap();
    }
    AudioSource {
        bytes: bytes.into_inner().into(),
    }
}

/// A firework's burst: one sharp pressure pulse and a short burst of noise that
/// darkens as it dies. It carries no tone, which would ring like a bell, and
/// little bass, which would land as a thud. Generated in code, so it needs
/// no sound pack.
fn pop_source() -> AudioSource {
    const PULSE: f32 = 0.006;
    let mut seed = 0x51f0_7c2bu32;
    let (mut soft, mut body, mut rumble) = (0., 0., 0.);
    generated_source(1, |time| {
        let noise = noise(&mut seed);
        // The blast rises at once, falls through zero and snaps back.
        let pulse = if time < PULSE {
            1. - 2. * time / PULSE
        } else {
            0.
        };
        soft += (pulse - soft) * 0.5;
        body += (noise - body) * (0.05 + 0.09 * (-time * 25.).exp());
        rumble += (body - rumble) * 0.02;
        let level = (-time * 24.).exp() + 0.3 * (-time * 7.).exp();
        // The last tenth fades out, so the sample ends in silence.
        let close = ((1. - time) / 0.1).min(1.);
        (soft * 0.4 + (body - rumble) * 1.9 * level) * close
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A mono 22,050 Hz WAV of `seconds` from a sample at each time.
    fn pcm(source: &AudioSource) -> Vec<f32> {
        hound::WavReader::new(Cursor::new(&source.bytes))
            .unwrap()
            .samples::<i16>()
            .map(|s| f32::from(s.unwrap()) / 32767.)
            .collect()
    }

    #[test]
    fn announcer_plays_calls_one_at_a_time_in_order_and_drops_stale_ones() {
        let mut samples: [Option<Sample>; NAMES.len()] = [const { None }; NAMES.len()];
        for (index, seconds) in [(3, 0.5), (5, 1.)] {
            samples[index] = Some(Sample {
                handle: Handle::default(),
                seconds,
                pcm: None,
            });
        }
        let mix = Mix::new(100, &reverserally_engine::settings::Sound::default());
        let mut world = World::new();
        let mut effects = 0;
        let mut announcer = Announcer::default();
        let mut play = |announcer: &mut Announcer, at: Instant| {
            announcer.play(&mut world.commands(), &samples, &mix, &mut effects, at);
            world.flush();
            effects
        };
        let start = Instant::now();
        let after = |seconds: f32| start + Duration::from_secs_f32(seconds);
        announcer.push(5, 1., start);
        announcer.push(3, 2., start);
        // A pack without the sample stays silent and takes no turn.
        announcer.push(FASTEST_LAP, 1., start);
        announcer.push(3, 1., start);
        assert_eq!(play(&mut announcer, start), 1);
        assert_eq!(
            play(&mut announcer, after(1.1)),
            1,
            "the first call still talks"
        );
        assert_eq!(play(&mut announcer, after(1.2)), 2);
        // At double speed the half-second ding ends after a quarter second.
        assert_eq!(play(&mut announcer, after(1.5)), 2);
        assert_eq!(play(&mut announcer, after(1.6)), 3);
        assert!(announcer.queue.is_empty());
        announcer.push(3, 1., after(2.));
        assert_eq!(
            play(&mut announcer, after(5.5)),
            3,
            "stale calls are dropped"
        );
        announcer.push(3, 1., after(6.));
        announcer.clear();
        assert_eq!(play(&mut announcer, after(6.)), 3);
    }

    #[test]
    fn rain_layers_crossfade_and_bundled_loops_decode_without_clipping() {
        assert_eq!(rain_layers(0.), [0.; 2]);
        assert_eq!(rain_layers(0.55), [8. * rain_gain(0.55), 0.]);
        assert_eq!(rain_layers(1.), [0., 3.2 * rain_gain(1.)]);
        for rain in [0.6, 0.8, 0.95] {
            let [soft, heavy] = rain_layers(rain);
            assert!(
                ((soft / 8.).powi(2) + (heavy / 3.2).powi(2) - rain_gain(rain).powi(2)).abs()
                    < 1e-6
            );
        }
        let energies = [false, true].map(|heavy| {
            let source = rain_source(heavy);
            let expected_frames = if heavy { 57856 } else { 49664 };
            let seconds =
                reverserally_engine::assets::sounds::validate_sample(&source.bytes).unwrap();
            assert!((seconds - expected_frames as f32 / 22050.).abs() < 1e-6);
            let samples = pcm(&source);
            assert_eq!(samples.len(), expected_frames);
            assert!(samples.iter().all(|s| s.abs() < 0.95));
            samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32
        });
        assert!(energies[1] > energies[0] * 2.);
    }

    #[test]
    fn original_pitch_tracks_drivetrain_gearing_reverse_and_water() {
        let idle = engine_pitch(0., 20., false);
        assert_eq!(idle, 25000. / 22050.);
        assert_eq!(engine_pitch(20., 20., false), 65000. / 22050.);
        assert_eq!(
            engine_pitch(-20., 20., false),
            engine_pitch(20., 20., false)
        );
        assert_eq!(engine_pitch(20., 40., false), engine_pitch(20., 20., true));
        assert_eq!(engine_pitch(f32::NAN, 20., false), 1.);
    }
    #[test]
    fn original_effect_gain_is_bounded_and_uses_impact_even_with_damage_off() {
        assert!(effect_gain(0.) < 0.0001);
        assert!((effect_gain(1e6) - 0.1).abs() < 1e-6);
        assert_eq!(effect_gain(1e8), 1.);
        assert_eq!(effect_gain(f32::MAX), 1.);
    }
    #[test]
    fn malformed_and_empty_wavs_are_rejected_before_playback() {
        let dir = std::env::temp_dir().join(format!("sound-wav-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("bad.wav");
        std::fs::write(&path, b"not a wav").unwrap();
        assert!(read_sample(&path, 0).is_err());
        let spec = hound::WavSpec {
            channels: 1,
            sample_rate: 22050,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        hound::WavWriter::create(&path, spec)
            .unwrap()
            .finalize()
            .unwrap();
        assert!(read_sample(&path, 0).is_err());
        let mut writer = hound::WavWriter::create(&path, spec).unwrap();
        for _ in 0..2205 {
            writer.write_sample(12_i16).unwrap();
        }
        writer.finalize().unwrap();
        let (source, seconds) = read_sample(&path, 0).unwrap();
        use bevy::audio::Decodable;
        assert!(source.decoder().next().is_some());
        assert!((seconds - 0.1).abs() < 1e-6);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// The RR pack's copy of a rain loop.
    fn rain_source(heavy: bool) -> AudioSource {
        let name = NAMES[RAIN + usize::from(heavy)];
        AudioSource {
            bytes: std::fs::read(
                std::path::PathBuf::from(env!("GAME_ROOT"))
                    .join(format!("assets/sounds/RR/{name}.wav")),
            )
            .unwrap()
            .into(),
        }
    }
}
