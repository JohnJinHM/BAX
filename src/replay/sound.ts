import { Vector3 } from "three";
import bank from "../replay-soundbank/bank.json";
import bankUrl from "../replay-soundbank/combat.ogg?url";
import { lowerBound } from "./scene";
import type { Cue, SoundEvent } from "./sound-events";
import type { ReplayStage } from "./stage";

// 同组共用真实时间冷却。留出击毁与占领声部，快进时仍能听清单个事件。
const mix: Record<Cue, [group: string, gap: number, priority: number]> = {
  select: ["ui", 0, 6], capture: ["capture", .48, 6], destroy: ["destroy", .31, 5],
  rifle: ["small", .18, 1], machineGun: ["small", .18, 2], autocannon: ["gun", .17, 2],
  mainGun: ["gun", .17, 4], artillery: ["gun", .18, 4], mortar: ["gun", .17, 3],
  launch: ["launch", .22, 4], hit: ["hit", .17, 2], ground: ["blast", .22, 3], airburst: ["blast", .22, 3],
};

export class ReplayAudio {
  private ctx: AudioContext | null = null;
  private output: DynamicsCompressorNode | null = null;
  private master: GainNode | null = null;
  private volume = 1;
  private buffer: AudioBuffer | null = null;
  private loading: Promise<void> | null = null;
  private voices = new Map<AudioBufferSourceNode, { gain: GainNode; priority: number }>();
  private last = new Map<string, number>();
  private generation = 0;
  private build: (() => SoundEvent[]) | null = null;
  private events: SoundEvent[] | null = null;
  private point = new Vector3();

  setScene(build: (() => SoundEvent[]) | null) {
    this.stop();
    this.build = build;
    this.events = null;
  }

  setVolume(value: number) {
    this.volume = value;
    if (!this.master) return;
    const { gain, context } = this.master;
    const now = context.currentTime, current = gain.value;
    gain.cancelScheduledValues(now);
    gain.setValueAtTime(current, now);
    gain.linearRampToValueAtTime(value, now + .015);
  }

  async unlock() {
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
    this.loading ??= fetch(bankUrl).then(async response => {
      if (!response.ok) throw new Error(`HTTP ${response.status}`);
      const buffer = await ctx.decodeAudioData(await response.arrayBuffer());
      if (ctx === this.ctx) this.buffer = buffer;
    }).catch(error => { this.loading = null; throw error; });
    await Promise.all([this.loading, running]);
  }

  private fade(source: AudioBufferSourceNode, gain: GainNode) {
    const now = gain.context.currentTime;
    gain.gain.setValueAtTime(gain.gain.value, now);
    gain.gain.linearRampToValueAtTime(0, now + .012);
    source.stop(now + .012);
    this.voices.delete(source);
  }

  stop() {
    this.generation++;
    for (const [source, voice] of this.voices) this.fade(source, voice.gain);
    this.last.clear();
  }

  async audition(cue: Cue) {
    if (this.volume === 0) return;
    const generation = this.generation;
    await this.unlock();
    if (this.generation === generation && !document.hidden) this.play(cue, 1, 0, 1);
  }

  private play(cue: Cue, level: number, pan: number, rate: number) {
    const ctx = this.ctx;
    if (!ctx || !this.buffer || !this.output || !this.volume || ctx.state !== "running") return false;
    const priority = mix[cue][2];
    if (this.voices.size >= 6) {
      let lowest: AudioBufferSourceNode | null = null, value = priority;
      for (const [node, voice] of this.voices) {
        if (voice.priority < value) { lowest = node; value = voice.priority; }
      }
      if (!lowest) return false;
      this.fade(lowest, this.voices.get(lowest)!.gain);
    }
    const source = ctx.createBufferSource(), gain = ctx.createGain(), stereo = ctx.createStereoPanner();
    source.buffer = this.buffer;
    source.playbackRate.value = rate;
    gain.gain.value = level;
    stereo.pan.value = pan;
    source.connect(gain).connect(stereo).connect(this.output);
    this.voices.set(source, { gain, priority });
    source.onended = () => { this.voices.delete(source); source.disconnect(); gain.disconnect(); stereo.disconnect(); };
    const [offset, duration] = bank.clips[cue];
    source.start(0, offset, duration);
    return true;
  }

  tick(from: number, to: number, stage: ReplayStage, shots: boolean, bullets: boolean, selected: number | null) {
    if (to <= from || !this.volume || !this.buffer || !this.ctx || !this.build || document.hidden) return;
    const events = this.events ??= this.build(), now = this.ctx.currentTime;
    const picks = new Map<string, { e: SoundEvent; gain: number; pan: number; rank: number }>();
    for (let i = lowerBound(events, from, e => e.at); i < events.length && events[i].at <= to; i++) {
      const e = events[i], [group, gap, priority] = mix[e.cue];
      if (e.at <= from || now - (this.last.get(group) ?? -Infinity) < gap) continue;
      if (!shots && e.cue !== "destroy" && e.cue !== "capture") continue;
      if (!bullets && group === "small") continue;
      let gain = e.gain, pan = 0;
      if (e.position) {
        const pt = stage.toScreen(this.point.copy(e.position));
        if (!pt) continue;
        const x = 2 * pt.x / stage.width - 1, y = 2 * pt.y / stage.height - 1;
        if (Math.abs(x) > 1 || Math.abs(y) > 1) continue;
        gain *= (1 - .39 * Math.min(1, Math.hypot(x, y))) * Math.min(1, Math.sqrt(2000 / stage.span));
        pan = x * .78;
      }
      const rank = priority + gain + (e.unit === selected ? .7 : 0);
      if (rank > (picks.get(group)?.rank ?? -Infinity)) picks.set(group, { e, gain, pan, rank });
    }
    for (const { e, gain, pan } of [...picks.values()].sort((a, b) => b.rank - a.rank).slice(0, 3)) {
      const variation = ((Math.round(e.at * 100) + e.unit) % 9 - 4) * .009;
      if (this.play(e.cue, gain, pan, e.cue === "capture" ? 1 : 1 + variation)) this.last.set(mix[e.cue][0], now);
    }
  }

  dispose() {
    this.setScene(null);
    this.output?.disconnect();
    this.master?.disconnect();
    if (this.ctx) void this.ctx.close();
    this.ctx = this.output = this.master = this.buffer = null;
  }
}
