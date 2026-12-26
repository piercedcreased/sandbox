//! The functions JavaScript calls. One world at a time.
use crate::*;

static mut WORLD: Option<World> = None;

#[allow(static_mut_refs)]
fn world() -> &'static mut World { unsafe { WORLD.get_or_insert_with(|| World::new(640, 360, false)) } }

macro_rules! export { ($($(#[$a:meta])* fn $n:ident($($p:ident: $t:ty),*) $(-> $r:ty)? $b:block)*) => { $( #[no_mangle] #[allow(clippy::too_many_arguments)] $(#[$a])* pub extern "C" fn $n($($p: $t),*) $(-> $r)? $b )* } }

export! {
    fn create(w: u32, h: u32, open: u32) { unsafe { WORLD = Some(World::new(w as usize, h as usize, open != 0)) } }
    fn resize(w: u32, h: u32) { let n = world().resized(w as usize, h as usize); unsafe { WORLD = Some(n) } }
    fn step() { world().step() }
    fn width() -> u32 { world().w as u32 - 2 }
    fn height() -> u32 { world().h as u32 - 2 }
    /// Changed rows packed as top << 16 | bottom, or 0xFFFFFFFF for none.
    fn draw(all: u32) -> u32 { world().draw(all != 0).map_or(u32::MAX, |(a, b)| (a as u32) << 16 | b as u32) }
    fn color_ptr() -> *const u8 { world().color.as_ptr() }
    fn data_ptr() -> *const u8 { world().data.as_ptr() }
    fn cells_ptr() -> *const u8 { world().cells.as_ptr() as *const u8 }
    fn cells_len() -> u32 { (world().cells.len() * size_of::<Cell>()) as u32 }
    fn air_ptr() -> *const f32 { world().air.as_ptr() }
    fn air_width() -> u32 { world().aw as u32 }
    fn air_height() -> u32 { world().ah as u32 }
    fn wake_all() { world().wake_all() }
    /// After cells were overwritten from outside: repair edges and air.
    fn restored() { let w = world(); let o = w.open_edges; w.set_edges(o); w.air.fill(1.); }
    fn set_gravity(g: u32) { let w = world(); w.gravity = g as u8; w.wake_all() }
    fn set_ambient(t: f32) { let w = world(); w.ambient = t; w.wake_all() }
    fn set_edges(open: u32) { world().set_edges(open != 0) }
    fn found_low() -> u32 { world().found as u32 }
    fn found_high() -> u32 { (world().found >> 32) as u32 }
    fn paint(x0: f32, y0: f32, x1: f32, y1: f32, r: f32, square: u32, over: u32, density: f32, mat: u32, t: f32, ph: i32, dye: u32, flags: u32, life: u32) {
        let brush = Cell { mat: mat as u8, t, ph: ph as i8, dye: [(dye >> 16) as u8, (dye >> 8) as u8, dye as u8], flags: flags as u8, life: life as u8, ..AIR };
        world().paint(x0, y0, x1, y1, r, square != 0, over != 0, density, brush)
    }
    fn tool(id: u32, x0: f32, y0: f32, x1: f32, y1: f32, r: f32, square: u32, power: f32) {
        world().tool(id as u8, x0, y0, x1, y1, r, square != 0, power)
    }
    /// Loudness totals, by kind of sound, since the last call to `quiet`.
    fn sounds_len() -> u32 { SOUNDS as u32 }
    fn sounds_ptr() -> *const f32 { world().sounds.as_ptr() }
    fn quiet() { world().sounds = [0.; SOUNDS] }
    /// Put a creature here. Returns 0 when there is no room.
    fn spawn(kind: u32, x: f32, y: f32) -> u32 { world().spawn(kind as u8, x, y) as u32 }
    fn population() -> u32 { world().population() as u32 }
    /// Recent blasts as x, y and size. `calm` clears the list.
    fn booms_ptr() -> *const f32 { world().booms.as_ptr() as *const f32 }
    fn booms_len() -> u32 { world().booms.len() as u32 }
    fn calm() { world().booms.clear() }
    /// Creatures and debris: pack them, then read `extras_len` bytes.
    fn pack_extras() -> *const u8 { let w = world(); w.pack_extras(); w.extras.as_ptr() }
    fn extras_len() -> u32 { world().extras.len() as u32 }
    /// Make room for `n` bytes, to be filled before `unpack_extras`.
    fn extras_room(n: u32) -> *mut u8 { let w = world(); w.extras = vec![0; n as usize]; w.extras.as_mut_ptr() }
    fn renamed_ptr() -> *mut u8 { world().renamed.as_mut_ptr() }
    fn unpack_extras() { world().unpack_extras() }
    fn awake_chunks() -> u32 { world().awake.iter().filter(|a| **a > 0).count() as u32 }
}
