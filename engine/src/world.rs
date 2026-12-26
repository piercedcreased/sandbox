use crate::{plants::TIP, *};

pub const CHUNK: usize = 32;
/// Ticks a chunk stays awake after the last change in it.
const LINGER: u8 = 30;
pub const BLOCK: usize = 4;
pub const BURNING: u8 = 1;
/// Which way a liquid cell last drifted along a flat surface.
const DRIFT: u8 = 2;
/// A solid that falls and piles up like a powder.
pub const LOOSE: u8 = 4;
/// Goes with LOOSE: turns back into a fixed block once it has landed.
const SETTLE: u8 = 8;
/// Water still falling as a raindrop.
pub const DROP: u8 = 64;
/// The same bit on a cloud: a fair-weather one, which never rains.
pub const FAIR: u8 = 64;
/// Water from the rain tool: it wets and cools things, then it is gone.
pub const FLEETING: u8 = 128;

/// Kinds of sound that are not a material landing. The first seven, for
/// landings, are listed in build.rs.
pub const SPLASH: usize = 7;
pub const BOILING: usize = 8;
pub const SIZZLE: usize = 9;
pub const FLAMES: usize = 10;
pub const MAGMA: usize = 11;
pub const RAINING: usize = 12;
pub const WHOOSH: usize = 13;
pub const BOOM: usize = 14;
pub const SOUNDS: usize = 15;

/// On fire: only for show, as in a firework. It lights nothing.
pub const SHOW: u8 = 16;

#[repr(C)]
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Cell {
    pub t: f32,
    pub mat: u8,
    pub vel: u8,
    /// Fire: ticks left. Fuel: how much has burned. Smoke: how thin it is.
    pub life: u8,
    pub wet: u8,
    pub salt: u8,
    /// -127 is the strongest acid, 127 the strongest base.
    pub ph: i8,
    /// Dye as cyan, magenta and yellow, so colours mix like paint.
    pub dye: [u8; 3],
    /// Random grain, carried by the cell so texture moves with the material.
    pub var: u8,
    pub flags: u8,
    /// Tick this cell last moved, so it isn't moved twice in one tick.
    pub stamp: u8,
}

pub const AIR: Cell = Cell { t: 20., mat: EMPTY, vel: 0, life: 0, wet: 0, salt: 0, ph: 0, dye: [0; 3], var: 0, flags: 0, stamp: 0 };

pub struct World {
    /// Size including a one-cell border on every side.
    pub w: usize,
    pub h: usize,
    pub cells: Vec<Cell>,
    pub awake: Vec<u8>,
    pub cw: usize,
    pub ch: usize,
    /// Air supply, one value per 4x4 block.
    pub air: Vec<f32>,
    air_open: Vec<u8>,
    pub aw: usize,
    pub ah: usize,
    air_timer: u32,
    pub tick: u32,
    pub rng: u32,
    pub ambient: f32,
    /// 0 down, 1 left, 2 up, 3 right, 4 none
    pub gravity: u8,
    /// Offset to the cell below, or 0 without gravity.
    down: isize,
    pub open_edges: bool,
    pub found: u64,
    /// Landings, splashes, flames and so on since the interface last asked.
    pub sounds: [f32; SOUNDS],
    pub color: Vec<u8>,
    pub data: Vec<u8>,
    lookup: Vec<u8>,
    /// A fixed number of places; a creature keeps the same one all its life.
    pub creatures: Vec<Creature>,
    /// Room for creatures.rs to work in, kept to save allocating every tick.
    pub(crate) holes: Vec<usize>,
    pub(crate) art: Vec<(i32, i32, [u8; 3], u8)>,
    pub flying: Vec<Flying>,
    /// Blasts waiting for the end of the tick: where and how big.
    pub(crate) pending: Vec<(usize, f32)>,
    /// Where walls may have come loose: left, top, right, bottom.
    pub(crate) shaken: Option<[usize; 4]>,
    pub(crate) shaken_at: u32,
    /// The same for supports lost to fire.
    pub(crate) burnt: Option<[usize; 4]>,
    pub(crate) pieces: Vec<Piece>,
    /// When to look again whether burning powder is shut in.
    pub(crate) next_look: u32,
    /// Blasts since the interface last asked: x, y and size.
    pub booms: Vec<[f32; 3]>,
    pub extras: Vec<u8>,
    /// For scenes from an older version: which material each number means now.
    pub renamed: [u8; 256],
}

#[inline(always)]
pub(crate) fn m(id: u8) -> &'static Mat { &MATS[id as usize] }

/// The few numbers the heat pass needs, packed so they stay in cache. Sized to
/// 256 so a byte index never needs a bounds check.
static HEAT: [(f32, f32); 256] = {
    let mut t = [(0., 1.); 256];
    let mut i = 0;
    while i < NMAT { t[i] = (MATS[i].cond, 1. / MATS[i].cap); i += 1; }
    t
};

impl World {
    pub fn new(iw: usize, ih: usize, open_edges: bool) -> World {
        let (w, h) = (iw + 2, ih + 2);
        let (cw, ch) = (w.div_ceil(CHUNK), h.div_ceil(CHUNK));
        let (aw, ah) = (w.div_ceil(BLOCK), h.div_ceil(BLOCK));
        let mut lookup = vec![255; NMAT * NMAT];
        for (i, r) in REACTIONS.iter().enumerate() {
            lookup[r.a as usize * NMAT + r.b as usize] = i as u8;
        }
        let mut world = World {
            w, h, cells: vec![AIR; w * h], awake: vec![LINGER; cw * ch], cw, ch,
            air: vec![1.; aw * ah], air_open: vec![0; aw * ah], aw, ah, air_timer: 0,
            tick: 0, rng: 0x9E3779B9, ambient: 20., gravity: 0, down: 0, open_edges, found: 0, sounds: [0.; SOUNDS],
            color: vec![0; iw * ih * 4], data: vec![0; iw * ih * 4], lookup,
            creatures: vec![creatures::NOBODY; MAX_CREATURES], holes: vec![], art: vec![], flying: vec![], pending: vec![],
            shaken: None, shaken_at: 0, burnt: None, pieces: vec![], next_look: 0, booms: vec![], extras: vec![], renamed: std::array::from_fn(|k| k as u8),
        };
        world.set_edges(open_edges);
        world
    }

    pub fn set_edges(&mut self, open: bool) {
        self.open_edges = open;
        let edge = Cell { mat: WALL, ..AIR };
        let (w, h) = (self.w, self.h);
        for x in 0..w { self.cells[x] = edge; self.cells[(h - 1) * w + x] = edge; }
        for y in 0..h { self.cells[y * w] = edge; self.cells[y * w + w - 1] = edge; }
        self.wake_all();
    }

    pub fn wake_all(&mut self) { self.awake.fill(LINGER); }

    #[inline(always)]
    pub fn rand(&mut self) -> u32 {
        let mut x = self.rng;
        x ^= x << 13; x ^= x >> 17; x ^= x << 5;
        self.rng = x;
        x
    }
    #[inline(always)]
    pub fn chance(&mut self, p: f32) -> bool { ((self.rand() >> 8) as f32) < p * 16777216. }

    #[inline(always)]
    pub(crate) fn is_border(&self, i: usize) -> bool {
        let (x, y) = (i % self.w, i / self.w);
        x == 0 || y == 0 || x == self.w - 1 || y == self.h - 1
    }

    pub fn wake(&mut self, i: usize) {
        let (x, y) = (i % self.w, i / self.w);
        let c = (y / CHUNK) * self.cw + x / CHUNK;
        self.awake[c] = LINGER;
        let (lx, ly) = (x % CHUNK, y % CHUNK);
        if lx == 0 || ly == 0 || lx == CHUNK - 1 || ly == CHUNK - 1 {
            for (dx, dy) in [(0, 0), (2, 0), (0, 2), (2, 2)] {
                let (nx, ny) = ((x + dx).saturating_sub(1), (y + dy).saturating_sub(1));
                if nx < self.w && ny < self.h {
                    self.awake[(ny / CHUNK) * self.cw + nx / CHUNK] = LINGER;
                }
            }
        }
    }

    pub fn find(&mut self, id: u8) { if id < 64 { self.found |= 1 << id; } }

    pub fn fresh(&mut self, mat: u8, t: f32) -> Cell {
        let var = self.rand() as u8;
        Cell { t, mat, var, stamp: self.tick as u8, life: if mat == FIRE { 20 + var % 24 } else { 0 }, ..AIR }
    }

    /// Turn a cell into another material, keeping its temperature, dye and grain.
    pub(crate) fn become_mat(&mut self, i: usize, to: u8) {
        let var = self.rand() as u8;
        let c = &mut self.cells[i];
        c.mat = to;
        c.life = 0;
        c.flags = 0;
        c.vel = 0;
        let k = m(to).kind;
        if to != WATER && to != ICE { c.salt = 0; c.ph = 0; }
        if to == EMPTY || matches!(k, Kind::Gas | Kind::Fire) { c.dye = [0; 3]; c.wet = 0; }
        if to == FIRE { c.life = 14 + var % 22; }
        self.wake(i);
    }

    pub(crate) fn neighbours(&self) -> [isize; 4] {
        let w = self.w as isize;
        [1, w, -1, -w]
    }

    /// An adjacent cell holding `mat`, starting from a random side.
    pub(crate) fn beside(&mut self, i: usize, mat: u8) -> Option<usize> {
        let r = self.rand() as usize;
        let n = self.neighbours();
        (0..4).map(|k| (i as isize + n[(k + r) & 3]) as usize).find(|&j| self.cells[j].mat == mat)
    }

    /// An adjacent cell that air can reach. Gas touches itself, so it counts.
    /// Air also finds its way between lumps of charcoal.
    fn exposed(&mut self, i: usize) -> Option<usize> {
        if self.cells[i].mat == CHARCOAL {
            let r = self.rand() as usize;
            let n = self.neighbours();
            return (0..4).find_map(|k| {
                let mut j = i as isize;
                for _ in 0..12 {
                    j += n[(k + r) & 3];
                    let b = &self.cells[j as usize];
                    if matches!(m(b.mat).kind, Kind::Empty | Kind::Gas | Kind::Fire) { return Some(j as usize); }
                    if !matches!(b.mat, CHARCOAL | ASH) { return None; }
                }
                None
            });
        }
        if m(self.cells[i].mat).kind == Kind::Gas { return Some(i); }
        let r = self.rand() as usize;
        let n = self.neighbours();
        (0..4).map(|k| (i as isize + n[(k + r) & 3]) as usize)
            .find(|&j| matches!(m(self.cells[j].mat).kind, Kind::Empty | Kind::Gas | Kind::Fire))
    }

    // ---------------------------------------------------------------- ticking

    pub fn step(&mut self) {
        self.tick = self.tick.wrapping_add(1);
        for a in &mut self.awake { *a = a.saturating_sub(1); }
        self.heat();
        if self.air_timer > 0 { self.air_timer -= 1; self.breathe(); }
        self.update();
        self.live();
        self.go_off();
        self.fly();
        self.settle();
    }

    /// Heat moves between touching cells. What one side loses the other gains.
    fn heat(&mut self) {
        let w = self.w;
        let flip = self.tick & 1 == 0;
        for cy in 0..self.ch {
            for cx in 0..self.cw {
                if self.awake[cy * self.cw + cx] == 0 { continue; }
                let (x0, x1) = ((cx * CHUNK).max(1), ((cx + 1) * CHUNK).min(w - 1));
                let (y0, y1) = ((cy * CHUNK).max(1), ((cy + 1) * CHUNK).min(self.h - 1));
                let mut peak = 0f32;
                let amb = self.ambient;
                for yy in y0..y1 {
                    let y = if flip { yy } else { y0 + y1 - 1 - yy };
                    // Two rows, so the compiler can see every index is in range.
                    let (head, tail) = self.cells.split_at_mut((y + 1) * w);
                    let row = &mut head[y * w + x0..y * w + x1 + 1];
                    let below = &mut tail[x0..x1];
                    let n = below.len();
                    let row = &mut row[..n + 1];
                    for k in 0..n {
                        let k = if flip { k } else { n - 1 - k };
                        let a = row[k];
                        let (ca, ia) = HEAT[a.mat as usize];
                        let mut t = a.t;
                        let (r, b) = (row[k + 1], below[k]);
                        let d = r.t - t;
                        if d.abs() >= 0.05 {
                            let (cb, ib) = HEAT[r.mat as usize];
                            let f = d * ca.min(cb);
                            t += f * ia;
                            row[k + 1].t = r.t - f * ib;
                            peak = peak.max(f.abs());
                        }
                        let d = b.t - t;
                        if d.abs() >= 0.05 {
                            let (cb, ib) = HEAT[b.mat as usize];
                            let f = d * ca.min(cb);
                            t += f * ia;
                            below[k].t = b.t - f * ib;
                            peak = peak.max(f.abs());
                        }
                        if a.mat == EMPTY { t += (amb - t) * 0.006; }
                        row[k].t = t;
                    }
                }
                if peak > 0.03 {
                    // Wake neighbours too, so heat can cross into sleeping chunks.
                    for (dx, dy) in [(1, 1), (0, 1), (2, 1), (1, 0), (1, 2)] {
                        let (nx, ny) = (cx + dx, cy + dy);
                        if nx >= 1 && ny >= 1 && nx <= self.cw && ny <= self.ch {
                            let n = (ny - 1) * self.cw + nx - 1;
                            let floor = if dx == 1 && dy == 1 { 8 } else if peak > 0.5 { 2 } else { 0 };
                            self.awake[n] = self.awake[n].max(floor);
                        }
                    }
                }
            }
        }
    }

    /// Air spreads between blocks that are open to each other. Only runs while
    /// something is burning or the air is still evening out.
    fn breathe(&mut self) {
        let (aw, ah, w, h) = (self.aw, self.ah, self.w, self.h);
        if self.tick % 6 == 0 || self.air_open[0] == 0 {
            for by in 0..ah { for bx in 0..aw {
                let mut rows = [0u8; BLOCK];
                for (dy, row) in rows.iter_mut().enumerate() { for dx in 0..BLOCK {
                    let (x, y) = (bx * BLOCK + dx, by * BLOCK + dy);
                    if x < w && y < h && matches!(m(self.cells[y * w + x].mat).kind, Kind::Empty | Kind::Gas | Kind::Fire) {
                        *row |= 1 << dx;
                    }
                }}
                // Bits: 1 can pass right, 2 can pass down, 128 computed.
                let spread = |a: u8, b: u8| { let mut r = a & b; for _ in 0..3 { r |= ((r << 1) | (r >> 1)) & b; } r };
                let mut down = rows[0];
                for r in &rows[1..] { down = spread(down, *r); }
                let cols: Vec<u8> = (0..BLOCK).map(|x| (0..BLOCK).fold(0, |a, y| a | ((rows[y] >> x & 1) << y))).collect();
                let mut across = cols[0];
                for c in &cols[1..] { across = spread(across, *c); }
                // A block split by a wall belongs to the side above or left of it.
                let split_v = down == 0 && rows[0] != 0 && rows[3] != 0;
                let split_h = across == 0 && cols[0] != 0 && cols[3] != 0;
                let mut o = 128;
                let (nx, ny) = ((bx + 1) * BLOCK, (by + 1) * BLOCK);
                let open = |x: usize, y: usize| x < w && y < h && matches!(m(self.cells[y * w + x].mat).kind, Kind::Empty | Kind::Gas | Kind::Fire);
                if !split_h && (0..BLOCK).any(|k| open(nx - 1, by * BLOCK + k) && open(nx, by * BLOCK + k)) { o |= 1; }
                if !split_v && (0..BLOCK).any(|k| open(bx * BLOCK + k, ny - 1) && open(bx * BLOCK + k, ny)) { o |= 2; }
                self.air_open[by * aw + bx] = o;
            }}
        }
        let mut low = false;
        for pass in 0..4 {
            for k in 0..aw * ah {
                let k = if pass & 1 == 0 { k } else { aw * ah - 1 - k };
                let o = self.air_open[k];
                let a = self.air[k];
                if o & 1 != 0 && (k + 1) % aw != 0 {
                    let f = (self.air[k + 1] - a) * 0.24;
                    self.air[k] += f; self.air[k + 1] -= f;
                }
                if o & 2 != 0 && k + aw < aw * ah {
                    let f = (self.air[k + aw] - self.air[k]) * 0.24;
                    self.air[k] += f; self.air[k + aw] -= f;
                }
                low |= a < 0.98;
            }
            // Fresh air always comes in at the top of the world.
            self.air[..aw].fill(1.);
        }
        if low { self.air_timer = self.air_timer.max(20); }
    }

    #[inline(always)]
    pub(crate) fn block(&self, i: usize) -> usize { (i / self.w / BLOCK) * self.aw + (i % self.w) / BLOCK }

    fn use_air(&mut self, i: usize, amount: f32) -> f32 {
        let b = self.block(i);
        self.air[b] = (self.air[b] - amount).max(0.);
        self.air_timer = 240;
        self.air[b]
    }

    fn update(&mut self) {
        let (w, h) = (self.w as isize, self.h as isize);
        // Start at the floor and work up. `out` steps away from the floor.
        let (outer, inner, out, side, origin) = match self.gravity {
            1 => (w - 2, h - 2, 1, w, w + 1),
            2 => (h - 2, w - 2, w, 1, w + 1),
            3 => (w - 2, h - 2, -1, w, w + w - 2),
            _ => (h - 2, w - 2, -w, 1, (h - 2) * w + 1),
        };
        self.down = if self.gravity == 4 { 0 } else { -out };
        let stamp = self.tick as u8;
        for o in 0..outer {
            let forward = (self.rand() >> 9) & 1 == 0;
            let mut n = 0;
            while n < inner {
                // Positions count from 1 because of the border.
                let step = CHUNK as isize - (n + 1) % CHUNK as isize;
                let len = step.min(inner - n);
                let first = if forward { n } else { inner - n - 1 };
                // Backward runs must break on the same chunk edges.
                let len = if forward { len } else { ((first + 1) % CHUNK as isize + 1).min(inner - n) };
                let start = origin + o * out + first * side;
                let c = (start / w) as usize / CHUNK * self.cw + (start % w) as usize / CHUNK;
                if self.awake[c] != 0 {
                    let d = if forward { side } else { -side };
                    for k in 0..len {
                        let i = (start + k * d) as usize;
                        let cell = &self.cells[i];
                        if cell.mat > WALL && cell.stamp != stamp { self.cell(i, -out, side); }
                    }
                }
                n += len;
            }
        }
    }

    // ------------------------------------------------------------- chemistry

    fn cell(&mut self, i: usize, down: isize, side: isize) {
        let c = self.cells[i];
        let mt = m(c.mat);

        if let Some(p) = &mt.hot {
            if c.t > p.t { self.melt(i, p); return; }
        }
        if let Some(p) = &mt.cold {
            if c.t < p.t {
                // Lava chilled by water has no time to form crystals.
                let quenched = c.mat == LAVA && (self.beside(i, WATER).is_some() || self.beside(i, STEAM).is_some());
                self.become_mat(i, if quenched { OBSIDIAN } else { p.to });
                self.cells[i].t += p.latent;
                self.drop_if_loose(i);
                if quenched { self.find(F_OBSIDIAN); } else if p.to == STONE { self.find(F_ROCK); }
                return;
            }
        }
        match c.mat {
            WATER => if self.water(i, c) { return; },
            ICE => if self.ice(i, c) { return; },
            STEAM => if self.condense(i, c, down) { return; },
            CLOUD => {
                if c.flags & FAIR != 0 {
                    // Once it has reached the sky it may drift anywhere up there.
                    if c.life == 0 && self.aloft(i, &c) { self.cells[i].life = 1; }
                    self.move_cloud(i, down, side);
                } else if !self.condense(i, c, down) && !self.rain(i, c, down) { self.move_cloud(i, down, side); }
                return;
            }
            FIRE => if self.fire(i, c) { return; },
            SMOKE => if self.chance(0.25) {
                self.cells[i].life = c.life.saturating_add(1);
                self.wake(i);
                if c.life > 130 { self.become_mat(i, EMPTY); return; }
            },
            SEED | ACORN | VINESEED | CACTUSSEED | SPORE => if self.seed(i, c, down, side) { return; },
            GRASS => if self.grass(i, c, down, side) { return; },
            BUD => if self.bud(i, c, down, side) { return; },
            LEAF | FLOWER | FRUIT | STEM | VINE | CACTUS | MUSHROOM => if self.hang(i, c, down, side) { return; },
            WOOD if c.flags & TIP != 0 => self.releaf(i, c),
            SALT | LYE | ASH => if self.dissolve(i, c) { return; },
            BODY => if self.body(i, c, down) { return; },
            GUNPOWDER | TNT | NITRO | FUSE => if self.charge(i, c) { return; },
            _ => {}
        }
        if mt.burn_rate > 0. && self.burn(i, c, mt) { return; }
        if mt.absorb && self.soak(i, c, down) { return; }
        if self.react(i, c) { return; }

        if self.gravity == 4 && !matches!(mt.kind, Kind::Fire | Kind::Gas) { return; }
        match mt.kind {
            Kind::Powder if c.flags & creatures::PACKED != 0 && self.packed(i, &c) => {}
            Kind::Powder => self.move_powder(i, mt, down, side),
            Kind::Solid if c.flags & LOOSE != 0 && matches!(c.mat, LEAF | FLOWER) => self.flutter(i, down, side),
            Kind::Solid if c.flags & LOOSE != 0 => self.move_powder(i, mt, down, side),
            Kind::Liquid => self.move_liquid(i, mt, down, side),
            Kind::Gas | Kind::Fire => self.move_gas(i, mt, down, side),
            _ => {}
        }
    }

    /// Living bodies are moved in creatures.rs. What is left of a dead one
    /// falls to dust, and that turns into soil.
    fn body(&mut self, i: usize, c: Cell, down: isize) -> bool {
        if c.flags & LOOSE == 0 {
            let id = creatures::owner(&c);
            let (x, y) = ((i % self.w) as i32, (i / self.w) as i32);
            let near = |b: &Creature| b.kind != 0 && (b.x - x).abs() < 24 && (b.y - y).abs() < 24;
            if self.creatures.get(id).is_some_and(near) { return true; }
            self.cells[i].flags |= LOOSE;
            self.cells[i].vel = 0;
        }
        self.wake(i);
        if c.t > 280. && self.chance(0.03) { self.become_mat(i, ASH); self.cells[i].dye = [0; 3]; return true; }
        if self.chance(0.0006) {
            let ground = self.cells[(i as isize + down) as usize].mat == DIRT;
            self.become_mat(i, if ground { DIRT } else { EMPTY });
            self.cells[i].dye = [0; 3];
            return true;
        }
        false
    }

    /// Steam turns back into water under water or on a cold ceiling. In open air
    /// it only becomes cloud, which has to climb and gather before it rains.
    fn condense(&mut self, i: usize, c: Cell, down: isize) -> bool {
        if c.t > 95. { return false; }
        let above = (i as isize - down) as usize;
        let b = self.cells[above];
        let ceiling = b.mat != ICE && !self.is_border(above) && matches!(m(b.mat).kind, Kind::Solid | Kind::Wall | Kind::Powder);
        if down != 0 && b.mat == WATER && self.chance(0.3) {
            self.become_mat(i, WATER);
            return true;
        }
        if down != 0 && ceiling && b.t < 70. && self.chance(0.01) {
            self.become_mat(i, WATER);
            self.find(F_STILL);
            return true;
        }
        if c.mat == STEAM && c.t < 75. && self.chance(0.1) {
            self.become_mat(i, CLOUD);
            return true;
        }
        false
    }

    /// How far a cell is from the sky, and how tall the world is.
    fn depth(&self, i: usize) -> (usize, usize) {
        let (x, y) = (i % self.w, i / self.w);
        match self.gravity {
            1 => (self.w - 2 - x, self.w - 2),
            2 => (self.h - 2 - y, self.h - 2),
            3 => (x - 1, self.w - 2),
            _ => (y - 1, self.h - 2),
        }
    }

    /// Whether a bit of cloud has reached the top of the world.
    fn aloft(&self, i: usize, c: &Cell) -> bool {
        let (depth, tall) = self.depth(i);
        // Once it has arrived it may drift anywhere in the sky.
        depth <= if c.life > 0 { tall / 5 } else { 0 }
    }

    /// Droplets grow (`life`) while a cloud hangs in the sky or under a roof.
    /// Heavy ones fall, sooner in the thick of a cloud than in a thin wisp.
    fn rain(&mut self, i: usize, c: Cell, down: isize) -> bool {
        if down == 0 { return false; }
        if c.life < 200 {
            let b = self.cells[(i as isize - down) as usize];
            let settled = self.aloft(i, &c) || match m(b.mat).kind {
                Kind::Solid | Kind::Wall | Kind::Powder => true,
                _ => b.mat == CLOUD && b.life > 40,
            };
            if settled && self.chance(0.25) { self.cells[i].life = c.life + 1; }
            return false;
        }
        let thick = self.neighbours().iter().filter(|d| self.cells[(i as isize + *d) as usize].mat == CLOUD).count() >= 2;
        if !self.chance(if thick { 0.002 } else { 0.0003 }) { return false; }
        let snow = c.t < 0.;
        self.become_mat(i, if snow { SNOW } else { WATER });
        if !snow { self.cells[i].flags |= DROP; }
        self.find(if snow { F_SNOWFALL } else { F_RAIN });
        true
    }

    /// In the sky, a wisp looks a little way off and drifts towards other
    /// cloud. Looking further sideways than up and down keeps clouds wide.
    fn gather(&self, i: usize, r: u32, up: isize, side: isize) -> Option<isize> {
        let (far, high) = ((r >> 4 & 31) as isize - 15, (r >> 12 & 15) as isize - 7);
        let (depth, tall) = self.depth(i);
        // Look no further than the edges of the sky.
        let there = depth as isize - high;
        if there < 0 || there > tall as isize / 5 { return None; }
        let across = if side == 1 { i % self.w } else { i / self.w } as isize + far;
        if across < 1 || across > if side == 1 { self.w } else { self.h } as isize - 2 { return None; }
        let seen = self.cells[(i as isize + far * side + high * up) as usize].mat == CLOUD;
        if !seen { return None; }
        Some(if (r >> 20 & 3) < 2 { side * far.signum() } else { up * high.signum() }).filter(|d| *d != 0)
    }

    fn move_cloud(&mut self, i: usize, down: isize, side: isize) {
        let c = self.cells[i];
        self.wake(i);
        let r = self.rand();
        let s = if r & 1 == 0 { side } else { -side };
        let up = -down;
        let tries = if self.gravity == 4 || self.aloft(i, &c) {
            // Still buoyant, so clouds press up against the top as they gather.
            let d = if r >> 24 & 1 == 0 && self.gravity != 4 { up } else {
                let Some(d) = self.gather(i, r, up, side) else { return };
                d
            };
            [d; 3]
        } else {
            match (r >> 8) & 7 { 0..=2 => [up, up + s, s], 3..=4 => [up + s, up, s], _ => [up, s, -s] }
        };
        for d in tries {
            let j = (i as isize + d) as usize;
            let b = self.cells[j];
            let ok = match m(b.mat).kind {
                Kind::Empty => true,
                Kind::Gas => d == up && !matches!(b.mat, CLOUD | STEAM) && m(b.mat).density > m(CLOUD).density,
                Kind::Liquid => d == up,
                Kind::Wall => self.open_edges && self.is_border(j),
                _ => false,
            };
            let shut = |k: isize| matches!(m(self.cells[(i as isize + k) as usize].mat).kind, Kind::Solid | Kind::Wall | Kind::Powder);
            if ok && !(d == up + s && shut(s) && shut(up)) {
                if self.go(i, j) { self.cells[j].stamp = self.tick as u8; }
                return;
            }
        }
    }

    /// Something that just turned solid in mid-air keeps falling until it lands.
    fn drop_if_loose(&mut self, i: usize) {
        if self.down == 0 || m(self.cells[i].mat).kind != Kind::Solid { return; }
        let under = &self.cells[(i as isize + self.down) as usize];
        // Ice belongs on top of water. Everything else sinks through liquids.
        let held = match m(under.mat).kind {
            Kind::Solid => under.flags & SETTLE == 0,
            Kind::Powder | Kind::Wall => true,
            Kind::Liquid => self.cells[i].mat == ICE,
            _ => false,
        };
        if !held { self.cells[i].flags |= LOOSE | SETTLE; self.wake(i); }
    }

    fn melt(&mut self, i: usize, p: &Phase) {
        let from = self.cells[i].mat;
        self.become_mat(i, p.to);
        self.cells[i].t -= p.latent;
        if p.to == WATER { self.cells[i].t = self.cells[i].t.max(0.5); }
        match p.to {
            MOLTENGLASS if from == SAND => self.find(F_GLASS),
            MOLTENIRON => self.find(F_FORGE),
            BRICK => self.find(F_BRICK),
            QUICKLIME if from == LIMESTONE => {
                self.find(F_QUICKLIME);
                if let Some(j) = self.beside(i, EMPTY) { let t = self.cells[i].t * 0.5; self.cells[j] = self.fresh(CO2, t); self.wake(j); }
            }
            _ => {}
        }
        if from == SLAKEDLIME { if let Some(j) = self.beside(i, EMPTY) { self.cells[j] = self.fresh(STEAM, 200.); self.wake(j); } }
        if from == SAND || from == CLAY { self.cells[i].wet = 0; }
    }

    fn freezing(salt: u8) -> f32 { -(salt as f32) * 0.085 }

    fn water(&mut self, i: usize, c: Cell) -> bool {
        if c.flags & FLEETING != 0 {
            // It stays just long enough to soak into dry soil.
            let falling = self.down != 0 && self.passes(&c, (i as isize + self.down) as usize);
            self.wake(i);
            if c.t > 100. || !falling && self.chance(0.06) {
                if c.t > 100. { self.sounds[SIZZLE] += 0.5; }
                self.become_mat(i, EMPTY);
                return true;
            }
        } else if c.t > 100. && self.chance((c.t - 100.) * 0.02) {
            self.boil(i, c);
            return true;
        }
        if c.flags & FLEETING == 0 && c.t < Self::freezing(c.salt) - 1. && self.chance(0.2) {
            self.become_mat(i, ICE);
            // Freezing gives off heat, but never enough to thaw it again.
            self.cells[i].t = (c.t + 6.).min(Self::freezing(c.salt));
            self.drop_if_loose(i);
            if c.dye.iter().any(|&d| d > 60) { self.find(F_COLOURICE); }
            return true;
        }
        let n = self.neighbours();
        let j = (i as isize + n[(self.rand() >> 7) as usize & 3]) as usize;
        let b = self.cells[j];
        if b.mat == WATER {
            self.blend(i, j, c, b);
        } else if c.ph < -8 {
            let mb = m(b.mat);
            if mb.corrode > 0. {
                self.wake(i);
                if self.chance(mb.corrode * -c.ph as f32 / 127.) {
                    self.cells[i].ph = (c.ph + 40).min(0);
                    self.cells[i].salt = c.salt.saturating_add(8);
                    self.cells[i].t += 4.;
                    match b.mat {
                        LIMESTONE => self.find(F_FIZZ),
                        IRON => { self.find(F_HYDROGEN); self.cells[i].dye[2] = c.dye[2].saturating_add(10); self.cells[i].dye[0] = c.dye[0].saturating_add(8); }
                        RUST => self.cells[i].dye[2] = c.dye[2].saturating_add(24),
                        _ => {}
                    }
                    self.become_mat(j, mb.corrode_to);
                    self.cells[j].t = c.t + 10.;
                }
            }
        }
        false
    }

    /// Two touching cells of water share what is dissolved in them.
    fn blend(&mut self, i: usize, j: usize, a: Cell, b: Cell) {
        fn half(a: u8, b: u8) -> (u8, u8) { let s = a as u16 + b as u16; ((s / 2) as u8, (s - s / 2) as u8) }
        let far = a.salt.abs_diff(b.salt) > 1 || a.ph.abs_diff(b.ph) > 1 || (0..3).any(|k| a.dye[k].abs_diff(b.dye[k]) > 1);
        if !far { return; }
        let (mut a, mut b) = (a, b);
        if a.ph.signum() * b.ph.signum() < 0 {
            let used = a.ph.unsigned_abs().min(b.ph.unsigned_abs());
            if used > 10 { self.find(F_NEUTRAL); }
            for c in [&mut a, &mut b] {
                c.ph -= c.ph.signum() * used as i8;
                c.salt = c.salt.saturating_add(used / 3);
                c.t += used as f32 * 0.3;
            }
        }
        (a.salt, b.salt) = half(a.salt, b.salt);
        let s = a.ph as i16 + b.ph as i16;
        (a.ph, b.ph) = ((s / 2) as i8, (s - s / 2) as i8);
        let hue = |d: [u8; 3]| (0..3).max_by_key(|&k| d[k]).filter(|&k| d[k] > 70);
        if let (Some(x), Some(y)) = (hue(a.dye), hue(b.dye)) { if x != y { self.find(F_COLOUR); } }
        for k in 0..3 { (a.dye[k], b.dye[k]) = half(a.dye[k], b.dye[k]); }
        self.cells[i] = a;
        self.cells[j] = b;
        self.wake(i);
    }

    /// Only the water leaves. What was dissolved stays behind in its neighbours,
    /// or falls out as a solid when there is no room left.
    fn boil(&mut self, i: usize, c: Cell) {
        let (mut salt, mut ph, mut dye) = (c.salt, c.ph, c.dye);
        for d in self.neighbours() {
            let j = (i as isize + d) as usize;
            let b = &mut self.cells[j];
            if b.mat != WATER { continue; }
            let k = salt.min(255 - b.salt);
            b.salt += k; salt -= k;
            let p = (b.ph as i16 + ph as i16).clamp(-127, 127) as i8;
            ph -= p - b.ph; b.ph = p;
            for n in 0..3 { let k = dye[n].min(255 - b.dye[n]); b.dye[n] += k; dye[n] -= k; }
        }
        let left = if salt > 70 { SALT } else if ph > 50 { LYE } else { STEAM };
        if left != STEAM {
            if let Some(j) = self.beside(i, EMPTY) { self.cells[j] = self.fresh(STEAM, 125.); self.wake(j); }
            if left == SALT { self.find(F_CRYSTALS); }
        }
        let hot = self.neighbours().iter().any(|d| { let b = &self.cells[(i as isize + d) as usize]; b.mat != WATER && b.t > 300. });
        self.sounds[if hot { SIZZLE } else { BOILING }] += 0.5;
        self.become_mat(i, left);
        self.cells[i].t = 118.;
        self.cells[i].dye = if left == STEAM { [0; 3] } else { dye };
    }

    fn ice(&mut self, i: usize, c: Cell) -> bool {
        if c.t > Self::freezing(c.salt) + 1. {
            self.become_mat(i, WATER);
            self.cells[i].t = (c.t - 6.).max(Self::freezing(c.salt));
            return true;
        }
        false
    }

    fn dissolve(&mut self, i: usize, c: Cell) -> bool {
        if c.mat == SALT && c.t > -21. {
            if let Some(j) = self.beside(i, ICE) {
                self.wake(i);
                if self.cells[j].salt < 110 && self.chance(0.05) {
                    self.become_mat(j, WATER);
                    self.cells[j].salt = self.cells[j].salt.saturating_add(140);
                    if self.cells[j].t < -0.5 { self.find(F_THAW); }
                    self.become_mat(i, EMPTY);
                    return true;
                }
            }
        }
        // Falling snow and packed ice both give way to salt.
        if c.mat == SALT && c.t > -21. {
            if let Some(j) = self.beside(i, SNOW) {
                self.wake(i);
                if self.chance(0.05) {
                    self.become_mat(j, WATER);
                    self.cells[j].salt = 160;
                    self.become_mat(i, EMPTY);
                    return true;
                }
            }
        }
        let Some(j) = self.beside(i, WATER) else { return false };
        let b = &mut self.cells[j];
        let ok = match c.mat {
            SALT if b.salt <= 95 => { b.salt += 160; true }
            LYE if b.ph <= 20 => {
                if b.ph < -10 { self.found |= 1 << F_NEUTRAL; }
                b.ph += 100; b.t += 30.; true
            }
            ASH if b.ph < 20 => { b.ph += 12; for d in &mut b.dye { *d = d.saturating_add(14); } true }
            _ => false,
        };
        if !ok { return false; }
        self.wake(j);
        if c.mat == SALT { self.find(F_BRINE); }
        let odds = if c.mat == ASH { 0.02 } else { 0.25 };
        if !self.chance(odds) {
            // Not yet: put it back.
            let b = &mut self.cells[j];
            match c.mat { SALT => b.salt -= 160, LYE => { b.ph -= 100; b.t -= 30. } _ => { b.ph -= 12; for d in &mut b.dye { *d = d.saturating_sub(14); } } }
            return false;
        }
        self.become_mat(i, EMPTY);
        true
    }

    fn soak(&mut self, i: usize, c: Cell, down: isize) -> bool {
        let limit = m(c.mat).sticky;
        if c.wet < limit && c.t < 95. {
            if let Some(j) = self.beside(i, WATER) {
                self.wake(i);
                if self.chance(0.12) {
                    let b = self.cells[j];
                    self.cells[i].wet = c.wet.saturating_add(210);
                    for k in 0..3 { self.cells[i].dye[k] = c.dye[k].max(b.dye[k] / 2); }
                    self.cells[i].salt = c.salt.saturating_add(b.salt / 2);
                    self.become_mat(j, EMPTY);
                    match c.mat { SAND => self.find(F_WETSAND), DIRT if c.wet > 90 => self.find(F_MUD), _ => {} }
                    return true;
                }
            }
        }
        if c.wet == 0 { return false; }
        // Damp creeps through the sand, a little faster downward.
        let r = self.rand() >> 5;
        let j = if r & 7 == 0 { i as isize + down } else { i as isize + self.neighbours()[(r >> 3) as usize & 3] } as usize;
        let b = self.cells[j];
        if b.mat == c.mat && c.wet > b.wet.saturating_add(3) {
            let k = (c.wet - b.wet) / 2;
            self.cells[i].wet -= k;
            self.cells[j].wet += k;
            for n in 0..3 { self.cells[j].dye[n] = b.dye[n].max((c.dye[n] as u16 * 15 / 16) as u8); }
            self.wake(j);
        } else if b.mat == EMPTY {
            let p = if c.t > 90. { 0.3 } else if c.mat == DIRT && c.t < 45. { return false } else { 0.004 };
            if self.chance(p) {
                self.cells[i].wet = c.wet.saturating_sub(30);
                if c.t > 90. { self.cells[i].t -= 12.; }
                if c.wet > 200 && c.t > 90. { self.cells[j] = self.fresh(STEAM, 110.); }
            }
            self.wake(i);
        }
        false
    }

    fn fire(&mut self, i: usize, c: Cell) -> bool {
        self.wake(i);
        if c.flags & SHOW != 0 {
            if c.life <= 1 { self.become_mat(i, EMPTY); } else { self.cells[i].life -= 1; }
            return true;
        }
        self.sounds[FLAMES] += 0.05;
        let air = self.use_air(i, 0.004);
        let mut loss = 1;
        if air < 0.25 { loss = 4; if air < 0.12 { self.find(F_STARVE); } }
        if c.life <= loss {
            let smoke = self.chance(0.1);
            self.become_mat(i, if smoke { SMOKE } else { EMPTY });
            if smoke { self.cells[i].t = c.t * 0.3; }
            return true;
        }
        self.cells[i].life = c.life - loss;
        // Flames licking fuel warm it much faster than plain contact.
        let j = (i as isize + self.neighbours()[(self.rand() >> 7) as usize & 3]) as usize;
        let ignite = m(self.cells[j].mat).ignite;
        if matches!(self.cells[j].mat, TNT | GUNPOWDER | FUSE | NITRO) && self.cells[j].wet <= 40 && self.chance(0.3) {
            self.cells[j].t = self.cells[j].t.max(ignite + 20.);
            self.wake(j);
        }
        if ignite > 0. && self.cells[j].t < ignite + 60. {
            self.cells[j].t += if self.cells[j].mat == HYDROGEN { 600. } else { 45. };
        }
        false
    }

    fn burn(&mut self, i: usize, c: Cell, mt: &Mat) -> bool {
        let lit = c.flags & BURNING != 0;
        if !lit {
            if c.t < mt.ignite || c.wet > 60 { return false; }
            // Only a surface that touches air can catch. Deeper fuel just gets hot.
            let Some(face) = self.exposed(i) else {
                // Drowned in lava there is no air to burn in, but it chars.
                if m(c.mat).kind != Kind::Liquid && c.mat != CHARCOAL && c.t > mt.ignite + 150. && self.chance(0.01) && self.neighbours().iter().any(|d| matches!(self.cells[(i as isize + d) as usize].mat, LAVA | MOLTENIRON | MOLTENGLASS | CHARCOAL)) {
                    self.become_mat(i, CHARCOAL);
                    self.find(F_CHARCOAL);
                    return true;
                }
                return false;
            };
            let b = self.block(face);
            if self.air[b] < 0.2 {
                // Hot enough to burn, but nothing to burn it with.
                if mt.charred != 0 { self.wake(i); if self.chance(0.012) { self.char(i, mt); return true; } }
                return false;
            }
            if c.mat == HYDROGEN {
                if self.tick >= self.next_look {
                    self.next_look = self.tick + 8;
                    if let Some((gas, at)) = self.shut_in(i, HYDROGEN).filter(|g| g.0.len() > 60) {
                        for &j in &gas { self.become_mat(j, FIRE); self.cells[j].t = 1900.; }
                        self.blast(at, (1.1 * (gas.len() as f32).sqrt()).min(60.));
                        self.find(F_POP);
                        return true;
                    }
                }
                self.use_air(face, 0.02);
                self.sounds[WHOOSH] += 0.2;
                let wet = self.chance(0.3);
                self.become_mat(i, if wet { STEAM } else { FIRE });
                self.cells[i].t = if wet { 400. } else { mt.burn_temp };
                self.cells[i].life = 10;
                self.find(F_POP);
                return true;
            }
            self.cells[i].flags |= BURNING;
        }
        self.wake(i);
        let Some(face) = self.exposed(i) else { self.cells[i].flags &= !BURNING; return false };
        let air = self.use_air(face, 0.0025);
        if air < 0.12 || c.t < mt.ignite * 0.55 {
            self.cells[i].flags &= !BURNING;
            if air < 0.12 { self.find(F_STARVE); }
            return false;
        }
        self.cells[i].t += (mt.burn_temp - c.t) * 0.06 * air;
        if m(c.mat).kind == Kind::Liquid {
            if let Some(j) = self.beside(i, WATER) {
                if self.chance(0.3) {
                    self.become_mat(j, STEAM);
                    self.cells[j].t = 220.;
                    self.find(F_OILFIRE);
                    if let Some(e) = self.beside(i, EMPTY) { self.cells[e] = self.fresh(FIRE, 1000.); self.cells[e].life = 60; }
                }
            }
        } else if self.beside(i, WATER).is_some() && self.chance(0.4) {
            self.cells[i].t = c.t * 0.5;
        }
        if self.beside(i, CO2).is_some() && self.chance(0.3) {
            self.cells[i].flags &= !BURNING;
            self.cells[i].t = c.t.min(mt.ignite - 40.);
            self.find(F_SMOTHER);
            return false;
        }
        if self.chance(mt.flame) {
            if let Some(j) = self.beside(i, EMPTY) {
                let smoke = self.chance(mt.smoky * 0.35);
                let t = if smoke { 200. } else { self.cells[i].t.max(700.) };
                let mut f = self.fresh(if smoke { SMOKE } else { FIRE }, t);
                f.salt = c.salt;
                self.cells[j] = f;
                self.wake(j);
            }
        }
        if self.chance(mt.burn_rate) {
            if c.life == 255 {
                if c.mat == WOOD { self.burned_through(i); }
                if mt.charred != 0 && air < 0.45 { self.char(i, mt); return true; }
                let ash = mt.ash != 0 && self.chance(0.3);
                self.become_mat(i, if ash { mt.ash } else { FIRE });
                return true;
            }
            self.cells[i].life = c.life.saturating_add(2);
        }
        false
    }

    fn char(&mut self, i: usize, mt: &Mat) {
        self.become_mat(i, mt.charred);
        self.find(F_CHARCOAL);
    }

    fn react(&mut self, i: usize, c: Cell) -> bool {
        let n = self.neighbours();
        let j = (i as isize + n[(self.rand() >> 11) as usize & 3]) as usize;
        let b = self.cells[j];
        // Rows are "a then b"; look the pair up both ways round.
        let (mut ia, mut ib) = (i, j);
        let mut k = self.lookup[c.mat as usize * NMAT + b.mat as usize];
        if k == 255 {
            k = self.lookup[b.mat as usize * NMAT + c.mat as usize];
            if k == 255 { return false; }
            (ia, ib) = (j, i);
        }
        let r = &REACTIONS[k as usize];
        let (ca, cb) = (self.cells[ia], self.cells[ib]);
        if ca.t < r.min || ca.t > r.max { return false; }
        self.wake(i);
        let p = r.chance * (1. + r.salt_boost * cb.salt as f32 / 255.);
        if !self.chance(p) { return false; }
        if r.to_a != ca.mat { self.become_mat(ia, r.to_a); }
        if r.to_b != cb.mat {
            if cb.mat == WATER && r.to_b == STEAM { self.sounds[SIZZLE] += 0.5; }
            // Steam would turn back into water that stays.
            self.become_mat(ib, if cb.mat == WATER && cb.flags & FLEETING != 0 { EMPTY } else { r.to_b });
        }
        if m(ca.mat).kind == Kind::Liquid { self.drop_if_loose(ia); }
        // Iron won from ore is a spongy lump, not part of a wall.
        if ca.mat == RUST && r.to_a == IRON { self.cells[ia].flags |= LOOSE; }
        // Quenching cools towards lukewarm, never past it into deep cold.
        self.cells[ia].t = if r.heat_a < 0. { (ca.t + r.heat_a).max(ca.t.min(110.)) } else { ca.t + r.heat_a };
        self.cells[ib].t = if r.set_b > -900. { r.set_b } else { cb.t + r.heat_b };
        if r.find != 255 { self.find(r.find); }
        true
    }

    // -------------------------------------------------------------- movement

    #[inline(always)]
    fn weight(c: &Cell) -> f32 { m(c.mat).density + if c.mat == WATER { c.salt as f32 * 0.6 } else { 0. } }

    /// Can `a` push into the cell at `j`?
    #[inline(always)]
    fn passes(&self, a: &Cell, j: usize) -> bool {
        let b = &self.cells[j];
        match m(b.mat).kind {
            Kind::Empty => true,
            Kind::Gas | Kind::Fire => m(a.mat).density > m(b.mat).density,
            Kind::Liquid => Self::weight(a) > Self::weight(b) + 40.,
            Kind::Wall => self.open_edges && self.is_border(j),
            // Falling powder flattens plants. Fruit and seeds drop through leaves.
            _ => a.mat != b.mat && match b.mat {
                GRASS | FLOWER => matches!(m(a.mat).kind, Kind::Powder | Kind::Solid),
                LEAF => matches!(a.mat, FRUIT | ACORN),
                _ => false,
            },
        }
    }

    /// Swap two cells, or drop the first out of the world at an open edge.
    #[inline(always)]
    pub(crate) fn go(&mut self, i: usize, j: usize) -> bool {
        self.wake(i);
        if self.cells[j].mat == WALL {
            self.cells[i] = AIR;
            self.cells[i].t = self.ambient;
            return false;
        }
        self.wake(j);
        self.cells.swap(i, j);
        true
    }

    /// Remember a landing, louder the faster it was.
    #[inline(always)]
    fn land(&mut self, mt: &Mat, vel: u8) {
        if vel > 3 { self.sounds[mt.sound] += vel as f32 / 20.; }
    }

    /// Tunnel walls pressed by ants hold until they are soaked or left with
    /// nothing beside them.
    fn packed(&mut self, i: usize, c: &Cell) -> bool {
        let holds = c.wet < 150 && self.neighbours().iter().filter(|d| matches!(m(self.cells[(i as isize + **d) as usize].mat).kind, Kind::Powder | Kind::Solid | Kind::Wall)).count() >= 2;
        if !holds { self.cells[i].flags &= !creatures::PACKED; }
        holds
    }

    fn move_powder(&mut self, i: usize, mt: &Mat, down: isize, side: isize) {
        let mut c = self.cells[i];
        let mut i = i;
        // Loose blocks are chunky, so they pile steeper than sand.
        let slide = if mt.kind == Kind::Solid { 0.4 } else { mt.slide };
        c.vel = (c.vel + 1).min(20);
        let steps = 1 + c.vel / 4;
        let mut moved = false;
        for _ in 0..steps {
            let j = (i as isize + down) as usize;
            if self.passes(&c, j) {
                let liquid = m(self.cells[j].mat).kind == Kind::Liquid;
                if liquid { self.land(mt, c.vel / 2); c.vel = 0; if self.chance(0.45) { self.wake(i); moved = true; break; } }
                if !self.go(i, j) { return; }
                i = j;
                moved = true;
                if liquid { break; }
                continue;
            }
            // Anything lighter than the liquid on top of it bobs up. Lava and
            // molten glass are too thick for that.
            let up = (i as isize - down) as usize;
            let b = self.cells[up];
            let mb = m(b.mat);
            if mb.kind == Kind::Liquid && mb.visc < 0.5 && Self::weight(&b) > mt.density + 40. {
                self.wake(i);
                if self.chance(0.5) { self.go(i, up); i = up; }
                c.vel = 0;
                break;
            }
            let sticky = mt.sticky > 0 && c.wet > mt.sticky && !(self.chance(0.3) && self.beside(i, WATER).is_some());
            if !sticky {
                let s = if self.rand() & 256 == 0 { side } else { -side };
                for s in [s, -s] {
                    let (a, b) = ((i as isize + s) as usize, (i as isize + s + down) as usize);
                    if self.passes(&c, a) && self.passes(&c, b) {
                        self.wake(i);
                        if self.chance(slide) {
                            if !self.go(i, b) { return; }
                            i = b;
                            moved = true;
                        }
                        break;
                    }
                }
            }
            self.land(mt, c.vel);
            c.vel /= 2;
            break;
        }
        let e = &mut self.cells[i];
        e.vel = if moved { c.vel } else { 0 };
        e.stamp = self.tick as u8;
        if !moved && c.flags & SETTLE != 0 {
            let under = &self.cells[(i as isize + down) as usize];
            if matches!(m(under.mat).kind, Kind::Solid | Kind::Powder | Kind::Wall) && under.flags & SETTLE == 0 {
                self.cells[i].flags &= !(LOOSE | SETTLE);
            }
        }
    }

    fn move_liquid(&mut self, i: usize, mt: &Mat, down: isize, side: isize) {
        let mut c = self.cells[i];
        let mut i = i;
        if mt.visc > 0. && self.chance(mt.visc) {
            if self.passes(&c, (i as isize + down) as usize) { self.wake(i); }
            return;
        }
        c.vel = (c.vel + 1).min(20);
        let mut fell = false;
        for _ in 0..1 + c.vel / 4 {
            let j = (i as isize + down) as usize;
            if !self.passes(&c, j) { break; }
            let liquid = m(self.cells[j].mat).kind == Kind::Liquid;
            if liquid {
                // One step a tick, or the lighter liquid would shoot to the top
                // at once and nothing stirred together would stay mixed.
                // The mark differs from the usual stamp, which only says that a
                // cell had its turn: still water below has always had it.
                let risen = self.tick as u8 ^ 128;
                if self.cells[j].stamp == risen || !self.chance(0.4) { self.wake(i); return; }
                self.cells[j].stamp = risen;
            }
            if !self.go(i, j) { return; }
            i = j;
            fell = true;
            // Sinking is slow, so it never ends in a knock.
            if liquid { c.vel = c.vel.min(4); break; }
        }
        if fell && mt.temp > 500. { self.sounds[MAGMA] += 0.1; }
        if !fell {
            if c.flags & DROP != 0 { self.sounds[RAINING] += 0.5; c.flags &= !DROP; }
            else if c.vel > 4 && mt.temp < 500. { self.sounds[SPLASH] += c.vel as f32 / 20.; }
            // Nitroglycerin can't take a knock.
            if c.mat == NITRO && c.vel > 10 { self.cells[i].flags |= BURNING; self.wake(i); return; }
            c.vel = 0;
            // Keep drifting the same way until something is in the way: this is
            // what lets a pool find its level instead of stopping in steps.
            let s = if c.flags & DRIFT == 0 { side } else { -side };
            let pushed = m(self.cells[(i as isize - down) as usize].mat).kind == Kind::Liquid;
            'dirs: for s in [s, -s] {
                let mut last = i;
                for k in 1..=mt.flow as isize {
                    let a = (i as isize + s * k) as usize;
                    if !self.passes(&c, a) { break; }
                    if self.cells[a].mat == WALL { self.go(i, a); return; }
                    let b = (a as isize + down) as usize;
                    if self.passes(&c, b) {
                        if !self.go(i, b) { return; }
                        i = b;
                        break 'dirs;
                    }
                    last = a;
                    // Slide past other liquids one cell at a time.
                    if m(self.cells[a].mat).kind == Kind::Liquid { break; }
                }
                if last != i {
                    // Drifting on a flat surface doesn't count as a change, so
                    // still water can fall asleep.
                    if pushed { self.wake(i); self.wake(last); }
                    self.cells.swap(i, last);
                    i = last;
                    break;
                }
                c.flags ^= DRIFT;
            }
        }
        let e = &mut self.cells[i];
        e.vel = c.vel;
        e.flags = c.flags;
        e.stamp = self.tick as u8;
    }

    fn move_gas(&mut self, i: usize, mt: &Mat, down: isize, side: isize) {
        let c = self.cells[i];
        self.wake(i);
        let r = self.rand();
        let light = mt.density < 1.2;
        let up = if light { -down } else { down };
        let s = if r & 1 == 0 { side } else { -side };
        let tries = match (r >> 1) & 7 {
            _ if self.gravity == 4 => [s, down, -s],
            0..=2 => [up, up + s, s],
            3..=4 => [up + s, s, up],
            _ => [s, up, -s],
        };
        for d in tries {
            let j = (i as isize + d) as usize;
            let b = self.cells[j];
            let mb = m(b.mat);
            let ok = match mb.kind {
                Kind::Empty => true,
                Kind::Gas | Kind::Fire => b.mat != c.mat && d == up && (mt.density < mb.density) == light,
                Kind::Liquid => light && d == up && r & 0x700 != 0,
                Kind::Wall => self.open_edges && self.is_border(j),
                _ => false,
            };
            // No squeezing diagonally between two solid corners.
            let corner = d == up + s && !matches!(m(self.cells[(i as isize + s) as usize].mat).kind, Kind::Empty | Kind::Gas | Kind::Fire)
                && !matches!(m(self.cells[(i as isize + up) as usize].mat).kind, Kind::Empty | Kind::Gas | Kind::Fire);
            if ok && !corner {
                if self.go(i, j) { self.cells[j].stamp = self.tick as u8; }
                return;
            }
        }
        // Bubbles of heavy gas still have to climb out of a liquid.
        if !light {
            let j = (i as isize - down) as usize;
            if m(self.cells[j].mat).kind == Kind::Liquid && self.go(i, j) { self.cells[j].stamp = self.tick as u8; }
        }
    }

    // ---------------------------------------------------------------- brush

    /// Push the liquid in this cell up to the surface to make room. Returns
    /// false when it is sealed in.
    pub(crate) fn displace(&mut self, i: usize) -> bool {
        let up = match self.gravity { 1 => 1, 2 => self.w as isize, 3 => -1, _ => -(self.w as isize) };
        let mut j = i;
        loop {
            j = (j as isize + up) as usize;
            match m(self.cells[j].mat).kind {
                Kind::Liquid | Kind::Powder => {}
                Kind::Solid if self.cells[j].flags & LOOSE != 0 => {}
                Kind::Empty | Kind::Gas | Kind::Fire => {
                    self.cells[j] = Cell { vel: 0, ..self.cells[i] };
                    self.wake(j);
                    return true;
                }
                _ => return false,
            }
        }
    }

    /// Carry one cell round the pointer and along with the stroke.
    fn swirl(&mut self, i: usize, x: f32, y: f32, dx: f32, dy: f32) {
        if !self.chance(0.6) { return; }
        let (px, py) = ((i % self.w) as f32 - 0.5 - x, (i / self.w) as f32 - 0.5 - y);
        let far = (px * px + py * py).sqrt().max(1.);
        let push = (dx * dx + dy * dy).sqrt().max(1.);
        let (a, b) = (self.rand() >> 8 & 255, self.rand() >> 8 & 255);
        let (ja, jb) = (a as f32 / 64. - 2., b as f32 / 64. - 2.);
        let tx = (-py / far * 2.5 + dx / push * 2. + ja).round() as isize;
        let ty = (px / far * 2.5 + dy / push * 2. + jb).round() as isize;
        let (nx, ny) = ((i % self.w) as isize + tx, (i / self.w) as isize + ty);
        if nx < 1 || ny < 1 || nx > self.w as isize - 2 || ny > self.h as isize - 2 { return; }
        let j = ny as usize * self.w + nx as usize;
        let loose = |c: &Cell| match m(c.mat).kind { Kind::Wall => false, Kind::Solid => c.flags & LOOSE != 0, _ => true };
        // Don't reach through walls.
        for k in 0..=4 {
            let (sx, sy) = ((tx * k) as f32 / 4., (ty * k) as f32 / 4.);
            let q = i as isize + sy.round() as isize * self.w as isize + sx.round() as isize;
            if !loose(&self.cells[q as usize]) { return; }
        }
        let airy = |c: &Cell| matches!(m(c.mat).kind, Kind::Empty | Kind::Gas | Kind::Fire);
        let (ca, cb) = (self.cells[i], self.cells[j]);
        // Stir under the surface more than it splashes.
        if i == j || airy(&ca) != airy(&cb) && !self.chance(0.15) { return; }
        self.cells.swap(i, j);
        if ca.mat == WATER && cb.mat == WATER { self.blend(i, j, cb, ca); }
        self.wake(i);
        self.wake(j);
    }

    /// Draw a capsule from one point to another, in world coordinates.
    #[allow(clippy::too_many_arguments)]
    pub fn paint(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, r: f32, square: bool, over: bool, density: f32, brush: Cell) {
        let solid = m(brush.mat).kind == Kind::Solid;
        self.each(x0, y0, x1, y1, r, square, |w, i| {
            let b = w.cells[i];
            if brush.mat == WATER && b.mat == WATER {
                let c = &mut w.cells[i];
                c.flags &= !FLEETING;
                if brush.dye != [0; 3] { c.dye = brush.dye; }
                else if brush.ph != 0 { c.ph = brush.ph; }
                else if c.ph != 0 || c.salt > 0 || c.dye != [0; 3] {
                    // Fresh water thins out whatever is dissolved.
                    c.ph = (c.ph as i16 * 7 / 8) as i8;
                    c.salt = (c.salt as u16 * 7 / 8) as u8;
                    c.dye = c.dye.map(|d| (d as u16 * 7 / 8) as u8);
                } else { return; }
                w.wake(i);
                return;
            }
            if brush.mat == CLOUD && b.mat == CLOUD {
                // Painting over a cloud switches it between fair and rainy.
                if (b.flags ^ brush.flags) & FAIR != 0 { w.cells[i].flags = brush.flags; w.cells[i].life = brush.life; w.wake(i); }
                return;
            }
            if solid && b.mat == brush.mat {
                // Painting over a block switches it between fixed and loose.
                if (b.flags ^ brush.flags) & LOOSE != 0 { w.cells[i].flags = brush.flags; w.wake(i); }
                return;
            }
            let free = matches!(m(b.mat).kind, Kind::Empty | Kind::Fire) || (m(b.mat).kind == Kind::Gas && b.mat != brush.mat);
            let fluid = m(b.mat).kind == Kind::Liquid && m(brush.mat).kind != Kind::Fire;
            if !(free || (over || fluid) && b.mat != brush.mat) || !w.chance(density) { return; }
            if fluid && !over { w.displace(i); }
            let f = w.fresh(brush.mat, brush.t);
            let life = if brush.life > 0 { brush.life } else { f.life };
            w.cells[i] = Cell { life, salt: brush.salt, ph: brush.ph, dye: brush.dye, flags: brush.flags, ..f };
            w.wake(i);
        });
    }

    /// Tools: 1 erase, 2 heat, 3 cool, 4 stir, 5 rain.
    #[allow(clippy::too_many_arguments)]
    pub fn tool(&mut self, tool: u8, x0: f32, y0: f32, x1: f32, y1: f32, r: f32, square: bool, power: f32) {
        if tool == 1 { self.flying.retain(|f| (f.x - 1. - x1).abs() > r || (f.y - 1. - y1).abs() > r); }
        self.each(x0, y0, x1, y1, r, square, |w, i| {
            match tool {
                1 => {
                    let b = w.cells[i];
                    if b.mat == BODY && b.flags & LOOSE == 0 && creatures::owner(&b) < MAX_CREATURES { w.remove(creatures::owner(&b)); }
                    w.cells[i] = AIR;
                    w.cells[i].t = w.ambient;
                }
                2 => w.cells[i].t = (w.cells[i].t + 14. * power).min(3000.),
                3 => w.cells[i].t = (w.cells[i].t - 8. * power).max(-200.),
                5 => {
                    if w.cells[i].mat != EMPTY || !w.chance(0.025 * power) { return; }
                    let drop = w.fresh(WATER, w.ambient.clamp(4., 60.));
                    w.cells[i] = Cell { flags: DROP | FLEETING, ..drop };
                }
                _ => return w.swirl(i, x1, y1, x1 - x0, y1 - y0),
            }
            w.wake(i);
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn each(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, r: f32, square: bool, mut f: impl FnMut(&mut World, usize)) {
        let lo = |a: f32, b: f32| (a.min(b) - r).floor().max(0.) as usize + 1;
        let hi = |a: f32, b: f32, n: usize| ((a.max(b) + r).ceil().max(-1.) + 1.).min(n as f32 - 2.) as usize;
        let (dx, dy) = (x1 - x0, y1 - y0);
        let len = (dx * dx + dy * dy).max(1e-6);
        let (ya, yb, xa, xb) = (lo(y0, y1), hi(y0, y1, self.h), lo(x0, x1), hi(x0, x1, self.w));
        // Lowest first, so liquid pushed up isn't trapped under what was just placed.
        let (flip_y, flip_x) = (self.gravity != 2, self.gravity == 3);
        for y in ya..=yb {
            let y = if flip_y { ya + yb - y } else { y };
            for x in xa..=xb {
                let x = if flip_x { xa + xb - x } else { x };
                let (px, py) = (x as f32 - 0.5 - x0, y as f32 - 0.5 - y0);
                let k = ((px * dx + py * dy) / len).clamp(0., 1.);
                let (ex, ey) = ((px - k * dx).abs(), (py - k * dy).abs());
                if if square { ex <= r && ey <= r } else { ex * ex + ey * ey <= r * r } {
                    f(self, y * self.w + x);
                }
            }
        }
    }

    /// Change the canvas size, keeping the scene centred and standing on the floor.
    pub fn resized(&self, iw: usize, ih: usize) -> World {
        let mut n = World::new(iw, ih, self.open_edges);
        n.gravity = self.gravity;
        n.ambient = self.ambient;
        n.found = self.found;
        n.rng = self.rng;
        n.tick = self.tick;
        n.creatures = self.creatures.clone();
        let dx = (iw as isize - (self.w as isize - 2)) / 2;
        let dy = ih as isize - (self.h as isize - 2);
        for y in 1..self.h - 1 { for x in 1..self.w - 1 {
            let (nx, ny) = (x as isize + dx, y as isize + dy);
            if nx >= 1 && ny >= 1 && nx < n.w as isize - 1 && ny < n.h as isize - 1 {
                n.cells[ny as usize * n.w + nx as usize] = self.cells[y * self.w + x];
            }
        }}
        for c in &mut n.creatures { c.travel(dx as i32, dy as i32, n.w as i32, n.h as i32); }
        n.flying = self.flying.iter().map(|f| Flying { x: f.x + dx as f32, y: f.y + dy as f32, ..*f }).filter(|f| f.x >= 1. && f.y >= 1. && f.x < n.w as f32 - 1. && f.y < n.h as f32 - 1.).collect();
        n.regroup();
        n
    }
}
