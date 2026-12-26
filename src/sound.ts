// Tiny synthesised sounds. The engine counts how hard powders land each frame,
// by kind of material, and every kind has its own short grain of noise.
interface Voice { tone: number; ring: number; length: number; gain: number }
const VOICES: Voice[] = [
  { tone: 5200, ring: 0.8, length: 0.03, gain: 0.9 }, // grain: a dry hiss
  { tone: 420, ring: 2.5, length: 0.07, gain: 1.5 }, // rock: a dull knock
  { tone: 900, ring: 0.5, length: 0.05, gain: 0.2 }, // soft: a hush
  { tone: 6400, ring: 14, length: 0.12, gain: 1.4 }, // glass: a tinkle
  { tone: 760, ring: 5, length: 0.06, gain: 1.5 }, // wood: a clack
  { tone: 1900, ring: 22, length: 0.2, gain: 1.8 }, // metal: a ting
];
const VARIANTS = 6;

export class Sound {
  private ctx: AudioContext | null = null;
  private out!: GainNode;
  private grains: AudioBuffer[][] = [];

  /** Browsers only allow sound after a click or key press. */
  wake(volume: number) {
    if (this.ctx) { if (this.ctx.state === "suspended") void this.ctx.resume(); return; }
    try {
      const ctx = new AudioContext({ latencyHint: "interactive" });
      this.ctx = ctx;
      const limit = ctx.createDynamicsCompressor();
      this.out = ctx.createGain();
      this.out.connect(limit).connect(ctx.destination);
      this.volume(volume);
      this.grains = VOICES.map((v) => Array.from({ length: VARIANTS }, () => grain(ctx, v)));
    } catch { this.ctx = null; }
  }

  volume(v: number) { if (this.ctx) this.out.gain.setTargetAtTime(v * v, this.ctx.currentTime, 0.02); }

  /** Play this frame's landings. */
  play(loudness: ArrayLike<number>) {
    const ctx = this.ctx;
    if (!ctx || ctx.state !== "running") return;
    for (let k = 0; k < VOICES.length; k++) {
      const hits = loudness[k]!;
      // Few landings give single ticks, many give a steady stream of grains.
      const n = Math.min(3, Math.floor(hits / 4 + Math.random()));
      const level = Math.min(1, 0.1 + Math.log1p(hits) * 0.16);
      for (let i = 0; i < n; i++) {
        const src = ctx.createBufferSource(), gain = ctx.createGain();
        src.buffer = this.grains[k]![Math.floor(Math.random() * VARIANTS)]!;
        src.playbackRate.value = 0.8 + Math.random() * 0.45;
        gain.gain.value = level * (0.5 + Math.random() * 0.5);
        src.connect(gain).connect(this.out);
        src.start(ctx.currentTime + Math.random() * 0.016);
      }
    }
  }
}

/** Noise through a resonant band-pass, fading out. */
function grain(ctx: BaseAudioContext, v: Voice): AudioBuffer {
  const n = Math.ceil(v.length * ctx.sampleRate), buffer = ctx.createBuffer(1, n, ctx.sampleRate), d = buffer.getChannelData(0);
  const w = (2 * Math.PI * v.tone * (0.85 + Math.random() * 0.3)) / ctx.sampleRate, a = Math.sin(w) / (2 * v.ring);
  let x1 = 0, x2 = 0, y1 = 0, y2 = 0, peak = 1e-6;
  for (let i = 0; i < n; i++) {
    const t = i / n, x = (Math.random() * 2 - 1) * (v.ring > 3 ? Math.exp(-t * 30) : 1);
    const y = (a * (x - x2) + 2 * Math.cos(w) * y1 - (1 - a) * y2) / (1 + a);
    x2 = x1; x1 = x; y2 = y1; y1 = y;
    d[i] = y * (1 - t) ** 2 * Math.min(1, i / 24);
    peak = Math.max(peak, Math.abs(d[i]!));
  }
  for (let i = 0; i < n; i++) d[i]! *= (v.gain * 0.3) / peak;
  return buffer;
}
