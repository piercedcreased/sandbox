//! Falling-sand engine. A flat grid of 16-byte cells, updated in place.
//!
//! Movement is written against a "down" and a "side" step instead of x and y,
//! so gravity can point anywhere and a 3D grid can reuse the same rules.
mod api;
mod blast;
mod creatures;
mod plants;
mod render;
#[cfg(test)]
mod tests;
mod world;

pub use blast::*;
pub use creatures::{Creature, MAX_CREATURES};
pub use world::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind { Empty, Wall, Solid, Powder, Liquid, Gas, Fire }

pub struct Phase { pub t: f32, pub to: u8, pub latent: f32 }

pub struct Mat {
    pub id: &'static str,
    pub kind: Kind, pub density: f32, pub cond: f32, pub cap: f32, pub slide: f32,
    pub flow: i32, pub visc: f32, pub temp: f32, pub color: [u8; 3], pub vary: i32,
    pub clear: bool, pub absorb: bool, pub hot: Option<Phase>, pub cold: Option<Phase>,
    pub ignite: f32, pub burn_temp: f32, pub burn_rate: f32, pub flame: f32, pub smoky: f32,
    pub ash: u8, pub charred: u8, pub corrode: f32, pub corrode_to: u8,
    /// How wet it must be to stick together. 0 never sticks.
    pub sticky: u8,
    /// Which sound it makes when it lands.
    pub sound: usize,
    /// How much of a blast it takes to break it.
    pub tough: f32,
}

pub struct Reaction {
    pub a: u8, pub b: u8, pub to_a: u8, pub to_b: u8, pub chance: f32, pub min: f32,
    pub max: f32, pub heat_a: f32, pub heat_b: f32, pub set_b: f32, pub salt_boost: f32,
    pub find: u8,
}

include!(concat!(env!("OUT_DIR"), "/tables.rs"));
