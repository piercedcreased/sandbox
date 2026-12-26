//! Plants. A seed that likes its spot turns into a bud, and the bud builds the
//! plant cell by cell as it moves. Every step drinks from the soil at the root,
//! so a plant stops when the soil dries out and carries on after rain.
use crate::*;

/// Part of a living plant.
pub const LIVE: u8 = 16;
/// The end of a branch, where leaves grow back.
pub const TIP: u8 = 32;
/// How damp dirt must be for plants.
const DAMP: u8 = 15;

/// What a bud grows into, kept in the top bits of its flags.
const FLOWERS: u8 = 0;
const TREE: u8 = 1;
const VINES: u8 = 2;
const CACTI: u8 = 3;
const MUSHROOMS: u8 = 4;
/// Chance per tick that a bud takes a step, and the water one step uses.
const PACE: [(f32, u8); 5] = [(0.03, 8), (0.05, 12), (0.04, 5), (0.015, 4), (0.02, 6)];

// A bud keeps its state in fields that mean other things in other materials:
// `life` steps left, `var` steps in total, `vel` height above the root,
// `ph` distance sideways from the root, `salt` which way it is heading.

fn growing_weather(c: &Cell) -> bool { c.t > 3. && c.t < 50. }
fn tinted(d: [u8; 3]) -> bool { d.iter().any(|&d| d > 30) }
fn open(c: &Cell) -> bool { matches!(m(c.mat).kind, Kind::Empty | Kind::Gas | Kind::Fire) }
fn plant(mat: u8) -> bool { matches!(mat, LEAF | FLOWER | FRUIT | STEM | VINE | CACTUS | MUSHROOM | BUD | GRASS) }
/// Something that stays put and that a plant can stand on or cling to.
fn firm(c: &Cell) -> bool { !plant(c.mat) && matches!(m(c.mat).kind, Kind::Solid | Kind::Powder | Kind::Wall) }

impl World {
    #[inline(always)]
    fn off(&self, i: usize, d: isize) -> usize { (i as isize + d) as usize }

    fn around(&self) -> [isize; 8] {
        let w = self.w as isize;
        [1, w, -1, -w, w + 1, w - 1, 1 - w, -1 - w]
    }

    /// Is this cell damp enough, and free of salt, for this kind of plant?
    fn feeds(&self, j: usize, kind: u8) -> bool {
        let b = &self.cells[j];
        b.salt < 60 && if kind == CACTI { b.mat == SAND && b.wet > 0 } else { b.mat == DIRT && b.wet > DAMP }
    }

    // ----------------------------------------------------------------- seeds

    pub(crate) fn seed(&mut self, i: usize, c: Cell, down: isize, side: isize) -> bool {
        let kind = match c.mat { SEED => FLOWERS, ACORN => TREE, VINESEED => VINES, CACTUSSEED => CACTI, _ => MUSHROOMS };
        let soil = self.off(i, down);
        if !growing_weather(&c) || !self.feeds(soil, kind) || kind == MUSHROOMS && !self.shaded(i, down) { return false; }
        self.wake(i);
        if !self.chance(0.012) { return false; }
        // Seeds that landed too close to a plant rot away, so a handful of
        // seeds makes a few good plants instead of a tangle.
        if self.crowded(i, kind, down, side) {
            if self.chance(0.25) { self.become_mat(i, EMPTY); return true; }
            return false;
        }
        if !self.near_air(i, down) { return false; }
        let r = self.rand() >> 8;
        let mut b = self.fresh(BUD, c.t);
        b.salt = 0;
        b.life = (match kind {
            FLOWERS => { b.salt = (r % 4) as u8; [7, 7, 15, 11][b.salt as usize] + (r >> 4) % 8 }
            TREE => 28 + (r >> 4) % 40,
            VINES => { b.salt = self.nearest_wall(i, side).unwrap_or(1 + (r & 1) as u8); 70 + (r >> 4) % 120 }
            CACTI => 9 + (r >> 4) % 14,
            _ => 3 + (r >> 4) % 7,
        }) as u8;
        b.var = b.life;
        b.dye = self.cells[soil].dye;
        b.flags = LIVE | kind << 5;
        self.cells[i] = b;
        self.wake(i);
        true
    }

    /// Whether a plant of the same kind already stands nearby.
    fn crowded(&self, i: usize, kind: u8, down: isize, side: isize) -> bool {
        let reach: isize = [4, 13, 6, 8, 5][kind as usize];
        (-reach..=reach).any(|k| (-3..=4).any(|up| {
            let Some(b) = self.cells.get((i as isize + k * side - up * down) as usize) else { return false };
            match b.mat {
                BUD => b.flags >> 5 == kind,
                STEM => kind == FLOWERS,
                WOOD => kind == TREE && b.flags & LIVE != 0,
                VINE => kind == VINES,
                CACTUS => kind == CACTI,
                MUSHROOM => kind == MUSHROOMS,
                _ => false,
            }
        }))
    }

    /// Which way to creep to reach something to climb: 1 or 2, as in a bud.
    fn nearest_wall(&self, i: usize, side: isize) -> Option<u8> {
        let (mut a, mut b) = (true, true);
        for k in 1..150 {
            for (on, s, way) in [(&mut a, side, 1), (&mut b, -side, 2)] {
                if !*on { continue; }
                let j = self.off(i, s * k);
                if firm(&self.cells[j]) { return Some(way); }
                *on = !self.is_border(j);
            }
        }
        None
    }

    /// Air within a few cells. A seedling can push through loose soil or a puddle.
    fn near_air(&self, i: usize, down: isize) -> bool {
        let mut j = i;
        for _ in 0..8 {
            j = self.off(j, -down);
            if open(&self.cells[j]) { return true; }
            if !plant(self.cells[j].mat) && !matches!(m(self.cells[j].mat).kind, Kind::Powder | Kind::Liquid) { return false; }
        }
        false
    }

    /// Something overhead: a roof, or the leaves of a tree.
    fn shaded(&self, i: usize, down: isize) -> bool {
        let mut j = i;
        for _ in 0..250 {
            j = self.off(j, -down);
            if self.is_border(j) { return false; }
            if m(self.cells[j].mat).kind == Kind::Solid && !matches!(self.cells[j].mat, GRASS | STEM | MUSHROOM | BUD) { return true; }
        }
        false
    }

    // ------------------------------------------------------------------ buds

    /// Take water from the soil round the root. Also picks up any dye in it.
    fn drink(&mut self, i: usize, c: &Cell, down: isize, side: isize) -> bool {
        let kind = c.flags >> 5;
        let root = i as isize + c.vel as isize * down - c.ph as isize * side;
        for _ in 0..6 {
            let r = self.rand() >> 6;
            let j = root + down * (1 + (r % 6) as isize) + side * ((r >> 8) % 11) as isize - side * 5;
            if j < 0 || j as usize >= self.cells.len() || !self.feeds(j as usize, kind) { continue; }
            let j = j as usize;
            self.cells[j].wet = self.cells[j].wet.saturating_sub(PACE[kind as usize].1);
            if tinted(self.cells[j].dye) { self.cells[i].dye = self.cells[j].dye; }
            self.wake(j);
            return true;
        }
        false
    }

    /// Put a piece of plant here if there is room for it.
    fn put(&mut self, j: usize, mat: u8, from: &Cell, dye: [u8; 3]) -> bool {
        let b = &self.cells[j];
        if !(open(b) || b.mat == GRASS || b.mat == LEAF && mat != LEAF) || b.mat == mat { return false; }
        let mut n = self.fresh(mat, from.t);
        n.vel = 1;
        n.dye = dye;
        if mat == WOOD { n.flags = LIVE; n.dye = [0; 3]; }
        self.cells[j] = n;
        self.wake(j);
        true
    }

    /// Move a bud `up` and `across`, leaving a piece of plant behind it.
    fn advance(&mut self, i: usize, body: u8, up: isize, across: isize, down: isize, side: isize) -> bool {
        let c = self.cells[i];
        let j = (i as isize - up * down + across * side) as usize;
        let b = self.cells[j];
        let soft = open(&b) || matches!(b.mat, GRASS | LEAF | FLOWER);
        if !soft && !(matches!(m(b.mat).kind, Kind::Powder | Kind::Liquid) && self.displace(j)) { return false; }
        if c.ph.unsigned_abs() > 120 || c.vel > 250 { return false; }
        self.cells[j] = Cell { life: c.life - 1, vel: (c.vel as isize + up).max(0) as u8, ph: (c.ph as isize + across) as i8, stamp: self.tick as u8, ..c };
        self.wake(j);
        self.cells[i] = AIR;
        self.put(i, body, &c, c.dye);
        true
    }

    pub(crate) fn bud(&mut self, i: usize, c: Cell, down: isize, side: isize) -> bool {
        if c.flags & BURNING != 0 { return false; }
        let held = firm(&self.cells[self.off(i, down)])
            || self.around().iter().any(|&d| matches!(self.cells[self.off(i, d)].mat, WOOD | STEM | VINE | CACTUS | MUSHROOM));
        if !held { self.wither(i); return true; }
        if !growing_weather(&c) { return false; }
        self.wake(i);
        let kind = c.flags >> 5;
        if !self.chance(PACE[kind.min(4) as usize].0) { return false; }
        if c.life > 0 && !self.drink(i, &c, down, side) { return false; }
        let c = self.cells[i];
        let r = self.rand() >> 8;
        let done = c.var.saturating_sub(c.life);
        let sway = if r & 7 == 0 { 1 } else if r & 7 == 1 { -1 } else { 0 };
        let at = |up: isize, across: isize| (i as isize - up * down + across * side) as usize;
        match kind {
            FLOWERS => {
                if c.life == 0 || !self.advance(i, STEM, 1, if done > 2 { sway } else { 0 }, down, side) { self.bloom(i, c, down, side); }
                else if done > 1 && done % 4 == 2 && c.life > 2 {
                    let s = if done % 8 == 2 { 1 } else { -1 };
                    self.put(at(0, s), LEAF, &c, [0; 3]);
                    self.put(at(1, 2 * s), LEAF, &c, [0; 3]);
                }
            }
            TREE if c.salt == 0 => {
                let lean = if done > 5 && r & 12 == 0 { sway } else { 0 };
                if c.life == 0 || !self.advance(i, WOOD, 1, lean, down, side) { self.leaf_out(i, &c, 5); self.find(F_TREE); return true; }
                // Thick at the bottom, thin at the top.
                let (life, total) = (c.life as u32, c.var as u32);
                if life * 3 > total { self.put(at(0, 1), WOOD, &c, [0; 3]); }
                if life * 3 > total * 2 && total > 34 { self.put(at(0, -1), WOOD, &c, [0; 3]); }
                if done as u32 * 5 > total * 2 && life > 3 && done % 4 == 0 {
                    let s = if done % 8 == 0 { 1 } else { -1 };
                    if let Some(k) = (1..4).find(|k| self.cells[at(0, k * s)].mat != WOOD) {
                        let long = (4 + life / 3).min(13) as u8;
                        let b = Cell { life: long, var: long, salt: if s > 0 { 1 } else { 2 }, ph: (c.ph as isize + k * s) as i8, ..c };
                        if open(&self.cells[at(0, k * s)]) || self.cells[at(0, k * s)].mat == LEAF { self.cells[at(0, k * s)] = b; self.wake(at(0, k * s)); }
                    }
                }
            }
            TREE => {
                let s = if c.salt == 1 { 1 } else { -1 };
                let up = (r >> 4 & 15 < 7) as isize;
                if c.life == 0 || !self.advance(i, WOOD, up, s, down, side) { self.leaf_out(i, &c, 4); return true; }
                if done > 2 {
                    for d in [1, -1] { if self.chance(0.4) && self.put(at(d, 0), LEAF, &c, c.dye) { self.cells[at(d, 0)].life = 2; } }
                }
            }
            VINES => return self.climb(i, c, down, side),
            CACTI if c.salt == 0 => {
                if c.life == 0 || !self.advance(i, CACTUS, 1, 0, down, side) { return self.cactus_top(i, c, down); }
                self.put(at(0, 1), CACTUS, &c, [0; 3]);
                self.put(at(0, -1), CACTUS, &c, [0; 3]);
                let (arm_a, arm_b) = (c.var * 2 / 5, c.var * 3 / 5);
                if c.var > 11 && (done == arm_a || done == arm_b && arm_a != arm_b) {
                    let s = if (done == arm_a) == (c.var & 1 == 0) { 1 } else { -1 };
                    if open(&self.cells[at(0, 2 * s)]) {
                        let long = 6 + c.var % 4;
                        self.cells[at(0, 2 * s)] = Cell { life: long, var: long, salt: if s > 0 { 1 } else { 2 }, ph: (c.ph as isize + 2 * s) as i8, ..c };
                    }
                }
            }
            CACTI => {
                let s = if c.salt == 1 { 1 } else { -1 };
                let (up, across) = if done < 2 { (0, s) } else { (1, 0) };
                if c.life == 0 || !self.advance(i, CACTUS, up, across, down, side) { return self.cactus_top(i, c, down); }
            }
            _ => if c.life == 0 || !self.advance(i, MUSHROOM, 1, 0, down, side) { self.cap(i, c, down, side); },
        }
        true
    }

    /// The end of a branch.
    fn leaf_out(&mut self, i: usize, c: &Cell, size: u8) {
        self.cells[i] = AIR;
        self.put(i, WOOD, c, [0; 3]);
        self.cells[i].flags = LIVE | TIP;
        // The wood itself stays brown, but remembers the colour of its leaves.
        self.cells[i].dye = c.dye;
        for d in self.around() {
            let j = self.off(i, d);
            if self.put(j, LEAF, c, c.dye) { self.cells[j].life = size; }
        }
    }

    /// Bare branches come back into leaf when it is warm enough.
    pub(crate) fn releaf(&mut self, i: usize, c: Cell) {
        if c.t < 8. || c.t > 50. || c.flags & BURNING != 0 { return; }
        let near = self.around().map(|d| self.cells[self.off(i, d)]);
        if near.iter().any(|b| b.mat == LEAF && b.flags & LOOSE == 0) || !near.iter().any(|b| b.mat == EMPTY) { return; }
        self.wake(i);
        if self.chance(0.004) { self.leaf_out(i, &c, 4); }
    }

    fn bloom(&mut self, i: usize, c: Cell, down: isize, side: isize) {
        const DAISY: &[(isize, isize)] = &[(-1, 0), (1, 0), (-1, 1), (1, 1), (-1, 2), (0, 2), (1, 2)];
        const TULIP: &[(isize, isize)] = &[(-1, 1), (1, 1), (-1, 2), (0, 2), (1, 2), (-1, 3), (1, 3)];
        const SUNFLOWER: &[(isize, isize)] = &[(-1, 0), (1, 0), (-2, 1), (2, 1), (-2, 2), (2, 2), (-2, 3), (2, 3), (-1, 4), (0, 4), (1, 4)];
        const LAVENDER: &[(isize, isize)] = &[(0, 1), (0, 2), (1, 0), (-1, -1), (1, -2), (-1, -3), (1, -4), (-1, -5)];
        self.cells[i] = AIR;
        self.put(i, STEM, &c, [0; 3]);
        let r = (self.rand() >> 8) as usize;
        let yellow = [0, 45, 230];
        let (petals, middle, natural): (_, &[(isize, isize)], [u8; 3]) = match c.salt {
            0 => (DAISY, &[(0, 1)], [[0, 0, 0], [0, 90, 20], [60, 60, 0]][r % 3]),
            1 => (TULIP, &[(0, 1)], [[0, 220, 200], [0, 40, 220], [90, 190, 20], [0, 130, 230]][r % 4]),
            2 => (SUNFLOWER, &[(-1, 1), (0, 1), (1, 1), (-1, 2), (0, 2), (1, 2), (-1, 3), (0, 3), (1, 3)], yellow),
            _ => (LAVENDER, &[], [120, 150, 20]),
        };
        let dyed = tinted(c.dye);
        let colour = if dyed { c.dye.map(|d| d.saturating_mul(2)) } else { natural };
        let centre = match c.salt { 0 => yellow, 2 => [130, 190, 230], _ => colour };
        for (set, dye) in [(middle, centre), (petals, colour)] {
            for (x, up) in set { self.put((i as isize - up * down + x * side) as usize, FLOWER, &c, dye); }
        }
        self.find(F_FLOWERS);
        if dyed { self.find(F_BOUQUET); }
    }

    fn cactus_top(&mut self, i: usize, c: Cell, down: isize) -> bool {
        self.cells[i] = AIR;
        self.put(i, CACTUS, &c, [0; 3]);
        if self.chance(0.6) {
            let dye = if tinted(c.dye) { c.dye.map(|d| d.saturating_mul(2)) } else { [0, 170, 40] };
            self.put(self.off(i, -down), FLOWER, &c, dye);
        }
        self.find(F_CACTUS);
        true
    }

    fn cap(&mut self, i: usize, c: Cell, down: isize, side: isize) {
        self.cells[i] = AIR;
        self.put(i, MUSHROOM, &c, [0; 3]);
        let glows = self.chance(0.3);
        let red = if tinted(c.dye) { c.dye.map(|d| d.saturating_mul(2)) } else if glows { [190, 40, 60] } else { [[30, 220, 200], [60, 120, 180]][(c.var & 1) as usize] };
        let wide = 2 + c.var as isize / 3;
        for row in 0..wide.min(3) { for x in -(wide - row)..=wide - row {
            let j = (i as isize - (row + 1) * down + x * side) as usize;
            let spot = !glows && row > 0 && self.chance(0.2);
            if self.put(j, MUSHROOM, &c, if spot { [0; 3] } else { red }) && glows { self.cells[j].flags = LIVE; }
        }}
        self.find(F_MUSHROOM);
    }

    /// Vines keep to surfaces: up a wall if there is one, else along the
    /// ground or a ceiling. Under a ceiling they let strands hang down.
    fn climb(&mut self, i: usize, c: Cell, down: isize, side: isize) -> bool {
        let end = |w: &mut World| { w.cells[i] = AIR; w.put(i, VINE, &c, [0; 3]); true };
        if c.life == 0 { return end(self); }
        if c.salt == 3 {
            if !open(&self.cells[self.off(i, down)]) || !self.advance(i, VINE, -1, 0, down, side) { return end(self); }
        } else {
            let s: isize = if c.salt == 1 { 1 } else { -1 };
            let clings = |w: &World, up: isize, across: isize| {
                let j = (i as isize - up * down + across * side) as usize;
                open(&w.cells[j]) && [1, w.w as isize, -1, -(w.w as isize)].iter().any(|&d| { let b = &w.cells[w.off(j, d)]; firm(b) || b.mat == WOOD })
            };
            let ways = [(1, 0), (1, s), (0, s), (-1, s), (1, -s), (0, -s)];
            let Some((up, across)) = ways.into_iter().find(|&(u, a)| clings(self, u, a)) else { return end(self) };
            if !self.advance(i, VINE, up, across, down, side) { return end(self); }
            if (up, across) == (0, -s) {
                // Turned a corner, for example from a wall onto a ceiling.
                let j = (i as isize + across * side) as usize;
                self.cells[j].salt = 3 - c.salt;
            }
            if up == 1 && c.vel > 12 { self.find(F_VINES); }
            let below = self.off(i, down);
            if firm(&self.cells[self.off(i, -down)]) && open(&self.cells[below]) && self.chance(0.3) {
                let long = 4 + (self.rand() >> 8) as u8 % 16;
                self.cells[below] = Cell { life: long, var: long, salt: 3, vel: c.vel.saturating_sub(1), ..c };
                self.wake(below);
            }
        }
        for d in self.neighbours() {
            let j = self.off(i, d);
            if self.chance(0.3) && self.put(j, LEAF, &c, c.dye) { self.cells[j].life = (self.rand() >> 8) as u8 & 1; }
        }
        true
    }

    // -------------------------------------------------------- grown pieces

    /// Cut greenery turns into a loose, browning leaf.
    fn wither(&mut self, i: usize) {
        self.become_mat(i, LEAF);
        self.cells[i].flags = LOOSE;
        self.cells[i].ph = 50;
        self.cells[i].dye = [0; 3];
    }

    /// Steps along the plant to whatever holds this cell up, or None if nothing
    /// does. Each cell looks only at its neighbours, so a cut travels along the
    /// plant from the place where it was made.
    fn held(&self, i: usize, mat: u8, down: isize) -> Option<u8> {
        let far = match mat { LEAF => 9, FLOWER => 5, STEM => 60, CACTUS => 80, MUSHROOM => 24, VINE => 250, _ => 1 };
        let mut best = 255u8;
        for d in self.around() {
            let b = &self.cells[self.off(i, d)];
            if b.flags & LOOSE != 0 && !firm(b) { continue; }
            let anchor = match mat {
                LEAF => matches!(b.mat, WOOD | STEM | VINE | BUD),
                FLOWER => matches!(b.mat, STEM | CACTUS | GRASS | VINE | BUD),
                FRUIT => matches!(b.mat, WOOD | LEAF),
                VINE => firm(b),
                _ => d == down && firm(b),
            };
            if anchor { return Some(1); }
            if b.mat == mat { best = best.min(b.vel); }
        }
        (best < far).then(|| best + 1)
    }

    /// Leaves, petals, fruit, stems and the like: stay up, ripen, turn, or fall.
    pub(crate) fn hang(&mut self, i: usize, c: Cell, down: isize, _side: isize) -> bool {
        if c.flags & LOOSE != 0 { return matches!(c.mat, LEAF | FLOWER | FRUIT) && self.rot(i, c, down); }
        match self.held(i, c.mat, down) {
            None => {
                self.wake(i);
                if matches!(c.mat, STEM | VINE) { self.wither(i); return true; }
                self.cells[i].flags |= LOOSE;
                self.cells[i].vel = 0;
                return false;
            }
            Some(far) => if far != c.vel { self.cells[i].vel = far; self.wake(i); },
        }
        if c.flags & BURNING != 0 { return false; }
        // Rain finds its way down through the leaves.
        if c.mat == LEAF && self.cells[self.off(i, -down)].mat == WATER {
            let mut j = i;
            for _ in 0..24 { if self.cells[j].mat == LEAF { j = self.off(j, down); } }
            if open(&self.cells[j]) { let up = self.off(i, -down); self.cells.swap(up, j); self.wake(up); self.wake(j); }
        }
        if c.mat == FRUIT && growing_weather(&c) {
            self.wake(i);
            if self.chance(0.02) { self.cells[i].ph = c.ph.saturating_add(1); }
            if c.ph > 100 { self.cells[i].flags |= LOOSE; self.cells[i].vel = 0; self.find(F_APPLE); }
        }
        if c.mat != LEAF { return false; }
        if c.t < 4. {
            self.wake(i);
            if self.chance(0.03) { self.cells[i].ph = c.ph.saturating_add(3); }
            if c.ph > 100 && self.chance(0.004) {
                self.cells[i].flags |= LOOSE;
                self.cells[i].life = 0;
                self.find(F_AUTUMN);
            }
        } else if c.ph > 0 {
            self.wake(i);
            if self.chance(0.05) { self.cells[i].ph -= 1; }
        }
        if c.life > 0 && c.t > 4. {
            self.wake(i);
            if self.chance(0.06) {
                let d = self.neighbours()[(self.rand() >> 8) as usize & 3];
                let j = self.off(i, d);
                if self.cells[j].mat == EMPTY {
                    let fruit = c.life < 3 && self.chance(0.012);
                    self.put(j, if fruit { FRUIT } else { LEAF }, &c, if fruit { [0; 3] } else { c.dye });
                    if !fruit { self.cells[j].life = c.life - 1; self.cells[j].vel = c.vel + 1; }
                }
                if self.chance(0.2) { self.cells[i].life -= 1; }
            }
        }
        false
    }

    /// What has fallen on damp soil rots into it. An apple may leave a seed.
    fn rot(&mut self, i: usize, c: Cell, down: isize) -> bool {
        if !growing_weather(&c) || !self.feeds(self.off(i, down), TREE) { return false; }
        self.wake(i);
        if !self.chance(0.02) { return false; }
        if c.ph < 126 { self.cells[i].ph = c.ph.max(0) + 1; return false; }
        let to = match c.mat { FRUIT => ACORN, _ if self.chance(0.3) => DIRT, _ => EMPTY };
        self.become_mat(i, to);
        self.cells[i].dye = [0; 3];
        if to == DIRT { self.cells[i].wet = 40; self.find(F_COMPOST); }
        true
    }

    /// Loose leaves and petals drift down slowly, float, and settle in heaps.
    pub(crate) fn flutter(&mut self, i: usize, down: isize, side: isize) {
        let r = self.rand() >> 8;
        let s = if r & 1 == 0 { side } else { -side };
        let (below, above) = (self.off(i, down), self.off(i, -down));
        let free = |w: &World, j: usize| open(&w.cells[j]) || w.cells[j].mat == WALL && w.open_edges && w.is_border(j);
        let to = if m(self.cells[above].mat).kind == Kind::Liquid && m(self.cells[above].mat).visc < 0.5 { above }
            else if free(self, below) { [below, self.off(i, down + s), below, self.off(i, s)][(r >> 1) as usize & 3] }
            else if free(self, self.off(i, s)) && free(self, self.off(i, s + down)) { self.off(i, s + down) }
            else { return };
        self.wake(i);
        if r >> 4 & 7 > 2 || to != above && !free(self, to) { return; }
        if self.go(i, to) { self.cells[to].stamp = self.tick as u8; }
    }

    // ----------------------------------------------------------------- grass

    /// Each blade has a height of its own that it grows back to when cut.
    pub(crate) fn grass(&mut self, i: usize, c: Cell, down: isize, side: isize) -> bool {
        let (up, below) = (self.off(i, -down), self.off(i, down));
        let under = self.cells[below];
        if under.mat != GRASS && !firm(&under) {
            self.wake(i);
            // Grass let go above the ground drops onto it.
            if open(&under) && self.gravity != 4 {
                if self.go(i, below) { self.cells[below].stamp = self.tick as u8; }
                return true;
            }
            if self.chance(0.2) { self.become_mat(i, EMPTY); return true; }
            return false;
        }
        let column = if side == 1 { i % self.w } else { i / self.w } as u32;
        let tallest = 2 + (column.wrapping_mul(2654435761) >> 13) % 5;
        let (mut tall, mut j) = (1, below);
        while self.cells[j].mat == GRASS && tall <= tallest { tall += 1; j = self.off(j, down); }
        if tall > tallest {
            self.wake(i);
            if self.chance(0.05) { self.become_mat(i, EMPTY); return true; }
            return false;
        }
        // Rain landing on a lawn runs down the blades into the soil.
        let drop = self.cells[up];
        if drop.mat == WATER && self.cells[j].mat == DIRT && self.cells[j].wet < 160 {
            self.cells[j].wet += 90;
            for k in 0..3 { self.cells[j].dye[k] = self.cells[j].dye[k].max(drop.dye[k] / 2); }
            self.wake(j);
            self.become_mat(up, EMPTY);
            return true;
        }
        if !growing_weather(&c) || !self.feeds(j, FLOWERS) { return false; }
        if tall < tallest && self.cells[up].mat == EMPTY {
            self.wake(i);
            if self.chance(0.012) { self.sprout(up, j, c.t); }
        }
        if tall == 1 {
            let s = if self.rand() >> 9 & 1 == 0 { side } else { -side };
            for d in [s, s - down, s + down] {
                let (e, soil) = (self.off(i, d), self.off(i, d + down));
                if self.cells[e].mat == EMPTY && self.feeds(soil, FLOWERS) {
                    self.wake(i);
                    if self.chance(0.012) { self.sprout(e, soil, c.t); self.find(F_GRASS); }
                    break;
                }
            }
        }
        false
    }

    fn sprout(&mut self, i: usize, soil: usize, t: f32) {
        self.cells[soil].wet = self.cells[soil].wet.saturating_sub(3);
        self.cells[i] = self.fresh(GRASS, t);
        self.wake(i);
    }
}
