#!/usr/bin/env node
// Editable source of the original RR sound pack. Every sample is synthesized
// here from oscillators, seeded noise and filters; no recording is read.
//
//   node assets/sound-sources/build-sound-pack.mjs           rewrite the WAV files
//   node assets/sound-sources/build-sound-pack.mjs --check   compare without writing
//   node assets/sound-sources/build-sound-pack.mjs --out DIR write elsewhere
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

function noise(length, random) {
  const out = new Float64Array(length);
  for (let i = 0; i < length; i++) out[i] = random() + random() + random() + random() - 2;
  return out;
}

/** Audio-EQ-cookbook biquad, normalized to [b0, b1, b2, a1, a2]. */
function biquad(type, hz, q, db = 0) {
  const w = (TAU * hz) / RATE;
  const c = Math.cos(w);
  const alpha = Math.sin(w) / (2 * q);
  let b0, b1, b2, a0, a2;
  const a1 = -2 * c;
  if (type === "lowpass") {
    b1 = 1 - c;
    b0 = b2 = b1 / 2;
    a0 = 1 + alpha;
    a2 = 1 - alpha;
  } else if (type === "highpass") {
    b1 = -(1 + c);
    b0 = b2 = (1 + c) / 2;
    a0 = 1 + alpha;
    a2 = 1 - alpha;
  } else if (type === "bandpass") {
    b0 = alpha;
    b1 = 0;
    b2 = -alpha;
    a0 = 1 + alpha;
    a2 = 1 - alpha;
  } else {
    const gain = Math.exp((db * Math.LN10) / 40);
    b0 = 1 + alpha * gain;
    b1 = a1;
    b2 = 1 - alpha * gain;
    a0 = 1 + alpha / gain;
    a2 = 1 - alpha / gain;
  }
  return [b0 / a0, b1 / a0, b2 / a0, a1 / a0, a2 / a0];
}

/**
 * Run one biquad. `coefficients` is fixed or a per-sample function. A looped
 * input is filtered twice and the second pass kept: the input repeats, so the
 * settled output repeats too and the loop point stays seamless.
 */
function filter(input, coefficients, looped = false) {
  const out = new Float64Array(input.length);
  const varying = typeof coefficients === "function";
  let x1 = 0;
  let x2 = 0;
  let y1 = 0;
  let y2 = 0;
  for (let pass = looped ? 0 : 1; pass < 2; pass++) {
    for (let i = 0; i < input.length; i++) {
      const k = varying ? coefficients(i) : coefficients;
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

/** Add a raised-cosine lobe at a fractional position, wrapping for loops. */
function lobe(buffer, center, halfWidth, level, wrap) {
  const length = buffer.length;
  for (let i = Math.ceil(center - halfWidth); i < center + halfWidth; i++) {
    if (!wrap && (i < 0 || i >= length)) continue;
    buffer[((i % length) + length) % length] +=
      level * (0.5 + 0.5 * Math.cos((Math.PI * (i - center)) / halfWidth));
  }
}

function rms(signal) {
  let sum = 0;
  for (const value of signal) sum += value * value;
  return Math.sqrt(sum / signal.length);
}

function peak(signal) {
  let max = 0;
  for (const value of signal) max = Math.max(max, Math.abs(value));
  return max;
}

function scale(signal, factor) {
  for (let i = 0; i < signal.length; i++) signal[i] *= factor;
  return signal;
}

const toRms = (signal, db) => scale(signal, decibels(db) / rms(signal));
const toPeak = (signal, db) => scale(signal, decibels(db) / peak(signal));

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

// ----------------------------------------------------------------- engine

/**
 * Small single-cylinder engine driven hard into clipping. One firing is 210
 * frames, so the 105 Hz firing rate and the loop of 216 firings are exact at
 * 22,050 Hz. Every firing is alike, so the note is a steady drone instead of a
 * burble.
 */
function engine() {
  const period = 210;
  const firings = 216;
  const length = period * firings;
  const random = rng(0x52520101);
  // Idle hunting. Firing times drift by a few frames over whole loop cycles.
  const sway = wander(length, random, [2, 3, 5, 9], 35);
  // Exhaust resonances struck by every firing, as [Hz, level, decay s, phase].
  const pipe = [
    [208, 1.1, 0.008, 1.0],
    [318, 1.1, 0.006, 0.4],
    [432, 0.6, 0.005, 2.1],
    [530, 0.35, 0.0045, 5.0],
    [640, 0.5, 0.004, 4.0],
    [845, 0.9, 0.0035, 1.2],
    [1180, 0.2, 0.0025, 3.3],
  ];
  const hum = new Float64Array(length);
  const ring = new Float64Array(length);
  const burn = new Float64Array(length);
  for (let firing = 0; firing < firings; firing++) {
    const nominal = firing * period;
    const at = nominal + sway[nominal] + (random() - 0.5) * 3;
    const level = 1 + (random() - 0.5) * 0.4;
    lobe(hum, at, 105, level, true);
    lobe(burn, at + 30, 60, level, true);
    for (const [hz, gain, decay, phase] of pipe) {
      const tuned = hz * (1 + (random() - 0.5) * 0.03);
      for (let i = Math.ceil(at); i < at + decay * RATE * 6; i++) {
        const t = (i - at) / RATE;
        ring[((i % length) + length) % length] +=
          level * gain * Math.exp(-t / decay) * Math.sin(TAU * tuned * t + phase);
      }
    }
  }
  let mean = 0;
  for (const value of hum) mean += value / length;
  for (let i = 0; i < length; i++) hum[i] -= mean;
  const hiss = noise(length, random);
  for (let i = 0; i < length; i++) hiss[i] *= 0.4 + burn[i];
  const rough = chain(hiss, true, biquad("highpass", 280, 0.7), biquad("lowpass", 1000, 0.7));
  const rumble = chain(
    noise(length, random),
    true,
    biquad("lowpass", 170, 0.7),
    biquad("highpass", 62, 0.7),
    biquad("highpass", 62, 0.7),
  );
  const drive = mix(
    length,
    [1 / rms(hum), hum],
    [1.05 / rms(ring), ring],
    [0.65 / rms(rough), rough],
    [0.3 / rms(rumble), rumble],
  );
  // Hard overdrive. Most of the wave sits on the ceiling, as in a clipped
  // recording. Bisect the bias that makes both ceilings equally long, which
  // leaves no offset. A highpass would tilt the flat tops instead.
  const clipped = new Float64Array(length);
  let low = -1;
  let high = 1;
  for (let step = 0; step < 40; step++) {
    const bias = (low + high) / 2;
    let sum = 0;
    for (let i = 0; i < length; i++) sum += clipped[i] = Math.tanh(4 * (drive[i] + bias));
    if (sum > 0) high = bias;
    else low = bias;
  }
  // A low-Q lowpass rounds the corners. Faint hiss keeps some air above it.
  const out = filter(clipped, biquad("lowpass", 2500, 0.5), true);
  const air = filter(noise(length, random), biquad("highpass", 3500, 0.7), true);
  for (let i = 0; i < length; i++) out[i] += (0.012 / rms(air)) * air[i];
  return toRms(out, -17);
}

// ------------------------------------------------------------------- skid

/**
 * Tyre squeal: narrow resonances wandering around 1.3 kHz and its octave over
 * a band of friction hiss, with a stick-slip flutter. All motion completes
 * whole cycles in the 4.5 s loop.
 */
function skid() {
  const length = seconds(4.5);
  const random = rng(0x52520202);
  const drift = wander(length, random, [3, 7, 13, 22], 0.055);
  const tone = (hz, q) => (i) => biquad("bandpass", hz * (1 + drift[i]), q);
  const squeal = filter(noise(length, random), tone(1310, 19), true);
  const whine = filter(noise(length, random), tone(2620, 12), true);
  const hiss = chain(
    noise(length, random),
    true,
    biquad("highpass", 1050, 0.6),
    biquad("highpass", 1050, 1.2),
    biquad("lowpass", 3500, 0.6),
    biquad("lowpass", 3500, 1.2),
  );
  const body = mix(length, [1 / rms(squeal), squeal], [0.13 / rms(whine), whine], [0.24 / rms(hiss), hiss]);
  const flutter = wander(length, random, [5, 11, 19, 31, 149, 163], 0.5);
  for (let i = 0; i < length; i++) body[i] *= 1 + flutter[i];
  const out = chain(
    body,
    true,
    biquad("highpass", 900, 0.52),
    biquad("highpass", 900, 0.71),
    biquad("highpass", 900, 1.93),
    biquad("lowpass", 4300, 0.54),
    biquad("lowpass", 4300, 1.31),
  );
  return limit(toRms(out, -10.8), 0.5, 0.72);
}

// ----------------------------------------------------------------- damage

/**
 * Dull body thump. A brief bright crack sits on a muffled low-mid knock, the
 * panel rebounds once, and a rumble holds until the cut.
 */
function damage() {
  const length = seconds(0.16);
  const random = rng(0x52520303);
  const body = chain(
    noise(length, random),
    false,
    biquad("highpass", 185, 0.8),
    biquad("highpass", 185, 0.6),
    biquad("lowpass", 470, 0.9),
    biquad("lowpass", 500, 0.6),
  );
  const low = chain(noise(length, random), false, biquad("lowpass", 105, 0.7), biquad("highpass", 38, 0.7));
  const mid = chain(noise(length, random), false, biquad("highpass", 620, 0.7), biquad("lowpass", 2400, 0.6));
  const crack = chain(noise(length, random), false, biquad("highpass", 3200, 0.7), biquad("lowpass", 7000, 0.6));
  toRms(body, 0);
  toRms(low, 0);
  toRms(mid, 0);
  toRms(crack, 0);
  const out = new Float64Array(length);
  // Two knocks of the same panel, the hit and then a softer rebound.
  const panel = [
    [232, 1, 0.014],
    [296, 0.7, 0.011],
    [404, 0.8, 0.009],
  ];
  for (const [at, level] of [
    [0, 0.35],
    [0.052, 0.21],
  ]) {
    for (const [hz, gain, decay] of panel) {
      for (let i = seconds(at); i < length; i++) {
        const t = i / RATE - at;
        out[i] += level * gain * Math.exp(-t / decay) * Math.sin(TAU * hz * t);
      }
    }
  }
  for (let i = 0; i < length; i++) {
    const t = i / RATE;
    const thump = Math.exp(-t / 0.03) + 0.27 * smooth(t / 0.05);
    out[i] +=
      thump * (0.9 * body[i] + 0.45 * low[i]) +
      (Math.exp(-t / 0.02) + 0.18) * 0.6 * mid[i] +
      (Math.exp(-t / 0.013) + 0.03) * 0.3 * crack[i];
    out[i] *= smooth(i / seconds(0.0012)) * smooth((length - i) / seconds(0.009));
  }
  return limit(toRms(out, -10.2), 0.55, 0.8);
}

// ------------------------------------------------------------------- ding

/** D5 chime: a clean fundamental with two quickly fading upper partials. */
function ding() {
  const length = seconds(0.7);
  const out = new Float64Array(length);
  const partials = [
    [1, 1, 0.26],
    [2, 0.1, 0.08],
    [3.01, 0.045, 0.045],
  ];
  for (let i = 0; i < length; i++) {
    const t = i / RATE;
    for (const [ratio, level, decay] of partials) {
      out[i] += level * Math.exp(-t / decay) * Math.sin(TAU * 587.33 * ratio * t);
    }
    out[i] *= smooth(i / seconds(0.014)) * smooth((length - i) / seconds(0.22));
  }
  return toPeak(out, -1);
}

// ------------------------------------------------------------------- yeah

const VOWELS = {
  // First three formants in Hz: the glide, the shouted vowel and its release.
  yeah: [
    [290, 2200, 2950],
    [700, 1750, 2600],
    [640, 1350, 2550],
  ],
  woo: [
    [330, 900, 2500],
    [420, 1000, 2650],
    [400, 950, 2600],
  ],
};
const BANDWIDTHS = [90, 120, 170];
const FORMANT_GAINS = [1, -0.7, 0.4];

/** One shouting voice: a sawtooth glottal source through moving formants. */
function voice(out, random, kind) {
  const woo = kind === "woo";
  const start = woo ? 0.15 + 0.8 * random() : 0.01 + 0.34 * random() * random();
  const duration = woo ? 0.45 + 0.6 * random() : 0.9 + 1.25 * random();
  const pitchSpread = random();
  const base = woo ? 520 + 300 * random() : 115 * Math.exp(1.15 * pitchSpread);
  const tract = woo ? 1 + 0.1 * random() : 0.92 + 0.26 * pitchSpread + 0.08 * (random() - 0.5);
  const glide = 0.05 + 0.09 * random();
  const vibratoRate = 4.5 + 2 * random();
  const vibratoPhase = random() * TAU;
  const breath = 0.1 + 0.2 * random();
  const level = (woo ? 0.35 : 0.5) + 0.5 * random();
  const first = seconds(start);
  const count = Math.min(seconds(duration), out.length - first);
  const state = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
  let coefficients = [];
  let phase = random();
  let waver = 0;
  let previous = 0;
  for (let i = 0; i < count; i++) {
    const t = i / RATE;
    const u = i / count;
    waver += ((random() - 0.5) * 0.06 - waver) * 0.02;
    const contour = woo
      ? 0.75 + 0.45 * Math.sin(Math.PI * Math.min(1, u * 1.25))
      : 0.8 + 0.3 * smooth(u / 0.15) - 0.25 * u;
    const hz = base * contour * (1 + 0.012 * Math.sin(TAU * vibratoRate * t + vibratoPhase) + waver);
    const step = hz / RATE;
    phase += step;
    if (phase >= 1) phase -= 1;
    let saw = 2 * phase - 1;
    if (phase < step) {
      const x = phase / step;
      saw -= x + x - x * x - 1;
    } else if (phase > 1 - step) {
      const x = (phase - 1) / step;
      saw -= x * x + x + x + 1;
    }
    const source = saw + breath * (random() - 0.5) * 4 * (1 - phase);
    const glottal = source - 0.6 * previous;
    previous = source;
    if (i % 24 === 0) {
      const [from, vowel, release] = VOWELS[kind];
      const opening = smooth(t / glide);
      const closing = smooth((u - 0.3) / 0.7);
      coefficients = from.map((hzFrom, formant) => {
        const target = vowel[formant] + (release[formant] - vowel[formant]) * closing;
        const center = (hzFrom + (target - hzFrom) * opening) * tract;
        return biquad("bandpass", center, center / BANDWIDTHS[formant]);
      });
    }
    let sum = 0;
    for (let formant = 0; formant < 3; formant++) {
      const k = coefficients[formant];
      const s = formant * 4;
      const y = k[0] * glottal + k[1] * state[s] + k[2] * state[s + 1] - k[3] * state[s + 2] - k[4] * state[s + 3];
      state[s + 1] = state[s];
      state[s] = glottal;
      state[s + 3] = state[s + 2];
      state[s + 2] = y;
      sum += FORMANT_GAINS[formant] * y;
    }
    const envelope = smooth(t / 0.06) * (1 - 0.45 * u) * smooth((count - i) / seconds(0.28));
    out[first + i] += level * envelope * sum;
  }
}

/** A cheering crowd: a distant roar, nearer shouted voices, whoops and claps. */
function yeah() {
  const length = seconds(2.5);
  const random = rng(0x52520505);
  const voices = new Float64Array(length);
  for (let i = 0; i < 110; i++) voice(voices, random, "yeah");
  const whoops = new Float64Array(length);
  for (let i = 0; i < 9; i++) voice(whoops, random, "woo");

  // The far crowd blurs into noise carrying the same vowel movement.
  const bed = noise(length, random);
  const roar = new Float64Array(length);
  const [from, vowel, release] = VOWELS.yeah;
  for (let formant = 0; formant < 3; formant++) {
    const band = filter(bed, (i) => {
      const t = i / RATE;
      const target = vowel[formant] + (release[formant] - vowel[formant]) * smooth((t - 0.7) / 1.6);
      const center = from[formant] + (target - from[formant]) * smooth((t - 0.03) / 0.3);
      return biquad("bandpass", center, center / (BANDWIDTHS[formant] * 4.5));
    });
    for (let i = 0; i < length; i++) roar[i] += Math.abs(FORMANT_GAINS[formant]) * band[i];
  }

  const claps = new Float64Array(length);
  for (let clapper = 0; clapper < 34; clapper++) {
    const tone = biquad("bandpass", 950 + 1700 * random(), 1.4 + 1.8 * random());
    const interval = 0.2 + 0.09 * random();
    const hand = 0.4 + 0.6 * random();
    for (let t = 0.12 + 0.5 * random(); t < 2.4; t += interval * (0.94 + 0.12 * random())) {
      const burst = new Float64Array(seconds(0.03));
      const strike = seconds(0.004);
      for (let i = 0; i < strike; i++) burst[i] = (random() - 0.5) * (1 - i / strike);
      const shaped = filter(burst, tone);
      const first = seconds(t);
      for (let i = 0; i < shaped.length && first + i < length; i++) claps[first + i] += hand * shaped[i];
    }
  }

  const dry = mix(
    length,
    [1 / rms(voices), voices],
    [0.3 / rms(whoops), whoops],
    [0.75 / rms(roar), roar],
    [0.4 / rms(claps), claps],
  );

  // Small open-air blur: four damped combs and two allpasses.
  const wet = new Float64Array(length);
  for (const delay of [661, 743, 829, 911]) {
    const line = new Float64Array(delay);
    let damped = 0;
    for (let i = 0; i < length; i++) {
      const at = i % delay;
      const echo = line[at];
      damped += (echo - damped) * 0.55;
      line[at] = dry[i] + 0.62 * damped;
      wet[i] += echo / 4;
    }
  }
  for (const delay of [113, 37]) {
    const line = new Float64Array(delay);
    for (let i = 0; i < length; i++) {
      const at = i % delay;
      const echo = line[at];
      line[at] = wet[i] + 0.5 * echo;
      wet[i] = echo - 0.5 * line[at];
    }
  }

  const out = chain(mix(length, [1, dry], [0.5, wet]), false, biquad("highpass", 180, 0.7), biquad("lowpass", 5200, 0.7));
  for (let i = 0; i < length; i++) {
    const t = i / RATE;
    out[i] *= smooth(t / 0.13) * (0.55 + 0.45 * Math.exp(-t / 0.9)) * smooth((2.5 - t) / 0.7);
  }
  return limit(toRms(out, -15.5), 0.55, 0.92);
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

const SAMPLES = { engine, skid, damage, ding, yeah };

const args = process.argv.slice(2);
const check = args.includes("--check");
const outFlag = args.indexOf("--out");
const directory = outFlag < 0 ? path.join(path.dirname(fileURLToPath(import.meta.url)), "../sounds/RR") : args[outFlag + 1];
if (!directory || args.some((arg, i) => arg !== "--check" && arg !== "--out" && i !== outFlag + 1)) {
  console.error("Usage: build-sound-pack.mjs [--check] [--out DIR]");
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
if (check) console.log("Sound pack matches its source");
