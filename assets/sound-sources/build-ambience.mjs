#!/usr/bin/env node
// Editable source of the RR pack's trackside sounds. Every sample is
// synthesized here from oscillators, seeded noise and filters; no recording
// is read.
//
//   node assets/sound-sources/build-ambience.mjs           rewrite the WAV files
//   node assets/sound-sources/build-ambience.mjs --check   compare without writing
//   node assets/sound-sources/build-ambience.mjs --out DIR write elsewhere
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const RATE = 22050;
const TAU = 2 * Math.PI;

// ---------------------------------------------------------------- helpers

/** Seeded uniform generator in [0, 1). Integer arithmetic keeps it portable. */
function rng(seed) {
  let state = seed >>> 0;
  return () => {
    state = (state + 0x6d2b79f5) >>> 0;
    let t = state;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

const smooth = (x) => {
  const t = x < 0 ? 0 : x > 1 ? 1 : x;
  return t * t * (3 - 2 * t);
};
const seconds = (value) => Math.round(value * RATE);
const decibels = (db) => Math.exp((db * Math.LN10) / 20);
const between = (random, low, high) => low + (high - low) * random();
const pick = (random, items) => items[Math.floor(random() * items.length)];

function noise(length, random) {
  const out = new Float64Array(length);
  for (let i = 0; i < length; i++) out[i] = random() + random() + random() + random() - 2;
  return out;
}

/** Audio-EQ-cookbook biquad, normalized to [b0, b1, b2, a1, a2]. */
function biquad(type, hz, q) {
  const w = (TAU * Math.min(hz, RATE * 0.45)) / RATE;
  const c = Math.cos(w);
  const alpha = Math.sin(w) / (2 * q);
  let b0, b1, b2;
  if (type === "lowpass") {
    b1 = 1 - c;
    b0 = b2 = b1 / 2;
  } else if (type === "highpass") {
    b1 = -(1 + c);
    b0 = b2 = (1 + c) / 2;
  } else {
    // Band-pass with unit gain at its centre.
    b0 = alpha;
    b1 = 0;
    b2 = -alpha;
  }
  const a0 = 1 + alpha;
  return [b0 / a0, b1 / a0, b2 / a0, (-2 * c) / a0, (1 - alpha) / a0];
}

/**
 * Run one biquad. `coefficients` is fixed or a function of the frame, read
 * every 32 frames. A looped input is filtered twice and the second pass kept:
 * the input repeats, so the settled output repeats too and the loop point
 * stays seamless.
 */
function filter(input, coefficients, looped = false) {
  const out = new Float64Array(input.length);
  const varying = typeof coefficients === "function";
  let k = varying ? coefficients(0) : coefficients;
  let x1 = 0;
  let x2 = 0;
  let y1 = 0;
  let y2 = 0;
  for (let pass = looped ? 0 : 1; pass < 2; pass++) {
    for (let i = 0; i < input.length; i++) {
      if (varying && i % 32 === 0) k = coefficients(i);
      const y = k[0] * input[i] + k[1] * x1 + k[2] * x2 - k[3] * y1 - k[4] * y2;
      x2 = x1;
      x1 = input[i];
      y2 = y1;
      y1 = y;
      out[i] = y;
    }
  }
  return out;
}

const chain = (input, looped, ...stages) =>
  stages.reduce((signal, stage) => filter(signal, stage, looped), input);

function mix(length, ...parts) {
  const out = new Float64Array(length);
  for (const [gain, signal] of parts) for (let i = 0; i < length; i++) out[i] += gain * signal[i];
  return out;
}

/** Add `part` at `start`, wrapping around the end for loops. */
function place(buffer, part, start, gain, wrap) {
  const length = buffer.length;
  for (let i = 0; i < part.length; i++) {
    const at = start + i;
    if (!wrap && at >= length) break;
    buffer[at % length] += gain * part[i];
  }
}

function rms(signal) {
  let sum = 0;
  for (const value of signal) sum += value * value;
  return Math.sqrt(sum / signal.length);
}

function scale(signal, factor) {
  for (let i = 0; i < signal.length; i++) signal[i] *= factor;
  return signal;
}

const toRms = (signal, db) => scale(signal, decibels(db) / rms(signal));

/** Linear below the knee, then a smooth approach to the ceiling. */
function limit(signal, knee, ceiling) {
  const room = ceiling - knee;
  for (let i = 0; i < signal.length; i++) {
    const magnitude = Math.abs(signal[i]);
    if (magnitude > knee) {
      const over = (magnitude - knee) / room;
      signal[i] = Math.sign(signal[i]) * (knee + (room * over) / (1 + over));
    }
  }
  return signal;
}

/** Sum of sines that complete whole cycles per loop: a seamless slow wander. */
function wander(length, random, cycles, depth) {
  const phases = cycles.map(() => random() * TAU);
  const out = new Float64Array(length);
  for (let i = 0; i < length; i++) {
    let value = 0;
    for (let k = 0; k < cycles.length; k++) {
      value += Math.sin((TAU * cycles[k] * i) / length + phases[k]);
    }
    out[i] = (depth * value) / cycles.length;
  }
  return out;
}

/** Rises over `attack` frames, falls over `release`, flat between. */
function swell(i, length, attack, release) {
  return smooth(i / attack) * smooth((length - i) / release);
}

/**
 * Diffuse the sound as open air and a large space do: four damped echoes,
 * then two all-pass stages. Looped input keeps its seam.
 */
function diffuse(dry, wetLevel, looped) {
  const length = dry.length;
  const wet = new Float64Array(length);
  for (const delay of [1117, 1361, 1559, 1789]) {
    const line = new Float64Array(delay);
    const part = new Float64Array(length);
    let damped = 0;
    for (let pass = looped ? 0 : 1; pass < 2; pass++) {
      for (let i = 0; i < length; i++) {
        const at = i % delay;
        const echo = line[at];
        damped += (echo - damped) * 0.5;
        line[at] = dry[i] + 0.7 * damped;
        part[i] = echo / 4;
      }
    }
    for (let i = 0; i < length; i++) wet[i] += part[i];
  }
  for (const delay of [241, 83]) {
    const line = new Float64Array(delay);
    const input = Float64Array.from(wet);
    for (let pass = looped ? 0 : 1; pass < 2; pass++) {
      for (let i = 0; i < length; i++) {
        const at = i % delay;
        const echo = line[at];
        line[at] = input[i] + 0.5 * echo;
        wet[i] = echo - 0.5 * line[at];
      }
    }
  }
  return mix(length, [1, dry], [wetLevel, wet]);
}

// ------------------------------------------------------------------ voices

/** First three formants of the vowels a crowd makes. */
const VOWELS = {
  a: [730, 1090, 2440],
  e: [530, 1840, 2480],
  i: [300, 2250, 2900],
  o: [570, 840, 2410],
  u: [320, 870, 2240],
  uh: [500, 1500, 2500],
};

/**
 * One voiced sound: a buzzing source with a little breath, shaped by three
 * formants that move from one vowel to the next while the pitch glides.
 * A shout pushes the formants up: `raised` multiplies them.
 */
function voiced(random, { length, pitch, from, to, breath = 0.15, attack = 0.03, release = 0.06, raised = 1 }) {
  const source = new Float64Array(length);
  let phase = random();
  let drift = 0;
  for (let i = 0; i < length; i++) {
    const t = i / length;
    drift += (random() - 0.5) * 0.004 - drift * 0.01;
    phase += ((pitch[0] + (pitch[1] - pitch[0]) * t) * (1 + drift)) / RATE;
    phase -= Math.floor(phase);
    // A falling ramp is rich in harmonics, as a throat is.
    source[i] = 1 - 2 * phase + breath * (random() * 4 - 2);
  }
  const out = new Float64Array(length);
  const [vowelA, vowelB] = [VOWELS[from], VOWELS[to]];
  [1, 0.7, 0.3].forEach((gain, formant) => {
    const shaped = filter(source, (i) => {
      const t = smooth(i / length);
      const hz = raised * (vowelA[formant] + (vowelB[formant] - vowelA[formant]) * t);
      return biquad("bandpass", hz, hz / (70 + 40 * formant));
    });
    for (let i = 0; i < length; i++) out[i] += gain * shaped[i];
  });
  const [rise, fall] = [seconds(attack), seconds(release)];
  for (let i = 0; i < length; i++) out[i] *= swell(i, length, rise, fall);
  return out;
}

// ------------------------------------------------------------------ crowd

/**
 * Everyone at once: noise with the colour of open mouths. A crowd this size
 * has no voice of its own left, only this roar and how it surges.
 */
function roar(length, random, formants, looped) {
  const hiss = noise(length, random);
  const out = new Float64Array(length);
  for (const [hz, q, gain] of formants) {
    const band = filter(hiss, biquad("bandpass", hz, q), looped);
    for (let i = 0; i < length; i++) out[i] += gain * band[i];
  }
  return out;
}

/**
 * A crowd with no car in front of it, heard from the trackside: the cheering crowd
 * sitting down. The same voices at talking pitch, shorter and fewer, over
 * the same steady roar, with a call or a whoop standing out here and there.
 * Its life comes from the voices, never from the roar swelling.
 */
function crowdMurmur() {
  const length = seconds(12);
  const random = rng(0x52520301);
  const vowels = Object.keys(VOWELS);
  // Hundreds of voices overlap until none stands out. They come in loose
  // bunches, as talk does, so the level never sits still.
  const voices = new Float64Array(length);
  let at = 0;
  while (at < 12) {
    const bunch = 3 + Math.floor(random() * 14);
    const spread = between(random, 0.15, 0.6);
    const lively = between(random, 0.55, 1);
    for (let voice = 0; voice < bunch; voice++) {
      const duration = between(random, 0.22, 0.8);
      const base = random() < 0.55 ? between(random, 110, 170) : between(random, 180, 290);
      const part = voiced(random, {
        length: seconds(duration),
        pitch: [base * between(random, 0.95, 1.2), base * between(random, 0.8, 1.1)],
        from: pick(random, vowels),
        to: pick(random, vowels),
        breath: 1.1,
        attack: 0.07,
        release: 0.2,
      });
      place(voices, part, seconds(at + between(random, 0, spread)), lively * between(random, 0.35, 1), true);
    }
    at += between(random, 0.05, 0.28);
  }
  // A call, a laugh or a whoop carries over the rest.
  const calls = new Float64Array(length);
  for (let call = 0; call < 26; call++) {
    const whoop = random() < 0.3;
    const duration = whoop ? between(random, 0.3, 0.6) : between(random, 0.25, 0.7);
    const base = whoop ? between(random, 460, 620) : between(random, 190, 380);
    const part = voiced(random, {
      length: seconds(duration),
      pitch: whoop ? [base, base * between(random, 1.2, 1.45)] : [base * 1.1, base * between(random, 0.8, 1)],
      from: whoop ? "u" : pick(random, ["e", "a", "o"]),
      to: whoop ? "u" : pick(random, ["a", "e", "uh"]),
      breath: whoop ? 0.3 : 0.6,
      attack: 0.05,
      release: 0.18,
    });
    place(calls, part, seconds(between(random, 0, 12)), between(random, 0.3, 1), true);
  }
  // Everyone further off: the cheering crowd's roar, lower and steady.
  const everyone = roar(
    length,
    random,
    [
      [650, 1.5, 1],
      [1350, 2.4, 0.7],
      [2500, 3, 0.45],
      [4000, 3, 0.3],
    ],
    true,
  );
  const surge = wander(length, random, [3, 5, 7, 11], 0.3);
  for (let i = 0; i < length; i++) everyone[i] *= 1 + surge[i];
  const out = chain(
    diffuse(mix(length, [1, toRms(voices, -20)], [1, toRms(everyone, -23)], [1, toRms(calls, -30)]), 0.9, true),
    true,
    biquad("highpass", 180, 0.7),
    biquad("lowpass", 4600, 0.7),
  );
  // A quiet bed: the crowd finds its voice when cars come by.
  return limit(toRms(out, -26), 0.5, 0.9);
}

/**
 * The same crowd on its feet: one surging roar. Hundreds of shouts overlap
 * until none stands out, over applause.
 */
function crowdCheer() {
  const length = seconds(7);
  const random = rng(0x52520302);
  const shouts = new Float64Array(length);
  for (let shout = 0; shout < 600; shout++) {
    const duration = between(random, 0.5, 1.5);
    const base = random() < 0.6 ? between(random, 170, 300) : between(random, 300, 480);
    const part = voiced(random, {
      length: seconds(duration),
      pitch: [base, base * between(random, 0.8, 1.15)],
      from: pick(random, ["a", "e", "a", "a"]),
      to: pick(random, ["a", "e", "uh", "a"]),
      breath: 1.1,
      attack: 0.12,
      release: 0.35,
    });
    place(shouts, part, seconds(between(random, 0, 7)), between(random, 0.5, 1), true);
  }
  const everyone = roar(
    length,
    random,
    [
      [720, 1.6, 1],
      [1500, 2.6, 0.7],
      [2600, 3.2, 0.4],
    ],
    true,
  );
  const surge = wander(length, random, [1, 2, 3, 4, 7], 0.45);
  for (let i = 0; i < length; i++) everyone[i] *= 1 + surge[i];
  // Applause: every clap is a few milliseconds of mid-band noise.
  const claps = new Float64Array(length);
  for (let clap = 0; clap < 7 * 220; clap++) {
    const size = seconds(between(random, 0.006, 0.014));
    const part = new Float64Array(size);
    for (let i = 0; i < size; i++) part[i] = (random() * 2 - 1) * Math.exp((-5 * i) / size);
    place(claps, part, Math.floor(random() * length), between(random, 0.2, 1), true);
  }
  const applause = chain(claps, true, biquad("bandpass", 1900, 0.8), biquad("highpass", 700, 0.7));
  const out = chain(
    diffuse(mix(length, [1, toRms(everyone, -19)], [1, toRms(shouts, -22)], [1, toRms(applause, -28)]), 0.9, true),
    true,
    biquad("highpass", 200, 0.7),
    biquad("lowpass", 4800, 0.7),
  );
  return limit(toRms(out, -17), 0.55, 0.92);
}

/** A crowd seeing a crash: one "aaah" from everyone, rising at once and sinking away. */
function crowdGasp() {
  const length = seconds(1.7);
  const random = rng(0x52520303);
  const voices = new Float64Array(length);
  for (let voice = 0; voice < 140; voice++) {
    const duration = between(random, 0.7, 1.3);
    const base = random() < 0.5 ? between(random, 140, 230) : between(random, 240, 400);
    const part = voiced(random, {
      length: seconds(duration),
      pitch: [base * between(random, 1.02, 1.12), base * between(random, 0.8, 0.92)],
      from: "a",
      to: pick(random, ["a", "a", "uh"]),
      breath: 1.3,
      attack: 0.1,
      release: duration * 0.6,
    });
    place(voices, part, seconds(between(random, 0, 0.22)), between(random, 0.5, 1), false);
  }
  const everyone = roar(
    length,
    random,
    [
      [730, 1.5, 1],
      [1150, 2.2, 0.8],
      [2440, 3, 0.4],
    ],
    false,
  );
  for (let i = 0; i < length; i++) {
    const t = i / RATE;
    everyone[i] *= smooth(t / 0.14) * (0.25 + 0.75 * Math.exp(-Math.max(0, t - 0.25) / 0.5));
  }
  const out = chain(
    diffuse(mix(length, [1, toRms(everyone, -19)], [1, toRms(voices, -23)]), 0.8, false),
    false,
    biquad("highpass", 200, 0.7),
    biquad("lowpass", 4600, 0.7),
  );
  for (let i = 0; i < length; i++) out[i] *= smooth((length - i) / seconds(0.5));
  return limit(toRms(out, -19), 0.55, 0.92);
}

/**
 * The stands answering the start: one great "yeaah" from everyone, bursting
 * out as the lights go and dying away. Plays once.
 */
function crowdYeah() {
  const length = seconds(3);
  const random = rng(0x5252030b);
  const voices = new Float64Array(length);
  for (let voice = 0; voice < 240; voice++) {
    const duration = between(random, 0.9, 2.2);
    const base = random() < 0.45 ? between(random, 185, 310) : between(random, 310, 530);
    const part = voiced(random, {
      length: seconds(duration),
      // Up into the shout, then sagging as the breath runs out.
      pitch: [base * between(random, 1.05, 1.2), base * between(random, 0.82, 0.95)],
      from: pick(random, ["i", "e", "e"]),
      to: "a",
      raised: 1.15,
      breath: 0.8,
      attack: 0.06,
      release: duration * 0.5,
    });
    place(voices, part, seconds(0.35 * random() * random()), between(random, 0.5, 1), false);
  }
  const whoops = new Float64Array(length);
  for (let whoop = 0; whoop < 10; whoop++) {
    const duration = between(random, 0.4, 0.9);
    const base = between(random, 590, 900);
    const part = voiced(random, {
      length: seconds(duration),
      pitch: [base, base * between(random, 1.2, 1.5)],
      from: "u",
      to: "u",
      breath: 0.3,
      attack: 0.06,
      release: 0.25,
    });
    place(whoops, part, seconds(between(random, 0.15, 1.3)), between(random, 0.4, 1), false);
  }
  const everyone = roar(
    length,
    random,
    [
      [850, 1.6, 1],
      [1750, 2.6, 0.7],
      [3000, 3.2, 0.4],
    ],
    false,
  );
  const out = chain(
    diffuse(mix(length, [1, toRms(voices, -19)], [1, toRms(everyone, -20)], [1, toRms(whoops, -31)]), 0.9, false),
    false,
    biquad("highpass", 230, 0.7),
    biquad("lowpass", 5800, 0.7),
  );
  for (let i = 0; i < length; i++) {
    const t = i / RATE;
    out[i] *= smooth(t / 0.13) * (0.5 + 0.5 * Math.exp(-t / 0.9)) * smooth((3 - t) / 1.1);
  }
  return limit(toRms(out, -17), 0.55, 0.92);
}

/**
 * An air horn somewhere in the stand: one clear, high blast, softened by
 * the distance. The game sounds it now and then and never the same twice.
 */
function crowdHorn() {
  const length = seconds(1.3);
  const random = rng(0x5252030a);
  const blast = seconds(0.6);
  const dry = new Float64Array(length);
  let phase = random();
  for (let i = 0; i < blast; i++) {
    const t = i / RATE;
    // The note settles at once and droops a little as it lets go.
    const bend = 1 - 0.025 * Math.exp(-t / 0.02) - 0.03 * smooth((i - blast * 0.85) / (blast * 0.15));
    phase += (TAU * 700 * bend) / RATE;
    // One steady reed: a clean tone with a few harmonics for its edge.
    let tone = 0;
    for (const [harmonic, level] of [
      [1, 1],
      [2, 0.5],
      [3, 0.3],
      [4, 0.12],
      [5, 0.05],
    ]) {
      tone += level * Math.sin(harmonic * phase);
    }
    dry[i] = tone * smooth(t / 0.02) * smooth((blast - i) / seconds(0.06));
  }
  const out = chain(diffuse(dry, 0.45, false), false, biquad("highpass", 350, 0.7), biquad("lowpass", 4200, 0.7));
  for (let i = 0; i < length; i++) out[i] *= smooth((length - i) / seconds(0.4));
  return limit(toRms(out, -21), 0.55, 0.92);
}

// ----------------------------------------------------------------- nature

/** One whistled note gliding from `from` to `to` Hz, bent by `curve`. */
function note(random, { duration, from, to, curve = 1, vibrato = 0, harmonic = 0.12, attack = 0.2 }) {
  const size = seconds(duration);
  const out = new Float64Array(size);
  let phase = random() * TAU;
  for (let i = 0; i < size; i++) {
    const t = i / size;
    const hz = from + (to - from) * Math.pow(t, curve) + vibrato * Math.sin(TAU * 28 * (i / RATE));
    phase += (TAU * hz) / RATE;
    out[i] = (Math.sin(phase) + harmonic * Math.sin(2 * phase)) * swell(i, size, size * attack, size * 0.45);
  }
  return out;
}

/** Songs of four made-up birds, each a list of notes with the gap after it. */
const SONGS = {
  // Two bright notes, see-sawing.
  seesaw(random) {
    const [high, low] = [between(random, 4300, 4900), between(random, 3300, 3700)];
    const notes = [];
    for (let i = 2 + Math.floor(random() * 4); i > 0; i--) {
      notes.push([note(random, { duration: 0.08, from: high, to: high * 0.97 }), 0.035]);
      notes.push([note(random, { duration: 0.1, from: low, to: low * 0.95 }), 0.09]);
    }
    return notes;
  },
  // A fast falling trill.
  trill(random) {
    const top = between(random, 5200, 6200);
    const notes = [];
    const count = 9 + Math.floor(random() * 10);
    for (let i = 0; i < count; i++) {
      const fade = 1 - (0.3 * i) / count;
      notes.push([scale(note(random, { duration: 0.04, from: top * fade, to: top * fade * 0.72, curve: 0.7 }), fade), 0.028]);
    }
    return notes;
  },
  // Slow, mellow flute phrases.
  flute(random) {
    const notes = [];
    let hz = between(random, 1900, 2700);
    for (let i = 3 + Math.floor(random() * 4); i > 0; i--) {
      const next = hz * pick(random, [0.75, 0.84, 1.12, 1.19, 1.33]);
      notes.push([
        note(random, { duration: between(random, 0.12, 0.26), from: hz, to: next, curve: 2.5, vibrato: 25, harmonic: 0.25 }),
        between(random, 0.03, 0.12),
      ]);
      hz = Math.min(3400, Math.max(1700, next));
    }
    return notes;
  },
  // Single cheeps.
  cheep(random) {
    const notes = [];
    for (let i = 1 + Math.floor(random() * 3); i > 0; i--) {
      const low = between(random, 2900, 3500);
      notes.push([note(random, { duration: 0.055, from: low, to: low * 1.45, curve: 0.6, attack: 0.3 }), between(random, 0.12, 0.3)]);
    }
    return notes;
  },
};

/**
 * Birdsong at the edge of a wood. Birds sing in turn from different
 * distances, with silences between them.
 */
function birds() {
  const length = seconds(11);
  const random = rng(0x52520304);
  const out = new Float64Array(length);
  const kinds = Object.keys(SONGS);
  // Each bird keeps its own song and distance and sings a few times a loop.
  for (let bird = 0; bird < 12; bird++) {
    const song = SONGS[kinds[bird % kinds.length]];
    const near = between(random, 0.12, 1);
    const tone = biquad("lowpass", 3500 + 6000 * near, 0.7);
    let at = between(random, 0, 4);
    while (at < 11) {
      let cursor = seconds(at);
      for (const [part, gap] of song(random)) {
        place(out, filter(part, tone), cursor, near, true);
        cursor += part.length + seconds(gap);
      }
      at = cursor / RATE + between(random, 1.2, 4.5);
    }
  }
  return limit(toRms(chain(diffuse(out, 0.5, true), true, biquad("highpass", 1200, 0.7)), -27), 0.4, 0.9);
}

/** Wind in leaves: a soft hiss that gusts, with leaves ticking against each other. */
function leaves() {
  const length = seconds(6);
  const random = rng(0x52520305);
  const hiss = chain(noise(length, random), true, biquad("highpass", 1300, 0.6), biquad("lowpass", 6500, 0.6));
  const gust = wander(length, random, [1, 2, 3, 5], 0.55);
  for (let i = 0; i < length; i++) hiss[i] *= Math.max(0.15, 0.8 + gust[i]);
  const ticks = new Float64Array(length);
  for (let tick = 0; tick < 6 * 900; tick++) {
    const size = seconds(between(random, 0.004, 0.02));
    const at = Math.floor(random() * length);
    // Leaves tick more when the wind is up.
    const level = between(random, 0.2, 0.7) * Math.max(0.1, 0.8 + gust[at]);
    const part = new Float64Array(size);
    for (let i = 0; i < size; i++) part[i] = (random() * 2 - 1) * Math.exp((-4 * i) / size);
    place(ticks, part, at, level, true);
  }
  const rustle = chain(ticks, true, biquad("highpass", 2400, 0.7), biquad("lowpass", 7000, 0.7));
  return limit(toRms(mix(length, [1, toRms(hiss, -30)], [1, toRms(rustle, -34)]), -29), 0.4, 0.9);
}

/** Crickets after dark: a handful chirping at their own pace over one long trill. */
function crickets() {
  const length = seconds(6);
  const random = rng(0x52520306);
  const out = new Float64Array(length);
  for (let cricket = 0; cricket < 7; cricket++) {
    const hz = between(random, 4000, 5300);
    // Whole chirps per loop keep the seam silent.
    const chirps = 11 + Math.floor(random() * 6);
    const period = length / chirps;
    const offset = random() * period;
    const level = between(random, 0.15, 1);
    const pulses = 2 + Math.floor(random() * 3);
    const pulse = seconds(0.017);
    for (let chirp = 0; chirp < chirps; chirp++) {
      // Now and then a cricket misses a beat.
      if (random() < 0.08) continue;
      for (let p = 0; p < pulses; p++) {
        const part = new Float64Array(pulse);
        for (let i = 0; i < pulse; i++) {
          part[i] = Math.sin((TAU * hz * i) / RATE) * Math.sin((Math.PI * i) / pulse) ** 2;
        }
        place(out, part, Math.floor(offset + chirp * period) + p * seconds(0.021), level, true);
      }
    }
  }
  // A tree cricket's unbroken trill, far off.
  const pulses = 6 * 43;
  for (let i = 0; i < length; i++) {
    const beat = Math.sin((Math.PI * pulses * i) / length) ** 2;
    out[i] += 0.1 * beat * Math.sin((TAU * 3150 * i) / RATE);
  }
  return limit(toRms(diffuse(out, 0.35, true), -28), 0.4, 0.9);
}

/** Cicadas in the heat: rasping buzzes that swell and die away in turn. */
function cicadas() {
  const length = seconds(6);
  const random = rng(0x52520307);
  const out = new Float64Array(length);
  for (const [hz, rasp, swells] of [
    [5600, 118, 2],
    [6500, 96, 3],
    [7300, 141, 1],
    [4900, 83, 2],
  ]) {
    const tone = chain(noise(length, random), true, biquad("bandpass", hz, 9), biquad("bandpass", hz, 6));
    const phase = random();
    const beats = Math.round((rasp * length) / RATE);
    const level = between(random, 0.5, 1);
    for (let i = 0; i < length; i++) {
      // Each buzz builds slowly and breaks off.
      const cycle = (i / length) * swells + phase;
      const build = smooth((cycle - Math.floor(cycle)) / 0.7) * smooth((1 - (cycle - Math.floor(cycle))) / 0.12);
      const beat = 0.35 + 0.65 * Math.abs(Math.sin((Math.PI * beats * i) / length));
      out[i] += level * tone[i] * beat * (0.12 + 0.88 * build);
    }
  }
  return limit(toRms(out, -29), 0.4, 0.9);
}

// ------------------------------------------------------------------ water

/** Small waves on a shore: each one runs up the stones, breaks and drains back. */
function water() {
  const length = seconds(8);
  const random = rng(0x52520308);
  const hiss = noise(length, random);
  const waves = [
    [0.3, 1],
    [2.9, 0.7],
    [5.2, 0.9],
    [6.7, 0.5],
  ];
  const level = new Float64Array(length);
  const colour = new Float64Array(length).fill(500);
  for (const [start, size] of waves) {
    const [rise, fall] = [seconds(0.7), seconds(1.9)];
    for (let i = 0; i < rise + fall; i++) {
      const at = (seconds(start) + i) % length;
      const shape = i < rise ? smooth(i / rise) ** 2 : Math.exp((-3.2 * (i - rise)) / fall);
      level[at] += size * shape;
      // The break is bright; the backwash darkens again.
      colour[at] += size * 2600 * (i < rise ? smooth(i / rise) : Math.exp((-4 * (i - rise)) / fall));
    }
  }
  const wash = filter(hiss, (i) => biquad("lowpass", colour[i], 0.8), true);
  for (let i = 0; i < length; i++) wash[i] *= 0.1 + level[i];
  // Water finding its way between stones.
  const gurgle = new Float64Array(length);
  for (let blip = 0; blip < 8 * 9; blip++) {
    const at = Math.floor(random() * length);
    const size = seconds(between(random, 0.02, 0.07));
    const low = between(random, 280, 800);
    const part = new Float64Array(size);
    let phase = 0;
    for (let i = 0; i < size; i++) {
      phase += (TAU * low * (1 + 0.8 * (i / size))) / RATE;
      part[i] = Math.sin(phase) * Math.sin((Math.PI * i) / size) ** 2;
    }
    place(gurgle, part, at, between(random, 0.2, 1) * (0.2 + level[at]), true);
  }
  const out = chain(mix(length, [1, toRms(wash, -27)], [1, toRms(gurgle, -36)]), true, biquad("highpass", 140, 0.7));
  return limit(toRms(out, -27), 0.4, 0.9);
}

// ----------------------------------------------------------------- whoosh

/**
 * Air torn past something close: a low, broad rush with a hollow, shifting
 * colour. The game shapes its level and pitch as things go by.
 */
function whoosh() {
  const length = seconds(3);
  const random = rng(0x52520309);
  const hiss = noise(length, random);
  const sway = wander(length, random, [1, 2, 3], 1);
  const body = filter(hiss, (i) => biquad("bandpass", 290 * Math.exp(0.25 * sway[i]), 0.9), true);
  const air = filter(hiss, (i) => biquad("bandpass", 820 * Math.exp(-0.2 * sway[i]), 1.2), true);
  const out = chain(mix(length, [1, body], [0.4, air]), true, biquad("highpass", 70, 0.7), biquad("lowpass", 2400, 0.7));
  return limit(toRms(out, -17), 0.55, 0.92);
}

// ------------------------------------------------------------------ files

/** Canonical 44-byte header, mono 16-bit PCM, no extra chunks. */
function wav(signal) {
  const bytes = Buffer.alloc(44 + signal.length * 2);
  bytes.write("RIFF", 0, "latin1");
  bytes.writeUInt32LE(bytes.length - 8, 4);
  bytes.write("WAVEfmt ", 8, "latin1");
  bytes.writeUInt32LE(16, 16);
  bytes.writeUInt16LE(1, 20);
  bytes.writeUInt16LE(1, 22);
  bytes.writeUInt32LE(RATE, 24);
  bytes.writeUInt32LE(RATE * 2, 28);
  bytes.writeUInt16LE(2, 32);
  bytes.writeUInt16LE(16, 34);
  bytes.write("data", 36, "latin1");
  bytes.writeUInt32LE(signal.length * 2, 40);
  for (let i = 0; i < signal.length; i++) {
    const sample = Math.round(signal[i] * 32767);
    if (sample < -32767 || sample > 32767) throw new Error("Sample exceeds 16-bit range");
    bytes.writeInt16LE(sample, 44 + i * 2);
  }
  return bytes;
}

const SAMPLES = {
  "crowd-murmur": crowdMurmur,
  "crowd-cheer": crowdCheer,
  "crowd-gasp": crowdGasp,
  "crowd-horn": crowdHorn,
  "crowd-yeah": crowdYeah,
  birds,
  leaves,
  crickets,
  cicadas,
  water,
  whoosh,
};

const args = process.argv.slice(2);
const check = args.includes("--check");
const outFlag = args.indexOf("--out");
const directory = outFlag < 0 ? path.join(path.dirname(fileURLToPath(import.meta.url)), "../sounds/RR") : args[outFlag + 1];
if (!directory || args.some((arg, i) => arg !== "--check" && arg !== "--out" && i !== outFlag + 1)) {
  console.error("Usage: build-ambience.mjs [--check] [--out DIR]");
  process.exit(2);
}

let stale = false;
if (!check) fs.mkdirSync(directory, { recursive: true });
for (const [name, synthesize] of Object.entries(SAMPLES)) {
  const file = path.join(directory, `${name}.wav`);
  const bytes = wav(synthesize());
  if (!check) {
    fs.writeFileSync(file, bytes);
    console.log(`Wrote ${file}`);
  } else if (!fs.existsSync(file) || !fs.readFileSync(file).equals(bytes)) {
    console.error(`Stale: ${file}`);
    stale = true;
  }
}
if (stale) process.exit(1);
if (check) console.log("Trackside sounds match their source");
