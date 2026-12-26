//! Explosions. A blast sends rays out from its middle. Every ray carries some
//! force, which fades with distance and is spent on whatever it breaks. What
//! breaks or was loose flies off as debris and lands again, so matter is moved
//! around, not deleted.
use crate::{creatures::{owner, MAX_CREATURES}, *};
use std::f32::consts::TAU;

/// A piece of a wall that was cut off and is falling as one.
pub const FALLING: u8 = 128;
const MAX_FLYING: usize = 9000;
/// The most charge that goes off in one blast. Bigger piles go off in a chain.
const CHARGE: usize = 500;

/// A cell in free flight. It is off the grid until it lands.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Flying { pub cell: Cell, pub x: f32, pub y: f32, pub vx: f32, pub vy: f32 }

fn airy(c: &Cell) -> bool { matches!(m(c.mat).kind, Kind::Empty | Kind::Gas | Kind::Fire) }
fn building(c: &Cell) -> bool {
    m(c.mat).kind == Kind::Solid && c.flags & LOOSE == 0 && !matches!(c.mat, BODY | LEAF | FLOWER | FRUIT | STEM | VINE | CACTUS | MUSHROOM | BUD | GRASS)
}

impl World {
    // --------------------------------------------------------------- charges

    /// Gunpowder, TNT, nitroglycerin and fuse carry their own oxygen, so they
    /// burn without air. Returns true when the cell is done for this tick.
    pub(crate) fn charge(&mut self, i: usize, c: Cell) -> bool {
        let mt = m(c.mat);
        let lit = c.flags & BURNING != 0;
        match c.mat {
            FUSE => {
                if !lit {
                    if c.t > mt.ignite { self.cells[i].flags |= BURNING; self.wake(i); }
                    return false;
                }
                self.wake(i);
                self.cells[i].life = c.life.saturating_add(1);
                self.cells[i].t = c.t.max(320.);
                self.sounds[SIZZLE] += 0.15;
                if self.chance(0.15) { if let Some(j) = self.beside(i, EMPTY) { let mut f = self.fresh(FIRE, 500.); f.life = 5; self.cells[j] = f; self.wake(j); } }
                if c.life < 7 { return false; }
                let w = self.w as isize;
                for d in [1, w, -1, -w, w + 1, w - 1, 1 - w, -1 - w] {
                    let j = (i as isize + d) as usize;
                    let t = m(self.cells[j].mat).ignite + 40.;
                    match self.cells[j].mat {
                        FUSE | TNT => self.cells[j].flags |= BURNING,
                        GUNPOWDER | NITRO | HYDROGEN | OIL => self.cells[j].t = self.cells[j].t.max(t),
                        _ => continue,
                    }
                    self.wake(j);
                }
                let smoke = self.chance(0.3);
                self.become_mat(i, if smoke { SMOKE } else { EMPTY });
                true
            }
            TNT => {
                if !lit {
                    if c.t < mt.ignite { return false; }
                    self.cells[i].flags |= BURNING;
                }
                self.wake(i);
                self.cells[i].life = c.life.saturating_add(1);
                if c.life < 8 { return false; }
                self.set_off(i, TNT, 4.4);
                true
            }
            NITRO => {
                if c.t < mt.ignite && !lit { return false; }
                self.set_off(i, NITRO, 5.);
                true
            }
            _ => {
                if c.t < mt.ignite || c.wet > 40 { return false; }
                // Powder in the open just flashes. Shut in, it bursts its walls.
                if self.tick >= self.next_look {
                    self.next_look = self.tick + 8;
                    if let Some((charge, at)) = self.shut_in(i, GUNPOWDER) {
                        for &j in &charge { self.become_mat(j, FIRE); self.cells[j].t = 1500.; }
                        self.blast(at, (3.2 * (charge.len() as f32).sqrt()).min(90.));
                        self.find(F_CONFINED);
                        return true;
                    }
                }
                self.sounds[WHOOSH] += 0.06;
                self.find(F_FLASH);
                for d in self.neighbours() {
                    let j = (i as isize + d) as usize;
                    if self.cells[j].mat == GUNPOWDER && self.cells[j].wet <= 40 { self.cells[j].t += 230.; self.wake(j); }
                }
                // A grain now and then is thrown up burning.
                if self.chance(0.05) && self.beside(i, EMPTY).is_some() {
                    let (a, b) = (self.unit(), self.unit());
                    let ember = Cell { t: 700., life: 26, ..self.fresh(FIRE, 700.) };
                    self.throw(i, ember, (a - 0.5) * 2., -0.6 - b * 1.6);
                }
                self.become_mat(i, FIRE);
                self.cells[i].t = 1400.;
                self.cells[i].life = 12;
                true
            }
        }
    }

    pub(crate) fn unit(&mut self) -> f32 { (self.rand() >> 8) as f32 / 16777216. }

    /// All of one material joined to this cell, nearest first.
    fn lump(&self, i: usize, mat: u8, most: usize) -> Vec<usize> {
        let mut seen = std::collections::HashSet::from([i]);
        let mut list = vec![i];
        let mut k = 0;
        while k < list.len() && list.len() < most {
            for d in self.neighbours() {
                let j = (list[k] as isize + d) as usize;
                if self.cells[j].mat == mat && seen.insert(j) { list.push(j); }
            }
            k += 1;
        }
        list
    }

    fn middle(&self, list: &[usize]) -> usize {
        let (x, y) = list.iter().fold((0, 0), |(x, y), &i| (x + i % self.w, y + i / self.w));
        y / list.len() * self.w + x / list.len()
    }

    fn set_off(&mut self, i: usize, mat: u8, strength: f32) {
        let list = self.lump(i, mat, CHARGE);
        for &j in &list { self.become_mat(j, FIRE); self.cells[j].t = 1900.; }
        let at = self.middle(&list);
        self.blast(at, (strength * (list.len() as f32).sqrt()).clamp(6., 100.));
        self.find(if mat == TNT { F_TNT } else { F_NITRO });
    }

    /// Whether a fuel sits in a closed space with little room to spare. Gives
    /// the cells of the fuel and the middle of them.
    pub(crate) fn shut_in(&self, i: usize, mat: u8) -> Option<(Vec<usize>, usize)> {
        let mut seen = std::collections::HashSet::from([i]);
        let (mut todo, mut fuel, mut k) = (vec![i], vec![], 0);
        while k < todo.len() {
            let c = &self.cells[todo[k]];
            if c.mat == mat { fuel.push(todo[k]); }
            for d in self.neighbours() {
                let j = (todo[k] as isize + d) as usize;
                if self.is_border(j) { if self.open_edges { return None; } continue; }
                let b = &self.cells[j];
                if (b.mat == mat || airy(b)) && seen.insert(j) { todo.push(j); }
            }
            k += 1;
            // Too much air to build up pressure.
            if k > 120 + fuel.len() * 5 || k > 24000 { return None; }
        }
        if fuel.len() < 10 { return None; }
        let at = self.middle(&fuel);
        Some((fuel, at))
    }

    // ---------------------------------------------------------------- blasts

    /// Something goes off here. It happens at the end of the tick.
    pub fn blast(&mut self, at: usize, size: f32) { self.pending.push((at, size)); }

    /// Take a cell off the grid and send it flying.
    pub(crate) fn throw(&mut self, i: usize, cell: Cell, vx: f32, vy: f32) -> bool {
        if self.flying.len() >= MAX_FLYING { return false; }
        self.flying.push(Flying { cell: Cell { vel: 0, flags: cell.flags & (LOOSE | BURNING | FLEETING), ..cell }, x: (i % self.w) as f32 + 0.5, y: (i / self.w) as f32 + 0.5, vx, vy });
        true
    }

    /// What a broken block turns into, and how much force breaking it takes.
    fn rubble(c: &Cell) -> (Cell, f32) {
        let tough = m(c.mat).tough;
        let loose = |c: &Cell| Cell { flags: c.flags & BURNING | LOOSE, life: 0, vel: 0, ..*c };
        let turned = |mat| Cell { mat, flags: 0, life: 0, vel: 0, ..*c };
        (match c.mat {
            STONE | CONCRETE | OBSIDIAN => turned(GRAVEL),
            GLASS => turned(SHARDS),
            ICE => turned(SNOW),
            _ => loose(c),
        }, tough)
    }

    pub(crate) fn go_off(&mut self) {
        for (at, size) in std::mem::take(&mut self.pending) {
            self.explode(at, size);
        }
    }

    fn explode(&mut self, at: usize, size: f32) {
        let (cx, cy) = ((at % self.w) as f32 + 0.5, (at / self.w) as f32 + 0.5);
        self.sounds[BOOM] += size;
        if self.booms.len() < 16 { self.booms.push([cx - 1., cy - 1., size]); }
        self.find(F_BOOM);
        let rays = (size * 9.).max(48.) as usize;
        let turn = self.unit() * TAU;
        let mut felt = [(0f32, 0f32, 0f32); MAX_CREATURES];
        let (w, h) = (self.w as f32, self.h as f32);
        for r in 0..rays {
            let a = turn + r as f32 / rays as f32 * TAU;
            let (dx, dy) = (a.cos(), a.sin());
            let mut force = size * (0.88 + 0.24 * self.unit());
            let mut last = usize::MAX;
            let mut far = 0.;
            while force > 0.5 {
                let (x, y) = (cx + dx * far, cy + dy * far);
                far += 0.7;
                force -= 0.7;
                if x < 1. || y < 1. || x >= w - 1. || y >= h - 1. { break; }
                let i = y as usize * self.w + x as usize;
                if i == last { continue; }
                last = i;
                let c = self.cells[i];
                let mt = m(c.mat);
                let k = (force / size).clamp(0., 1.);
                let push = (0.5 + 3.6 * k) * (0.6 + 0.6 * self.unit()) * (1400. / mt.density.clamp(300., 8000.)).powf(0.3);
                let skew = (self.unit() - 0.5) * 0.5;
                let (vx, vy) = ((dx - dy * skew) * push, (dy + dx * skew) * push);
                self.wake(i);
                match mt.kind {
                    Kind::Wall => break,
                    Kind::Empty | Kind::Gas | Kind::Fire => {
                        if c.mat == HYDROGEN { self.cells[i].t += 500.; continue; }
                        let p = self.unit();
                        if k > 0.58 || k > 0.4 && p < 0.35 {
                            let life = (5. + 24. * k * self.unit()) as u8;
                            self.cells[i] = Cell { life, ..self.fresh(FIRE, 900. + 900. * k) };
                        } else if p < 0.05 && c.mat == EMPTY { self.cells[i] = Cell { life: 30, ..self.fresh(SMOKE, 160.) }; }
                    }
                    Kind::Solid if c.mat == BODY && c.flags & LOOSE == 0 => {
                        let id = owner(&c);
                        if id < MAX_CREATURES && k > felt[id].0 { felt[id] = (k, dx, dy); }
                        force -= 0.6;
                    }
                    _ if matches!(c.mat, TNT | NITRO | GUNPOWDER | FUSE) => {
                        // Sets off the next charge a few ticks later.
                        if c.mat == TNT { if c.flags & BURNING == 0 { self.cells[i].flags |= BURNING; self.cells[i].life = 3 + (self.rand() >> 8) as u8 % 4; } }
                        else { self.cells[i].t = self.cells[i].t.max(mt.ignite + 60.); }
                        force -= 1.5;
                    }
                    Kind::Solid if c.flags & LOOSE == 0 => {
                        let (piece, tough) = Self::rubble(&c);
                        if force < tough { self.cells[i].t += 160. * k; break; }
                        force -= tough;
                        let hot = Cell { t: c.t + 220. * k, ..piece };
                        // With more wall behind it, a chip can only fly back.
                        let (nx, ny) = (x + dx * 1.5, y + dy * 1.5);
                        let backed = nx >= 1. && ny >= 1. && nx < w - 1. && ny < h - 1. && building(&self.cells[ny as usize * self.w + nx as usize]);
                        let way = if backed { -0.35 - 0.4 * self.unit() } else { 0.9 };
                        if self.throw(i, hot, vx * way, vy * way) { self.become_mat(i, EMPTY); } else { self.cells[i] = hot; }
                    }
                    kind => {
                        // Loose things and liquids. Deep ones only get pressed.
                        let liquid = kind == Kind::Liquid;
                        force -= if liquid { 0.5 } else { 0.35 + mt.density / 4000. };
                        if k < 0.12 || liquid && self.unit() < 0.35 { continue; }
                        let c = Cell { t: if liquid { c.t } else { c.t + 120. * k }, ..c };
                        if self.throw(i, c, vx, vy) { self.become_mat(i, EMPTY); }
                    }
                }
            }
        }
        for (id, &(k, dx, dy)) in felt.iter().enumerate() {
            if k > 0. { self.shove(id, k, dx, dy, size); }
        }
        // Look for cut-off pieces once the dust has begun to clear.
        let r = size as usize + 3;
        let (x, y) = (cx as usize, cy as usize);
        let b = [x.saturating_sub(r).max(1), y.saturating_sub(r).max(1), (x + r).min(self.w - 2), (y + r).min(self.h - 2)];
        self.shake(b);
    }

    /// Look here for loose pieces in a moment.
    fn shake(&mut self, b: [usize; 4]) {
        self.shaken = Some(self.shaken.map_or(b, |a| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]));
        self.shaken_at = self.tick;
    }

    fn shove(&mut self, id: usize, k: f32, dx: f32, dy: f32, size: f32) {
        let g = self.gravity;
        let c = &mut self.creatures[id];
        if c.kind == 0 { return; }
        let (down, side) = match g { 1 => (-dx, dy), 2 => (-dy, dx), 3 => (dx, dy), _ => (dy, dx) };
        c.vx += side * k * 3.;
        c.vy += down * k * 3. - k * 1.4;
        c.hp -= k * k * (40. + size * 5.);
    }

    /// A firework bursts: a ring, a ball or a star of coloured sparks.
    pub(crate) fn sparkle(&mut self, at: usize, look: u32) {
        const INKS: [[u8; 3]; 7] = [[255, 84, 72], [96, 176, 255], [255, 214, 84], [120, 240, 130], [232, 130, 255], [255, 156, 60], [240, 244, 255]];
        let (a, b) = (INKS[(look >> 4) as usize % 7], INKS[(look >> 12) as usize % 7]);
        let n = 130;
        for k in 0..n {
            let turn = k as f32 / n as f32 * TAU * if look & 3 == 2 { 1. } else { 13. };
            let speed = match look & 3 {
                0 => 2.3 * self.unit().sqrt(),
                1 => if k & 1 == 0 { 2.2 } else { 1.1 },
                2 => 1.2 + 1.2 * (turn * 2.5).cos().abs(),
                _ => 1.9 + 0.3 * self.unit(),
            };
            let life = 45 + (self.rand() >> 8) as u8 % 30;
            let spark = Cell { dye: if k & 1 == 0 { a } else { b }, life, ..self.fresh(FIRE, 300.) };
            self.throw(at, spark, turn.cos() * speed, turn.sin() * speed);
        }
        self.sounds[BOOM] += 9.;
        self.find(F_FIREWORK);
    }

    // ---------------------------------------------------------------- flight

    pub(crate) fn fly(&mut self) {
        if self.flying.is_empty() { return; }
        let pull = match self.gravity { 1 => (-0.085, 0.), 2 => (0., -0.085), 3 => (0.085, 0.), 4 => (0., 0.), _ => (0., 0.085) };
        let mut list = std::mem::take(&mut self.flying);
        list.retain_mut(|f| {
            let spark = f.cell.mat == FIRE;
            let light = if spark { 0.4 } else { 1. };
            f.vx += pull.0 * light;
            f.vy += pull.1 * light;
            let drag = if spark { 0.955 } else { 0.993 };
            f.vx = (f.vx * drag).clamp(-7., 7.);
            f.vy = (f.vy * drag).clamp(-7., 7.);
            if spark {
                f.cell.life = f.cell.life.saturating_sub(1);
                if f.cell.life == 0 { return false; }
            } else { f.cell.t += (self.ambient - f.cell.t) * 0.002; }
            let steps = f.vx.abs().max(f.vy.abs()).ceil().max(1.) as usize;
            let mut here = f.y as usize * self.w + f.x as usize;
            self.wake(here);
            for _ in 0..steps {
                let (x, y) = (f.x + f.vx / steps as f32, f.y + f.vy / steps as f32);
                if x < 1. || y < 1. || x >= self.w as f32 - 1. || y >= self.h as f32 - 1. {
                    if self.open_edges { return false; }
                    if spark { return false; }
                    // Bounce off the edge of the world, but settle on its floor.
                    if x < 1. || x >= self.w as f32 - 1. { f.vx *= -0.4; } else { f.vy *= -0.4; }
                    if f.vx.abs() + f.vy.abs() < 0.6 || self.gravity != 4 && f.vx * pull.0 + f.vy * pull.1 < 0. { return !self.touch_down(here, f.cell); }
                    break;
                }
                let next = y as usize * self.w + x as usize;
                if next != here && !airy(&self.cells[next]) {
                    if spark { return false; }
                    let b = self.cells[next];
                    // Leaves and blades of grass give way.
                    if matches!(b.mat, LEAF | FLOWER | GRASS) && self.unit() < 0.7 { f.vx *= 0.8; f.vy *= 0.8; (f.x, f.y, here) = (x, y, next); continue; }
                    let hard = m(b.mat).kind != Kind::Liquid;
                    if hard && f.vx.abs() + f.vy.abs() > 2.2 && self.unit() < 0.5 {
                        // Chips bounce.
                        let side = next % self.w != here % self.w;
                        if side { f.vx *= -0.35; } else { f.vy *= -0.35; f.vx *= 0.7; }
                        self.sounds[m(f.cell.mat).sound] += 0.3;
                        break;
                    }
                    return !self.touch_down(here, f.cell);
                }
                (f.x, f.y, here) = (x, y, next);
            }
            if spark && f.cell.dye != [0; 3] && f.cell.life & 1 == 0 && self.cells[here].mat == EMPTY {
                // Fireworks leave a short glowing trail.
                self.cells[here] = Cell { life: 1 + f.cell.life / 8, dye: f.cell.dye, flags: SHOW, ..self.fresh(FIRE, self.ambient.max(60.)) };
            }
            self.wake(here);
            true
        });
        // Anything thrown in the meantime.
        list.append(&mut self.flying);
        self.flying = list;
    }

    /// Back onto the grid. Returns false when there is no space at all.
    fn touch_down(&mut self, i: usize, c: Cell) -> bool {
        self.sounds[m(c.mat).sound] += 0.2;
        if m(self.cells[i].mat).kind == Kind::Gas && m(c.mat).kind != Kind::Gas {
            let gas = self.cells[i];
            self.cells[i] = AIR;
            self.let_out(i, c);
            self.let_out(i, gas);
            return true;
        }
        self.let_out(i, c)
    }

    // --------------------------------------------------------- falling pieces

    /// After a blast: find walls that no longer rest on anything and let each
    /// one fall in one piece.
    pub(crate) fn settle(&mut self) {
        // More than once, because rubble may prop a piece up for a moment.
        let since = self.tick.wrapping_sub(self.shaken_at);
        if matches!(since, 3 | 25 | 70 | 160) {
            if let Some(b) = self.shaken { self.look_for_loose(b, false); }
            if since == 160 { self.shaken = None; }
        }
        if self.tick & 31 == 0 { if let Some(b) = self.burnt.take() { self.look_for_loose(b, true); } }
        let mut pieces = std::mem::take(&mut self.pieces);
        pieces.retain_mut(|p| self.drop_piece(p));
        self.pieces = pieces;
    }

    fn look_for_loose(&mut self, b: [usize; 4], fire: bool) {
        let mut seen = vec![0u8; self.cells.len()];
        for y in b[1]..=b[3] { for x in b[0]..=b[2] {
            let i = y * self.w + x;
            if seen[i] != 0 || !building(&self.cells[i]) || self.cells[i].flags & FALLING != 0 { continue; }
            if let Some(piece) = self.cut_off(i, &mut seen) {
                // A beam that is all flames is left to burn up where it is.
                if fire && piece.iter().filter(|&&j| self.cells[j].flags & BURNING != 0).count() * 5 > piece.len() { continue; }
                self.let_go(piece.into_iter().map(|j| j as u32).collect(), 0.);
            }
        }}
    }

    /// Part of a building has burned away, so what it held up may come down.
    pub(crate) fn burned_through(&mut self, i: usize) {
        let (x, y) = (i % self.w, i / self.w);
        let b = [x.saturating_sub(2).max(1), y.saturating_sub(2).max(1), (x + 2).min(self.w - 2), (y + 2).min(self.h - 2)];
        self.burnt = Some(self.burnt.map_or(b, |a| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]));
    }

    /// The whole piece this cell belongs to, or None if it is held up.
    fn cut_off(&self, i: usize, seen: &mut [u8]) -> Option<Vec<usize>> {
        let w = self.w as isize;
        let down = self.drop_step();
        if down == 0 { return None; }
        let mut todo = vec![i];
        let mut piece = vec![];
        seen[i] = 1;
        while let Some(i) = todo.pop() {
            piece.push(i);
            let under = (i as isize + down) as usize;
            let b = &self.cells[under];
            let mut held = self.is_border(under) && !self.open_edges || b.mat == WALL && !self.is_border(under)
                || m(b.mat).kind == Kind::Powder && !airy(&self.cells[(under as isize + down) as usize]);
            // Downward last, so it is looked at first and finds the floor soon.
            for d in [-down, 1 - w, -1 - w, w + 1, w - 1, -1, 1, -w, w, down] {
                let j = (i as isize + d) as usize;
                // 2 marks what is known to stand.
                held |= self.cells[j].mat == WALL && !self.is_border(j) || seen[j] == 2;
                if seen[j] == 0 && building(&self.cells[j]) { seen[j] = 1; todo.push(j); }
            }
            if held {
                for j in piece.into_iter().chain(todo) { seen[j] = 2; }
                return None;
            }
        }
        Some(piece)
    }

    pub(crate) fn drop_step(&self) -> isize { match self.gravity { 1 => -1, 2 => -(self.w as isize), 3 => 1, 4 => 0, _ => self.w as isize } }

    fn let_go(&mut self, cells: Vec<u32>, vel: f32) {
        let tag = self.pieces.last().map_or(1, |p| p.tag % 250 + 1);
        for &i in &cells { let c = &mut self.cells[i as usize]; c.flags |= FALLING; c.vel = tag; }
        self.pieces.push(Piece { cells, vel, tag, moved: false });
    }

    fn drop_piece(&mut self, p: &mut Piece) -> bool {
        // Some of it may have burned, melted or been painted over on the way.
        p.cells.retain(|&i| { let c = &self.cells[i as usize]; c.flags & FALLING != 0 && c.vel == p.tag && m(c.mat).kind == Kind::Solid });
        if p.cells.is_empty() { return false; }
        let down = self.drop_step();
        p.vel = (p.vel + 0.09).min(4.);
        let steps = (p.vel + self.unit()) as usize;
        for _ in 0..steps {
            if down == 0 { return true; }
            let falling = |b: &Cell| b.flags & FALLING != 0 && m(b.mat).kind == Kind::Solid;
            let tag = p.tag;
            let of_piece = |b: &Cell| falling(b) && b.vel == tag;
            let gives_way = |b: &Cell| airy(b) || m(b.mat).kind == Kind::Liquid || matches!(b.mat, LEAF | FLOWER | GRASS | BODY | FRUIT | STEM | VINE | MUSHROOM);
            let crumb = |b: &Cell| m(b.mat).kind == Kind::Powder || b.flags & LOOSE != 0 && m(b.mat).kind == Kind::Solid;
            let (mut firm, mut wait) = (false, false);
            // Crumbs lying on a ledge of the piece itself ride along with it.
            let mut riders: Vec<u32> = vec![];
            for &i in &p.cells {
                let mut j = (i as isize + down) as usize;
                let from = riders.len();
                while !of_piece(&self.cells[j]) && !gives_way(&self.cells[j]) && crumb(&self.cells[j]) { riders.push(j as u32); j = (j as isize + down) as usize; }
                let b = &self.cells[j];
                if of_piece(b) { continue; }
                if falling(b) { wait = true; continue; }
                if !gives_way(b) { firm = true; break; }
                // Rubble on its way down only slows it.
                wait |= riders.len() > from;
            }
            if firm {
                for &i in &p.cells { self.cells[i as usize].flags &= !FALLING; self.cells[i as usize].vel = 0; self.wake(i as usize); }
                let sound = m(self.cells[p.cells[0] as usize].mat).sound;
                self.sounds[sound] += (p.cells.len() as f32).sqrt() * p.vel;
                // The rubble it came down on may still slide away.
                if p.moved {
                    let (xs, ys) = (p.cells.iter().map(|i| *i as usize % self.w), p.cells.iter().map(|i| *i as usize / self.w));
                    self.shake([xs.clone().min().unwrap(), ys.clone().min().unwrap(), xs.max().unwrap(), ys.max().unwrap()]);
                }
                if p.vel > 1.5 { self.sounds[BOOM] += (p.cells.len() as f32).sqrt() * 0.25; }
                return false;
            }
            if wait { p.vel *= 0.5; return true; }
            // Move the lowest cells first, so each one swaps with what is under it.
            let (w, g) = (self.w as u32, self.gravity);
            let own = p.cells.len();
            p.cells.append(&mut riders);
            p.cells.sort_unstable_by_key(|&i| match g { 1 => i % w, 2 => i, 3 => u32::MAX - i % w, _ => u32::MAX - i });
            let riding = p.cells.len() > own;
            p.moved = true;
            for i in &mut p.cells {
                let j = (*i as isize + down) as usize;
                let crushed = self.cells[j];
                if crushed.mat == BODY && crushed.flags & LOOSE == 0 {
                    let id = owner(&crushed);
                    if id < self.creatures.len() { self.creatures[id].hp -= 4.; }
                    self.cells[j] = AIR;
                }
                self.cells.swap(*i as usize, j);
                self.wake(*i as usize);
                self.wake(j);
                *i = j as u32;
            }
            if riding { p.cells.retain(|&i| self.cells[i as usize].flags & FALLING != 0); }
        }
        true
    }

    /// Pieces that were falling when a scene was saved.
    pub(crate) fn regroup(&mut self) {
        self.pieces.clear();
        let mut seen = vec![false; self.cells.len()];
        for i in 0..self.cells.len() {
            if seen[i] || !self.falls(i) { continue; }
            seen[i] = true;
            let (mut list, mut k) = (vec![i as u32], 0);
            let w = self.w as isize;
            while k < list.len() {
                for d in [1, w, -1, -w, w + 1, w - 1, 1 - w, -1 - w] {
                    let j = (list[k] as isize + d) as usize;
                    if self.falls(j) && !seen[j] { seen[j] = true; list.push(j as u32); }
                }
                k += 1;
            }
            self.let_go(list, 0.5);
        }
    }
    fn falls(&self, i: usize) -> bool { building(&self.cells[i]) && self.cells[i].flags & FALLING != 0 }

    // ----------------------------------------------- what isn't on the grid

    /// Creatures and debris as bytes, to go with a copy of the cells: a count
    /// and the debris, then a count, the size of one creature, and for each
    /// its number and itself.
    pub fn pack_extras(&mut self) {
        fn raw<T: Copy>(v: &T) -> &[u8] { unsafe { std::slice::from_raw_parts(v as *const T as *const u8, size_of::<T>()) } }
        let o = &mut self.extras;
        o.clear();
        o.extend((self.flying.len() as u32).to_le_bytes());
        for f in &self.flying { o.extend(raw(f)); }
        o.extend((self.creatures.iter().filter(|c| c.kind != 0).count() as u32).to_le_bytes());
        o.extend((size_of::<Creature>() as u32).to_le_bytes());
        for (id, c) in self.creatures.iter().enumerate().filter(|(_, c)| c.kind != 0) {
            o.extend((id as u32).to_le_bytes());
            o.extend(raw(c));
        }
    }

    /// The other way round, from `extras`. Skips anything that makes no sense.
    pub fn unpack_extras(&mut self) {
        self.flying.clear();
        self.pending.clear();
        self.shaken = None;
        for c in &mut self.creatures { c.kind = 0; }
        let data = std::mem::take(&mut self.extras);
        let names = std::mem::replace(&mut self.renamed, std::array::from_fn(|k| k as u8));
        let (w, h) = (self.w, self.h);
        let mut at = 0;
        let mut take = |n: usize| { let r = data.get(at..at + n); at += n; r };
        let int = |b: Option<&[u8]>| b.map_or(0, |b| u32::from_le_bytes(b.try_into().unwrap()) as usize);
        let n = int(take(4));
        for _ in 0..n.min(MAX_FLYING) {
            let Some(b) = take(size_of::<Flying>()) else { break };
            let mut f = unsafe { std::ptr::read_unaligned(b.as_ptr() as *const Flying) };
            f.cell.mat = names[f.cell.mat as usize];
            let inside = f.x >= 1. && f.y >= 1. && f.x < w as f32 - 1. && f.y < h as f32 - 1.;
            if inside && f.vx.is_finite() && f.vy.is_finite() && f.cell.t.is_finite() && (f.cell.mat as usize) < NMAT { self.flying.push(f); }
        }
        let n = int(take(4));
        let size = int(take(4));
        if size == size_of::<Creature>() {
            for _ in 0..n.min(MAX_CREATURES) {
                let id = int(take(4));
                let Some(b) = take(size) else { break };
                let mut c = unsafe { std::ptr::read_unaligned(b.as_ptr() as *const Creature) };
                c.carry.mat = names[c.carry.mat as usize];
                if id < MAX_CREATURES && c.sane(w, h) { self.creatures[id] = c; }
            }
        }
        self.extras = data;
        self.regroup();
    }
}

/// `tag` is also in the `vel` of its cells, to tell pieces apart as they fall.
pub struct Piece { pub cells: Vec<u32>, pub vel: f32, tag: u8, moved: bool }
