import { BRUSHES, engine } from "./engine";

/** A small landscape that already has a few reactions waiting to happen. */
export function starterScene() {
  const w = engine.width, h = engine.height, u = h / 360;
  const o = { size: 0, square: true, over: true, dye: "#d0308c" };
  const put = (id: string, x0: number, y0: number, x1: number, y1: number, size: number, square = false) =>
    engine.stroke(BRUSHES[id]!, w / 2 + x0 * u, h - y0 * u, w / 2 + x1 * u, h - y1 * u, { ...o, size: size * u, square });
  engine.stroke(BRUSHES.erase!, 0, 0, w, h, { ...o, size: 9999 });
  const half = w / 2 / u;
  // Ground, with a lake bed in the middle and a cliff on the left.
  put("stone", -half, 6, half, 6, 8, true);
  put("stone", -half, 24, -150, 24, 26);
  put("stone", -half, 70, -232, 70, 24);
  put("limestone", 120, 18, half, 18, 22);
  // A small garden between the cliff and the lake.
  put("dirt", -200, 54, -156, 54, 5, true);
  put("grass", -199, 61, -157, 61, 1, true);
  for (const x of [-184, -176, -168, -160]) put("seed", x, 64, x, 64, 0.5, true);
  put("water", -196, 76, -160, 76, 4, true);
  // Lava held on the cliff behind a wooden gate.
  put("stone", -half, 92, -half + 6, 150, 7, true);
  for (let i = 0; i < 4; i++) put("lava", -half + 18, 102, -254, 102, 10, true);
  put("wood", -226, 96, -226, 122, 5, true);
  // The lake.
  for (let i = 0; i < 4; i++) put("water", -112, 26, 84, 26, 11, true);
  // A tree seed in damp soil, well away from the lava.
  put("dirt", 104, 46, 138, 46, 5, true);
  put("grass", 106, 52, 136, 52, 1, true);
  for (const x of [113, 121, 129]) put("acorn", x, 56, x, 56, 0.5, true);
  put("water", 108, 66, 134, 66, 4, true);
  // A cabin and an iron tank of acid on the right.
  put("wood", 150, 44, 150, 86, 3, true);
  put("wood", 214, 44, 214, 86, 3, true);
  put("wood", 144, 90, 220, 90, 4, true);
  put("glass", 172, 66, 192, 66, 7, true);
  put("iron", 244, 44, 300, 44, 4, true);
  put("iron", 242, 44, 242, 84, 3, true);
  put("iron", 302, 44, 302, 84, 3, true);
  for (let i = 0; i < 3; i++) put("water", 256, 60, 288, 60, 9, true);
  // A dune pouring down as the game opens.
  for (let i = 0; i < 5; i++) put("sand", -70 + i * 9, 150 + i * 16, -30 + i * 9, 150 + i * 16, 12);
}
