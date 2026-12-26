// Recorded sounds. The engine adds up how much is landing, splashing or burning
// each frame, by kind of sound. Most kinds are one steady recording that never
// stops and only swells and fades. A few are single hits.
import boil from "./audio/boil.ogg";
import boom from "./audio/boom.ogg";
import chime from "./audio/chime.ogg";
import fire from "./audio/fire.ogg";
import gravel from "./audio/gravel.ogg";
import lava from "./audio/lava.ogg";
import leaf from "./audio/leaf.ogg";
import rain from "./audio/rain.ogg";
import rock from "./audio/rock.ogg";
import sand from "./audio/sand.ogg";
import sizzle from "./audio/sizzle.ogg";
import snow from "./audio/snow.ogg";
import water from "./audio/water.ogg";
import whoosh from "./audio/whoosh.ogg";
import wood from "./audio/wood.ogg";

/** `full` is how much has to happen in one frame for full loudness. */
interface Voice { name: string; file?: Uint8Array; gain: number; full: number; hit?: boolean }
/** In the order the engine counts them: see build.rs and world.rs. */
const VOICES: Voice[] = [
  { name: "sand", file: sand, gain: 0.45, full: 90 },
  { name: "gravel", file: gravel, gain: 0.35, full: 90 },
  { name: "rock", file: rock, gain: 0.55, full: 90 },
  { name: "leaf", file: leaf, gain: 0.5, full: 40 },
  { name: "snow", file: snow, gain: 0.5, full: 90 },
  { name: "wood", file: wood, gain: 0.7, full: 60, hit: true },
  // Everything without a recording of its own makes a small bloop.
  { name: "plain", gain: 0.22, full: 60, hit: true },
  { name: "water", file: water, gain: 0.4, full: 90 },
  { name: "boil", file: boil, gain: 0.6, full: 8 },
  { name: "sizzle", file: sizzle, gain: 0.35, full: 8 },
  { name: "fire", file: fire, gain: 0.7, full: 30 },
  { name: "lava", file: lava, gain: 0.7, full: 12 },
  { name: "rain", file: rain, gain: 0.9, full: 8 },
  { name: "whoosh", file: whoosh, gain: 0.45, full: 10, hit: true },
  { name: "boom", file: boom, gain: 0.75, full: 90, hit: true },
];
const CHIME = 0.45;

export class Sound {
  private ctx: AudioContext | null = null;
  private out!: GainNode;
  private beds: (GainNode | undefined)[] = [];
  private hits: Record<string, AudioBuffer> = {};
  private level = VOICES.map(() => 0);
  private next = VOICES.map(() => 0);
  /** Added by placing blocks, on top of what the engine reports. */
  private extra = VOICES.map(() => 0);

  /** Browsers only allow sound after a click or key press. */
  wake(volume: number) {
    if (this.ctx) { if (this.ctx.state === "suspended") void this.ctx.resume(); return; }
    try {
      const ctx = new AudioContext({ latencyHint: "interactive" });
      this.ctx = ctx;
      this.out = new GainNode(ctx, { gain: volume * volume });
      this.out.connect(new DynamicsCompressorNode(ctx, { threshold: -18, ratio: 4 })).connect(ctx.destination);
      this.hits.plain = bloop(ctx);
      void this.decode(chime).then((b) => { this.hits.chime = b; }, console.warn);
      VOICES.forEach(({ name, file, hit }, k) => {
        if (!file) return;
        void this.decode(file).then((b) => {
          if (hit) { this.hits[name] = b; return; }
          const src = new AudioBufferSourceNode(ctx, { buffer: seamless(ctx, b), loop: true });
          const bed = new GainNode(ctx, { gain: 0 });
          src.connect(bed).connect(this.out);
          src.start();
          this.beds[k] = bed;
        }).catch(console.warn);
      });
    } catch { this.ctx = null; }
  }

  /** Decoding takes the buffer away, so hand it a copy. */
  private decode(file: Uint8Array) { return this.ctx!.decodeAudioData(file.slice().buffer as ArrayBuffer); }

  volume(v: number) { if (this.ctx) this.out.gain.setTargetAtTime(v * v, this.ctx.currentTime, 0.03); }

  once(name: string, gain = CHIME) {
    const buffer = this.hits[name];
    if (!this.ctx || !buffer) return;
    const src = new AudioBufferSourceNode(this.ctx, { buffer });
    src.connect(new GainNode(this.ctx, { gain })).connect(this.out);
    src.start();
  }

  /** The player put down a block. `first` is the press, not the drag after it. */
  place(name: string, first: boolean) {
    const k = VOICES.findIndex((v) => v.name === name), v = VOICES[k];
    if (!v) return;
    if (!v.hit) this.extra[k] = first ? 60 : 12;
    else if (first) this.once(name, v.gain);
  }

  /** Follow what happened this frame. Pass null for silence. */
  play(heard: ArrayLike<number> | null) {
    const ctx = this.ctx;
    if (!ctx || ctx.state !== "running") return;
    const now = ctx.currentTime;
    VOICES.forEach((v, k) => {
      const amount = (heard ? heard[k]! : 0) + this.extra[k]!;
      this.extra[k] = 0;
      // Average over about a tenth of a second, so single frames never click.
      const level = (this.level[k] = this.level[k]! * 0.85 + amount * 0.15);
      const loud = Math.min(1, Math.log1p(level) / Math.log1p(v.full));
      if (!v.hit) {
        // Rises quickly, dies away slowly, like a pour settling.
        this.beds[k]?.gain.setTargetAtTime(loud * v.gain, now, amount > level ? 0.05 : 0.16);
      } else if (amount > 0.5 && now > this.next[k]!) {
        this.next[k] = now + (v.file ? 0.22 : 0.5);
        this.once(v.name, v.gain * (0.3 + loud * 0.5));
      }
    });
  }
}

/** Blend the end of a recording into its start, so it repeats without a gap. */
function seamless(ctx: BaseAudioContext, from: AudioBuffer): AudioBuffer {
  const skip = Math.round(from.sampleRate * 0.05), fade = Math.round(from.sampleRate * 0.6), n = from.length - 2 * skip - fade;
  const out = ctx.createBuffer(1, n, from.sampleRate), a = from.getChannelData(0), b = out.getChannelData(0);
  for (let i = 0; i < n; i++) b[i] = i < fade ? a[skip + i]! * Math.sqrt(i / fade) + a[skip + n + i]! * Math.sqrt(1 - i / fade) : a[skip + i]!;
  return out;
}

/** A soft round note that slides up, like a drop falling into a jar. */
function bloop(ctx: BaseAudioContext): AudioBuffer {
  const n = Math.round(ctx.sampleRate * 0.14), out = ctx.createBuffer(1, n, ctx.sampleRate), d = out.getChannelData(0);
  let phase = 0;
  for (let i = 0; i < n; i++) {
    const t = i / n;
    phase += (2 * Math.PI * (260 + 300 * t * t)) / ctx.sampleRate;
    d[i] = Math.sin(phase) * Math.min(1, t * 14) * (1 - t) ** 2;
  }
  return out;
}
