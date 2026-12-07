import bank from "../replay-soundbank/bank.json";
import bankUrl from "../replay-soundbank/combat.ogg?url";
import smokeClips from "../replay-soundbank/smoke.json";
import smokeUrl from "../replay-soundbank/smoke.ogg?url";
import { lowerBound, type Point3, type SceneUnit } from "./scene";
import { distanceMix, movementCue, movementSpeed, ReplayListener, type MovementCue, type SpatialMix } from "./sound-space";
import type { Cue, SoundEvent } from "./sound-events";
import type { ReplayStage } from "./stage";

// 同组共用真实时间冷却。留出击毁与占领声部，快进时仍能听清单个事件。
const mix: Record<Cue, [group: string, gap: number, priority: number]> = {
  select: ["ui", 0, 6], capture: ["capture", .48, 6], destroy: ["destroy", .31, 5],
  rifle: ["small", .18, 1], machineGun: ["small", .18, 2], autocannon: ["gun", .17, 2],
  mainGun: ["gun", .17, 4], artillery: ["gun", .18, 4], mortar: ["gun", .17, 3],
  launch: ["launch", .22, 4], hit: ["hit", .17, 2], ground: ["blast", .22, 3], airburst: ["blast", .22, 3],
  bomb: ["bomb", .22, 5], nuclear: ["nuclear", 1.2, 8], tracks: ["tracks", 0, 0], rotor: ["rotor", 0, 0],
  smokeShell: ["smoke", .22, 3], smokeVehicle: ["smoke", .22, 3],
};
const isSmokeCue = (cue: Cue): cue is keyof typeof smokeClips => cue === "smokeShell" || cue === "smokeVehicle";

interface Voice {
  cue: Cue; source: AudioBufferSourceNode; gain: GainNode; filter: BiquadFilterNode; stereo: StereoPannerNode;
  level: number; position: Point3 | null;
}

export class ReplayAudio {
  private ctx: AudioContext | null = null;
  private output: DynamicsCompressorNode | null = null;
  private master: GainNode | null = null;
  private volume = 1;
  private buffer: AudioBuffer | null = null;
  private smokeBuffer: AudioBuffer | null = null;
  private loading: Promise<void> | null = null;
  private voices = new Set<Voice>();
  private loops = new Map<MovementCue, Voice>();
  private movers: { unit: SceneUnit; cue: MovementCue }[] = [];
  private listener = new ReplayListener();
  private nextSpatial = 0;
  private last = new Map<string, number>();
  private generation = 0;
  private build: (() => SoundEvent[]) | null = null;
  private events: SoundEvent[] | null = null;

  setScene(build: (() => SoundEvent[]) | null, units: SceneUnit[] = []) {
    this.stop();
    this.build = build;
    this.events = null;
    this.movers = [];
    for (const unit of units) {
      const cue = movementCue(unit);
      if (cue) this.movers.push({ unit, cue });
    }
  }

  setVolume(value: number) {
    this.volume = value;
    if (!value) this.stop();
    if (!this.master) return;
    const { gain, context } = this.master;
    const now = context.currentTime, current = gain.value;
    gain.cancelScheduledValues(now);
    gain.setValueAtTime(current, now);
    gain.linearRampToValueAtTime(value, now + .015);
  }

  async unlock() {
    if (this.volume === 0) return;
    if (!this.ctx) {
      this.ctx = new AudioContext();
      this.output = this.ctx.createDynamicsCompressor();
      this.output.threshold.value = -10;
      this.output.knee.value = 8;
      this.output.ratio.value = 4;
      this.master = this.ctx.createGain();
      this.master.gain.value = this.volume;
      this.output.connect(this.master).connect(this.ctx.destination);
    }
    const ctx = this.ctx;
    const running = ctx.state === "running" ? Promise.resolve() : ctx.resume();
    const decode = async (url: string) => {
      const response = await fetch(url);
      if (!response.ok) throw new Error(`HTTP ${response.status}`);
      return ctx.decodeAudioData(await response.arrayBuffer());
    };
    this.loading ??= Promise.all([decode(bankUrl), decode(smokeUrl)]).then(([combat, smoke]) => {
      if (ctx === this.ctx) { this.buffer = combat; this.smokeBuffer = smoke; }
    }).catch(error => { this.loading = null; throw error; });
    await Promise.all([this.loading, running]);
  }

  private fade(voice: Voice, seconds = .015) {
    const { source, gain } = voice;
    const now = gain.context.currentTime;
    const current = gain.gain.value;
    gain.gain.cancelScheduledValues(now);
    gain.gain.setValueAtTime(current, now);
    gain.gain.linearRampToValueAtTime(0, now + seconds);
    source.stop(now + seconds);
    this.voices.delete(voice);
  }

  stop() {
    this.generation++;
    for (const voice of this.voices) this.fade(voice);
    for (const voice of this.loops.values()) this.fade(voice);
    this.loops.clear();
    this.nextSpatial = 0;
    this.last.clear();
  }

  async audition(cue: Cue, distance = 0) {
    if (this.volume === 0) return;
    const generation = this.generation;
    await this.unlock();
    if (this.generation === generation && !document.hidden) this.play(cue, 1, distanceMix(cue, distance), 1, null);
  }

  private play(cue: Cue, level: number, spatial: SpatialMix, rate: number, position: Point3 | null, loop = false) {
    const ctx = this.ctx;
    const buffer = isSmokeCue(cue) ? this.smokeBuffer : this.buffer;
    if (!ctx || !buffer || !this.output || !this.volume || ctx.state !== "running") return null;
    const priority = mix[cue][2];
    if (!loop && this.voices.size >= 6) {
      let lowest: Voice | null = null, value = priority;
      for (const voice of this.voices) {
        const other = mix[voice.cue][2];
        if (other < value) { lowest = voice; value = other; }
      }
      if (!lowest) return null;
      this.fade(lowest);
    }
    const source = ctx.createBufferSource(), gain = ctx.createGain(), stereo = ctx.createStereoPanner();
    source.buffer = buffer;
    source.playbackRate.value = rate;
    const filter = ctx.createBiquadFilter();
    filter.type = "lowpass";
    filter.Q.value = .707;
    filter.frequency.value = spatial.cutoff;
    gain.gain.value = loop ? 0 : level * spatial.gain;
    if (loop) gain.gain.setTargetAtTime(level * spatial.gain, ctx.currentTime, .060);
    stereo.pan.value = spatial.pan;
    source.connect(filter).connect(gain).connect(stereo).connect(this.output);
    const voice = { cue, source, filter, gain, stereo, level, position };
    if (!loop) this.voices.add(voice);
    source.onended = () => { this.voices.delete(voice); source.disconnect(); filter.disconnect(); gain.disconnect(); stereo.disconnect(); };
    const [offset, duration] = isSmokeCue(cue) ? smokeClips[cue] : bank.clips[cue];
    if (loop) {
      source.loop = true;
      source.loopStart = offset;
      source.loopEnd = offset + duration;
      source.start(0, offset);
    } else {
      if (cue === "rotor" || cue === "tracks") {
        const now = ctx.currentTime, peak = level * spatial.gain;
        gain.gain.setValueAtTime(0, now);
        gain.gain.linearRampToValueAtTime(peak, now + .05);
        gain.gain.setValueAtTime(peak, now + duration - .08);
        gain.gain.linearRampToValueAtTime(0, now + duration);
      }
      source.start(0, offset, duration);
    }
    return voice;
  }

  private updateVoice(voice: Voice, spatial: SpatialMix, level: number) {
    const now = voice.gain.context.currentTime;
    voice.gain.gain.setTargetAtTime(level * spatial.gain, now, .055);
    voice.filter.frequency.setTargetAtTime(spatial.cutoff, now, .055);
    voice.stereo.pan.setTargetAtTime(spatial.pan, now, .055);
  }

  private updateMovement(at: number) {
    const best = new Map<MovementCue, { spatial: SpatialMix; level: number; rate: number }>();
    const pos = { x: 0, y: 0, z: 0 }, previous = { ...pos };
    for (const { unit, cue } of this.movers) {
      const speed = movementSpeed(unit, at, pos, previous);
      if (!speed) continue;
      const spatial = this.listener.mix(cue, pos);
      const stride = Math.min(1, speed / (cue === "tracks" ? 11 : 32));
      const level = .36 + .38 * stride;
      const other = best.get(cue);
      if (spatial.gain * level < .028 || (other && other.spatial.gain * other.level >= spatial.gain * level)) continue;
      best.set(cue, { spatial, level, rate: .88 + .18 * stride });
    }
    for (const [cue, voice] of this.loops) {
      if (!best.has(cue)) { this.fade(voice, .12); this.loops.delete(cue); }
    }
    for (const [cue, { spatial, level, rate }] of best) {
      const voice = this.loops.get(cue);
      if (voice) {
        this.updateVoice(voice, spatial, level);
        voice.source.playbackRate.setTargetAtTime(rate, voice.source.context.currentTime, .10);
      } else {
        const created = this.play(cue, level, spatial, rate, null, true);
        if (created) this.loops.set(cue, created);
      }
    }
  }

  tick(from: number, to: number, stage: ReplayStage, shots: boolean, bullets: boolean, selected: number | null) {
    if (to <= from || !this.volume || !this.buffer || !this.ctx || !this.build || document.hidden) return;
    const events = this.events ??= this.build(), now = this.ctx.currentTime;
    this.listener.update(stage);
    if (now >= this.nextSpatial) {
      this.nextSpatial = now + .09;
      for (const voice of this.voices) {
        if (voice.position) this.updateVoice(voice, this.listener.mix(voice.cue, voice.position), voice.level);
      }
      this.updateMovement(to);
    }
    const picks = new Map<string, { e: SoundEvent; spatial: SpatialMix; rank: number }>();
    for (let i = lowerBound(events, from, e => e.at); i < events.length && events[i].at <= to; i++) {
      const e = events[i], [group, gap, priority] = mix[e.cue];
      if (e.at <= from || now - (this.last.get(group) ?? -Infinity) < gap) continue;
      if (!shots && e.cue !== "destroy" && e.cue !== "capture") continue;
      if (!bullets && group === "small") continue;
      const spatial = e.position ? this.listener.mix(e.cue, e.position) : distanceMix(e.cue, 0);
      const gain = e.gain * spatial.gain;
      if (gain < .025) continue;
      const rank = priority + gain + (e.unit === selected ? .7 : 0);
      if (rank > (picks.get(group)?.rank ?? -Infinity)) picks.set(group, { e, spatial, rank });
    }
    for (const { e, spatial } of [...picks.values()].sort((a, b) => b.rank - a.rank).slice(0, 3)) {
      const variation = ((Math.round(e.at * 100) + e.unit) % 9 - 4) * .009;
      if (this.play(e.cue, e.gain, spatial, e.cue === "capture" ? 1 : 1 + variation, e.position)) this.last.set(mix[e.cue][0], now);
    }
  }

  dispose() {
    this.setScene(null);
    this.output?.disconnect();
    this.master?.disconnect();
    if (this.ctx) void this.ctx.close();
    this.ctx = this.output = this.master = this.buffer = this.smokeBuffer = null;
  }
}
