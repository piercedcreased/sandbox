// Soft synthesised sounds. The engine counts how hard powders land each frame,
// by kind of material. Fine powders are one smooth wash of filtered noise that
// swells and fades with the pour. Hard blocks add a few quiet knocks on top.
interface Wash { low: number; high: number; gain: number }
interface Knock { tone: number; ring: number; length: number; gain: number }
interface Voice { wash?: Wash; knock?: Knock }
const VOICES: Voice[] = [
  { wash: { low: 500, high: 3200, gain: 0.5 } }, // sand
  { wash: { low: 180, high: 1100, gain: 0.35 }, knock: { tone: 240, ring: 1.6, length: 0.09, gain: 0.3 } }, // rock
  { wash: { low: 250, high: 1300, gain: 0.3 } }, // snow, ash, seeds
  { wash: { low: 2200, high: 6500, gain: 0.1 }, knock: { tone: 3400, ring: 14, length: 0.16, gain: 0.16 } }, // glass
  { wash: { low: 200, high: 900, gain: 0.2 }, knock: { tone: 380, ring: 4, length: 0.08, gain: 0.35 } }, // wood
  { wash: { low: 700, high: 2400, gain: 0.08 }, knock: { tone: 1250, ring: 20, length: 0.25, gain: 0.2 } }, // metal
  { wash: { low: 140, high: 1000, gain: 0.6 } }, // dirt, clay
];

export class Sound {
  private ctx: AudioContext | null = null;
  private out!: GainNode;
  private beds: (GainNode | null)[] = [];
  private level = VOICES.map(() => 0);
  private knocks: (AudioBuffer[] | null)[] = [];
  private nextKnock = VOICES.map(() => 0);

  /** Browsers only allow sound after a click or key press. */
  wake(volume: number) {
    if (this.ctx) { if (this.ctx.state === "suspended") void this.ctx.resume(); return; }
    try {
      const ctx = new AudioContext({ latencyHint: "interactive" });
      this.ctx = ctx;
      this.out = new GainNode(ctx, { gain: volume * volume });
      this.out.connect(new DynamicsCompressorNode(ctx, { threshold: -18, ratio: 4 })).connect(ctx.destination);
      const noise = softNoise(ctx);
      this.beds = VOICES.map(({ wash }, k) => {
        if (!wash) return null;
        const src = new AudioBufferSourceNode(ctx, { buffer: noise, loop: true });
        const bed = new GainNode(ctx, { gain: 0 });
        src.connect(new BiquadFilterNode(ctx, { type: "highpass", frequency: wash.low, Q: 0.4 }))
          .connect(new BiquadFilterNode(ctx, { type: "lowpass", frequency: wash.high, Q: 0.4 })).connect(bed).connect(this.out);
        src.start(0, (k * 0.61) % noise.duration);
        return bed;
      });
      this.knocks = VOICES.map(({ knock }) => knock ? Array.from({ length: 5 }, () => knockSound(ctx, knock)) : null);
    } catch { this.ctx = null; }
  }

  volume(v: number) { if (this.ctx) this.out.gain.setTargetAtTime(v * v, this.ctx.currentTime, 0.03); }

  /** Follow this frame's landings. Pass null for silence. */
  play(landed: ArrayLike<number> | null) {
    const ctx = this.ctx;
    if (!ctx || ctx.state !== "running") return;
    const now = ctx.currentTime;
    VOICES.forEach(({ wash, knock }, k) => {
      const hits = landed ? landed[k]! : 0;
      // Average over about a tenth of a second, so single frames never click.
      const level = (this.level[k] = this.level[k]! * 0.85 + hits * 0.15);
      const loud = Math.min(1, Math.log1p(level) / 4.5);
      // Rises quickly, dies away slowly, like a pour settling.
      if (wash) this.beds[k]!.gain.setTargetAtTime(loud * wash.gain, now, hits > level ? 0.05 : 0.16);
      if (knock && hits > 0.5 && now > this.nextKnock[k]!) {
        // At most a dozen knocks a second, however much is falling.
        this.nextKnock[k] = now + 0.08 + Math.random() * 0.12;
        const src = new AudioBufferSourceNode(ctx, { buffer: this.knocks[k]![Math.floor(Math.random() * 5)]!, playbackRate: 0.8 + Math.random() * 0.4 });
        src.connect(new GainNode(ctx, { gain: knock.gain * (0.3 + loud * 0.7) })).connect(this.out);
        src.start();
      }
    });
  }
}

/** Four seconds of pink noise, gentler on the ear than plain white noise. */
function softNoise(ctx: BaseAudioContext): AudioBuffer {
  const rate = ctx.sampleRate, n = rate * 4, fade = Math.floor(rate / 4);
  const raw = new Float32Array(n + fade);
  let a = 0, b = 0, c = 0;
  for (let i = 0; i < raw.length; i++) {
    const w = Math.random() * 2 - 1;
    a = 0.99765 * a + w * 0.099046;
    b = 0.963 * b + w * 0.2965164;
    c = 0.57 * c + w * 1.0526913;
    raw[i] = (a + b + c + w * 0.1848) * 0.22;
  }
  const buffer = ctx.createBuffer(1, n, rate), d = buffer.getChannelData(0);
  // Blend the end into the start so the loop has no seam.
  for (let i = 0; i < n; i++) d[i] = i < fade ? raw[i]! * Math.sqrt(i / fade) + raw[n + i]! * Math.sqrt(1 - i / fade) : raw[i]!;
  return buffer;
}

/** A muffled tap: a short burst ringing through a band-pass, with soft edges. */
function knockSound(ctx: BaseAudioContext, k: Knock): AudioBuffer {
  const n = Math.ceil(k.length * ctx.sampleRate), buffer = ctx.createBuffer(1, n, ctx.sampleRate), d = buffer.getChannelData(0);
  const w = (2 * Math.PI * k.tone * (0.9 + Math.random() * 0.2)) / ctx.sampleRate, alpha = Math.sin(w) / (2 * k.ring);
  let x1 = 0, x2 = 0, y1 = 0, y2 = 0, peak = 1e-6;
  for (let i = 0; i < n; i++) {
    const t = i / n, x = (Math.random() * 2 - 1) * Math.exp(-t * 18);
    const y = (alpha * (x - x2) + 2 * Math.cos(w) * y1 - (1 - alpha) * y2) / (1 + alpha);
    x2 = x1; x1 = x; y2 = y1; y1 = y;
    d[i] = y * (1 - t) ** 2 * Math.min(1, i / (ctx.sampleRate * 0.004));
    peak = Math.max(peak, Math.abs(d[i]!));
  }
  for (let i = 0; i < n; i++) d[i]! /= peak;
  return buffer;
}
