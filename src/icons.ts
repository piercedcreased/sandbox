/** Small pictures for the buttons of things that aren't a plain material. */
export const ICONS: Record<string, { rows: string[]; colors: Record<string, string> }> = {
  human: {
    rows: ["....hhhh....", "...hhhhhh...", "...hhssss...", "...hssess...", "....ssss....", "...tttttt...", "..tttttttt..", "..sttttt.s..", "....pppp....", "....p..p....", "....p..p....", "...bb..bb..."],
    colors: { h: "#5c3a20", s: "#e2b28a", e: "#1e1a1e", t: "#407ec8", p: "#4a4440", b: "#8e7452" },
  },
  cow: {
    rows: ["............", ".......g..g.", ".......kkkk.", "wwkkwwwkkekk", "wkkkkwwwwwnn", "w.kkwwkkwwnn", "w.wwwwkkw...", "w.wwwwwww...", "..wwuuwww...", "..w.w.w.w...", "..w.w.w.w...", "..f.f.f.f..."],
    colors: { w: "#eeeae2", k: "#5a4a48", g: "#cec0a0", e: "#ffffff", n: "#e69e94", u: "#eca6a4", f: "#8a7c76" },
  },
  ant: {
    rows: ["............", "............", ".a........a.", "..a......a..", "...hh...bb..", "..hhhtttbbb.", "..hehtttbbbb", "..hhhtttbbb.", "...l.l.l.b..", "..l.l...l...", ".l..l....l..", "............"],
    colors: { a: "#9a4a34", h: "#9a4a34", e: "#ffe0c8", t: "#7a3626", b: "#8a3e2c", l: "#6c3022" },
  },
  butterfly: {
    rows: ["............", ".oo......oo.", "occo....occo", "occcoa.aocco", "occccbbccco.", ".occcbbccco.", "..occbbcco..", ".occcbbccco.", ".occo..occo.", "..oo....oo..", "............", "............"],
    colors: { o: "#8a4a1c", c: "#f49228", b: "#c8b4a4", a: "#c8b4a4" },
  },
  firefly: {
    rows: ["............", "............", "......ww....", ".....www....", "..yy.ww.....", ".yYYyddd....", "yYYYYdddrr..", "yYYYYdddrre.", ".yYYyddd.r..", "..yy.l.l....", "............", "............"],
    colors: { y: "#8a9a20", Y: "#e8ff50", d: "#6a5a4c", r: "#a05a3c", w: "#a8acb4", l: "#6a5a4c", e: "#ffffff" },
  },
  bomb: {
    rows: ["........yo..", ".......ryy..", "......r.....", "....KKKK....", "...KKKKKK...", "..KLLKKKKK..", "..KLKKKKKK..", "..KKKKKKKK..", "..KKKKKKKK..", "...KKKKKK...", "....KKKK....", "............"],
    colors: { K: "#50545f", L: "#b4bac8", r: "#ba9e74", y: "#ffe282", o: "#ffa03c" },
  },
  firework: {
    rows: ["..y...p...y.", "...y..p..y..", "....y...y...", "..pp..o..pp.", "....y...y...", "...y..r..y..", ".....rrr....", ".....www....", ".....rrr....", ".....www....", "......x.....", "......x....."],
    colors: { y: "#ffd654", p: "#e882ff", o: "#ffffff", r: "#d63430", w: "#f0ece2", x: "#a07c50" },
  },
};
