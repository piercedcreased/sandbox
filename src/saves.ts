import { engine, MATERIALS } from "./engine";

// Save file: "SNDB", version (u16), header length (u32), JSON header, then the
// gzipped cells, followed by creatures and flying debris. The header lists
// material names in order, so saves still open after an update adds, removes or
// reorders materials.
const MAGIC = 0x42444e53;
/** 2 added creatures and debris. */
const VERSION = 2;
interface Header { w: number; h: number; materials: string[]; gravity: number; ambient: number; open: boolean }
export type World = Pick<Header, "gravity" | "ambient" | "open">;

const pipe = async (data: BlobPart, via: GenericTransformStream) =>
  new Uint8Array(await new Response(new Blob([data]).stream().pipeThrough(via as ReadableWritablePair<Uint8Array, Uint8Array>)).arrayBuffer());

export async function pack(world: World): Promise<Uint8Array> {
  const header: Header = { w: engine.width, h: engine.height, materials: MATERIALS.map((m) => m.id), ...world };
  const head = new TextEncoder().encode(JSON.stringify(header));
  const extras = engine.extras().slice(), cells = engine.cells();
  const all = new Uint8Array(cells.length + extras.length);
  all.set(cells);
  all.set(extras, cells.length);
  const body = await pipe(all, new CompressionStream("gzip"));
  const out = new Uint8Array(10 + head.length + body.length), v = new DataView(out.buffer);
  v.setUint32(0, MAGIC, true);
  v.setUint16(4, VERSION, true);
  v.setUint32(6, head.length, true);
  out.set(head, 10);
  out.set(body, 10 + head.length);
  return out;
}

export async function unpack(file: Uint8Array): Promise<World> {
  const v = new DataView(file.buffer, file.byteOffset, file.byteLength);
  if (file.length < 10 || v.getUint32(0, true) !== MAGIC) throw new Error("That file isn't a SANDBOX save.");
  if (v.getUint16(4, true) > VERSION) throw new Error("This save comes from a newer version of the game. Restart to update, then open it again.");
  const n = v.getUint32(6, true);
  const head = JSON.parse(new TextDecoder().decode(file.subarray(10, 10 + n))) as Header;
  const size = (head.w + 2) * (head.h + 2) * 16;
  if (!(head.w >= 16 && head.h >= 16 && head.w <= 4096 && head.h <= 4096)) throw new Error("That save is damaged.");
  const cells = await pipe(file.slice(10 + n), new DecompressionStream("gzip")).catch(() => { throw new Error("That save is damaged."); });
  if (cells.length < size) throw new Error("That save is damaged.");
  const map = head.materials.map((id) => Math.max(0, MATERIALS.findIndex((m) => m.id === id)));
  for (let i = 4; i < size; i += 16) cells[i] = map[cells[i]!] ?? 0;
  engine.create(head.w, head.h, head.open);
  engine.cells().set(cells.subarray(0, size));
  engine.setGravity(head.gravity);
  engine.setAmbient(head.ambient);
  engine.restored(cells.subarray(size), map);
  return head;
}

export interface Slot { id: number; name: string; date: number; thumb: string; file: Uint8Array }

const db = new Promise<IDBDatabase>((ok, fail) => {
  const r = indexedDB.open("sandbox", 1);
  r.onupgradeneeded = () => r.result.createObjectStore("saves", { keyPath: "id" });
  r.onsuccess = () => ok(r.result);
  r.onerror = () => fail(r.error);
});
db.catch(() => {});
async function ask<T>(mode: IDBTransactionMode, f: (s: IDBObjectStore) => IDBRequest<T>): Promise<T> {
  const s = (await db).transaction("saves", mode).objectStore("saves");
  return new Promise((ok, fail) => { const r = f(s); r.onsuccess = () => ok(r.result); r.onerror = () => fail(r.error); });
}
/** Slot 0 is the scene that was open when the game last closed. */
export const slots = {
  list: async () => (await ask<Slot[]>("readonly", (s) => s.getAll())).filter((s) => s.id).sort((a, b) => b.date - a.date),
  get: (id: number) => ask<Slot | undefined>("readonly", (s) => s.get(id)),
  put: (slot: Slot) => ask("readwrite", (s) => s.put(slot)),
  remove: (id: number) => ask("readwrite", (s) => s.delete(id)),
};

/** Recent states, for rewind and undo. Older ones drop out when memory runs short. */
export class History {
  private list: { cells: Uint8Array; extras: Uint8Array; mark: boolean; tick: number }[] = [];
  private limit = 192 * 1024 * 1024;
  /** Ticks between automatic snapshots, so the budget covers about ten seconds. */
  get interval() { return Math.max(10, Math.ceil(600 / (this.limit / engine.cells().length))); }
  get seconds() { return this.list.length ? (this.tick - this.list[0]!.tick) / 60 : 0; }
  tick = 0;
  push(mark = false) {
    const size = engine.cells().length;
    this.list = this.list.filter((s) => s.cells.length === size);
    const old = (this.list.length + 1) * size > this.limit || this.list.length > 90 ? this.list.shift() : undefined;
    const cells = old?.cells ?? new Uint8Array(size);
    cells.set(engine.cells());
    this.list.push({ cells, extras: engine.extras().slice(), mark, tick: this.tick });
  }
  back(): boolean {
    const s = this.list.pop();
    if (!s || s.cells.length !== engine.cells().length) return false;
    engine.cells().set(s.cells);
    engine.restored(s.extras);
    this.tick = s.tick;
    return true;
  }
  undo(): boolean {
    const i = this.list.findLastIndex((s) => s.mark);
    if (i < 0) return false;
    this.list.length = i + 1;
    return this.back();
  }
  clear() { this.list = []; }
}
