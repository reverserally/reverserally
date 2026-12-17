//! Audio-only pass over the very same fractional replay frames as the PNG pass.
use super::{Capture, Frame, Shot};
use anyhow::{Context, Result, ensure};
use bevy::{ecs::system::RunSystemOnce, prelude::*};
use reverserally_audio::{self as audio, offline};
use reverserally_core::{
    self as core,
    free_camera::FreeCamera,
    race_flow::{COUNTDOWN_DURATION, Flow},
    render_shared::{FollowCamera, ViewState},
    simulation::Simulation,
};
use reverserally_engine::{file_publish, profiles, recording::Reader, settings};
use reverserally_render::render;
use std::{
    fs,
    io::{BufWriter, Seek, Write},
    path::Path,
};

pub fn export(input: &Capture, fps: u32, sounds: Option<&Path>, countdown: bool) -> Result<()> {
    let output = &input.output;
    let preset = input.settings.as_deref();
    ensure!(
        !output.try_exists()?,
        "Output already exists: {}",
        output.display()
    );
    let (shot, mut args) = input.load(None, None)?;
    // No terrain textures or distant scenery are needed for listening.
    args.terrain_reconstruction = false;
    args.outside_world = false;
    if let Some(path) = preset {
        args.preferences.sound = settings::read(path)?.sound;
    }
    args.unmute = true;
    args.sound_volume = args.preferences.sound.volume;
    let pack = args.preferences.sound.pack.clone();
    let (selected, base) = match sounds {
        Some(path) => (Some(path), Path::new(".")),
        None => (
            pack.as_deref(),
            preset.and_then(Path::parent).unwrap_or(Path::new(".")),
        ),
    };
    args.select_sound_pack(selected, base);
    if selected.is_some() {
        audio::validate_pack(&args.sounds_dir)?;
    }
    let mut reference = Reader::open_verified(&input.replay)?;
    let (mut sim, args, track) = core::prepare_session(args)?;
    shot.validate_replay(&sim)?;
    if countdown {
        let go = (COUNTDOWN_DURATION * f64::from(fps) - 1e-9).ceil() as usize;
        ensure!(
            shot.frames.len() > go && shot.frames[..go].iter().all(|f| f.tick == 0.),
            "Countdown needs 2.1 seconds at tick zero followed by a launch frame"
        );
    }
    // Start cleanly even for an edit a few ticks into an existing race.
    shot.frames[0].seek(&mut sim)?;
    let mut world = World::new();
    world.init_resource::<Assets<Image>>();
    if let Some(track) = &track {
        world.insert_resource(core::weather::Precipitation::for_track(track));
    }
    render::lifecycle::prepare_presentation(&mut world, sim, &args, track)?;
    ensure!(
        world.resource::<audio::Playback>().samples[..audio::REQUIRED_NAMES.len()]
            .iter()
            .all(Option::is_some),
        "Incomplete sound pack. Stage the game assets or pass --sounds-dir"
    );
    world.spawn(Window {
        resolution: (shot.width, shot.height).into(),
        focused: true,
        ..default()
    });
    world.spawn((FollowCamera, Transform::default(), Projection::default()));
    world.spawn((render::Readout, Text::default()));
    world.resource_mut::<ViewState>().follow_player = shot.slot;
    if countdown {
        world.resource_mut::<Flow>().begin_resume();
    }

    let stage = output.with_file_name(format!(".director-{}.wav.partial", profiles::new_id()));
    let file = fs::File::create_new(&stage)?;
    let result = (|| {
        let mut writer = BufWriter::new(file);
        write_shot(&mut world, &mut reference, &shot, fps, &mut writer)?;
        writer.flush()?;
        writer.get_ref().sync_all()?;
        drop(writer);
        file_publish::create(&stage, output).context("Publish replay WAV")
    })();
    let _ = fs::remove_file(stage);
    result
}

fn write_shot(
    world: &mut World,
    reference: &mut Reader,
    shot: &Shot,
    fps: u32,
    writer: impl Write + Seek,
) -> Result<()> {
    let mut device = offline::Output::default();
    let mut wav = hound::WavWriter::new(
        writer,
        hound::WavSpec {
            channels: 2,
            sample_rate: offline::RATE,
            bits_per_sample: 32,
            sample_format: hound::SampleFormat::Float,
        },
    )?;
    let boundary =
        |n: usize| (n as u64 * u64::from(offline::RATE) + u64::from(fps / 2)) / u64::from(fps);
    ensure!(
        boundary(shot.frames.len()) * 8 + 128 <= u64::from(u32::MAX),
        "Shot exceeds RIFF size limit"
    );
    let mut buffer = Vec::new();
    for (i, frame) in shot.frames.iter().enumerate() {
        let (speed, velocity) = motion(&shot.frames, i, fps);
        if shot.camera.is_none() {
            world
                .resource_mut::<FreeCamera>()
                .set_moving_pose(frame.camera()?, velocity);
        }
        let before = {
            let mut sim = world.non_send_mut::<Simulation>();
            let playback = sim.playback.as_mut().context("Missing replay")?;
            playback.speed = speed;
            playback.paused = false;
            frame.seek(&mut sim)?
        };
        if i > 0 {
            world
                .resource_mut::<Flow>()
                .update(1. / f64::from(fps), true, false);
        }
        world
            .run_system_once(render::display)
            .map_err(|e| anyhow::anyhow!("Position microphone: {e:?}"))?;
        buffer.resize(2 * (boundary(i + 1) - boundary(i)) as usize, 0.);
        device.render(world, &mut buffer)?;
        for &sample in &buffer {
            wav.write_sample(sample)?;
        }
        frame.verify(world, reference, before)?;
    }
    wav.finalize()?;
    Ok(())
}

fn motion(frames: &[Frame], i: usize, fps: u32) -> (f64, Vec3) {
    // Use timeline time for the flying microphone and signed source time for
    // the cars. A cut is not a supersonic flight, and the grid idles at 1x.
    let a = &frames[i.saturating_sub(1)];
    let b = &frames[i.max(1).min(frames.len() - 1)];
    let delta = b.tick - a.tick;
    let rate = delta * f64::from(fps) / 100.;
    let speed = if delta.abs() > 16. || rate.abs() < 0.001 {
        1.
    } else {
        rate
    };
    let velocity = match (a.eye, b.eye) {
        (Some(a), Some(b)) => (Vec3::from(b) - Vec3::from(a)) * fps as f32,
        _ => Vec3::ZERO,
    };
    (
        speed,
        if velocity.length() < 343. {
            velocity
        } else {
            Vec3::ZERO
        },
    )
}
