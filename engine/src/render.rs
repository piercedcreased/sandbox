use crate::{plants::LIVE, *};

/// Heat glow: dull red near 500 °C through orange to white.
fn blackbody(t: f32) -> [f32; 3] {
    let k = ((t - 480.) / 1200.).clamp(0., 1.3);
    [(k * 2.6).min(1.), (k * 1.25 - 0.12).clamp(0., 1.), (k * 1.1 - 0.62).clamp(0., 1.)]
}

impl World {
    /// Write colours for every awake chunk. Returns the first and last changed
    /// rows, or None when nothing moved.
    ///
    /// `color` is RGB plus the kind of cell times 32, and how thin smoke is. `data` is temperature (two bytes),
    /// acidity, and how strongly the cell glows.
    /// Acidity is 0 for anything that isn't water.
    pub fn draw(&mut self, all: bool) -> Option<(usize, usize)> {
        let iw = self.w - 2;
        let (mut top, mut bottom) = (usize::MAX, 0);
        for cy in 0..self.ch { for cx in 0..self.cw {
            if !all && self.awake[cy * self.cw + cx] == 0 { continue; }
            let (x0, x1) = ((cx * CHUNK).max(1), ((cx + 1) * CHUNK).min(self.w - 1));
            let (y0, y1) = ((cy * CHUNK).max(1), ((cy + 1) * CHUNK).min(self.h - 1));
            if x0 >= x1 || y0 >= y1 { continue; }
            top = top.min(y0 - 1);
            bottom = bottom.max(y1 - 1);
            for y in y0..y1 { for x in x0..x1 {
                let c = self.cells[y * self.w + x];
                let o = ((y - 1) * iw + x - 1) * 4;
                let (rgb, kind, glow) = shade(&c);
                self.color[o..o + 4].copy_from_slice(&[rgb[0], rgb[1], rgb[2], kind]);
                let t = ((c.t + 273.) * 16.).clamp(0., 65535.) as u16;
                self.data[o..o + 4].copy_from_slice(&[(t >> 8) as u8, t as u8, if c.mat == WATER || c.mat == ICE { (c.ph as i16 + 128) as u8 } else { 0 }, glow]);
            }}
        }}
        // Debris in flight goes on top. Its chunks are awake, so it is wiped
        // again next time.
        for f in &self.flying {
            let (x, y) = (f.x as usize, f.y as usize);
            if self.awake[y / CHUNK * self.cw + x / CHUNK] == 0 && !all { continue; }
            if !matches!(MATS[self.cells[y * self.w + x].mat as usize].kind, Kind::Empty | Kind::Gas | Kind::Fire) { continue; }
            let o = ((y - 1) * iw + x - 1) * 4;
            let (rgb, kind, glow) = shade(&f.cell);
            self.color[o..o + 4].copy_from_slice(&[rgb[0], rgb[1], rgb[2], kind]);
            self.data[o + 3] = glow;
        }
        (top != usize::MAX).then_some((top, bottom))
    }
}

fn shade(c: &Cell) -> ([u8; 3], u8, u8) {
    let m = &MATS[c.mat as usize];
    let kind = match m.kind {
        Kind::Empty => 0, Kind::Powder => 1, Kind::Liquid => 2, Kind::Solid | Kind::Wall => 3, Kind::Gas => 4, Kind::Fire => 5,
    };
    if c.mat == BODY {
        // Bodies carry their own colours, and fireflies their own light.
        let dead = c.flags & LOOSE != 0;
        let mut p = c.dye.map(|v| v as f32 + (c.var as f32 - 128.) / if dead { 12. } else { 40. });
        if c.t > 480. { mix(&mut p, blackbody(c.t).map(|v| v * 255.), 0.6); }
        return (p.map(|v| v.clamp(0., 255.) as u8), if dead { 1 } else { 7 } * 32, if dead { 0 } else { c.vel });
    }
    let loose = c.flags & LOOSE != 0;
    let kind = if m.clear { 6 } else if loose { 1 } else { kind };
    if m.kind == Kind::Empty { return (m.color, 0, 0); }
    let grain = (c.var as i32 - 128) * (m.vary + if loose { 16 } else { 0 }) / 128;
    let mut p = m.color.map(|v| (v as i32 + grain) as f32);
    if c.mat == WATER || c.mat == ICE {
        if c.ph < 0 { mix(&mut p, [150., 196., 60.], -c.ph as f32 / 127. * 0.85); }
        if c.ph > 0 { mix(&mut p, [150., 120., 214.], c.ph as f32 / 127. * 0.6); }
        mix(&mut p, [150., 186., 206.], c.salt as f32 / 255. * 0.35);
    }
    let strength = c.dye.iter().copied().max().unwrap() as f32 / 255.;
    if strength > 0. && c.mat != GRASS && c.mat != FIRE {
        let ink = c.dye.map(|d| 250. - d as f32 * 0.86);
        mix(&mut p, ink, (strength * 1.5).min(0.92) * if m.kind == Kind::Powder { 0.7 } else { 1. });
    }
    if (c.mat == LEAF || c.mat == FLOWER) && c.ph > 0 { mix(&mut p, [176., 98., 40.], c.ph as f32 / 127. * 0.9); }
    if c.mat == FRUIT && c.flags & LOOSE == 0 { mix(&mut p, [112., 158., 54.], 1. - (c.ph.max(0) as f32 / 90.).min(1.)); }
    if c.wet > 0 { let k = 1. - (c.wet as f32 / 90.).min(1.) * 0.34; p = p.map(|v| v * k); }
    let mut glow = 0.;
    // Smoke fades out as it ages. The renderer blends it into the background.
    let thin = if c.mat == SMOKE { (c.life as u32 * 31 / 130).min(31) as u8 } else { 0 };
    if m.kind == Kind::Fire {
        let k = (c.life as f32 / 34.).min(1.);
        p = [255., 90. + 130. * k, 20. + 90. * k * k];
        if c.dye != [0; 3] { p = c.dye.map(|v| v as f32 * (0.35 + 0.65 * (c.life as f32 / 20.).min(1.))); }
        else if c.salt > 30 { p = [255., 205., 40.]; }
        glow = 0.55 + 0.45 * k;
    } else if c.t > 480. {
        let b = blackbody(c.t);
        let k = ((c.t - 480.) / 500.).clamp(0., 0.9) * if m.kind == Kind::Gas { 0.4 } else { 1. };
        mix(&mut p, [b[0] * 255., b[1] * 255., b[2] * 255.], k);
        glow = k * 0.95;
    }
    if c.mat == CLOUD { mix(&mut p, [126., 136., 156.], c.life as f32 / 200. * 0.8); }
    if c.mat == MUSHROOM && c.flags & LIVE != 0 { glow = f32::max(glow, 0.4); }
    if c.flags & BURNING != 0 { glow = f32::max(glow, 0.5); }
    (p.map(|v| v.clamp(0., 255.) as u8), kind * 32 + thin, (glow * 255.) as u8)
}

fn mix(p: &mut [f32; 3], to: [f32; 3], k: f32) { for i in 0..3 { p[i] += (to[i] - p[i]) * k; } }
