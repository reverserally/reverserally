// Web Audio owns playback only. The Rust session supplies pitch, skid energy
// and race cues. Keep one engine voice per car across pitch and volume changes.
export class RaceSound {
  constructor(settings) {
    this.settings = settings;
    this.buffers = new Map();
    this.loops = new Map();
    this.effects = new Set();
    this.previous = null;
  }

  async unlock() {
    this.context ??= new AudioContext();
    await this.context.resume();
    if (this.buffers.size) return;
    // Rain is optional in a pack, as in the native game.
    const samples = ['engine', 'skid', 'ding', 'yeah', 'damage', 'rain-soft', 'rain-heavy'];
    const loaded = await Promise.all(samples.map(async name => {
      const file = 'assets/sounds/RR/' + name + '.wav';
      const response = await fetch(file);
      if (response.status === 404 && name.startsWith('rain-')) return null;
      if (!response.ok) throw Error(file + ' (HTTP ' + response.status + ')');
      return [name, await this.context.decodeAudioData(await response.arrayBuffer())];
    }));
    this.buffers = new Map(loaded.filter(Boolean));
  }

  voice(name, category, level, pitch, loop) {
    const source = this.context.createBufferSource();
    const gain = this.context.createGain();
    source.buffer = this.buffers.get(name);
    source.loop = loop;
    source.playbackRate.value = pitch;
    gain.gain.value = this.volume(category, level);
    source.connect(gain).connect(this.context.destination);
    const voice = { source, gain };
    source.onended = () => {
      source.disconnect();
      gain.disconnect();
      this.effects.delete(voice);
    };
    source.start();
    return voice;
  }

  volume(category, level) {
    return level * this.settings.volume * this.settings[category + '_volume'] / 10000;
  }

  loop(id, name, category, level, pitch = 1) {
    let voice = this.loops.get(id);
    if (!voice && level > 0 && this.buffers.has(name)) {
      voice = this.voice(name, category, level, pitch, true);
      this.loops.set(id, voice);
    }
    if (voice) {
      voice.source.playbackRate.value = pitch;
      voice.gain.gain.value = this.volume(category, level);
    }
  }

  cue(name, level = 1, pitch = 1) {
    if (this.effects.size < 16) this.effects.add(this.voice(name, 'effects', level, pitch, false));
  }

  silence() {
    for (const { source } of [...this.loops.values(), ...this.effects]) source.stop();
    this.loops.clear();
    this.effects.clear();
  }

  present(pitches, humanSkid, aiSkid, impact, rain, countdown, finalLap, winner, lowFuel, clock, paused, finished) {
    const previous = this.previous;
    this.previous = { countdown, finalLap, winner, lowFuel, clock, paused };
    if (!this.buffers.size) return;
    if (paused || document.hidden) { this.silence(); return; }
    const ai = this.settings.ai_volume / 100;
    pitches.forEach((pitch, i) => this.loop(i, 'engine', 'engine', finished ? 0 : i ? 0.4467 * ai : 1, pitch));
    const skid = Math.min(humanSkid, 1e8) + Math.min(aiSkid, 1e8) * ai * ai;
    this.loop('skid', 'skid', 'skid', finished ? 0 : Math.sqrt(Math.min(skid / 1e8, 1)));
    this.loop('light', 'rain-soft', 'rain', rain * (1 - rain));
    this.loop('heavy', 'rain-heavy', 'rain', rain * rain);
    if (impact > 0) this.cue('damage', impact);
    if (winner && !previous?.winner) this.cue('yeah');
    if (finalLap && !previous?.finalLap) this.cue('ding');
    if (lowFuel && !previous?.lowFuel) this.cue('ding', 1, 0.65);
    // A timed session dings its last three seconds and sounds low at zero.
    if (clock >= 0 && clock < previous?.clock) {
      if (clock === 0) this.cue('ding', 1, 0.65);
      else if (clock <= 3) this.cue('ding');
    }
    if (countdown !== previous?.countdown || (countdown === 3 && previous?.paused)) {
      this.cue('ding', 1, countdown ? 24000 / 22050 : 32000 / 22050);
    }
  }
}
