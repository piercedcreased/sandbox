//! People, cows, bugs, bombs and fireworks. Each one is a small animated
//! picture made of real cells: every tick its cells are lifted off the grid, it
//! looks around, moves, and is put back down. Whatever fluid was in the way
//! goes into the space it left, so nothing is lost and sand lands on it, water
//! carries it and fire burns it like anything else.
use crate::*;

pub const MAX_CREATURES: usize = 400;
pub const HUMAN: u8 = 1;
pub const COW: u8 = 2;
pub const ANT: u8 = 3;
pub const BUTTERFLY: u8 = 4;
pub const FIREFLY: u8 = 5;
pub const BOMB: u8 = 6;
pub const ROCKET: u8 = 7;

/// Soil that ants have pressed into a tunnel wall, so it doesn't cave in.
pub const PACKED: u8 = 32;

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Creature {
    /// 0 for a free slot.
    pub kind: u8,
    /// Gravity when it was last put down, which decides how it stands.
    pub g: u8,
    pub face: i8,
    pub state: u8,
    /// The cell its feet stand in.
    pub x: i32,
    pub y: i32,
    fx: f32,
    fy: f32,
    pub vx: f32,
    /// Falling speed, negative when going up.
    pub vy: f32,
    pub t: f32,
    pub hp: f32,
    breath: f32,
    phase: f32,
    /// Random at birth: picks clothes, hair, coat or wing colours.
    pub look: u32,
    timer: u16,
    panic: u16,
    pub burning: u16,
    food: u16,
    pub carry: Cell,
    trail: [[i16; 2]; 3],
    goal: [i16; 2],
    /// Dirt, soot or a cold blue skin: how strongly.
    soot: u8,
    dig: u8,
    spare: [u8; 6],
}
impl Creature {
    /// Move along when the canvas changes size, or drop out of a smaller one.
    pub(crate) fn travel(&mut self, dx: i32, dy: i32, w: i32, h: i32) {
        self.x += dx;
        self.y += dy;
        for t in &mut self.trail { *t = [t[0] + dx as i16, t[1] + dy as i16]; }
        self.goal = [-1; 2];
        if self.x < 1 || self.y < 1 || self.x > w - 2 || self.y > h - 2 { self.kind = 0; }
    }
    /// Whether one read from a file can be let loose in a world this big.
    pub(crate) fn sane(&self, w: usize, h: usize) -> bool {
        self.kind >= 1 && self.kind <= ROCKET && self.g <= 4 && self.face.abs() == 1
            && self.x > -30 && self.y > -30 && self.x < w as i32 + 30 && self.y < h as i32 + 30 && (self.carry.mat as usize) < NMAT
            && [self.fx, self.fy, self.vx, self.vy, self.t, self.hp, self.breath, self.phase].iter().all(|v| v.is_finite() && v.abs() < 1e6)
    }
}
pub(crate) const NOBODY: Creature = Creature { kind: 0, g: 0, face: 1, state: 0, x: 0, y: 0, fx: 0., fy: 0., vx: 0., vy: 0., t: 37., hp: 100., breath: 600., phase: 0., look: 0, timer: 0, panic: 0, burning: 0, food: 0, carry: AIR, trail: [[0; 2]; 3], goal: [-1; 2], soot: 0, dig: 0, spare: [0; 6] };

/// How much room a body needs. `half` cells either side of the middle, `tall`
/// cells up. The lowest `low` rows are only legs, at `legs` from the middle, so
/// it can stand on bumpy ground.
struct Shape { half: i32, tall: i32, low: i32, legs: i32, step: i32, jump: i32, reach: i32 }
fn shape(kind: u8) -> Shape {
    match kind {
        HUMAN => Shape { half: 2, tall: 16, low: 3, legs: 1, step: 4, jump: 9, reach: 5 },
        COW => Shape { half: 7, tall: 12, low: 3, legs: 6, step: 3, jump: 0, reach: 11 },
        BUTTERFLY => Shape { half: 1, tall: 3, low: 0, legs: 0, step: 0, jump: 0, reach: 4 },
        FIREFLY => Shape { half: 1, tall: 2, low: 0, legs: 0, step: 0, jump: 0, reach: 3 },
        BOMB => Shape { half: 2, tall: 5, low: 0, legs: 0, step: 0, jump: 0, reach: 5 },
        ROCKET => Shape { half: 1, tall: 9, low: 0, legs: 0, step: 0, jump: 0, reach: 3 },
        _ => Shape { half: 0, tall: 1, low: 0, legs: 0, step: 0, jump: 0, reach: 4 },
    }
}

/// What its skin felt since the last tick.
#[derive(Default)]
struct Sense { cells: u32, heat: f32, flames: u32, molten: u32, water: u32, acid: f32, air: u32, choke: u32 }

pub(crate) enum Fate { Lives, Dies, Leaves, Bursts(f32) }

/// Down and sideways for each direction of gravity, as steps in x and y.
fn basis(g: u8) -> ((i32, i32), (i32, i32)) {
    match g { 1 => ((-1, 0), (0, 1)), 2 => ((0, -1), (1, 0)), 3 => ((1, 0), (0, 1)), _ => ((0, 1), (1, 0)) }
}

pub(crate) fn owner(c: &Cell) -> usize { c.salt as usize | (c.ph as u8 as usize) << 8 }
fn alive(c: &Cell) -> bool { c.mat == BODY && c.flags & LOOSE == 0 }

// ------------------------------------------------------------------ pictures

const HAIR: [&[&str]; 3] = [
    &["...hhh...", "..hhhhh..", "..hhsss..", "..hsses..", "...ssss..", "....S...."],
    &["...hhh...", "..hhhhh..", "..hhsss..", ".hhsses..", ".hh.sss..", ".hh.S...."],
    &["...ccc...", "..ccccc..", "..ccccCC.", "..hsses..", "...ssss..", "....S...."],
];
const ARMS: [&[&str]; 4] = [
    &["..ttttt..", "..TtttT..", "..TtttT..", "..stttS..", "...ttt..."],
    &["..ttttt..", "..TtttT..", ".TTttt.T.", ".s.ttt.S.", "...ttt..."],
    // Both arms up, then one. The hands reach above this row, see `picture`.
    &[".TtttttT.", "...ttt...", "...ttt...", "...ttt...", "...ttt..."],
    &["..tttttT.", "..Tttt...", "..Tttt...", "..sttt...", "...ttt..."],
];
const LEGS: [&[&str]; 6] = [
    &["...ppp...", "...pPp...", "...p.p...", "...p.p...", "...b.bb.."],
    &["...ppp...", "..PP.pp..", "..P...p..", ".P....p..", ".b....bb."],
    &["...ppp...", "...pPP...", "...p.PP..", "...p..b..", "...bb...."],
    &["...ppp...", "..pp.PP..", "..p...P..", ".p....P..", ".b....bb."],
    &["...ppp...", "...Ppp...", "...P.pp..", "...P..b..", "...bb...."],
    &["...ppp...", "..pp.PP..", "..p...P..", "..b...b..", "........."],
];
const COW_UP: &[&str] = &[
    "..............g.g...",
    ".............Kkkkk..",
    "............wkkkekk.",
    "..wwkkkwwwwwkkkkkknn",
    ".wwkkkkkwwwwkkwwwwnn",
    "wwwwkkkkwwwwkkww....",
    "w.wwwkkwwwkkwwww....",
    "w.wwwwwwwwkkkwww....",
    "k.WwwwwwwwwwwwW.....",
    "..WW.uuu...WWW......",
];
const COW_DOWN: &[&str] = &[
    "....................",
    "....................",
    "....................",
    "..wwkkkwwwwwwww.....",
    ".wwkkkkkwwwwkkww....",
    "wwwwkkkkwwwwkkkkw...",
    "w.wwwkkwwwkkwwkkkg..",
    "w.wwwwwwwwkkkw.kkkg.",
    "k.WwwwwwwwwwwW.kkek.",
    "..WW.uuu...WWW.kkkk.",
];
const HOOVES: [&[&str]; 4] = [
    &["..w.W......w.W......", "..w.W......w.W......", "..f.f......f.f......"],
    &[".w..W.....w..W......", ".w...W....w...W.....", ".f...f....f...f....."],
    &["...wW.......wW......", "...W.w......W.w.....", "...f.f......f.f....."],
    &["..W..w.....W..w.....", ".W...w....W...w.....", ".f...f....f...f....."],
];
/// The last rows of a grazing cow's muzzle, drawn over the legs.
const MUZZLE: &[&str] = &["................nnn.", "................nn.."];
const WINGS: [&[&str]; 3] = [
    &["oc.co", "ccbcc", ".cbc.", ".o.o."],
    &["o...o", "ccbcc", ".cbc.", "....."],
    &[".o.o.", ".cbc.", "..b..", "....."],
];
const BOMB_BODY: &[&str] = &["...r...", "..KKK..", ".KLLKK.", ".KLKKK.", ".KKKKK.", "..KKK.."];
const ROCKET_BODY: &[&str] = &[".q.", "qqq", "www", "qqq", "www", "qqq", "www", ".x.", ".x.", ".x."];

const SKIN: [[u8; 3]; 6] = [[244, 204, 170], [226, 178, 138], [198, 146, 104], [160, 108, 74], [122, 80, 54], [92, 60, 42]];
const HAIRS: [[u8; 3]; 7] = [[48, 34, 26], [92, 58, 32], [150, 96, 44], [214, 170, 92], [176, 74, 36], [30, 28, 32], [176, 172, 168]];
const SHIRTS: [[u8; 3]; 9] = [[206, 62, 54], [64, 126, 200], [240, 188, 62], [70, 156, 96], [234, 232, 224], [150, 92, 178], [236, 128, 64], [84, 186, 190], [226, 128, 160]];
const TROUSERS: [[u8; 3]; 5] = [[58, 78, 124], [74, 68, 64], [142, 116, 82], [44, 48, 60], [96, 108, 78]];
const COATS: [([u8; 3], [u8; 3]); 4] = [([238, 234, 226], [46, 42, 44]), ([238, 230, 214], [146, 84, 48]), ([176, 110, 64], [134, 78, 44]), ([232, 226, 214], [96, 70, 54])];
const FLIERS: [([u8; 3], [u8; 3]); 6] = [([244, 146, 40], [60, 34, 24]), ([86, 156, 240], [30, 50, 110]), ([248, 222, 84], [150, 96, 30]), ([240, 240, 236], [150, 150, 170]), ([232, 96, 150], [110, 36, 80]), ([160, 112, 232], [70, 40, 120])];

fn dim(c: [u8; 3], k: f32) -> [u8; 3] { c.map(|v| (v as f32 * k) as u8) }

fn paint_of(c: &Creature, ch: u8) -> [u8; 3] {
    let pick = |shift: u32, n: usize| (c.look >> shift) as usize % n;
    if c.kind == COW {
        let (base, patch) = COATS[[0, 0, 1, 2, 3][pick(0, 5)]];
        return match ch { b'w' => base, b'W' => dim(base, 0.8), b'k' => patch, b'K' => dim(patch, 0.8), b'g' => [206, 192, 160], b'e' => [250, 250, 250], b'n' => [230, 158, 148], b'u' => [236, 166, 164], _ => [52, 44, 42] };
    }
    if c.kind == BUTTERFLY {
        let (wing, rim) = FLIERS[pick(0, FLIERS.len())];
        return match ch { b'c' => wing, b'o' => rim, _ => [104, 86, 84] };
    }
    if c.kind == ROCKET {
        return match ch { b'q' => [[214, 52, 48], [52, 106, 206], [226, 164, 40], [138, 66, 182]][pick(0, 4)], b'w' => [240, 236, 226], _ => [150, 114, 72] };
    }
    let (skin, hair, shirt) = (SKIN[pick(0, 6)], HAIRS[pick(4, 7)], SHIRTS[pick(8, 9)]);
    let trousers = TROUSERS[pick(13, 5)];
    match ch {
        b's' => skin, b'S' => dim(skin, 0.84), b'h' => hair, b'e' => [30, 26, 30],
        b't' => shirt, b'T' => dim(shirt, 0.78), b'p' => trousers, b'P' => dim(trousers, 0.74), b'b' => [46, 38, 36],
        b'c' => SHIRTS[pick(18, 9)], b'C' => dim(SHIRTS[pick(18, 9)], 0.76),
        b'K' => [44, 46, 54], b'L' => [112, 118, 132], b'r' => [186, 158, 116],
        _ => [255, 220, 120],
    }
}

/// Every coloured cell of the creature as it looks right now: sideways from
/// the middle, up from the feet, colour and glow.
fn picture(c: &Creature, tick: u32, out: &mut Vec<(i32, i32, [u8; 3], u8)>) {
    out.clear();
    let mut rows = |top: i32, mid: i32, art: &[&str]| for (r, line) in art.iter().enumerate() {
        for (k, &ch) in line.as_bytes().iter().enumerate() {
            if ch != b'.' { out.push(((k as i32 - mid) * c.face as i32, top - r as i32, paint_of(c, ch), 0)); }
        }
    };
    match c.kind {
        HUMAN => {
            let (air, moving) = (c.state == FALL, matches!(c.state, WALK | SWIM));
            let beat = (c.phase * 0.32) as usize & 3;
            let arms = if c.panic > 0 && (tick >> 3) & 1 == 0 || c.state == SWIM && beat < 2 { 2 }
                else if c.state == WAVE && tick >> 3 & 1 == 0 { 3 }
                else if moving && beat & 1 == 0 || air { 1 } else { 0 };
            rows(15 - 5 - 6, 4, LEGS[if air { 5 } else if moving { 1 + beat } else { 0 }]);
            rows(9, 4, ARMS[arms]);
            if arms == 2 { rows(11, 4, &[".s.....s.", ".T.....T."]); }
            if arms == 3 { rows(12, 4, &["........s", ".......T.", ".......T."]); }
            rows(15, 4, HAIR[[0, 1, 0, 1, 2][(c.look >> 22) as usize % 5]]);
            // Blink now and then.
            if (tick + (c.look & 127)) % 190 < 5 { rows(12, 4, &[".....s..."]); }
        }
        COW => {
            let beat = if c.state == WALK { 1 + (c.phase * 0.24) as usize % 3 } else { 0 };
            rows(12, 9, if c.state == GRAZE { COW_DOWN } else { COW_UP });
            rows(2, 9, HOOVES[beat]);
            if c.state == GRAZE { rows(2 - (tick >> 4 & 1) as i32, 9, MUZZLE); }
        }
        BUTTERFLY => {
            let slow = c.state == REST;
            rows(3, 2, WINGS[if slow { [0, 1, 2, 1][(tick >> 4) as usize & 3] } else { [0, 1, 2, 1][(tick >> 1) as usize & 3] }]);
        }
        FIREFLY => {
            let f = c.face as i32;
            let pulse = ((tick as f32 * 0.045 + (c.look & 255) as f32).sin() * 0.7 + 0.45).clamp(0.05, 1.);
            out.extend([(0, 0, [66, 56, 48], 0), (f, 0, [120, 62, 40], 0), (0, 1, [96, 98, 104], 0)]);
            out.push((-f, 0, [(120. + 105. * pulse) as u8, (120. + 135. * pulse) as u8, 50], (pulse * 255.) as u8));
        }
        BOMB => {
            rows(5, 3, BOMB_BODY);
            if tick & 2 == 0 { out.push((c.face as i32, 6, [255, 226, 130], 255)); } else { out.push((0, 6, [255, 160, 60], 200)); }
        }
        ROCKET => rows(9, 1, ROCKET_BODY),
        _ => {}
    }
    let (black, blue) = (c.soot as f32 / 255. * 0.8, ((22. - c.t) / 22.).clamp(0., 0.6));
    if black > 0. || blue > 0. && c.kind <= COW {
        for p in out.iter_mut() {
            for (v, cold) in p.2.iter_mut().zip([120., 160., 220.]) {
                let k = *v as f32 + (cold - *v as f32) * if c.kind <= COW { blue } else { 0. };
                *v = (k * (1. - black)) as u8;
            }
        }
    }
}

const IDLE: u8 = 0;
const WALK: u8 = 1;
const FALL: u8 = 2;
const SWIM: u8 = 3;
const GRAZE: u8 = 4;
const WAVE: u8 = 5;
const REST: u8 = 6;

fn hurts(b: &Cell) -> bool {
    matches!(b.mat, FIRE | LAVA | MOLTENGLASS | MOLTENIRON) || b.mat != EMPTY && b.t > 90. || b.mat != BODY && b.flags & BURNING != 0 && m(b.mat).ignite > 0.
        || b.mat == WATER && (b.ph < -45 || b.ph > 70)
}

impl World {
    /// The cell this far sideways and up from a creature's feet.
    #[inline]
    fn spot(&self, c: &Creature, x: i32, y: i32, across: i32, up: i32) -> Option<usize> {
        let ((dx, dy), (sx, sy)) = basis(c.g);
        let (px, py) = (x + across * sx - up * dx, y + across * sy - up * dy);
        (px >= 1 && py >= 1 && px <= self.w as i32 - 2 && py <= self.h as i32 - 2).then(|| py as usize * self.w + px as usize)
    }

    fn shift(c: &mut Creature, across: i32, up: i32) {
        let ((dx, dy), (sx, sy)) = basis(c.g);
        c.x += across * sx - up * dx;
        c.y += across * sy - up * dy;
    }
    fn moved(c: &Creature, across: i32, up: i32) -> (i32, i32) { let mut n = *c; Self::shift(&mut n, across, up); (n.x, n.y) }

    /// Can a body be here? Plants are walked past and fluids are pushed aside.
    #[inline]
    fn roomy(&self, j: Option<usize>) -> bool {
        j.map_or(self.open_edges, |j| self.roomy_cell(&self.cells[j]))
    }
    #[inline]
    fn roomy_cell(&self, b: &Cell) -> bool {
        match m(b.mat).kind {
            Kind::Empty | Kind::Gas | Kind::Fire | Kind::Liquid => true,
            Kind::Wall => false,
            _ => matches!(b.mat, BODY | GRASS | FLOWER | LEAF | STEM | VINE | FRUIT | MUSHROOM | BUD | FUSE) || b.mat == WOOD && b.flags & plants::LIVE != 0,
        }
    }

    fn fits(&self, c: &Creature, across: i32, up: i32) -> bool {
        let s = shape(c.kind);
        let (x, y) = Self::moved(c, across, up);
        (s.low..s.tall).all(|u| (-s.half..=s.half).all(|a| self.roomy(self.spot(c, x, y, a, u))))
            && (0..s.low).all(|u| self.roomy(self.spot(c, x, y, -s.legs, u)) && self.roomy(self.spot(c, x, y, s.legs, u)))
    }

    // ------------------------------------------------------- birth and death

    /// Put a new creature near a point. Returns its number plus one, or 0 when
    /// there is no room for it.
    pub fn spawn(&mut self, kind: u8, x: f32, y: f32) -> usize {
        let Some(id) = self.creatures.iter().position(|c| c.kind == 0) else { return 0 };
        if kind == 0 || kind > ROCKET { return 0; }
        let mut c = Creature { kind, g: self.gravity, look: self.rand() >> 3, ..NOBODY };
        c.face = if self.rand() & 256 == 0 { 1 } else { -1 };
        c.x = (x.floor() as i32 + 1).clamp(1, self.w as i32 - 2);
        c.y = (y.floor() as i32 + 1).clamp(1, self.h as i32 - 2);
        c.timer = match kind { BOMB => 150, ROCKET => 45, _ => 20 + (self.rand() >> 8) as u16 % 60 };
        if kind >= BOMB || kind == ANT { c.t = self.ambient; }
        // The pointer is on its middle, not its feet.
        Self::shift(&mut c, 0, -(shape(kind).tall / 2));
        let Some((a, u)) = (0..24).flat_map(|u| [0, 1, -1, 2, -2, 4, -4].map(|a| (a, u))).find(|&(a, u)| self.fits(&c, a, u)) else { return 0 };
        Self::shift(&mut c, a, u);
        c.trail = [[c.x as i16, c.y as i16]; 3];
        self.holes.clear();
        self.put_down(id, &mut c);
        self.creatures[id] = c;
        id + 1
    }

    pub fn population(&self) -> usize { self.creatures.iter().filter(|c| c.kind != 0).count() }

    /// Take a creature out of the world without a trace.
    pub fn remove(&mut self, id: usize) {
        let c = self.creatures[id];
        if c.kind == 0 { return; }
        self.lift(id, &c);
        self.fill_holes(&mut Vec::new());
        self.creatures[id].kind = 0;
    }

    fn crumble(&mut self, id: usize, c: &Creature) {
        self.each_own(id, c, |w, i, _| {
            let grain = w.rand() as u8;
            let b = &mut w.cells[i];
            b.flags = LOOSE;
            b.vel = 0;
            b.var = grain;
            w.wake(i);
        });
        self.creatures[id].kind = 0;
        if c.carry.mat != EMPTY { if let Some(i) = self.spot(c, c.x, c.y, 0, 1) { self.let_out(i, c.carry); } }
    }

    // ------------------------------------------------- on and off the grid

    fn each_own(&mut self, id: usize, c: &Creature, mut f: impl FnMut(&mut World, usize, i32)) {
        if c.kind == ANT {
            for k in 0..4 {
                let [x, y] = if k == 0 { [c.x as i16, c.y as i16] } else { c.trail[k - 1] };
                if x < 1 || y < 1 || x as usize > self.w - 2 || y as usize > self.h - 2 { continue; }
                let i = y as usize * self.w + x as usize;
                if alive(&self.cells[i]) && owner(&self.cells[i]) == id { f(self, i, 0); }
            }
            return;
        }
        let s = shape(c.kind);
        for up in -4..=s.tall + 2 { for a in -s.reach..=s.reach {
            let Some(i) = self.spot(c, c.x, c.y, a, up) else { continue };
            if alive(&self.cells[i]) && owner(&self.cells[i]) == id { f(self, i, up); }
        }}
    }

    /// Take the creature off the grid and note what its skin was touching.
    fn lift(&mut self, id: usize, c: &Creature) -> Sense {
        let mut s = Sense::default();
        let head = shape(c.kind).tall * 5 / 8;
        let mut holes = std::mem::take(&mut self.holes);
        holes.clear();
        self.each_own(id, c, |w, i, up| {
            s.cells += 1;
            s.heat += w.cells[i].t;
            for d in w.neighbours() {
                let b = &w.cells[(i as isize + d) as usize];
                match b.mat {
                    BODY => continue,
                    EMPTY if up >= head || c.kind > COW => { if w.air[w.block(i)] > 0.15 { s.air += 1; } else { s.choke += 1; } }
                    FIRE => s.flames += 1,
                    LAVA | MOLTENGLASS | MOLTENIRON => s.molten += 1,
                    WATER => { s.water += 1; s.acid = s.acid.max(if b.ph < 0 { -b.ph as f32 } else { b.ph as f32 * 0.7 }); }
                    CO2 | SMOKE | HYDROGEN if up >= head => s.choke += 1,
                    _ => if b.flags & BURNING != 0 && m(b.mat).ignite > 0. { s.flames += 1; } else if b.t > 250. { s.molten += 1; },
                }
            }
            holes.push(i);
        });
        for &i in &holes { self.cells[i] = Cell { t: self.ambient, ..AIR }; self.wake(i); }
        self.holes = holes;
        s
    }

    /// Fluid that was in the way goes into the space the creature left.
    fn fill_holes(&mut self, moved: &mut Vec<Cell>) {
        for k in 0..self.holes.len() {
            let i = self.holes[k];
            if self.cells[i].mat != EMPTY { continue; }
            let Some(b) = moved.pop() else { break };
            self.cells[i] = b;
        }
    }

    /// Put a cell into the first open space at or above here.
    pub(crate) fn let_out(&mut self, i: usize, c: Cell) -> bool {
        let ((dx, dy), _) = basis(self.gravity);
        let up = -(dy as isize * self.w as isize + dx as isize);
        let mut j = i as isize;
        while !self.is_border(j as usize) {
            if matches!(m(self.cells[j as usize].mat).kind, Kind::Empty | Kind::Fire) {
                self.cells[j as usize] = Cell { vel: 0, ..c };
                self.wake(j as usize);
                return true;
            }
            // Up through anything loose, but never through a wall.
            let b = &self.cells[j as usize];
            if matches!(m(b.mat).kind, Kind::Solid | Kind::Wall) && b.flags & LOOSE == 0 && b.mat != BODY { break; }
            j += up;
        }
        // Nothing above: look round about.
        for r in 1..30isize { for (a, b) in (-r..=r).flat_map(|k| [(k, r), (k, -r), (r, k), (-r, k)]) {
            let (x, y) = ((i % self.w) as isize + a, (i / self.w) as isize + b);
            if x < 1 || y < 1 || x > self.w as isize - 2 || y > self.h as isize - 2 { continue; }
            let j = y as usize * self.w + x as usize;
            if self.cells[j].mat == EMPTY { self.cells[j] = Cell { vel: 0, ..c }; self.wake(j); return true; }
        }}
        false
    }

    fn put_down(&mut self, id: usize, c: &mut Creature) {
        let mut art = std::mem::take(&mut self.art);
        let mut moved: Vec<Cell> = Vec::new();
        let mut spots: Vec<(usize, [u8; 3], u8)> = Vec::with_capacity(art.len());
        if c.kind == ANT {
            let shades = [[122, 50, 32], [84, 34, 26], [104, 42, 28], [66, 28, 24]];
            for k in 0..4 {
                let [x, y] = if k == 0 { [c.x as i16, c.y as i16] } else { c.trail[k - 1] };
                let colour = if k == 0 && c.carry.mat != EMPTY { m(c.carry.mat).color } else { shades[k] };
                if x >= 1 && y >= 1 && (x as usize) < self.w - 1 && (y as usize) < self.h - 1 { spots.push((y as usize * self.w + x as usize, colour, 0)); }
            }
        } else {
            picture(c, self.tick, &mut art);
            let standing = matches!(c.kind, HUMAN | COW) && !matches!(c.state, FALL | SWIM);
            for &(a, up, colour, glow) in &art {
                let mut up = up;
                // Legs reach down to uneven ground.
                if up == 0 && standing {
                    while up > -3 && self.roomy(self.spot(c, c.x, c.y, a, up - 1)) && self.spot(c, c.x, c.y, a, up - 1).is_some() {
                        let leg = art.iter().find(|p| p.1 == 1 && (p.0 - a).abs() <= 1).map_or(colour, |p| p.2);
                        if let Some(i) = self.spot(c, c.x, c.y, a, up) { spots.push((i, leg, 0)); }
                        up -= 1;
                    }
                }
                if let Some(i) = self.spot(c, c.x, c.y, a, up) { spots.push((i, colour, glow)); }
            }
        }
        for &(i, dye, glow) in &spots {
            let b = self.cells[i];
            match m(b.mat).kind {
                Kind::Empty | Kind::Fire => {}
                Kind::Liquid | Kind::Gas => moved.push(b),
                Kind::Powder if c.dig > 0 => moved.push(b),
                // Later parts of the picture are drawn over earlier ones.
                _ if alive(&b) && owner(&b) == id => {}
                _ => continue,
            }
            let var = (c.look >> (i & 7)) as u8;
            self.cells[i] = Cell { t: c.t, mat: BODY, vel: glow, life: c.kind, salt: id as u8, ph: (id >> 8) as i8, dye, var, ..AIR };
            self.wake(i);
        }
        c.dig = 0;
        self.fill_holes(&mut moved);
        if !moved.is_empty() {
            let top = self.spot(c, c.x, c.y, 0, shape(c.kind).tall - 1).or(self.spot(c, c.x, c.y, 0, 0));
            for b in moved { if let Some(i) = top { self.let_out(i, b); } }
        }
        self.art = art;
    }

    // ------------------------------------------------------------- one tick

    pub(crate) fn live(&mut self) {
        for id in 0..self.creatures.len() {
            if self.creatures[id].kind == 0 { continue; }
            let mut c = self.creatures[id];
            let sense = self.lift(id, &c);
            if c.g != self.gravity {
                c.g = self.gravity;
                (c.vy, c.fx, c.fy) = (0., 0., 0.);
            }
            if sense.cells > 0 { c.t = sense.heat / sense.cells as f32; }
            let fate = match c.kind {
                HUMAN | COW => self.walker(&mut c, &sense),
                ANT => self.ant(&mut c, &sense),
                BUTTERFLY | FIREFLY => self.flier(&mut c, &sense),
                BOMB => self.bomb(&mut c, &sense),
                _ => self.rocket(&mut c, &sense),
            };
            let outside = c.x < -20 || c.y < -20 || c.x > self.w as i32 + 20 || c.y > self.h as i32 + 20;
            if matches!(fate, Fate::Leaves) || outside {
                self.fill_holes(&mut Vec::new());
                self.creatures[id].kind = 0;
                continue;
            }
            if let Fate::Bursts(size) = fate {
                self.creatures[id].kind = 0;
                let up = shape(c.kind).tall / 2;
                let i = self.spot(&c, c.x, c.y, 0, up).or(self.spot(&c, c.x, c.y, 0, 0));
                if let Some(i) = i { if c.kind == ROCKET { self.sparkle(i, c.look); } else { self.blast(i, size); } }
                continue;
            }
            self.put_down(id, &mut c);
            self.creatures[id] = c;
            if matches!(fate, Fate::Dies) { self.crumble(id, &c); }
        }
    }

    /// Warmth, burns, acid and breath. Returns false when it was too much.
    fn suffer(&mut self, c: &mut Creature, s: &Sense) -> bool {
        let small = c.kind > COW;
        let warm = if small { self.ambient.clamp(5., 30.) } else { 37. };
        c.t += (warm - c.t).clamp(-0.4, 0.25);
        if c.t > 48. { c.hp -= ((c.t - 48.) * if small { 0.1 } else { 0.012 }).min(4.); }
        if c.t < 4. { c.hp -= 0.05; }
        if s.molten > 0 { c.hp -= 2.5; c.panic = 90; c.soot = c.soot.saturating_add(4); }
        if (s.flames > 0 && self.chance(0.12) || s.molten > 0) && s.water == 0 && c.burning == 0 { c.burning = 170; }
        if c.burning > 0 {
            c.burning -= 1;
            c.panic = c.panic.max(60);
            c.hp -= if small { 3. } else { 0.32 };
            if c.burning & 1 == 0 { c.soot = c.soot.saturating_add(1); }
            if s.water > 2 { c.burning = 0; self.sounds[SIZZLE] += 3.; }
            let sh = shape(c.kind);
            let r = (self.rand() >> 8) as i32;
            if r & 3 == 0 {
                if let Some(i) = self.spot(c, c.x, c.y, (r >> 4) % (2 * sh.half + 3) - sh.half - 1, (r >> 9) % (sh.tall + 2)) {
                    if self.cells[i].mat == EMPTY { let mut f = self.fresh(FIRE, 420.); f.life = 9; self.cells[i] = f; self.wake(i); }
                }
            }
        }
        if s.water > 0 && s.acid > 25. { c.hp -= (s.acid - 20.) * if small { 0.05 } else { 0.006 }; c.panic = c.panic.max(60); }
        // Water washes soot off.
        if s.water > 4 && c.burning == 0 && self.tick & 3 == 0 { c.soot = c.soot.saturating_sub(1); }
        if s.air >= if small { 1 } else { 4 } && s.air * 2 >= s.choke { c.breath = (c.breath + 6.).min(600.); }
        else { c.breath -= 1.; if c.breath <= 0. { c.hp -= 0.6; } }
        if c.hp > 0. { c.hp = (c.hp + 0.012).min(100.); }
        c.hp > 0.
    }

    /// How much of the body is under a liquid that can carry it, and whether
    /// there is any liquid at all.
    fn afloat(&self, c: &Creature) -> (f32, f32) {
        let tall = shape(c.kind).tall;
        let reach = shape(c.kind).reach + 1;
        let (mut wet, mut lift) = (0., 0.);
        for up in 0..tall {
            // Its own cells are off the grid now, so look at either side.
            let near = [reach, -reach].map(|a| self.spot(c, c.x, c.y, a, up).map(|j| &self.cells[j]).filter(|b| self.roomy_cell(b)));
            let n = near.iter().flatten().count().max(1) as f32;
            for b in near.into_iter().flatten() {
                if m(b.mat).kind == Kind::Liquid { wet += 1. / n; lift += m(b.mat).density / 1000. / n; }
            }
        }
        (wet / tall as f32, lift / tall as f32)
    }

    /// Fall, float or stand. Returns how hard it landed.
    fn fall(&mut self, c: &mut Creature) -> f32 {
        let (wet, lift) = self.afloat(c);
        if self.gravity == 4 { c.vy *= 0.98; } else { c.vy += 0.09 - lift * 0.112; }
        // Drag, much more of it in a liquid.
        c.vy = (c.vy * (1. - 0.14 * wet)).clamp(-3., 5.);
        c.fy += c.vy;
        while c.fy >= 1. {
            if !self.fits(c, 0, -1) { let hit = c.vy; c.vy = 0.; c.fy = 0.; return hit; }
            Self::shift(c, 0, -1);
            c.fy -= 1.;
        }
        while c.fy <= -1. {
            if !self.fits(c, 0, 1) { c.vy = c.vy.max(0.); c.fy = 0.; break; }
            Self::shift(c, 0, 1);
            c.fy += 1.;
        }
        // Thrown sideways by a blast.
        c.vx *= if self.fits(c, 0, -1) { 0.985 } else { 0.8 };
        if c.vx.abs() > 0.05 {
            c.fx += c.vx;
            while c.fx.abs() >= 1. {
                let d = c.fx.signum() as i32;
                if !self.fits(c, d, 0) { c.vx = -c.vx * 0.3; c.fx = 0.; break; }
                Self::shift(c, d, 0);
                c.fx -= d as f32;
            }
        }
        0.
    }

    /// One step along the ground, over bumps and down slopes.
    fn stride(&mut self, c: &mut Creature, speed: f32, grounded: bool, step: i32) -> bool {
        c.fx += speed * c.face as f32;
        c.phase += speed * 2.2;
        while c.fx.abs() >= 1. {
            let d = c.fx.signum() as i32;
            c.fx -= d as f32;
            let Some(up) = (0..=step).find(|&u| self.fits(c, d, u) && (u == 0 || self.fits(c, 0, u))) else { c.fx = 0.; return false };
            Self::shift(c, d, up);
            if grounded && up == 0 {
                let drop = (1..=step + 1).find(|&k| !self.fits(c, 0, -k)).map_or(0, |k| k - 1);
                Self::shift(c, 0, -drop);
            }
        }
        true
    }

    /// Anything nasty within sight on one side.
    fn danger(&self, c: &Creature, way: i32) -> bool {
        let s = shape(c.kind);
        if self.creatures.iter().any(|b| b.kind == BOMB && (b.x - c.x).abs() + (b.y - c.y).abs() < 50 && {
            let (_, (sx, sy)) = basis(c.g);
            ((b.x - c.x) * sx + (b.y - c.y) * sy).signum() == way
        }) { return true; }
        for k in (1..15).step_by(2) {
            let mut wall = true;
            for up in -5..s.tall {
                let Some(i) = self.spot(c, c.x, c.y, (s.half + k) * way, up) else { continue };
                if hurts(&self.cells[i]) { return true; }
                if up >= s.low && self.roomy(Some(i)) { wall = false; }
            }
            if wall { return false; }
        }
        false
    }

    /// How far down the ground is, just ahead.
    fn drop_ahead(&self, c: &Creature) -> i32 {
        let across = (shape(c.kind).half + 2) * c.face as i32;
        (1..60).find(|&k| {
            let j = self.spot(c, c.x, c.y, across, -k);
            j.is_none() || !self.roomy(j) || j.is_some_and(|j| m(self.cells[j].mat).kind == Kind::Liquid)
        }).unwrap_or(60)
    }

    fn walker(&mut self, c: &mut Creature, s: &Sense) -> Fate {
        let sh = shape(c.kind);
        if !self.suffer(c, s) { return Fate::Dies; }
        // Buried or built over: wriggle free, or dig up through sand.
        if !self.fits(c, 0, 0) {
            if let Some((a, u)) = [(0, 1), (0, 2), (1, 0), (-1, 0), (1, 1), (-1, 1), (2, 0), (-2, 0), (0, 3)].into_iter().find(|&(a, u)| self.fits(c, a, u)) {
                Self::shift(c, a, u);
            } else if self.tick % 5 == 0 { self.dig_up(c); }
            c.panic = c.panic.max(30);
            c.state = IDLE;
            (c.vy, c.fy) = (0., 0.);
            return Fate::Lives;
        }
        let hit = self.fall(c);
        if hit > 2.6 {
            c.hp -= (hit - 2.6) * 46.;
            if c.hp <= 0. { return Fate::Dies; }
        }
        let grounded = !self.fits(c, 0, -1);
        let (wet, _) = self.afloat(c);
        let swimming = wet > 0.45 && !grounded || wet > 0.7;
        if c.panic > 0 { c.panic -= 1; }
        c.timer = c.timer.saturating_sub(1);
        // Look both ways now and then.
        if (self.tick + (c.look & 3)) & 3 == 0 {
            let (ahead, behind) = (self.danger(c, c.face as i32), self.danger(c, -c.face as i32));
            if ahead && !behind { c.face = -c.face; }
            if ahead || behind { c.panic = c.panic.max(80); }
        }
        if c.kind == COW && c.panic == 0 && grounded && wet < 0.2 && self.graze(c) { return Fate::Lives; }
        if c.kind == HUMAN { self.snack(c); }
        if c.timer == 0 {
            let r = self.rand() >> 8;
            c.timer = 60 + (r % 200) as u16;
            c.state = match r >> 9 & 7 { 0..=3 => WALK, 4 if c.kind == HUMAN => WAVE, _ => IDLE };
            if c.state == WAVE { c.timer = 60; }
            if r >> 13 & 3 == 0 { c.face = -c.face; }
        }
        if matches!(c.state, FALL | SWIM | GRAZE | REST) { c.state = IDLE; }
        let going = c.state == WALK || c.panic > 0 || swimming;
        if going {
            let cold = if c.t < 25. { 0.5 } else { 1. };
            let speed = cold * match (c.kind, c.panic > 0) { (HUMAN, true) => 0.5, (HUMAN, _) => 0.2, (_, true) => 0.4, _ => 0.11 } * if wet > 0.4 { 0.6 } else { 1. };
            let limit = if c.panic > 0 { 40 } else if c.kind == HUMAN { 16 } else { 7 };
            if grounded && wet < 0.3 && self.drop_ahead(c) > limit { c.face = -c.face; c.state = IDLE; c.timer = 30; c.fx = 0.; }
            else if !self.stride(c, speed, grounded, sh.step + if wet > 0.3 { 4 } else { 0 }) {
                let d = c.face as i32;
                let over = grounded && (sh.step + 1..=sh.jump).any(|u| self.fits(c, d, u) && self.fits(c, 0, u));
                if over { c.vy = -1.3; } else if grounded || swimming { c.face = -c.face; }
            }
        }
        c.state = if swimming { SWIM } else if self.fits(c, 0, -2) && c.vy.abs() > 0.3 { FALL } else if going { WALK } else { c.state };
        Fate::Lives
    }

    /// Climb one cell through loose sand, which slides under the feet.
    fn dig_up(&mut self, c: &mut Creature) {
        let s = shape(c.kind);
        let soft = (-s.half..=s.half).all(|a| {
            let j = self.spot(c, c.x, c.y, a, s.tall);
            self.roomy(j) || j.is_some_and(|j| m(self.cells[j].mat).kind == Kind::Powder)
        });
        if soft { Self::shift(c, 0, 1); }
        c.dig = 1;
    }

    /// Cows eat grass from the top, so it can grow back.
    fn graze(&mut self, c: &mut Creature) -> bool {
        let d = c.face as i32;
        let mut found = None;
        for a in 6..11 { for up in 0..6 { if let Some(i) = self.spot(c, c.x, c.y, a * d, up) { if self.cells[i].mat == GRASS { found = Some((i, up)); } } } }
        // Leave the stubble alone, or the lawn never recovers.
        let Some((i, _)) = found.filter(|&(_, up)| up >= 1) else { return false };
        if c.state != GRAZE { if !self.chance(0.02) { return false; } c.state = GRAZE; c.food = c.food.saturating_add(1); }
        if self.tick % 28 != 0 { return true; }
        self.become_mat(i, EMPTY);
        c.hp = (c.hp + 5.).min(100.);
        c.food += 1;
        self.find(F_GRAZING);
        if c.food > 14 {
            // What goes in must come out, and it is good for the soil.
            c.food = 0;
            if let Some(i) = self.spot(c, c.x, c.y, -9 * d, 4) {
                for j in [i, i + 1] { if self.cells[j].mat == EMPTY { self.cells[j] = self.fresh(DIRT, 30.); self.cells[j].wet = 110; self.wake(j); } }
            }
        }
        true
    }

    /// People eat ripe apples they find on the ground.
    fn snack(&mut self, c: &mut Creature) {
        if (self.tick + c.look) % 16 != 0 { return; }
        for a in -4..=4 { for up in -1..12 {
            let Some(i) = self.spot(c, c.x, c.y, a, up) else { continue };
            if self.cells[i].mat == FRUIT && self.cells[i].flags & LOOSE != 0 {
                self.become_mat(i, EMPTY);
                c.hp = (c.hp + 25.).min(100.);
                self.find(F_SNACK);
                return;
            }
        }}
    }

    // ----------------------------------------------------------------- bugs

    fn flier(&mut self, c: &mut Creature, s: &Sense) -> Fate {
        if !self.suffer(c, s) { return Fate::Dies; }
        if !self.fits(c, 0, 0) {
            let Some((a, u)) = [(0, 1), (1, 0), (-1, 0), (0, 2), (0, -1), (0, 3)].into_iter().find(|&(a, u)| self.fits(c, a, u)) else { c.hp -= 0.4; return Fate::Lives };
            Self::shift(c, a, u);
        }
        let r = self.rand() >> 8;
        // Look for a flower, or for grass and leaves after dark things.
        let likes = |b: &Cell| if c.kind == BUTTERFLY { b.mat == FLOWER && b.flags & LOOSE == 0 } else { matches!(b.mat, GRASS | LEAF) };
        if c.state == REST {
            c.timer = c.timer.saturating_sub(1);
            let still = self.spot(c, c.x, c.y, 0, -1).is_some_and(|i| likes(&self.cells[i]));
            if c.timer > 0 && still && c.burning == 0 && s.flames == 0 { return Fate::Lives; }
            c.state = IDLE;
            c.goal = [-1; 2];
            c.timer = 120;
            // Pollen from the last flower makes seeds on this one.
            if still && c.kind == BUTTERFLY {
                if c.food > 0 && self.chance(0.3) { if let Some(i) = self.spot(c, c.x, c.y, 2, 0) { if self.cells[i].mat == EMPTY { self.cells[i] = self.fresh(SEED, 20.); self.wake(i); self.find(F_POLLEN); } } }
                c.food = 1;
            }
        }
        c.timer = c.timer.saturating_sub(1);
        if c.goal[0] < 0 && c.timer == 0 {
            for _ in 0..8 {
                let q = self.rand() >> 7;
                let (x, y) = (c.x + (q % 121) as i32 - 60, c.y + (q >> 9) as i32 % 121 - 60);
                if x < 1 || y < 2 || x > self.w as i32 - 2 || y > self.h as i32 - 2 { continue; }
                let i = y as usize * self.w + x as usize;
                if likes(&self.cells[i]) && self.cells[i - self.w].mat == EMPTY { c.goal = [x as i16, y as i16]; c.timer = 400; break; }
            }
        }
        if c.timer == 0 { c.goal = [-1; 2]; }
        // Flutter: mostly noise, with a pull towards the goal and off the ground.
        let ((dx, dy), (sx, sy)) = basis(c.g);
        let (wide, high) = if c.kind == BUTTERFLY { (0.09, 0.12) } else { (0.04, 0.035) };
        c.vx += ((r & 255) as f32 / 127.5 - 1.) * wide;
        c.vy += ((r >> 8 & 255) as f32 / 127.5 - 1.) * high;
        if c.goal[0] >= 0 {
            let (gx, gy) = (c.goal[0] as i32 - c.x, c.goal[1] as i32 - c.y);
            let (a, down) = (gx * sx + gy * sy, gx * dx + gy * dy);
            c.vx += (a as f32 * 0.01).clamp(-0.03, 0.03);
            c.vy += ((down - 1) as f32 * 0.01).clamp(-0.035, 0.035);
            if a.abs() <= 1 && (0..=2).contains(&down) {
                Self::shift(c, a, 1 - down);
                if self.fits(c, 0, 0) { c.state = REST; c.timer = 160 + (r & 255) as u16; (c.vx, c.vy) = (0., 0.); return Fate::Lives; }
                Self::shift(c, -a, down - 1);
                c.goal = [-1; 2];
            }
        } else if self.gravity != 4 {
            // Stay a little above whatever is below.
            let low = (1..70).find(|&k| { let j = self.spot(c, c.x, c.y, 0, -k); j.is_none() || !matches!(m(self.cells[j.unwrap()].mat).kind, Kind::Empty | Kind::Gas) }).unwrap_or(70);
            let want = if c.kind == BUTTERFLY { 26 } else { 16 } + (c.look >> 5 & 15) as i32;
            c.vy += if low < want { -0.012 } else { 0.012 };
        }
        // Keep clear of heat.
        for (a, u) in [(5, 0), (-5, 0), (0, 5), (0, -5)] {
            if self.spot(c, c.x, c.y, a, u).is_some_and(|i| hurts(&self.cells[i])) { c.vx -= a as f32 * 0.05; c.vy += u as f32 * 0.05; }
        }
        if s.water > 0 { c.vy -= 0.02; c.vx *= 0.8; }
        let top = if c.kind == BUTTERFLY { 0.55 } else { 0.3 };
        c.vx = (c.vx * 0.95).clamp(-top, top);
        c.vy = (c.vy * 0.95).clamp(-top, top);
        if c.vx.abs() > 0.08 { c.face = c.vx.signum() as i8; }
        c.fx += c.vx;
        c.fy -= c.vy;
        if c.fx.abs() >= 1. {
            let d = c.fx.signum() as i32;
            c.fx -= d as f32;
            if self.fits(c, d, 0) { Self::shift(c, d, 0); } else { c.vx = -c.vx; }
        }
        if c.fy.abs() >= 1. {
            let d = c.fy.signum() as i32;
            c.fy -= d as f32;
            if self.fits(c, 0, d) { Self::shift(c, 0, d); } else { c.vy = -c.vy; }
        }
        Fate::Lives
    }

    fn soil(b: &Cell) -> bool { matches!(b.mat, DIRT | SAND | CLAY) }

    /// Ants walk on any surface, even upside down, dig tunnels in soil and
    /// carry the grains outside.
    fn ant(&mut self, c: &mut Creature, s: &Sense) -> Fate {
        if !self.suffer(c, s) { return Fate::Dies; }
        let open = |b: &Cell| matches!(m(b.mat).kind, Kind::Empty | Kind::Gas) || matches!(b.mat, BODY | GRASS | LEAF | STEM | FLOWER | VINE);
        let from = *c;
        let at = |w: &World, a: i32, u: i32| w.spot(&from, from.x, from.y, a, u);
        let grip = |b: &Cell| !matches!(m(b.mat).kind, Kind::Empty | Kind::Gas | Kind::Fire | Kind::Liquid) && b.mat != BODY;
        const ROUND: [(i32, i32); 8] = [(1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1)];
        let here = self.spot(c, c.x, c.y, 0, 0);
        // A grain that fell on it, or water: push through.
        // They hold on to anything but the edge of the world, or they would all end
        // up on the ceiling.
        let held = ROUND.iter().any(|&(a, u)| at(self, a, u).map_or(u < 0 && !self.open_edges, |j| grip(&self.cells[j]))) || here.is_some_and(|i| grip(&self.cells[i]));
        let step = |c: &mut Creature, a: i32, u: i32| {
            c.trail = [[c.x as i16, c.y as i16], c.trail[0], c.trail[1]];
            Self::shift(c, a, u);
        };
        if s.water > 0 && here.is_some_and(|i| m(self.cells[i].mat).kind == Kind::Liquid) {
            // Ants float up and paddle.
            let a = if self.rand() & 512 == 0 { 1 } else { -1 };
            if at(self, 0, 1).is_some_and(|j| !grip(&self.cells[j])) { step(c, 0, 1); } else if at(self, a, 0).is_some_and(|j| !grip(&self.cells[j])) { step(c, a, 0); }
            return Fate::Lives;
        }
        if !held && self.gravity != 4 {
            match at(self, 0, -1) {
                Some(j) if !grip(&self.cells[j]) => step(c, 0, -1),
                None if self.open_edges => return Fate::Leaves,
                _ => {}
            }
            return Fate::Lives;
        }
        c.timer = c.timer.wrapping_add(1);
        if self.tick % 3 != c.look % 3 { return Fate::Lives; }
        let r = self.rand() >> 8;
        // `state` is the way it is heading, as an index into ROUND.
        if c.state > 7 || r % 40 == 0 { c.state = (r >> 6 & 7) as u8; }
        let sky = (1..14).all(|u| at(self, 0, u).is_none_or(|j| open(&self.cells[j])));
        if c.carry.mat != EMPTY {
            c.food = c.food.saturating_add(1);
            // Out in the open, a little way from the hole, or after far too long.
            if (sky && c.food > 26 && r % 6 == 0) || c.food > 900 {
                if let Some(j) = ROUND.iter().filter_map(|&(a, u)| at(self, a, u.max(0))).find(|&j| self.cells[j].mat == EMPTY) {
                    self.cells[j] = Cell { flags: 0, vel: 0, stamp: self.tick as u8, ..c.carry };
                    self.wake(j);
                    c.carry = AIR;
                    c.food = 0;
                }
            }
        }
        // Digging: one long tunnel at a time, mostly down and sideways. Grains
        // go up the line of ants to the heap beside the entrance.
        if c.panic == 0 && c.carry.mat == EMPTY && r % if sky { 90 } else { 50 } == 0 && ROUND[4..].iter().any(|&(a, u)| at(self, a, u).is_some_and(|j| Self::soil(&self.cells[j]))) {
            c.panic = 30 + (r >> 8) as u16 % 130;
            if sky || c.goal[0] < 0 { c.goal = [c.x as i16, c.y as i16]; }
            c.state = if sky { 5 + (r >> 6) as u8 % 3 } else { [4, 5, 6, 7, 0][(r >> 6) as usize % 5] };
        }
        if c.panic > 0 && s.flames + s.molten == 0 {
            c.panic -= 1;
            if r >> 4 & 7 == 0 { c.state = match (c.state, r >> 7 & 1) { (0, _) => 7, (4, _) => 5, (k, 0) => k - 1, (7, _) => 0, (k, _) => k + 1 }; }
            for turn in [0, 1, 7, 2, 6] {
                let k = (c.state as usize + turn) & 7;
                let (a, u) = ROUND[k];
                if u > 0 { continue; }
                let Some(j) = at(self, a, u).filter(|&j| Self::soil(&self.cells[j])) else { continue };
                // Not into water, and not into the next tunnel.
                let near = |d: i32| at(self, a * d, u * d).is_some_and(|j| matches!(m(self.cells[j].mat).kind, Kind::Empty | Kind::Liquid));
                let dry = self.neighbours().iter().all(|d| m(self.cells[(j as isize + d) as usize].mat).kind != Kind::Liquid);
                if !dry || near(2) || near(3) { continue; }
                let grain = Cell { flags: 0, vel: 0, ..self.cells[j] };
                self.cells[j] = AIR;
                self.wake(j);
                for dy in -2..=2isize { for dx in -2..=2isize {
                    let q = (j as isize + dy * self.w as isize + dx) as usize;
                    if q < self.cells.len() && Self::soil(&self.cells[q]) { self.cells[q].flags |= PACKED; self.cells[q].vel = 0; }
                }}
                if c.carry.mat == EMPTY { c.carry = grain; } else {
                    let aside = (7 + (r >> 12) as i32 % 10) * if r >> 16 & 1 == 0 { 1 } else { -1 };
                    let door = Creature { x: c.goal[0] as i32, y: c.goal[1] as i32, ..from };
                    let heap = (0..24).find_map(|u| self.spot(&door, door.x, door.y, aside, u).filter(|&j| self.cells[j].mat == EMPTY)).or(self.spot(&door, door.x, door.y, 0, 0));
                    if !heap.is_some_and(|j| self.let_out(j, grain)) { self.cells[j] = grain; c.panic = 0; return Fate::Lives; }
                }
                c.food = 0;
                if !sky { self.find(F_ANTS); }
                c.state = k as u8;
                step(c, a, u);
                return Fate::Lives;
            }
            // Nothing left to dig here.
            if r & 3 == 0 { c.panic = 0; }
        }
        // Follow the surface, turning as little as possible. A loaded ant
        // prefers up, an empty one wanders.
        let mut best: Option<(i32, usize)> = None;
        for k in 0..8 {
            let (a, u) = ROUND[k];
            let Some(j) = at(self, a, u) else { continue };
            if !open(&self.cells[j]) || hurts(&self.cells[j]) { continue; }
            let to = [(j % self.w) as i16, (j / self.w) as i16];
            let holds = ROUND.iter().any(|&(b, v)| at(self, a + b, u + v).map_or(v < 0 && !self.open_edges, |q| grip(&self.cells[q])));
            if !holds { continue; }
            let turn = (k as i32 - c.state as i32).rem_euclid(8);
            let mut cost = turn.min(8 - turn) * 4 + (self.rand() >> 9 & 7) as i32;
            if c.trail.contains(&to) { cost += 30; }
            if c.carry.mat != EMPTY && !sky { cost -= u * 7; }
            if best.is_none_or(|b| cost < b.0) { best = Some((cost, k)); }
        }
        if let Some((_, k)) = best { c.state = k as u8; step(c, ROUND[k].0, ROUND[k].1); }
        else if here.is_some_and(|i| grip(&self.cells[i])) {
            // Buried: it works its way up through the grains.
            if at(self, 0, 1).is_some_and(|j| m(self.cells[j].mat).kind == Kind::Powder || open(&self.cells[j])) { c.dig = 1; step(c, 0, 1); }
        }
        Fate::Lives
    }

    // ---------------------------------------------------- bombs and rockets

    fn bomb(&mut self, c: &mut Creature, s: &Sense) -> Fate {
        c.timer = c.timer.saturating_sub(1);
        if s.molten > 0 || s.flames > 3 || c.t > 200. { c.timer = c.timer.min(8); }
        if c.timer == 0 || c.hp <= 0. { return Fate::Bursts(44.); }
        if self.fits(c, 0, 0) {
            let hit = self.fall(c);
            if hit > 0.8 { c.vy = -hit * 0.3; self.sounds[m(IRON).sound] += 1.; }
        }
        Fate::Lives
    }

    fn rocket(&mut self, c: &mut Creature, s: &Sense) -> Fate {
        if s.water > 6 && c.state == IDLE { c.timer = c.timer.max(45); }
        c.timer = c.timer.saturating_sub(1);
        if c.state == IDLE {
            if self.fits(c, 0, 0) { self.fall(c); }
            if c.timer == 0 || c.hp <= 0. { c.state = WALK; c.vy = -0.3; c.timer = 60 + (c.look >> 9 & 31) as u16; self.sounds[WHOOSH] += 6.; }
        } else {
            c.vy = (c.vy - 0.05).max(-2.6);
            c.fy -= c.vy;
            while c.fy >= 1. {
                if !self.fits(c, 0, 1) { return Fate::Bursts(0.); }
                Self::shift(c, 0, 1);
                c.fy -= 1.;
            }
            if c.timer == 0 { return Fate::Bursts(0.); }
        }
        // Sparks from the tail, more of them once it flies.
        let r = self.rand() >> 8;
        if c.state != IDLE || r & 3 == 0 {
            if let Some(i) = self.spot(c, c.x, c.y, (r >> 3) as i32 % 3 - 1, -1) {
                if self.cells[i].mat == EMPTY { let mut f = self.fresh(FIRE, 500.); f.life = 6 + (r >> 6) as u8 % 9; self.cells[i] = f; self.wake(i); }
            }
        }
        Fate::Lives
    }
}
