import wasm from "../engine/target/wasm32-unknown-unknown/release/engine.wasm";
import materials from "../data/materials.json";
import brushData from "../data/brushes.json";

type Exports = Record<string, (...args: number[]) => number> & { memory: WebAssembly.Memory };
export interface Brush { id: string; name: string; color: number[]; vary: number; about: string; mat: number; temp: number; ph: number; dye: boolean; tool: number; kind: string; sound: string; flags: number; life: number; creature: number }

interface MaterialRow { id: string; name: string; kind: string; sound?: string; color: number[]; vary?: number; about?: string; temp?: number }
interface SpecialRow { name: string; color: number[]; about: string; mat?: string; ph?: number; dye?: boolean; tool?: number; flags?: number; life?: number; creature?: number }

export const MATERIALS = materials as MaterialRow[];
const special = brushData.special as Record<string, SpecialRow>;
const matIndex = (id: string) => MATERIALS.findIndex((m) => m.id === id);

export const GROUPS = brushData.groups;
export const BRUSHES: Record<string, Brush> = {};
for (const id of GROUPS.flatMap((g) => g.items)) {
  const s = special[id];
  const mat = matIndex(s ? s.mat ?? "empty" : id);
  const m = MATERIALS[mat]!;
  BRUSHES[id] = {
    id, mat, name: s?.name ?? m.name, color: s?.color ?? m.color, vary: m.vary ?? 0,
    about: s?.about ?? m.about ?? "", temp: m.temp ?? 20, ph: s?.ph ?? 0,
    dye: s?.dye ?? false, tool: s?.tool ?? 0, kind: s?.tool ? "tool" : s?.creature ? "creature" : m.kind,
    creature: s?.creature ?? 0,
    flags: s?.flags ?? 0, life: s?.life ?? 0,
    sound: m.sound ?? (m.kind === "solid" ? "rock" : "sand"),
  };
}

/** Brush ids by the number the engine gives each kind of creature. */
export const CREATURES = Object.values(BRUSHES).reduce<string[]>((all, b) => { if (b.creature) all[b.creature] = b.id; return all; }, []);
/** How far to drag before the next one is placed. */
const SPACING = [0, 11, 24, 7, 9, 9, 16, 14];
let placedAt = { x: -1e9, y: -1e9 };

/** The engine's flag for a solid that falls. */
const LOOSE = 4;

let x: Exports;
export async function loadEngine() {
  const { instance } = await WebAssembly.instantiate(wasm as BufferSource, {});
  x = instance.exports as Exports;
}

const bytes = (ptr: number, len: number) => new Uint8Array(x.memory.buffer, ptr >>> 0, len);

export const engine = {
  get width() { return x.width!() },
  get height() { return x.height!() },
  create: (w: number, h: number, open: boolean) => void x.create!(w, h, +open),
  resize: (w: number, h: number) => void x.resize!(w, h),
  step: () => void x.step!(),
  setGravity: (g: number) => void x.set_gravity!(g),
  setAmbient: (t: number) => void x.set_ambient!(t),
  setEdges: (open: boolean) => void x.set_edges!(+open),
  /** Returns the changed rows as [first, last], or null. */
  draw(all: boolean): [number, number] | null {
    const r = x.draw!(+all) >>> 0;
    return r === 0xffffffff ? null : [r >>> 16, r & 0xffff];
  },
  color: () => bytes(x.color_ptr!(), engine.width * engine.height * 4),
  data: () => bytes(x.data_ptr!(), engine.width * engine.height * 4),
  cells: () => bytes(x.cells_ptr!(), x.cells_len!()),
  air: () => ({ w: x.air_width!(), h: x.air_height!(), data: new Float32Array(x.memory.buffer, x.air_ptr!() >>> 0, x.air_width!() * x.air_height!()) }),
  /** Creatures and flying debris, which are not part of cells(). */
  extras: () => { const p = x.pack_extras!(); return bytes(p, x.extras_len!()); },
  /**
   * Call after writing into cells(), with the extras that go with them. A scene
   * from an older version also says what each of its material numbers means now.
   */
  restored(extras: Uint8Array, renamed?: number[]) {
    x.restored!();
    const p = x.extras_room!(extras.length);
    bytes(p, extras.length).set(extras);
    if (renamed) bytes(x.renamed_ptr!(), 256).set(renamed.slice(0, 256));
    x.unpack_extras!();
  },
  /** Blasts since the last call, as x, y and size. */
  booms(): number[][] {
    const n = x.booms_len!();
    if (!n) return [];
    const v = new Float32Array(x.memory.buffer, x.booms_ptr!() >>> 0, n * 3), list = Array.from({ length: n }, (_, k) => [...v.slice(k * 3, k * 3 + 3)]);
    x.calm!();
    return list;
  },
  population: () => x.population!(),
  /** A new press may place a creature right where the last one went. */
  lift: () => { placedAt = { x: -1e9, y: -1e9 }; },
  /** How much is landing, splashing, burning and so on since the last call, by kind of sound. */
  sounds(): Float32Array {
    const s = new Float32Array(x.memory.buffer, x.sounds_ptr!() >>> 0, x.sounds_len!()).slice();
    x.quiet!();
    return s;
  },
  found: () => (BigInt(x.found_high!() >>> 0) << 32n) | BigInt(x.found_low!() >>> 0),
  stroke(b: Brush, ax: number, ay: number, bx: number, by: number, o: { size: number; square: boolean; over: boolean; dye: string; loose?: boolean }) {
    if (b.creature) {
      const gap = SPACING[b.creature]!;
      const far = Math.hypot(bx - ax, by - ay), steps = Math.ceil(far / 2);
      for (let k = 0; k <= steps; k++) {
        const px = steps ? ax + ((bx - ax) * k) / steps : bx, py = steps ? ay + ((by - ay) * k) / steps : by;
        if (Math.hypot(px - placedAt.x, py - placedAt.y) < gap) continue;
        if (x.spawn!(b.creature, px, py)) placedAt = { x: px, y: py };
      }
      return;
    }
    if (b.tool) return void x.tool!(b.tool, ax, ay, bx, by, o.size, +o.square, 1);
    let dye = 0;
    if (b.dye) {
      const rgb = parseInt(o.dye.slice(1), 16);
      // Paint works by taking light away, so store what the colour lacks.
      dye = 0xffffff - rgb || 1;
    }
    const density = { solid: 1, wall: 1, liquid: 0.6, powder: 0.35, gas: 0.3, fire: 0.3 }[b.kind] ?? 1;
    x.paint!(ax, ay, bx, by, o.size, +o.square, +o.over, o.size < 1.5 ? 1 : density, b.mat, b.temp, b.ph, dye, b.flags | (o.loose && b.kind === "solid" ? LOOSE : 0), b.life);
  },
  /** What is under the pointer. */
  inspect(cx: number, cy: number) {
    const w = engine.width, h = engine.height;
    if (cx < 0 || cy < 0 || cx >= w || cy >= h) return null;
    const at = ((cy + 1) * (w + 2) + cx + 1) * 16;
    const v = new DataView(x.memory.buffer, (x.cells_ptr!() >>> 0) + at, 16);
    const loose = !!(v.getUint8(14) & 4);
    const creature = MATERIALS[v.getUint8(4)]!.id === "body" && !loose ? CREATURES[v.getUint8(6)] : undefined;
    return { creature, t: v.getFloat32(0, true), mat: v.getUint8(4), wet: v.getUint8(7), salt: v.getUint8(8), ph: v.getInt8(9), dye: [10, 11, 12].map((k) => v.getUint8(k)), burning: !!(v.getUint8(14) & 1), fair: !!(v.getUint8(14) & 64) };
  },
};
