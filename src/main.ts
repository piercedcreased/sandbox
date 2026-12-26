import { BRUSHES, GROUPS, MATERIALS, engine, loadEngine } from "./engine";
import { LOOKS, Renderer, VIEWS, type ViewOptions } from "./gl";
import { ICONS } from "./icons";
import { History, pack, slots, unpack, type Slot } from "./saves";
import { Sound } from "./sound";
import { starterScene } from "./starter";
import discoveries from "../data/discoveries.json";
import news from "../data/news.json";
import pkg from "../package.json";

interface UpdateStatus { state: "checking" | "current" | "downloading" | "ready" | "offline"; version?: string; reason?: string }
interface Shell { alive?(): void; onUpdate(f: (s: UpdateStatus) => void): void; check(): void; onSave(f: () => Promise<void>): void; restart(): void }
declare global { interface Window { shell?: Shell } }

const $ = <T extends HTMLElement = HTMLElement>(id: string) => document.getElementById(id) as T;
const TICK = 1000 / 60;
const SPEEDS = [0.1, 0.25, 0.5, 1, 2, 4, 8, 0];
const SIZES: [string, number, number][] = [["Small", 320, 180], ["Medium", 640, 360], ["Large", 960, 540], ["Huge", 1920, 1080]];

const defaults = {
  brush: "sand", size: 6, square: false, over: false, loose: false, sound: true, volume: 0.6, dye: "#d0308c", speed: 1,
  look: 0, view: 0, viewMix: 0.85, bloom: 0.6, light: 1, grain: 1, calm: matchMedia("(prefers-reduced-motion: reduce)").matches,
  /** Background colour, or empty for the one that belongs to each look. */
  sky: "",
  gravity: 0, ambient: 20, open: false, background: false, outline: true, found: [] as string[], seen: "",
};
const S = { ...defaults };
let firstRun = false;
try { firstRun = !localStorage.getItem("settings"); Object.assign(S, JSON.parse(localStorage.getItem("settings") ?? "{}")); } catch { /* first run, or storage is off */ }
if (!BRUSHES[S.brush]) S.brush = "sand";
const keep = () => { try { localStorage.setItem("settings", JSON.stringify(S)); } catch { /* storage is off */ } };

const canvas = $<HTMLCanvasElement>("view"), ring = $("ring");
const history = new History();
const sound = new Sound();
let renderer: Renderer;
let paused = false, rewinding = false, dirty = true, redraw = true;
let pointer: { x: number; y: number; inside: boolean } = { x: 0, y: 0, inside: false };
let stroke: { brush: string; x: number; y: number; line: boolean } | null = null;

const el = <K extends keyof HTMLElementTagNameMap>(tag: K, props: Record<string, unknown> = {}, ...kids: (Node | string)[]) => {
  const e = Object.assign(document.createElement(tag), props);
  e.append(...kids);
  return e;
};

function toast(title: string, text = "") {
  const t = el("div", { className: "toast" }, el("b", {}, title), text);
  $("toasts").append(t);
  while ($("toasts").children.length > 3) $("toasts").firstChild!.remove();
  setTimeout(() => t.remove(), 6000);
}

// ------------------------------------------------------------------ palette

function swatch(id: string) {
  const b = BRUSHES[id]!, c = el("canvas", { width: 12, height: 12 }), g = c.getContext("2d")!;
  const icon = ICONS[id];
  if (icon) {
    icon.rows.forEach((row, y) => [...row].forEach((ch, x) => { if (ch !== ".") { g.fillStyle = icon.colors[ch]!; g.fillRect(x, y, 1, 1); } }));
    return c;
  }
  let seed = id.length * 97 + id.charCodeAt(0);
  for (let y = 0; y < 12; y++) for (let x = 0; x < 12; x++) {
    seed = (seed * 16807) % 2147483647;
    const n = ((seed % 100) / 50 - 1) * (b.vary * 0.8 + 3) + (y === 0 ? 14 : y === 11 ? -14 : 0);
    let rgb = b.color;
    if (id === "dye") rgb = [[214, 48, 140], [48, 150, 214], [230, 190, 40]][Math.floor((x + y * 0.6) / 6.3) % 3]!;
    if (id === "fire" || id === "lava") rgb = [rgb[0]!, rgb[1]! + (y - 6) * (id === "fire" ? 12 : 5), rgb[2]!];
    g.fillStyle = `rgb(${rgb.map((v) => Math.max(0, Math.min(255, v + n)))})`;
    g.fillRect(x, y, 1, 1);
  }
  return c;
}

function pick(id: string) {
  S.brush = id;
  for (const b of document.querySelectorAll<HTMLElement>(".mat")) b.setAttribute("aria-pressed", String(b.dataset.id === id));
  $("dyelabel").hidden = !BRUSHES[id]!.dye;
  $("loose").hidden = BRUSHES[id]!.kind !== "solid";
  keep();
}

function buildPalette() {
  for (const g of GROUPS) {
    const grid = el("div", { className: "grid" });
    for (const id of g.items) {
      const b = el("button", { className: "mat", title: BRUSHES[id]!.about, onclick: () => pick(id) }, swatch(id), el("span", {}, BRUSHES[id]!.name));
      b.dataset.id = id;
      grid.append(b);
    }
    $("palette").append(el("h3", {}, g.name), grid);
  }
}

// ------------------------------------------------------------------ canvas

/** Draws fewer screen pixels when the graphics chip can't keep up. */
let coarse = 1;
function fit() {
  const stage = $("stage"), dpr = devicePixelRatio || 1, w = engine.width, h = engine.height;
  const room = Math.min((stage.clientWidth * dpr) / w, (stage.clientHeight * dpr) / h);
  // Whole-number zoom keeps squares even; below 1x or when it wastes a lot of room, just fill.
  const zoom = room >= 1 && Math.floor(room) / room > 0.82 ? Math.floor(room) : room;
  const outW = Math.round(w * zoom), outH = Math.round(h * zoom);
  canvas.width = Math.round(outW / coarse);
  canvas.height = Math.round(outH / coarse);
  canvas.style.width = `${outW / dpr}px`;
  canvas.style.height = `${outH / dpr}px`;
  redraw = true;
  placeRing();
}

const cellPx = () => canvas.clientWidth / engine.width;
/**
 * Up to a point the brush outline is part of the system cursor itself, so it
 * can't trail behind the pointer. Cursors have a size limit, so a larger
 * outline is drawn on the page and replaces the cursor: always exactly one.
 */
const CURSOR_LIMIT = 96;
const fitsCursor = (d: number) => (d + 4) * (devicePixelRatio || 1) <= CURSOR_LIMIT;
let cursorKey = "";
function drawCursor(d: number) {
  const dpr = devicePixelRatio || 1, whole = S.outline && fitsCursor(d);
  if (S.outline && !whole) { cursorKey = ""; canvas.style.cursor = "none"; return; }
  const key = [whole ? Math.round(d) : 0, S.square, dpr].join();
  if (key === cursorKey) return;
  cursorKey = key;
  const size = whole ? Math.max(16, Math.ceil(d) + 4) : 16, mid = size / 2;
  const c = el("canvas", { width: Math.round(size * dpr), height: Math.round(size * dpr) }), g = c.getContext("2d")!;
  g.scale(c.width / size, c.height / size);
  // A small brush is a solid dot. From 10px it opens up into a hollow outline.
  const hollow = whole && d >= 10, w = hollow ? d : Math.max(5, whole ? d : 5);
  g.beginPath();
  if (S.square) g.rect(mid - w / 2, mid - w / 2, w, w);
  else g.arc(mid, mid, w / 2, 0, Math.PI * 2);
  g.strokeStyle = "rgb(0 0 0 / .7)";
  g.lineWidth = hollow ? 3 : 2;
  g.stroke();
  g.strokeStyle = g.fillStyle = "#fff";
  g.lineWidth = 1;
  if (hollow) g.stroke();
  else g.fill();
  canvas.style.cursor = `image-set(url(${c.toDataURL()}) ${dpr}x) ${Math.floor(mid)} ${Math.floor(mid)}, crosshair`;
}

function placeRing() {
  const d = Math.max(4, S.size * 2 * cellPx());
  drawCursor(d);
  const show = pointer.inside && S.outline && !fitsCursor(d);
  ring.style.opacity = show ? "1" : "0";
  if (!show) return;
  const box = canvas.getBoundingClientRect(), stage = $("stage").getBoundingClientRect();
  ring.style.width = ring.style.height = `${d}px`;
  ring.style.borderRadius = S.square ? "0" : "50%";
  ring.style.transform = `translate(${box.left - stage.left + pointer.x * cellPx() - d / 2}px,${box.top - stage.top + pointer.y * cellPx() - d / 2}px)`;
}

/** What to call it: creatures share one material, and so do both kinds of cloud. */
function kindOf(c: { mat: number; fair: boolean; creature?: string }) {
  if (c.creature) return c.creature;
  const id = MATERIALS[c.mat]!.id;
  return id === "cloud" && !c.fair ? "raincloud" : id;
}

function track(e: PointerEvent) {
  const r = canvas.getBoundingClientRect();
  pointer = { x: ((e.clientX - r.left) / r.width) * engine.width, y: ((e.clientY - r.top) / r.height) * engine.height, inside: true };
}

canvas.addEventListener("pointerdown", (e) => {
  track(e);
  e.preventDefault();
  if (e.button === 1) {
    const c = engine.inspect(Math.floor(pointer.x), Math.floor(pointer.y));
    const id = c && kindOf(c);
    if (id && BRUSHES[id]) pick(id);
    return;
  }
  if (e.button > 2) return;
  try { canvas.setPointerCapture(e.pointerId); } catch { /* the finger has already lifted */ }
  history.push(true);
  engine.lift();
  stroke = { brush: e.button === 2 ? "erase" : S.brush, x: pointer.x, y: pointer.y, line: e.shiftKey };
  // Paint now, not on the next frame: a trackpad tap can be over by then.
  apply();
  placed(true);
});
canvas.addEventListener("pointermove", (e) => { track(e); placeRing(); apply(); placed(false); });
canvas.addEventListener("pointerup", (e) => {
  track(e);
  if (stroke) { stroke.line = false; apply(); }
  stroke = null;
});
canvas.addEventListener("pointercancel", () => { stroke = null; });
canvas.addEventListener("pointerleave", () => { pointer.inside = false; placeRing(); });
canvas.addEventListener("contextmenu", (e) => e.preventDefault());
let scrolled = 0;
$("stage").addEventListener("wheel", (e) => { 
  e.preventDefault();
  // A mouse wheel sends one big step, a trackpad many tiny ones: add them up.
  scrolled += e.deltaMode ? e.deltaY * 40 : e.deltaY;
  const steps = Math.trunc(scrolled / 40);
  if (!steps) return;
  scrolled -= steps * 40;
  resizeBrush(-Math.sign(steps));
}, { passive: false });

function apply() {
  if (!stroke || stroke.line) return;
  engine.stroke(BRUSHES[stroke.brush]!, stroke.x, stroke.y, pointer.x, pointer.y, { ...S, size: S.size === 1 ? 0.7 : S.size });
  stroke.x = pointer.x;
  stroke.y = pointer.y;
  dirty = redraw = true;
}

/** Blocks and gases make a sound as you place them. The rest is heard when it lands or flows. */
function placed(first: boolean) {
  if (!stroke || !S.sound) return;
  const b = BRUSHES[stroke.brush]!;
  if (b.kind === "solid" && !S.loose) sound.place(b.sound, first);
  else if (first && ["solid", "gas", "wall", "creature"].includes(b.kind)) sound.place("plain", true);
}

function resizeBrush(by: number) {
  S.size = Math.max(1, Math.min(60, S.size + by * Math.max(1, Math.round(S.size / 8))));
  $<HTMLInputElement>("size").value = String(S.size);
  $("sizeout").textContent = String(S.size);
  placeRing();
  keep();
}

// ------------------------------------------------------------------ loop

let last = 0, owed = 0, ticks = 0, frames = 0, paceAt = 0;
function frame(now: number) {
  requestAnimationFrame(frame);
  const dt = Math.min(100, now - last);
  last = now;
  if (rewinding) {
    if (frames % 2 === 0 && !history.back()) rewinding = false;
    redraw = true;
  } else {
    if (!paused) {
      apply();
      owed = S.speed ? Math.min(owed + (dt / TICK) * S.speed, Math.max(2, S.speed * 2)) : 1e9;
      const stop = performance.now() + 9;
      while (owed >= 1 && performance.now() < stop) {
        tick();
        owed--;
      }
      if (!S.speed) owed = 0;
    }
  }
  const landed = engine.sounds();
  sound.play(S.sound && !rewinding && !paused ? landed : null);
  blasts(now);
  renderer.frame(S as ViewOptions, now / 1000, redraw);
  redraw = false;
  frames++;
  if (now - paceAt > 500) { report(now); }
}

/** Each blast sends a ripple through the picture and gives it a small shake. */
let ripples: { x: number; y: number; size: number; at: number }[] = [];
let shake = 0;
function blasts(now: number) {
  for (const [x, y, size] of engine.booms()) {
    if (S.calm) continue;
    ripples.push({ x: x!, y: y!, size: size!, at: now });
    shake = Math.min(7, Math.hypot(shake, size! / 14));
  }
  ripples = ripples.filter((r) => now - r.at < 700).slice(-4);
  renderer.waves.fill(0);
  ripples.forEach((r, k) => {
    const age = (now - r.at) / 700;
    renderer.waves.set([r.x, r.y, r.size * 2.6 * Math.sqrt(age), (1 - age) ** 2 * Math.min(1, r.size / 45)], k * 4);
  });
  if (!shake) return;
  shake = shake < 0.3 ? 0 : shake * 0.88;
  canvas.style.transform = shake ? `translate(${(Math.random() - 0.5) * shake * 2}px,${(Math.random() - 0.5) * shake * 2}px)` : "";
}

function tick() {
  engine.step();
  ticks++;
  dirty = true;
  if (++history.tick % history.interval === 0) history.push();
}

function report(now: number) {
  const span = now - paceAt, rate = (ticks * TICK) / span, fps = Math.round((frames * 1000) / span);
  const want = S.speed;
  const speed = paused ? "Paused" : !want ? `Max speed, running at ${rate.toFixed(1)}×` : rate < want * 0.9 ? `${want}× (running at ${rate.toFixed(1)}×)` : `${want}×`;
  $("pace").textContent = `${speed}   ${engine.width} × ${engine.height}   ${fps} fps`;
  ticks = frames = 0;
  paceAt = now;
  probe();
  checkFound();
  // Two slow seconds in a row: draw with less detail from now on.
  slow = !document.hidden && fps < 40 ? slow + 1 : 0;
  if (slow >= 4 && coarse === 1 && canvas.width > engine.width * 1.5) { coarse = Math.min(2, canvas.width / engine.width); fit(); }
}
let slow = 0;

function probe() {
  const c = pointer.inside ? engine.inspect(Math.floor(pointer.x), Math.floor(pointer.y)) : null;
  if (!c) { $("probe").textContent = BRUSHES[S.brush]!.about; return; }
  const crowd = c.creature === "ant" ? "Ant" : undefined;
  const parts = [crowd ?? BRUSHES[kindOf(c)]?.name ?? MATERIALS[c.mat]!.name, `${Math.round(c.t)} °C`];
  // Plants keep other things in these fields.
  const watery = ["water", "ice", "dirt", "sand", "clay"].includes(MATERIALS[c.mat]!.id);
  if (watery && c.salt > 5) parts.push(`${Math.round(c.salt / 2.55)}% salt`);
  if (watery && c.ph < -5) parts.push(`acid ${Math.round(-c.ph / 1.27)}%`);
  if (watery && c.ph > 5) parts.push(`base ${Math.round(c.ph / 1.27)}%`);
  if (!c.creature && c.wet > 40) parts.push("wet");
  if (!["body", "fire"].includes(MATERIALS[c.mat]!.id) && Math.max(...c.dye) > 20) parts.push("dyed");
  if (c.burning) parts.push("burning");
  $("probe").textContent = parts.join(", ");
}

let seen = 0n;
function checkFound() {
  const now = engine.found();
  if (now === seen) return;
  seen = now;
  discoveries.forEach((d, i) => {
    if (!(now >> BigInt(i) & 1n) || S.found.includes(d.id)) return;
    S.found.push(d.id);
    toast(d.name, d.text);
    if (S.sound) sound.once("chime");
  });
  keep();
  drawBook();
}

function drawBook() {
  const n = discoveries.filter((d) => S.found.includes(d.id)).length;
  $("count").textContent = `${n}/${discoveries.length}`;
  $("book").replaceChildren(...discoveries.map((d) => {
    const got = S.found.includes(d.id);
    return el("div", { className: got ? "note" : "note hidden" }, el("h3", {}, got ? d.name : "Not found yet"), el("p", {}, got ? d.text : d.hint));
  }));
}

// ------------------------------------------------------------------ controls

function setPaused(p: boolean) {
  paused = p;
  $("playlabel").textContent = p ? "Play" : "Pause";
  $("playicon").setAttribute("d", p ? "M5 3l12 7-12 7z" : "M5 3h4v14H5zM11 3h4v14h-4z");
}
function undo() { if (history.undo()) redraw = dirty = true; else toast("Nothing to undo"); }
function step() { setPaused(true); tick(); redraw = true; }

function fillSelect(id: string, names: readonly string[], value: number, on: (i: number) => void) {
  const s = $<HTMLSelectElement>(id);
  s.append(...names.map((n, i) => el("option", { value: String(i) }, n)));
  s.value = String(value);
  s.onchange = () => { on(+s.value); keep(); redraw = true; s.blur(); };
}

function drawer(name: string) {
  const box = $("drawer"), same = !box.hidden && box.dataset.open === name;
  box.hidden = same;
  box.dataset.open = name;
  $("drawertitle").textContent = { book: "Notebook", saves: "Scenes", options: "Options" }[name]!;
  for (const id of ["book", "saves", "options"]) $(id).hidden = id !== name;
  if (name === "saves" && !same) void drawSlots();
}

function setLoose(on: boolean) { S.loose = on; $("loose").setAttribute("aria-pressed", String(on)); keep(); }
function setSound(on: boolean) { S.sound = on; $("mute").textContent = on ? "Sound on" : "Sound off"; keep(); }

function buildControls() {
  setLoose(S.loose);
  setSound(S.sound);
  $("loose").onclick = () => setLoose(!S.loose);
  $("mute").onclick = () => setSound(!S.sound);
  for (const e of ["pointerdown", "keydown"]) addEventListener(e, () => sound.wake(S.volume));
  $("play").onclick = () => setPaused(!paused);
  $("stepper").onclick = step;
  $("undo").onclick = undo;
  const rw = $("rewind");
  rw.onpointerdown = () => { rewinding = true; };
  addEventListener("pointerup", () => { rewinding = false; });
  fillSelect("speed", SPEEDS.map((s) => (s ? `${s}×` : "Max")), SPEEDS.indexOf(S.speed), (i) => { S.speed = SPEEDS[i]!; });
  fillSelect("look", LOOKS, S.look, (i) => { S.look = i; });
  fillSelect("data", VIEWS, S.view, (i) => { S.view = i; });
  const size = $<HTMLInputElement>("size");
  size.oninput = () => { S.size = +size.value; resizeBrush(0); };
  size.value = String(S.size);
  resizeBrush(0);
  const shape = $("shape"), over = $("over"), dye = $<HTMLInputElement>("dye");
  shape.classList.toggle("sq", S.square);
  shape.onclick = () => { S.square = !S.square; shape.classList.toggle("sq", S.square); placeRing(); keep(); };
  over.setAttribute("aria-pressed", String(S.over));
  over.onclick = () => { S.over = !S.over; over.setAttribute("aria-pressed", String(S.over)); keep(); };
  dye.value = S.dye;
  dye.oninput = () => { S.dye = dye.value; keep(); };
  for (const b of document.querySelectorAll<HTMLElement>("[data-drawer]")) b.onclick = () => drawer(b.dataset.drawer!);
  $("shut").onclick = () => drawer($("drawer").dataset.open!);

  addEventListener("keydown", (e) => {
    if ((e.target as HTMLElement).matches("input:not([type=range]),select")) return;
    const key = e.key.toLowerCase();
    if (e.ctrlKey || e.metaKey) { if (key === "z") { e.preventDefault(); undo(); } return; }
    if (key === " ") { e.preventDefault(); if (!e.repeat) setPaused(!paused); }
    else if (key === ".") step();
    else if (key === "[") resizeBrush(-1);
    else if (key === "]") resizeBrush(1);
    else if (key === "r") rewinding = true;
    else if (key === "e") pick("erase");
    else if (key === "f") setLoose(!S.loose);
    else if (key === "m") setSound(!S.sound);
    else if (key === "l") { const s = $<HTMLSelectElement>("look"); s.value = String((S.look + 1) % LOOKS.length); s.dispatchEvent(new Event("change")); }
    else if (key === "escape" && !$("drawer").hidden) drawer($("drawer").dataset.open!);
  });
  addEventListener("keyup", (e) => { if (e.key.toLowerCase() === "r") rewinding = false; });
  // A focused button would swallow the space bar.
  addEventListener("click", (e) => (e.target as HTMLElement).closest?.("footer button, .mat")?.dispatchEvent(new Event("blur")) && (document.activeElement as HTMLElement)?.blur());
}

// ------------------------------------------------------------------ options

function setCanvas(w: number, h: number) {
  w = Math.max(64, Math.min(2560, Math.round(w) || 640));
  h = Math.max(64, Math.min(1440, Math.round(h) || 360));
  engine.resize(w, h);
  history.clear();
  dirty = true;
  fit();
  buildOptions();
}

function buildOptions() {
  const box = $("options");
  const field = (label: string, ...inputs: Node[]) => el("label", { className: "field" }, label, el("span", {}, ...inputs));
  const select = (names: string[], value: number, on: (i: number) => void) => {
    const s = el("select", {}, ...names.map((n, i) => el("option", { value: String(i) }, n)));
    s.value = String(value);
    s.onchange = () => { on(+s.value); keep(); redraw = true; };
    return s;
  };
  const slider = (key: "bloom" | "light" | "grain" | "viewMix" | "volume", max: number) => {
    const s = el("input", { type: "range", min: "0", max: String(max), step: "0.05" });
    s.value = String(S[key]);
    s.oninput = () => { S[key] = +s.value; if (key === "volume") sound.volume(S.volume); keep(); };
    return s;
  };
  const check = (label: string, key: "calm" | "background" | "outline", on = () => {}) => {
    const c = el("input", { type: "checkbox", checked: S[key] });
    c.onchange = () => { S[key] = c.checked; keep(); on(); };
    return el("label", { className: "field check" }, label, c);
  };
  const sky = el("input", { type: "color", value: S.sky || "#0e1218" });
  const plain = el("button", { textContent: "Reset", disabled: !S.sky });
  sky.oninput = () => { S.sky = sky.value; plain.disabled = false; keep(); };
  plain.onclick = () => { S.sky = ""; sky.value = "#0e1218"; plain.disabled = true; keep(); };
  const w = engine.width, h = engine.height;
  const preset = SIZES.findIndex((s) => s[1] === w && s[2] === h);
  const number = (v: number) => el("input", { type: "number", value: String(v), min: "64", max: "2560" });
  const cw = number(w), ch = number(h);
  const ambient = el("input", { type: "number", value: String(S.ambient), min: "-150", max: "500" });
  ambient.onchange = () => { S.ambient = Math.max(-150, Math.min(500, +ambient.value || 0)); ambient.value = String(S.ambient); engine.setAmbient(S.ambient); keep(); };
  box.replaceChildren(
    el("h3", {}, "Canvas"),
    field("Size", select([...SIZES.map((s) => `${s[0]}, ${s[1]} × ${s[2]}`), "Custom"], preset < 0 ? 4 : preset, (i) => { const s = SIZES[i]; if (s) setCanvas(s[1], s[2]); })),
    field("Width and height", cw, el("span", {}, " "), ch),
    el("div", { className: "row" }, el("button", { onclick: () => setCanvas(+cw.value, +ch.value) }, "Apply size")),
    el("p", {}, "Changing size keeps your scene, standing on the floor. Anything outside a smaller canvas is lost."),
    field("Edges", select(["Solid walls", "Open, things fall out"], +S.open, (i) => { S.open = !!i; engine.setEdges(S.open); })),
    el("h3", {}, "World"),
    field("Gravity", select(["Down", "Left", "Up", "Right", "None"], S.gravity, (i) => { S.gravity = i; engine.setGravity(i); })),
    field("Air temperature, °C", ambient),
    el("h3", {}, "Picture"),
    field("Background color", sky, plain),
    field("Bloom", slider("bloom", 2)),
    field("Light from fire and lava", slider("light", 2)),
    field("Grain", slider("grain", 2)),
    field("Data overlay strength", slider("viewMix", 1)),
    check("Show brush outline", "outline", placeRing),
    check("Reduce flashing", "calm"),
    check("Keep running when minimised", "background"),
    el("h3", {}, "Sound"),
    field("Volume", slider("volume", 1)),
    el("h3", {}, "Keys"),
    el("p", {}, "Space pauses, full stop steps once, hold R to rewind, Ctrl+Z undoes. The wheel or [ and ] change brush size. Right-click erases, middle-click picks a material, hold Shift for a straight line. L changes the look, E picks the eraser, F makes blocks loose, M turns sound on or off."),
    el("h3", {}, "Version"),
    el("p", { id: "version" }),
    el("div", { className: "row" }, el("button", { id: "check" }), el("button", { onclick: () => showNews(4) }, "What's new")),
  );
  drawUpdate();
}

let update: UpdateStatus | null = null;
function drawUpdate() {
  const text = update && {
    checking: "Checking for updates.", current: "You have the latest version.", downloading: `Downloading version ${update.version}.`,
    ready: `Version ${update.version} is ready and installs when you close the game.`, offline: `Couldn't check for updates. ${update.reason ?? ""} It will try again in a minute.`,
  }[update.state];
  $("version").textContent = `SANDBOX ${pkg.version}. ${text ?? ""}`;
  const ready = update?.state === "ready", button = $<HTMLButtonElement>("check");
  button.hidden = !window.shell;
  button.textContent = ready ? "Restart now" : "Check for updates";
  button.disabled = update?.state === "checking" || update?.state === "downloading";
  button.onclick = () => (ready ? window.shell!.restart() : window.shell!.check());
  $("update").hidden = !ready;
  if (ready) {
    $("update").querySelector("span")!.textContent = `Version ${update!.version} is ready`;
    $("update").querySelector("button")!.onclick = () => window.shell!.restart();
  }
}

// ------------------------------------------------------------------ scenes

const world = () => ({ gravity: S.gravity, ambient: S.ambient, open: S.open });
function thumb() {
  // The picture is only readable straight after drawing it.
  renderer.frame(S as ViewOptions, performance.now() / 1000, true);
  const c = el("canvas", { width: 208, height: Math.round((208 * engine.height) / engine.width) });
  c.getContext("2d")!.drawImage(canvas, 0, 0, c.width, c.height);
  return c.toDataURL("image/jpeg", 0.8);
}
async function open(file: Uint8Array) {
  const w = await unpack(file);
  Object.assign(S, { gravity: w.gravity, ambient: w.ambient, open: w.open });
  history.clear();
  seen = 0n;
  fit();
  buildOptions();
}
async function autosave() {
  if (!dirty) return;
  dirty = false;
  await slots.put({ id: 0, name: "", date: Date.now(), thumb: "", file: await pack(world()) });
}
const complain = (e: unknown) => toast("That didn't work", e instanceof Error ? e.message : String(e));

async function drawSlots() {
  let list: Slot[] = [];
  try { list = await slots.list(); } catch (e) { complain(e); }
  $("slots").replaceChildren(...(list.length ? list.map((s) => {
    const kids: Node[] = [el("button", { onclick: () => open(s.file).catch(complain) }, "Open")];
    if (window.shell) kids.push(el("button", { onclick: () => {
      const a = el("a", { href: URL.createObjectURL(new Blob([s.file as BlobPart])), download: `${s.name.replace(/[^\w -]/g, "") || "scene"}.sandbox` });
      a.click();
      setTimeout(() => URL.revokeObjectURL(a.href), 60000);
    } }, "Export"));
    const del = el("button", {}, "Delete");
    del.onclick = () => {
      if (del.textContent === "Delete") { del.textContent = "Really delete?"; return; }
      slots.remove(s.id).then(drawSlots, complain);
    };
    kids.push(del);
    return el("div", { className: "slot" }, el("img", { src: s.thumb, alt: "" }), el("div", {}, el("b", {}, s.name), el("small", {}, new Date(s.date).toLocaleString()), el("div", {}, ...kids)));
  }) : [el("p", { className: "note" }, "Saved scenes show up here.")]));
}

function buildScenes() {
  $<HTMLFormElement>("saveform").onsubmit = async (e) => {
    e.preventDefault();
    const name = $<HTMLInputElement>("savename");
    try {
      await slots.put({ id: Date.now(), name: name.value.trim() || "Untitled scene", date: Date.now(), thumb: thumb(), file: await pack(world()) });
      name.value = "";
      await drawSlots();
    } catch (err) { complain(err); }
  };
  const replace = (f: () => void) => { history.push(true); f(); dirty = redraw = true; };
  $("clear").onclick = () => replace(() => { engine.stroke({ ...BRUSHES.erase! }, 0, 0, engine.width, engine.height, { size: 9999, square: true, over: true, dye: "#000000" }); });
  $("starter").onclick = () => replace(starterScene);
  const file = $<HTMLInputElement>("file");
  $("import").onclick = () => file.click();
  file.onchange = async () => {
    const f = file.files?.[0];
    if (f) await f.arrayBuffer().then((b) => open(new Uint8Array(b))).catch(complain);
    file.value = "";
  };
}

// ------------------------------------------------------------------ what's new

/** Everything that changed since the version this player last saw. */
function showNews(count: number) {
  $("newslist").replaceChildren(...news.slice(0, count).map((n) => el("section", {}, el("h3", {}, n.title), el("small", {}, `Version ${n.version}`), el("ul", {}, ...n.items.map((i) => el("li", {}, i))))));
  const box = $<HTMLDialogElement>("news");
  if (!box.open) box.showModal();
}

function buildNews() {
  const box = $<HTMLDialogElement>("news");
  $("newsdone").onclick = () => box.close();
  // Keys belong to the window while it is open, not to the game behind it.
  box.addEventListener("keydown", (e) => e.stopPropagation());
  box.addEventListener("click", (e) => { if (e.target === box) box.close(); });
  if (S.seen === pkg.version) return;
  const last = news.findIndex((n) => n.version === S.seen);
  S.seen = pkg.version;
  keep();
  if (!firstRun && last !== 0) showNews(last < 0 ? 1 : Math.min(last, 4));
}

// ------------------------------------------------------------------ start

async function start() {
  await loadEngine();
  window.shell?.alive?.();
  engine.create(640, 360, S.open);
  let restored = false;
  try {
    const s = await slots.get(0);
    if (s) { await unpack(s.file).then((w) => Object.assign(S, { gravity: w.gravity, ambient: w.ambient, open: w.open })); restored = true; }
  } catch { engine.create(640, 360, S.open); }
  engine.setGravity(S.gravity);
  engine.setAmbient(S.ambient);
  if (!restored) starterScene();
  renderer = new Renderer(canvas);
  buildPalette();
  buildControls();
  buildScenes();
  buildOptions();
  drawBook();
  pick(S.brush);
  buildNews();
  new ResizeObserver(fit).observe($("stage"));
  document.addEventListener("visibilitychange", () => { if (document.hidden) { void autosave().catch(() => {}); sound.play(null); } last = performance.now(); });
  setInterval(() => void autosave().catch(() => {}), 15000);
  // Timers keep going while minimised only if the player asked for that.
  setInterval(() => { if (document.hidden && S.background && !paused) for (let i = 0; i < 60 * (S.speed || 1); i++) tick(); }, 1000);

  window.shell?.onUpdate((u) => {
    update = u;
    drawUpdate();
  });
  window.shell?.onSave(() => { dirty = true; return autosave(); });
  requestAnimationFrame((t) => { last = paceAt = t; frame(t); });
}
start().catch((e: unknown) => {
  document.body.replaceChildren(el("p", { style: "margin:auto;max-width:44ch" }, `SANDBOX couldn't start. ${e instanceof Error ? e.message : e}`));
});
