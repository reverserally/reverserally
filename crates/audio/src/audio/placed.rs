//! A sample mixed to mono and placed in the stereo field while it plays.
use bevy::audio::{AudioSource, Decodable};
use rodio::Source;
use std::{
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
    time::Duration,
};

/// Seconds for a voice to cover 63% of a gain change. Longer than a rendered
/// frame, so per-frame placement updates do not step audibly.
const GLIDE_SECONDS: f32 = 0.012;
/// Frames between reads of the shared placement.
const REFRESH_FRAMES: usize = 32;

/// Left and right amplitudes shared between the mixer system and one voice.
pub struct Placement([AtomicU32; 2]);

impl Placement {
    pub fn new(channels: [f32; 2]) -> Arc<Self> {
        Arc::new(Self(channels.map(|gain| AtomicU32::new(gain.to_bits()))))
    }

    pub fn set(&self, channels: [f32; 2]) {
        for (stored, gain) in self.0.iter().zip(channels) {
            let gain = if gain.is_finite() { gain.max(0.) } else { 0. };
            stored.store(gain.to_bits(), Ordering::Relaxed);
        }
    }

    pub fn get(&self) -> [f32; 2] {
        [0, 1].map(|ear| f32::from_bits(self.0[ear].load(Ordering::Relaxed)))
    }
}

/// Decoded mono frames, shared by every voice playing the sample.
#[derive(Clone)]
pub struct Pcm {
    frames: Arc<[f32]>,
    rate: rodio::SampleRate,
    /// How many frames ahead of the left ear the right one plays.
    stagger: usize,
}

impl Pcm {
    /// Decode a validated sample once. A placed sound is a point source, so
    /// its channels are averaged.
    pub fn decode(source: &AudioSource) -> Self {
        let mut decoder = source.decoder();
        let rate = decoder.sample_rate();
        let channels = decoder.channels().get() as usize;
        let mut frames = Vec::new();
        'decode: loop {
            let mut frame = 0.;
            for _ in 0..channels {
                let Some(sample) = decoder.next() else {
                    break 'decode;
                };
                frame += sample;
            }
            frames.push(frame / channels as f32);
        }
        Self {
            frames: frames.into(),
            rate,
            stagger: 0,
        }
    }

    /// Sound that comes from all around, such as a crowd or a wood, instead
    /// of from one point. The right ear plays the loop half-way round from
    /// the left, so the two ears never carry the same wave.
    pub fn wide(mut self) -> Self {
        self.stagger = self.frames.len() / 2;
        self
    }

    /// A voice that reports span boundaries every `span` frames. Rodio applies
    /// a new playback speed only at a boundary, so engines keep theirs short.
    pub fn voice(&self, placement: Arc<Placement>, looping: bool, span: usize) -> Voice {
        let gains = placement.get();
        Voice {
            frames: self.frames.clone(),
            rate: self.rate,
            stagger: self.stagger,
            position: 0,
            looping,
            placement,
            gains,
            targets: gains,
            glide: 1. - (-1. / (GLIDE_SECONDS * self.rate.get() as f32)).exp(),
            right: None,
            span: span.max(1) * 2,
            remaining: span.max(1) * 2,
        }
    }

    pub fn seconds(&self) -> f32 {
        self.frames.len() as f32 / self.rate.get() as f32
    }

    /// Frames in two milliseconds, the engine span.
    pub fn prompt_span(&self) -> usize {
        self.rate.get() as usize / 500
    }
}

/// Stereo playback of one placed sample. It loops by itself: rodio's repeat
/// buffers its input, which would freeze the gains heard on the first pass.
pub struct Voice {
    frames: Arc<[f32]>,
    rate: rodio::SampleRate,
    stagger: usize,
    position: usize,
    looping: bool,
    placement: Arc<Placement>,
    gains: [f32; 2],
    targets: [f32; 2],
    glide: f32,
    right: Option<f32>,
    span: usize,
    remaining: usize,
}

impl Voice {
    fn ended(&self) -> bool {
        self.right.is_none()
            && (self.frames.is_empty() || (!self.looping && self.position == self.frames.len()))
    }

    fn count(&mut self) {
        self.remaining -= 1;
        if self.remaining == 0 {
            self.remaining = self.span;
        }
    }
}

impl Iterator for Voice {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if let Some(right) = self.right.take() {
            self.count();
            return Some(right);
        }
        if self.ended() {
            return None;
        }
        if self.position == self.frames.len() {
            self.position = 0;
        }
        if self.position.is_multiple_of(REFRESH_FRAMES) {
            self.targets = self.placement.get();
        }
        let sample = self.frames[self.position];
        let right = if self.stagger == 0 {
            sample
        } else {
            self.frames[(self.position + self.stagger) % self.frames.len()]
        };
        self.position += 1;
        for (gain, target) in self.gains.iter_mut().zip(self.targets) {
            *gain += (target - *gain) * self.glide;
        }
        self.right = Some(right * self.gains[1]);
        self.count();
        Some(sample * self.gains[0])
    }
}

impl Source for Voice {
    fn current_span_len(&self) -> Option<usize> {
        if self.ended() {
            Some(0)
        } else if self.looping {
            Some(self.remaining)
        } else {
            let left = (self.frames.len() - self.position) * 2 + usize::from(self.right.is_some());
            Some(self.remaining.min(left))
        }
    }

    fn channels(&self) -> rodio::ChannelCount {
        rodio::ChannelCount::new(2).unwrap()
    }

    fn sample_rate(&self) -> rodio::SampleRate {
        self.rate
    }

    fn total_duration(&self) -> Option<Duration> {
        (!self.looping)
            .then(|| Duration::from_secs_f64(self.frames.len() as f64 / self.rate.get() as f64))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pcm(frames: &[f32]) -> Pcm {
        Pcm {
            frames: frames.into(),
            rate: rodio::SampleRate::new(22050).unwrap(),
            stagger: 0,
        }
    }

    #[test]
    fn spans_stay_frame_aligned_and_one_shots_end_on_a_frame() {
        let mut looped = pcm(&[0.1; 7]).voice(Placement::new([1., 1.]), true, 4);
        for expected in [8, 7, 6, 5, 4, 3, 2, 1, 8, 7] {
            assert_eq!(looped.current_span_len(), Some(expected));
            looped.next().unwrap();
        }
        let mut once = pcm(&[0.1; 3]).voice(Placement::new([1., 2.]), false, 4);
        assert_eq!(
            once.total_duration(),
            Some(Duration::from_secs_f64(3. / 22050.))
        );
        let mut spans = Vec::new();
        let mut samples = Vec::new();
        loop {
            spans.push(once.current_span_len().unwrap());
            let Some(sample) = once.next() else {
                break;
            };
            samples.push(sample);
        }
        assert_eq!(spans, [6, 5, 4, 3, 2, 1, 0]);
        assert_eq!(samples, [0.1, 0.2, 0.1, 0.2, 0.1, 0.2]);
        assert_eq!(once.next(), None);
        let mut empty = pcm(&[]).voice(Placement::new([1., 1.]), true, 4);
        assert_eq!((empty.current_span_len(), empty.next()), (Some(0), None));
    }
}
