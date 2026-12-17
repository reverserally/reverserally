//! Run the race audio system against a pull-driven rodio output instead of a device.
use super::{Playback, Sound, Voice, update};
use anyhow::{Context, Result, ensure};
use bevy::{
    audio::{AudioSinkPlayback, Decodable, PlaybackMode},
    ecs::system::RunSystemOnce,
    prelude::*,
};
use rodio::{Player, Source, mixer};
use std::time::{Duration, Instant};

pub const RATE: u32 = 48_000;

pub struct Output {
    mixer: mixer::Mixer,
    source: mixer::MixerSource,
    start: Instant,
    frames: u64,
}

impl Default for Output {
    fn default() -> Self {
        let (mixer, source) = mixer::mixer(2.try_into().unwrap(), RATE.try_into().unwrap());
        Self {
            mixer,
            source,
            start: Instant::now(),
            frames: 0,
        }
    }
}

impl Output {
    /// Call once per picture after positioning the camera. This world must have
    /// race audio initialized, without Bevy's device-backed AudioPlugin.
    pub fn render(&mut self, world: &mut World, stereo: &mut [f32]) -> Result<()> {
        ensure!(stereo.len().is_multiple_of(2), "Incomplete stereo frame");
        let elapsed = Duration::from_secs_f64(self.frames as f64 / f64::from(RATE));
        world.resource_mut::<Playback>().mix.offline_time = Some(self.start + elapsed);
        world
            .run_system_once(update)
            .map_err(|e| anyhow::anyhow!("Update replay audio: {e:?}"))?;
        self.drain(world, stereo)?;
        self.frames += (stereo.len() / 2) as u64;
        Ok(())
    }

    fn drain(&mut self, world: &mut World, stereo: &mut [f32]) -> Result<()> {
        // Bevy's AudioOutput is private and always opens a device. Connect the
        // same players to our mixer once, leaving future changes to audio::update.
        let mut queued = world.query_filtered::<
            (Entity, &AudioPlayer<Sound>, &PlaybackSettings),
            (With<Voice>, Without<AudioSink>),
        >();
        let sounds = world.resource::<Assets<Sound>>();
        let mut sinks = Vec::new();
        for (entity, player, settings) in queued.iter(world) {
            ensure!(
                !settings.spatial
                    && settings.start_position.is_none()
                    && settings.duration.is_none(),
                "Unsupported playback settings on race voice"
            );
            let decoder = sounds
                .get(&player.0)
                .context("Missing race sound")?
                .decoder();
            let player = Player::connect_new(&self.mixer);
            match settings.mode {
                PlaybackMode::Loop => player.append(decoder.repeat_infinite()),
                PlaybackMode::Once | PlaybackMode::Despawn => player.append(decoder),
                PlaybackMode::Remove => anyhow::bail!("Unexpected removable race voice"),
            }
            let mut sink = AudioSink::new(player);
            sink.set_speed(settings.speed);
            sink.set_volume(settings.volume);
            if settings.muted {
                sink.mute();
            }
            if settings.paused {
                sink.pause();
            }
            sinks.push((entity, sink));
        }
        for (entity, sink) in sinks {
            world.entity_mut(entity).insert(sink);
        }
        for sample in stereo {
            *sample = self.source.next().unwrap_or(0.);
            ensure!(sample.is_finite(), "Non-finite replay audio");
        }
        let finished: Vec<_> = world
            .query_filtered::<(Entity, &AudioSink, &PlaybackSettings), With<Voice>>()
            .iter(world)
            .filter(|(_, sink, settings)| {
                matches!(settings.mode, PlaybackMode::Despawn) && sink.empty()
            })
            .map(|(entity, _, _)| entity)
            .collect();
        for entity in finished {
            world.despawn(entity);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::{Pcm, generated_source, pop_source};
    use bevy::audio::Volume;

    #[test]
    fn offline_player_keeps_live_placement_and_removes_finished_cues() {
        let mut world = World::new();
        world.init_resource::<Assets<Sound>>();
        let mut output = Output::default();
        let pcm = Pcm::decode(&generated_source(1, |_| 0.4));
        let (sound, placement) = Sound::placed(&pcm, [1., 0.], true, pcm.prompt_span());
        let handle = world.resource_mut::<Assets<Sound>>().add(sound);
        let id = world
            .spawn((
                Voice::Engine(0),
                placement,
                AudioPlayer(handle),
                PlaybackSettings::ONCE.with_volume(Volume::Linear(0.5)),
            ))
            .id();
        let mut chunk = vec![0.; RATE as usize * 3];
        output.drain(&mut world, &mut chunk).unwrap();
        // Player::connect_new starts with an empty queue. Check the steady
        // state after rodio's initial span and the placement glide.
        let settled = |chunk: &[f32], ear: usize| {
            chunk[RATE as usize..]
                .as_chunks::<2>()
                .0
                .iter()
                .all(|pair| (pair[ear] - 0.2_f32).abs() < 0.001 && pair[1 - ear].abs() < 0.001)
        };
        assert!(settled(&chunk, 0));
        world.get::<crate::Stereo>(id).unwrap().0.set([0., 1.]);
        output.drain(&mut world, &mut chunk).unwrap();
        assert!(settled(&chunk, 1));
        world.despawn(id);
        let handle = world
            .resource_mut::<Assets<Sound>>()
            .add(Sound::Plain(pop_source()));
        let cue = world
            .spawn((
                Voice::Effect {
                    expires: Instant::now(),
                    gain: 1.,
                },
                AudioPlayer(handle),
                PlaybackSettings::DESPAWN,
            ))
            .id();
        output.drain(&mut world, &mut chunk).unwrap();
        assert!(chunk.iter().any(|v| v.abs() > 0.));
        assert!(world.get_entity(cue).is_err());
        output.drain(&mut world, &mut chunk).unwrap();
        assert!(chunk.iter().all(|v| *v == 0.));
    }
}
