use crate::*;

fn fill(w: &mut World, x0: usize, y0: usize, x1: usize, y1: usize, mat: u8) {
    for y in y0..y1 { for x in x0..x1 {
        let c = w.fresh(mat, MATS[mat as usize].temp);
        let i = (y + 1) * w.w + x + 1;
        w.cells[i] = c;
    }}
    w.wake_all();
}
fn count(w: &World, mat: u8) -> usize { w.cells.iter().filter(|c| c.mat == mat).count() }
fn run(w: &mut World, n: usize) { for _ in 0..n { w.step(); } }
fn found(w: &World, f: u8) -> bool { w.found >> f & 1 == 1 }
fn at(w: &World, x: usize, y: usize) -> Cell { w.cells[(y + 1) * w.w + x + 1] }

#[test]
fn cell_is_16_bytes() { assert_eq!(size_of::<Cell>(), 16); }

#[test]
fn sand_piles_and_nothing_is_lost() {
    let mut w = World::new(100, 80, false);
    fill(&mut w, 45, 5, 55, 45, SAND);
    run(&mut w, 400);
    assert_eq!(count(&w, SAND), 400);
    assert_eq!(at(&w, 50, 79).mat, SAND);
    assert_eq!(at(&w, 50, 20).mat, EMPTY);
    assert_eq!(w.awake.iter().filter(|a| **a > 0).count(), 0, "a settled pile should sleep");
}

#[test]
fn water_levels_and_sleeps() {
    let mut w = World::new(100, 60, false);
    fill(&mut w, 0, 20, 20, 60, WATER);
    run(&mut w, 1500);
    assert_eq!(count(&w, WATER), 800);
    let height = |x: usize| (0..60).filter(|&y| at(&w, x, y).mat == WATER).count();
    for x in 0..100 { assert!((7..=9).contains(&height(x)), "column {x} is {}", height(x)); }
    assert_eq!(w.awake.iter().filter(|a| **a > 0).count(), 0, "still water should sleep");
}

#[test]
fn gravity_works_every_way() {
    for (g, x, y) in [(0, 20, 39), (1, 0, 20), (2, 20, 0), (3, 39, 20)] {
        let mut w = World::new(40, 40, false);
        w.gravity = g;
        fill(&mut w, 18, 18, 23, 23, SAND);
        run(&mut w, 200);
        assert_eq!(count(&w, SAND), 25);
        assert_eq!(at(&w, x, y).mat, SAND, "gravity {g}");
    }
}

#[test]
fn open_edges_let_things_out() {
    let mut w = World::new(40, 40, true);
    fill(&mut w, 10, 10, 30, 30, SAND);
    run(&mut w, 300);
    assert_eq!(count(&w, SAND), 0);
}

#[test]
fn oil_floats_on_water() {
    let mut w = World::new(20, 60, false);
    fill(&mut w, 0, 20, 20, 40, OIL);
    fill(&mut w, 0, 0, 20, 20, WATER);
    run(&mut w, 2500);
    let mean = |m: u8| { let v: Vec<_> = (0..1200).filter(|i| at(&w, i % 20, i / 20).mat == m).map(|i| i / 20).collect(); v.iter().sum::<usize>() as f32 / v.len() as f32 };
    assert!(mean(OIL) + 12. < mean(WATER), "{} {}", mean(OIL), mean(WATER));
}

#[test]
fn salt_dissolves_and_boils_back() {
    let mut w = World::new(40, 40, false);
    fill(&mut w, 0, 20, 40, 40, WATER);
    fill(&mut w, 0, 14, 40, 20, SALT);
    run(&mut w, 1500);
    let salt: u32 = w.cells.iter().map(|c| c.salt as u32).sum();
    assert_eq!(salt + 160 * count(&w, SALT) as u32, 240 * 160, "no salt is lost while dissolving");
    assert!(found(&w, F_BRINE));
    for _ in 0..3000 { w.tool(2, 20., 30., 20., 30., 40., true, 0.3); w.step(); }
    assert!(found(&w, F_CRYSTALS));
    assert!(count(&w, SALT) > 60, "{}", count(&w, SALT));
}

#[test]
fn acid_and_lye_cancel() {
    let mut w = World::new(30, 30, false);
    fill(&mut w, 0, 10, 30, 30, WATER);
    for c in &mut w.cells { if c.mat == WATER { c.ph = -60; } }
    fill(&mut w, 0, 0, 30, 10, LYE);
    run(&mut w, 2500);
    assert!(found(&w, F_NEUTRAL));
}

#[test]
fn acid_eats_limestone_then_runs_out() {
    let mut w = World::new(40, 40, false);
    fill(&mut w, 0, 20, 40, 40, LIMESTONE);
    fill(&mut w, 0, 15, 40, 20, WATER);
    for c in &mut w.cells { if c.mat == WATER { c.ph = -120; } }
    run(&mut w, 6000);
    let left = count(&w, LIMESTONE);
    assert!(found(&w, F_FIZZ));
    assert!(left > 0 && left < 800, "{left}");
    assert!(w.cells.iter().filter(|c| c.mat == WATER).all(|c| c.ph > -30));
}

#[test]
fn lime_loop_closes() {
    let mut w = World::new(40, 40, false);
    fill(&mut w, 0, 30, 40, 40, LIMESTONE);
    for _ in 0..300 { w.tool(2, 20., 35., 20., 35., 30., true, 1.); w.step(); }
    assert!(found(&w, F_QUICKLIME));
    let mut w = World::new(40, 40, false);
    fill(&mut w, 0, 30, 40, 40, QUICKLIME);
    fill(&mut w, 0, 26, 40, 30, WATER);
    run(&mut w, 600);
    assert!(found(&w, F_SLAKING) && count(&w, SLAKEDLIME) > 25, "{}", count(&w, SLAKEDLIME));
    let mut w = World::new(40, 40, false);
    fill(&mut w, 0, 30, 40, 40, SLAKEDLIME);
    fill(&mut w, 0, 10, 40, 20, CO2);
    run(&mut w, 2000);
    assert!(found(&w, F_LIMELOOP));
}

#[test]
fn lava_makes_stone_and_obsidian() {
    let mut w = World::new(60, 60, false);
    fill(&mut w, 0, 50, 60, 60, SAND);
    fill(&mut w, 10, 30, 50, 45, LAVA);
    run(&mut w, 1500);
    run(&mut w, 8000);
    assert!(found(&w, F_ROCK));
    let mut w = World::new(60, 60, false);
    fill(&mut w, 0, 40, 60, 60, WATER);
    fill(&mut w, 20, 10, 40, 20, LAVA);
    run(&mut w, 1000);
    assert!(found(&w, F_OBSIDIAN) && count(&w, OBSIDIAN) > 10, "{} obsidian, {} stone, {} gravel, {} lava", count(&w, OBSIDIAN), count(&w, STONE), count(&w, GRAVEL), count(&w, LAVA));
}

#[test]
fn wood_burns_in_the_open_and_chars_when_sealed() {
    let burn = |sealed: bool| {
        let mut w = World::new(80, 60, false);
        if sealed { fill(&mut w, 20, 25, 60, 60, WALL); fill(&mut w, 22, 27, 58, 58, EMPTY); }
        fill(&mut w, 30, 48, 50, 58, WOOD);
        for _ in 0..60 { w.paint(40., 45., 40., 45., 4., false, false, 0.5, Cell { mat: FIRE, t: 950., ..AIR }); w.step(); }
        run(&mut w, 4000);
        (count(&w, WOOD), count(&w, CHARCOAL), found(&w, F_STARVE))
    };
    let (wood, charcoal, starved) = burn(false);
    assert!(wood < 20 && charcoal < 20 && !starved, "open fire should leave only ash: {wood} wood {charcoal} charcoal");
    let (wood, charcoal, starved) = burn(true);
    assert!(starved && wood + charcoal > 60, "sealed fire should go out: {wood} wood {charcoal} charcoal");
}

#[test]
fn iron_rusts_and_smelts_back() {
    let rust = |salt: u8| {
        let mut w = World::new(40, 40, false);
        fill(&mut w, 0, 10, 40, 40, WATER);
        for c in &mut w.cells { if c.mat == WATER { c.salt = salt; } }
        fill(&mut w, 10, 20, 30, 30, IRON);
        run(&mut w, 1500);
        count(&w, RUST)
    };
    let (fresh, brine) = (rust(0), rust(200));
    assert!(fresh > 0 && brine > fresh * 3, "{fresh} vs {brine}");
    let mut w = World::new(40, 40, false);
    for y in 30..40 { fill(&mut w, 0, y, 40, y + 1, if y % 2 == 0 { RUST } else { CHARCOAL }); }
    for _ in 0..500 { w.tool(2, 20., 35., 20., 35., 30., true, 0.4); w.step(); }
    assert!(found(&w, F_SMELTING));
}

#[test]
fn hydrogen_pops() {
    let mut w = World::new(60, 60, false);
    fill(&mut w, 0, 0, 60, 20, HYDROGEN);
    fill(&mut w, 28, 10, 32, 14, FIRE);
    run(&mut w, 200);
    assert!(found(&w, F_POP));
    assert!(count(&w, HYDROGEN) < 100, "{}", count(&w, HYDROGEN));
}

#[test]
fn salt_melts_ice_below_zero_and_steam_rains() {
    let mut w = World::new(40, 40, false);
    w.ambient = -8.;
    fill(&mut w, 0, 30, 40, 40, ICE);
    fill(&mut w, 0, 28, 40, 30, SALT);
    for c in &mut w.cells { c.t = -8.; }
    run(&mut w, 1500);
    assert!(found(&w, F_THAW) && count(&w, WATER) > 10);
    let mut w = World::new(40, 40, false);
    fill(&mut w, 0, 30, 40, 40, STEAM);
    run(&mut w, 9000);
    assert!(found(&w, F_RAIN) && count(&w, WATER) > 300, "{}", count(&w, WATER));
}

#[test]
fn heat_is_conserved_between_solids() {
    let mut w = World::new(30, 30, false);
    fill(&mut w, 0, 0, 30, 30, IRON);
    for x in 0..15 { for y in 0..30 { let i = (y + 1) * w.w + x + 1; w.cells[i].t = 1000.; } }
    let sum = |w: &World| w.cells.iter().filter(|c| c.mat == IRON).map(|c| c.t as f64).sum::<f64>();
    let before = sum(&w);
    run(&mut w, 2000);
    assert!((sum(&w) / before - 1.).abs() < 0.001);
    assert!((at(&w, 0, 0).t - at(&w, 29, 0).t).abs() < 25.);
}

#[test]
fn resize_keeps_the_scene_on_the_floor() {
    let mut w = World::new(40, 40, false);
    fill(&mut w, 18, 38, 22, 40, STONE);
    let n = w.resized(80, 60);
    assert_eq!(count(&n, STONE), 8);
    assert_eq!(at(&n, 40, 59).mat, STONE);
}

#[test]
#[ignore = "timing, run with --release -- --ignored --nocapture"]
fn speed() {
    for (iw, ih) in [(640, 360), (960, 540), (1920, 1080)] {
        let mut w = World::new(iw, ih, false);
        for k in 0..8 { fill(&mut w, k * iw / 8, ih / 4, (k * iw / 8) + iw / 10, ih * 3 / 4, [SAND, WATER, OIL, SALT, LAVA, WOOD, WATER, STEAM][k]); }
        let t = std::time::Instant::now();
        run(&mut w, 200);
        let a = t.elapsed().as_secs_f64() * 5.;
        let t = std::time::Instant::now();
        for _ in 0..50 { w.draw(true); }
        println!("{iw}x{ih}: {a:.2} ms per tick, {:.2} ms to colour", t.elapsed().as_secs_f64() * 20.);
    }
}

#[test]
fn nothing_gets_colder_than_its_surroundings_by_itself() {
    let mut w = World::new(60, 60, false);
    fill(&mut w, 0, 40, 60, 60, WATER);
    fill(&mut w, 20, 30, 40, 40, WOOD);
    for _ in 0..300 { w.paint(30., 25., 30., 25., 8., false, false, 0.3, Cell { mat: FIRE, t: 300., ..AIR }); w.step(); }
    fill(&mut w, 20, 10, 40, 20, LAVA);
    run(&mut w, 1000);
    assert!(w.cells.iter().all(|c| c.t > 0.), "{:?}", w.cells.iter().map(|c| c.t).fold(99., f32::min));
}

#[test]
fn loose_stone_falls_and_fixed_stone_stays() {
    let mut w = World::new(60, 60, false);
    let stone = |flags| Cell { mat: STONE, t: 20., flags, ..AIR };
    w.paint(15., 10., 15., 10., 4., true, false, 1., stone(0));
    w.paint(45., 10., 45., 10., 4., true, false, 1., stone(LOOSE));
    let n = count(&w, STONE);
    run(&mut w, 200);
    assert_eq!(count(&w, STONE), n);
    assert_eq!(at(&w, 15, 10).mat, STONE);
    assert_eq!(at(&w, 45, 10).mat, EMPTY);
    assert_eq!(at(&w, 45, 59).mat, STONE);
    assert!(w.sounds[MATS[STONE as usize].sound] > 0., "landing stone should make a sound");
    // Painting loose stone over the fixed block sets it free.
    w.paint(15., 10., 15., 10., 4., true, false, 1., stone(LOOSE));
    run(&mut w, 200);
    assert_eq!((at(&w, 15, 10).mat, count(&w, STONE)), (EMPTY, n));
}

/// Damp ground with a row of seeds on it, left to grow.
fn garden(ground: u8, wet: u8, dye: [u8; 3], seed: u8, gap: usize, ticks: usize) -> World {
    let mut w = World::new(160, 110, false);
    fill(&mut w, 0, 90, 160, 110, ground);
    for c in &mut w.cells { if c.mat == ground { c.wet = wet; c.dye = dye; } }
    for x in (gap / 2..160).step_by(gap) { fill(&mut w, x, 80, x + 1, 81, seed); }
    run(&mut w, ticks);
    w
}

#[test]
fn flower_seeds_need_damp_dirt_and_take_dye() {
    let w = garden(DIRT, 60, [0; 3], SEED, 10, 6000);
    assert!(count(&w, STEM) > 80 && count(&w, FLOWER) > 60 && count(&w, LEAF) > 20, "{} {} {}", count(&w, STEM), count(&w, FLOWER), count(&w, LEAF));
    assert_eq!((count(&w, GRASS), count(&w, BUD)), (0, 0), "flower seeds make flowers, not grass");
    assert!(found(&w, F_FLOWERS) && !found(&w, F_BOUQUET));
    assert_eq!(count(&garden(DIRT, 0, [0; 3], SEED, 10, 3000), STEM), 0);
    assert_eq!(count(&garden(STONE, 0, [0; 3], SEED, 10, 3000), STEM), 0);
    assert!(found(&garden(DIRT, 60, [0, 90, 0], SEED, 10, 6000), F_BOUQUET));
}

#[test]
fn a_heap_of_seeds_makes_a_few_good_plants() {
    let mut w = garden(DIRT, 90, [0; 3], EMPTY, 10, 1);
    fill(&mut w, 74, 82, 86, 90, SEED);
    run(&mut w, 20000);
    assert!(count(&w, SEED) < 5, "{} seeds left over", count(&w, SEED));
    let stems = (0..160).filter(|&x| at(&w, x, 88).mat == STEM).count();
    assert!((1..=6).contains(&stems), "{stems} stems");
}

#[test]
fn trees_drink_stop_when_dry_and_drop_what_is_cut() {
    let dry = garden(DIRT, 20, [0; 3], ACORN, 160, 9000);
    let mut w = garden(DIRT, 200, [0; 3], ACORN, 160, 9000);
    assert!(found(&w, F_TREE) && count(&w, WOOD) > 60 && count(&w, LEAF) > 120, "{} wood {} leaves", count(&w, WOOD), count(&w, LEAF));
    assert!(count(&dry, WOOD) < count(&w, WOOD), "{} wood on dry soil", count(&dry, WOOD));
    let water = |w: &World| w.cells.iter().filter(|c| c.mat == DIRT).map(|c| c.wet as u32).sum::<u32>();
    assert!(water(&w) + 400 < 200 * 160 * 20, "a tree uses up water");
    // Cut it down: every leaf comes off and lies on the ground.
    for c in &mut w.cells { if c.mat == WOOD || c.mat == BUD { *c = AIR; } }
    w.wake_all();
    run(&mut w, 1500);
    assert!(w.cells.iter().all(|c| c.mat != LEAF || c.flags & LOOSE != 0), "leaves can't hang in the air");
    assert!((0..60).all(|y| (0..160).all(|x| at(&w, x, y).mat != LEAF)));
}

#[test]
fn leaves_turn_in_the_cold_and_come_back() {
    let mut w = garden(DIRT, 200, [0; 3], ACORN, 160, 9000);
    let hanging = |w: &World| w.cells.iter().filter(|c| c.mat == LEAF && c.flags & LOOSE == 0).count();
    let before = hanging(&w);
    w.ambient = 0.;
    for c in &mut w.cells { c.t = 0.; }
    w.wake_all();
    run(&mut w, 9000);
    assert!(found(&w, F_AUTUMN) && hanging(&w) * 4 < before, "{} of {before} leaves still up", hanging(&w));
    w.ambient = 20.;
    for c in &mut w.cells { c.t = 20.; }
    w.wake_all();
    run(&mut w, 6000);
    assert!(hanging(&w) * 2 > before, "{} of {before} leaves came back", hanging(&w));
}

#[test]
fn apples_ripen_and_leaves_rot() {
    let w = garden(DIRT, 200, [0; 3], ACORN, 40, 30000);
    assert!(found(&w, F_APPLE));
    let mut w = garden(DIRT, 100, [0; 3], LEAF, 3, 12000);
    assert!(found(&w, F_COMPOST) && count(&w, LEAF) < 10, "{}", count(&w, LEAF));
    // On stone they just lie there.
    w = garden(STONE, 0, [0; 3], LEAF, 3, 3000);
    assert_eq!(count(&w, LEAF), 53);
}

#[test]
fn vines_climb_cacti_like_sand_mushrooms_like_shade() {
    let mut w = garden(DIRT, 200, [0; 3], EMPTY, 10, 1);
    fill(&mut w, 60, 20, 66, 90, STONE);
    fill(&mut w, 50, 89, 51, 90, VINESEED);
    run(&mut w, 12000);
    assert!(found(&w, F_VINES), "{} vine", count(&w, VINE));
    let top = (0..110).find(|&y| (0..160).any(|x| at(&w, x, y).mat == VINE)).unwrap();
    assert!(top < 70, "vine reached row {top}");
    let w = garden(SAND, 12, [0; 3], CACTUSSEED, 40, 9000);
    assert!(found(&w, F_CACTUS) && count(&w, CACTUS) > 60, "{}", count(&w, CACTUS));
    assert_eq!(count(&garden(DIRT, 60, [0; 3], CACTUSSEED, 40, 3000), CACTUS), 0);
    assert_eq!(count(&garden(DIRT, 60, [0; 3], SPORE, 20, 3000), MUSHROOM), 0, "too bright");
    let mut w = garden(DIRT, 60, [0; 3], SPORE, 20, 1);
    fill(&mut w, 0, 40, 160, 42, WOOD);
    run(&mut w, 6000);
    assert!(found(&w, F_MUSHROOM) && count(&w, MUSHROOM) > 40, "{}", count(&w, MUSHROOM));
}

#[test]
fn grass_spreads_trims_itself_and_drinks_rain() {
    let mut w = World::new(80, 40, false);
    fill(&mut w, 0, 30, 80, 40, DIRT);
    for c in &mut w.cells { if c.mat == DIRT { c.wet = 100; } }
    fill(&mut w, 38, 5, 42, 15, GRASS);
    run(&mut w, 200);
    assert!((38..42).all(|x| at(&w, x, 29).mat == GRASS), "grass dropped from above should land");
    run(&mut w, 15000);
    let tall = |w: &World, x: usize| (0..30).filter(|&y| at(w, x, y).mat == GRASS).count();
    assert!((0..80).filter(|&x| tall(&w, x) > 0).count() > 60 && found(&w, F_GRASS));
    assert!((0..80).all(|x| tall(&w, x) <= 6), "a lawn, not a hedge");
    assert_eq!(count(&w, FLOWER), 0);
    let mut w = World::new(40, 40, false);
    fill(&mut w, 0, 30, 40, 40, DIRT);
    fill(&mut w, 0, 28, 40, 30, GRASS);
    fill(&mut w, 0, 20, 40, 22, WATER);
    run(&mut w, 1500);
    assert!(count(&w, WATER) < 10, "{} water left on the lawn", count(&w, WATER));
    for c in &mut w.cells { if c.mat == DIRT { *c = AIR; } }
    w.wake_all();
    run(&mut w, 600);
    assert!((0..39).all(|y| (0..40).all(|x| at(&w, x, y).mat != GRASS || at(&w, x, y + 1).mat != EMPTY)), "no floating grass");
}

/// Writes a picture of every kind of plant for a person to look at.
#[test]
#[ignore = "makes a picture: cargo test --release -- --ignored plant_picture"]
fn plant_picture() {
    let (iw, ih) = (640, 240);
    let mut w = World::new(iw, ih, false);
    w.rng = std::env::var("SEED").ok().and_then(|s| s.parse().ok()).unwrap_or(77);
    fill(&mut w, 0, 205, 520, 240, DIRT);
    fill(&mut w, 520, 205, 640, 240, SAND);
    for c in &mut w.cells { if c.mat == DIRT { c.wet = 200; } if c.mat == SAND { c.wet = 20; } }
    for x in 0..40 { if x % 3 == 0 { fill(&mut w, x * 3, 203, x * 3 + 1, 205, SEED); } }
    fill(&mut w, 30, 203, 34, 205, GRASS);
    for x in [170, 215, 260] { fill(&mut w, x, 203, x + 1, 205, ACORN); }
    fill(&mut w, 340, 110, 348, 205, STONE); fill(&mut w, 348, 110, 480, 116, STONE); fill(&mut w, 472, 116, 480, 150, STONE);
    fill(&mut w, 325, 203, 327, 205, VINESEED); fill(&mut w, 352, 203, 353, 205, VINESEED);
    for x in [390, 410, 430, 450] { fill(&mut w, x, 203, x + 1, 205, SPORE); }
    for x in [545, 580, 615] { fill(&mut w, x, 203, x + 1, 205, CACTUSSEED); }
    let dir = std::env::var("OUT").unwrap_or("/tmp".into());
    for k in 1..=3 {
        run(&mut w, [600, 1800, 9000][k - 1]);
        w.draw(true);
        let mut out = format!("P6 {iw} {ih} 255\n").into_bytes();
        for p in w.color.chunks(4) { out.extend(&p[..3]); }
        std::fs::write(format!("{dir}/plants{k}.ppm"), out).unwrap();
    }
}

#[test]
fn clay_bakes_cement_sets_snow_melts() {
    let mut w = World::new(40, 40, false);
    fill(&mut w, 0, 30, 40, 40, CLAY);
    for _ in 0..300 { w.tool(2, 20., 35., 20., 35., 30., true, 0.7); w.step(); }
    assert!(found(&w, F_BRICK));
    let mut w = World::new(40, 40, false);
    fill(&mut w, 0, 30, 40, 40, WATER);
    fill(&mut w, 10, 5, 30, 15, CEMENT);
    run(&mut w, 1500);
    assert!(count(&w, CONCRETE) > 40);
    let mut w = World::new(40, 40, false);
    fill(&mut w, 0, 36, 40, 40, SNOW);
    run(&mut w, 6000);
    assert_eq!(count(&w, SNOW), 0);
}

#[test]
fn nothing_freezes_in_mid_air() {
    // Melt a stone ceiling and let it drip.
    let mut w = World::new(100, 150, false);
    fill(&mut w, 20, 10, 80, 14, STONE);
    for _ in 0..120 { w.tool(2, 50., 12., 50., 12., 40., true, 1.); w.step(); }
    run(&mut w, 5000);
    assert!(count(&w, STONE) > 100);
    // Every bit of stone must now hang together with the floor.
    let mut reached = vec![false; w.cells.len()];
    let mut todo: Vec<usize> = (0..100).map(|x| 150 * w.w + x + 1).collect();
    while let Some(i) = todo.pop() {
        if reached[i] || w.cells[i].mat != STONE { continue; }
        reached[i] = true;
        for dy in [-1, 0, 1] { for dx in [-1, 0, 1] { todo.push((i as isize + dy * w.w as isize + dx) as usize); } }
    }
    let floating = (0..w.cells.len()).filter(|&i| w.cells[i].mat == STONE && !reached[i]).count();
    assert_eq!(floating, 0);
    assert!(w.cells.iter().all(|c| c.flags & LOOSE == 0), "landed stone should be fixed again");
}

#[test]
fn seeds_wait_for_water() {
    let mut w = World::new(60, 40, false);
    fill(&mut w, 0, 30, 60, 40, DIRT);
    fill(&mut w, 20, 28, 40, 29, SEED);
    run(&mut w, 4000);
    assert_eq!((count(&w, STEM), count(&w, FLOWER)), (0, 0), "dry seeds must not sprout");
    fill(&mut w, 20, 10, 40, 14, WATER);
    run(&mut w, 6000);
    assert!(count(&w, STEM) > 10, "{} stem after watering", count(&w, STEM));
}

#[test]
fn steam_climbs_into_cloud_before_it_rains() {
    let mut w = World::new(120, 200, false);
    fill(&mut w, 40, 180, 80, 200, STEAM);
    let (mut lowest_rain, mut highest) = (200, 200);
    for _ in 0..12000 {
        let before: Vec<bool> = w.cells.iter().map(|c| c.mat == WATER).collect();
        w.step();
        if let Some(i) = w.cells.iter().position(|c| c.mat == CLOUD) { highest = highest.min(i / w.w - 1); }
        // Water that appears with no water next to it a moment ago is new rain.
        if lowest_rain == 200 {
            if let Some(i) = (0..w.cells.len()).find(|&i| w.cells[i].mat == WATER && !before[i]) { lowest_rain = i / w.w - 1; }
        }
    }
    assert!(found(&w, F_RAIN));
    assert!(highest == 0, "clouds stopped {highest} rows below the top");
    assert!(lowest_rain < 80, "first rain formed at row {lowest_rain} of 200");
    assert_eq!(count(&w, STEAM) + count(&w, CLOUD) + count(&w, WATER), 800, "no water made or lost");
    assert!(count(&w, WATER) > 400, "{}", count(&w, WATER));
}

#[test]
fn cold_ceilings_drip_and_cold_clouds_snow() {
    let mut w = World::new(60, 100, false);
    fill(&mut w, 10, 60, 50, 64, IRON);
    fill(&mut w, 15, 66, 45, 80, STEAM);
    run(&mut w, 1500);
    assert!(found(&w, F_STILL));
    let mut w = World::new(60, 100, false);
    w.ambient = -10.;
    for c in &mut w.cells { c.t = -10.; }
    fill(&mut w, 10, 70, 50, 90, STEAM);
    run(&mut w, 6000);
    assert!(found(&w, F_SNOWFALL) && count(&w, SNOW) > 100, "{}", count(&w, SNOW));
}

#[test]
fn brushes_work_inside_liquids() {
    for liquid in [WATER, OIL, LAVA] { for thing in [SAND, STONE, CHARCOAL, SALT, OIL, WATER, CO2] {
        if liquid == thing { continue; }
        let mut w = World::new(60, 60, false);
        fill(&mut w, 0, 20, 60, 60, liquid);
        let t = MATS[liquid as usize].temp;
        w.paint(30., 45., 30., 45., 4., false, false, 1., Cell { mat: thing, t, ..AIR });
        assert!(count(&w, thing) > 40, "{thing} in {liquid}");
        assert_eq!(count(&w, liquid), 2400, "{thing} should push {liquid} aside, not delete it");
    }}
}

#[test]
fn light_powder_floats_and_heavy_powder_sinks() {
    let mean = |mat: u8| {
        let mut w = World::new(40, 60, false);
        fill(&mut w, 0, 20, 40, 60, WATER);
        w.paint(20., 40., 20., 40., 4., false, false, 1., Cell { mat, t: 20., ..AIR });
        run(&mut w, 600);
        let v: Vec<_> = (0..2400).filter(|i| at(&w, i % 40, i / 40).mat == mat).map(|i| i / 40).collect();
        v.iter().sum::<usize>() as f32 / v.len() as f32
    };
    assert!(mean(CHARCOAL) < 25., "{}", mean(CHARCOAL));
    assert!(mean(GRAVEL) > 55., "{}", mean(GRAVEL));
}

#[test]
fn stirring_mixes_a_tank() {
    let spread = |stir: bool| {
        let mut w = World::new(60, 40, false);
        fill(&mut w, 0, 10, 60, 40, WATER);
        for i in 0..w.cells.len() { if w.cells[i].mat == WATER && i % w.w < 31 { w.cells[i].dye = [200, 0, 0]; } }
        for _ in 0..180 { if stir { w.tool(4, 30., 25., 30., 25., 12., false, 1.); } w.step(); }
        let v: Vec<f32> = w.cells.iter().enumerate().filter(|(i, c)| c.mat == WATER && (24..38).contains(&(i % w.w)) && (20..32).contains(&(i / w.w))).map(|(_, c)| c.dye[0] as f32).collect();
        let m = v.iter().sum::<f32>() / v.len() as f32;
        assert_eq!(count(&w, WATER), 1800);
        (v.iter().map(|d| (d - m).powi(2)).sum::<f32>() / v.len() as f32).sqrt()
    };
    let (still, stirred) = (spread(false), spread(true));
    assert!(stirred < 12. && still > stirred * 2., "still {still}, stirred {stirred}");
    // Oil and water mix while stirred.
    let mut w = World::new(60, 40, false);
    fill(&mut w, 0, 10, 60, 25, OIL);
    fill(&mut w, 0, 25, 60, 40, WATER);
    for _ in 0..60 { w.tool(4, 30., 25., 30., 25., 12., false, 1.); w.step(); }
    let deep = (0..2400).filter(|i| i / 60 > 29 && at(&w, i % 60, i / 60).mat == OIL).count();
    assert!(deep > 8, "{deep} oil cells pulled under");
}

#[test]
fn old_ways_of_making_things_work() {
    let bake = |a: u8, b: u8, t: f32| {
        let mut w = World::new(30, 30, false);
        for y in 10..30 { fill(&mut w, 0, y, 30, y + 1, if y % 2 == 0 { a } else { b }); }
        for _ in 0..600 { for c in &mut w.cells { if c.mat != WALL && c.mat != EMPTY { c.t = t; } } w.step(); }
        w
    };
    assert_eq!(count(&bake(SAND, SAND, 1300.), MOLTENGLASS), 0, "plain sand needs more heat");
    assert!(count(&bake(SAND, ASH, 1100.), MOLTENGLASS) > 100);
    let w = bake(RUST, CHARCOAL, 1000.);
    assert!(count(&w, IRON) > 50 && count(&w, MOLTENIRON) == 0);
    assert!(found(&bake(CHARCOAL, STEAM, 900.), F_WATERGAS));
    let mut w = World::new(30, 30, false);
    fill(&mut w, 0, 20, 30, 30, STONE);
    for c in &mut w.cells { if c.mat == STONE { c.t = 700.; } }
    fill(&mut w, 0, 10, 30, 20, WATER);
    run(&mut w, 600);
    assert!(found(&w, F_SPALL) && count(&w, GRAVEL) > 10);
}

#[test]
fn a_charcoal_fire_is_hot_enough_for_glass_and_iron_but_not_molten_iron() {
    let furnace = |charge: [u8; 2]| {
        let mut w = World::new(60, 60, false);
        fill(&mut w, 10, 30, 13, 60, BRICK);
        fill(&mut w, 47, 30, 50, 60, BRICK);
        for y in 40..60 { for x in 13..47 {
            let k = (x + y * 3) % 6;
            fill(&mut w, x, y, x + 1, y + 1, if k < 4 { CHARCOAL } else { charge[k - 4] });
        }}
        for _ in 0..200 { w.paint(30., 38., 30., 38., 14., false, false, 0.5, Cell { mat: FIRE, t: 950., ..AIR }); w.step(); }
        run(&mut w, 8000);
        w
    };
    let w = furnace([SAND, ASH]);
    println!("glass {}", count(&w, GLASS) + count(&w, MOLTENGLASS));
    assert!(found(&w, F_GLASS));
    let w = furnace([RUST, RUST]);
    println!("iron {} rust {} charcoal {} hottest {}", count(&w, IRON), count(&w, RUST), count(&w, CHARCOAL), w.cells.iter().map(|c| c.t).fold(0., f32::max));
    assert!(found(&w, F_SMELTING) && !found(&w, F_FORGE));
}

/// Every material against every other, cold and hot. Nothing may crash, run
/// away in temperature, or make more matter than there was.
#[test]
fn every_pair_behaves() {
    let mut report = String::new();
    for t in [20f32, 1000.] { for a in 2..NMAT as u8 { for b in a..NMAT as u8 {
        let mut w = World::new(24, 24, false);
        for y in 8..24 { for x in 0..24 { fill(&mut w, x, y, x + 1, y + 1, if (x / 3 + y / 3) % 2 == 0 { a } else { b }); } }
        let hot = t.max(MATS[a as usize].temp).max(MATS[b as usize].temp);
        for c in &mut w.cells { if c.mat != WALL && t > 20. { c.t = t; } }
        run(&mut w, 400);
        let (na, nb) = (MATS[a as usize].id, MATS[b as usize].id);
        let peak = w.cells.iter().map(|c| c.t).fold(-300f32, f32::max);
        assert!(w.cells.iter().all(|c| c.t.is_finite()), "{na} + {nb}");
        assert!(peak < hot + 1950. && w.cells.iter().all(|c| c.t > -60.), "{na} + {nb} at {t}: {peak}");
        let mut made: Vec<(usize, u8)> = (2..NMAT as u8).filter(|&m| m != a && m != b).map(|m| (count(&w, m), m)).filter(|c| c.0 > 4).collect();
        made.sort_by(|x, y| y.cmp(x));
        if !made.is_empty() {
            report += &format!("{t:>5} {na}+{nb} -> {} | peak {peak:.0}\n", made.iter().map(|(n, m)| format!("{} {n}", MATS[*m as usize].id)).collect::<Vec<_>>().join(", "));
        }
    }}}
    println!("{report}");
}

#[test]
fn rain_tool_waters_and_cools_but_leaves_no_water() {
    let shower = |w: &mut World, x: f32| for _ in 0..600 { w.tool(5, x, 10., x, 10., 8., false, 1.); w.step(); };
    // On bare stone every drop is gone soon after it lands.
    let mut w = World::new(80, 60, false);
    fill(&mut w, 0, 50, 80, 60, STONE);
    shower(&mut w, 40.);
    assert!(w.sounds[RAINING] > 0., "drops should be heard landing");
    run(&mut w, 400);
    assert_eq!((count(&w, WATER), count(&w, STEAM), count(&w, CLOUD)), (0, 0, 0));
    // Soil keeps the moisture.
    let mut w = World::new(80, 60, false);
    fill(&mut w, 0, 50, 80, 60, DIRT);
    shower(&mut w, 40.);
    run(&mut w, 400);
    assert_eq!(count(&w, WATER), 0);
    assert!(w.cells.iter().filter(|c| c.mat == DIRT && c.wet > 40).count() > 50, "rain should wet the soil");
    // Lava crusts over, and the pool below a shower doesn't rise.
    let mut w = World::new(80, 60, false);
    fill(&mut w, 0, 50, 40, 60, LAVA);
    fill(&mut w, 40, 40, 42, 60, WALL);
    fill(&mut w, 42, 50, 80, 60, WATER);
    shower(&mut w, 20.);
    shower(&mut w, 60.);
    run(&mut w, 400);
    assert!(count(&w, OBSIDIAN) > 0, "rain should quench lava");
    assert!(count(&w, WATER) <= 380, "a pool should not fill up");
}

#[test]
fn rain_tool_puts_out_a_fire() {
    let left = |rain: bool| {
        let mut w = World::new(80, 60, false);
        fill(&mut w, 30, 50, 50, 60, WOOD);
        for _ in 0..200 { w.paint(40., 46., 40., 46., 5., false, false, 0.3, Cell { mat: FIRE, t: 950., ..AIR }); w.step(); }
        for _ in 0..1500 { if rain { w.tool(5, 40., 10., 40., 10., 14., false, 1.); } w.step(); }
        w.cells.iter().filter(|c| c.flags & BURNING != 0 && c.mat == WOOD).count()
    };
    let (dry, wet) = (left(false), left(true));
    println!("burning: dry {dry}, wet {wet}");
    assert!(dry > 10 && wet == 0, "dry {dry}, wet {wet}");
}

#[test]
fn fair_clouds_stay_and_rain_clouds_rain() {
    let sky = |flags, life| {
        let mut w = World::new(80, 100, false);
        w.paint(40., 40., 40., 40., 9., false, false, 0.6, Cell { mat: CLOUD, flags, life, ..AIR });
        let n = count(&w, CLOUD);
        let mut wet = 0;
        for _ in 0..6000 { w.step(); wet = wet.max(count(&w, WATER)); }
        (w, n, wet)
    };
    let (mut w, n, wet) = sky(FAIR, 0);
    assert_eq!((count(&w, CLOUD), wet), (n, 0), "a fair cloud should stay whole and dry");
    let low = w.cells.iter().rposition(|c| c.mat == CLOUD).unwrap() / w.w;
    assert!(low <= 25, "it should hang in the sky, but reaches row {low}");
    // Painting rain cloud over it makes it rain after all.
    w.paint(40., 10., 40., 10., 80., true, false, 1., Cell { mat: CLOUD, life: 120, ..AIR });
    run(&mut w, 6000);
    assert!(count(&w, WATER) > 0);
    let (_, _, wet) = sky(0, 120);
    assert!(wet > 5, "a rain cloud should rain, got {wet}");
}

// ------------------------------------------------- creatures and explosions

use crate::creatures::{ANT, BOMB, BUTTERFLY, COW, FIREFLY, HUMAN, ROCKET};

/// Save what the world looks like, blown up `zoom` times.
fn snap(w: &mut World, name: &str, zoom: usize) {
    w.draw(true);
    let (iw, ih) = (w.w - 2, w.h - 2);
    let mut out = format!("P6 {} {} 255\n", iw * zoom, ih * zoom).into_bytes();
    for y in 0..ih * zoom { for x in 0..iw * zoom { let o = (y / zoom * iw + x / zoom) * 4; out.extend(&w.color[o..o + 3]); } }
    std::fs::write(format!("{}/{name}.ppm", std::env::var("OUT").unwrap_or("/tmp".into())), out).unwrap();
}

/// Writes pictures of creatures and blasts for a person to look at.
#[test]
#[ignore = "makes pictures: cargo test --release -- --ignored creature_picture"]
fn creature_picture() {
    let mut w = World::new(240, 70, false);
    fill(&mut w, 0, 60, 240, 70, DIRT);
    for c in &mut w.cells { if c.mat == DIRT { c.wet = 120; } }
    fill(&mut w, 100, 58, 190, 60, GRASS);
    fill(&mut w, 200, 40, 201, 60, STEM); fill(&mut w, 199, 38, 202, 40, FLOWER);
    for k in 0..7 { w.spawn(HUMAN, 10. + k as f32 * 13., 45.); }
    for k in 0..3 { w.spawn(COW, 115. + k as f32 * 28., 45.); }
    for k in 0..5 { w.spawn(BUTTERFLY, 190. + k as f32 * 9., 25.); }
    for k in 0..4 { w.spawn(FIREFLY, 100. + k as f32 * 12., 25.); }
    for k in 0..4 { w.spawn(ANT, 205. + k as f32 * 8., 57.); }
    w.spawn(BOMB, 225., 40.); w.spawn(ROCKET, 235., 40.);
    for k in 0..6 { run(&mut w, [30, 8, 8, 60, 200, 600][k]); snap(&mut w, &format!("life{k}"), 5); println!("{} alive", w.population()); }
}

#[test]
#[ignore = "makes pictures"]
fn blast_picture() {
    let mut w = World::new(320, 180, false);
    fill(&mut w, 0, 150, 320, 180, STONE);
    fill(&mut w, 0, 144, 320, 150, DIRT);
    fill(&mut w, 60, 60, 66, 144, BRICK); fill(&mut w, 110, 60, 116, 144, BRICK); fill(&mut w, 54, 54, 122, 60, BRICK);
    fill(&mut w, 80, 134, 92, 144, TNT);
    fill(&mut w, 230, 120, 290, 144, SAND); fill(&mut w, 245, 130, 275, 142, GUNPOWDER);
    for x in 0..82 { fill(&mut w, 172 - x, 143, 173 - x, 144, FUSE); }
    w.spawn(HUMAN, 190., 130.); w.spawn(COW, 30., 130.);
    for i in 0..w.cells.len() { if w.cells[i].mat == FUSE { w.cells[i + 8].t = 400.; break; } }
    for k in 0..10 { run(&mut w, [60, 12, 6, 12, 20, 40, 60, 100, 200, 400][k]); snap(&mut w, &format!("blast{k}"), 3); println!("{} flying {} pieces", w.flying.len(), w.pieces.len()); }
}

/// Counts every bit of matter, on the grid or in the air.
fn matter(w: &World) -> usize {
    w.cells.iter().map(|c| c.mat).chain(w.flying.iter().map(|f| f.cell.mat)).filter(|&t| !matches!(MATS[t as usize].kind, Kind::Empty | Kind::Fire | Kind::Gas | Kind::Wall) && t != BODY).count()
}

#[test]
fn blasts_move_matter_and_do_not_delete_it() {
    for inside in [SAND, WATER, STONE, WOOD, IRON, GLASS, BRICK, DIRT, OIL] {
        let mut w = World::new(200, 140, false);
        fill(&mut w, 0, 100, 200, 140, inside);
        let before = matter(&w);
        w.blast(110 * w.w + 100, 35.);
        w.step();
        assert!(w.flying.len() > 20, "{inside} threw {}", w.flying.len());
        for _ in 0..2500 { w.step(); }
        assert!(w.flying.is_empty(), "{} still in the air", w.flying.len());
        let after = matter(&w) + count(&w, STEAM) + count(&w, CLOUD);
        // Oil burns away; everything else must still be there.
        if !matches!(inside, OIL | WOOD) { assert_eq!(after, before, "{}", MATS[inside as usize].id); }
        assert!(found(&w, F_BOOM));
    }
}

#[test]
fn blast_strength_follows_the_material() {
    let hole = |mat: u8| {
        let mut w = World::new(200, 200, false);
        fill(&mut w, 0, 0, 200, 200, mat);
        fill(&mut w, 96, 96, 104, 104, EMPTY);
        w.blast(100 * w.w + 100, 40.);
        run(&mut w, 1);
        40000 - 64 - count(&w, mat)
    };
    let (glass, brick, stone, concrete, iron) = (hole(GLASS), hole(BRICK), hole(STONE), hole(CONCRETE), hole(IRON));
    println!("glass {glass} brick {brick} stone {stone} concrete {concrete} iron {iron}");
    assert!(glass > brick && brick > stone && stone > concrete && concrete > iron && iron > 0);
    let mut w = World::new(60, 60, false);
    fill(&mut w, 20, 20, 40, 40, WALL);
    fill(&mut w, 22, 22, 38, 38, EMPTY);
    w.blast(30 * w.w + 30, 60.);
    run(&mut w, 50);
    assert_eq!(count(&w, WALL), 400 - 256 + 62 * 4 - 4, "walls never break");
}

#[test]
fn tnt_needs_a_flame_and_goes_off_in_a_chain() {
    let mut w = World::new(200, 100, false);
    fill(&mut w, 0, 90, 200, 100, STONE);
    for k in 0..6 { fill(&mut w, 10 + k * 16, 84, 16 + k * 16, 90, TNT); }
    run(&mut w, 600);
    assert_eq!(count(&w, TNT), 216, "TNT must wait for a flame");
    fill(&mut w, 8, 84, 10, 90, FIRE);
    let mut bangs = vec![];
    for k in 0..400 { w.step(); if !w.booms.is_empty() { bangs.push(k); w.booms.clear(); } }
    assert_eq!(count(&w, TNT), 0);
    assert!(bangs.len() >= 4, "blasts should follow each other: {bangs:?}");
}

#[test]
fn gunpowder_flashes_in_the_open_and_bursts_when_shut_in() {
    let bang = |shut: bool, wet: u8| {
        let mut w = World::new(120, 80, false);
        fill(&mut w, 40, 40, 80, 80, BRICK);
        fill(&mut w, 44, if shut { 44 } else { 40 }, 76, 76, EMPTY);
        fill(&mut w, 44, 60, 76, 76, GUNPOWDER);
        for c in &mut w.cells { if c.mat == GUNPOWDER { c.wet = wet; } }
        let i = 62 * w.w + 60;
        w.cells[i].t = 800.;
        run(&mut w, 300);
        (w.cells.iter().filter(|c| c.mat == BRICK && c.flags & LOOSE == 0).count(), count(&w, GUNPOWDER), found(&w, F_CONFINED), found(&w, F_FLASH))
    };
    let (open, shut, damp) = (bang(false, 0), bang(true, 0), bang(true, 200));
    println!("open {open:?} shut {shut:?} damp {damp:?}");
    assert!(open.0 > 440 && open.1 == 0 && !open.2 && open.3);
    assert!(shut.0 < 400 && shut.2);
    assert!(damp.1 > 400 && !damp.2);
}

#[test]
fn nitroglycerin_hates_falling_and_fuses_burn_under_water() {
    let drop = |y: usize| {
        let mut w = World::new(80, 120, false);
        fill(&mut w, 0, 110, 80, 120, IRON);
        fill(&mut w, 35, y, 45, y + 5, NITRO);
        run(&mut w, 400);
        count(&w, NITRO)
    };
    assert_eq!(drop(104), 50, "poured gently it is safe");
    assert_eq!(drop(30), 0, "dropped, it goes off");
    let mut w = World::new(120, 40, false);
    fill(&mut w, 0, 20, 120, 40, WATER);
    fill(&mut w, 5, 39, 105, 40, FUSE);
    fill(&mut w, 105, 36, 109, 40, TNT);
    w.cells[40 * w.w + 6].t = 400.;
    run(&mut w, 300);
    assert!(count(&w, FUSE) > 20, "a fuse takes its time");
    run(&mut w, 900);
    assert_eq!((count(&w, FUSE), count(&w, TNT)), (0, 0));
}

#[test]
fn cut_off_pieces_fall_whole() {
    let mut w = World::new(160, 160, false);
    fill(&mut w, 0, 150, 160, 160, STONE);
    fill(&mut w, 78, 80, 82, 150, WOOD);
    fill(&mut w, 60, 70, 100, 80, CONCRETE);
    w.blast(120 * w.w + 80, 14.);
    run(&mut w, 8);
    assert_eq!(w.pieces.len(), 1);
    assert!(count(&w, STONE) > 1500);
    // Saving in mid-fall must not leave it hanging.
    w.pack_extras();
    w.unpack_extras();
    assert_eq!(w.pieces.len(), 1);
    run(&mut w, 400);
    assert!(w.pieces.is_empty());
    assert_eq!(count(&w, CONCRETE), 400, "it should land in one piece");
    let rows: Vec<usize> = (0..160).filter(|&y| (0..160).any(|x| at(&w, x, y).mat == CONCRETE)).collect();
    assert!(rows.len() == 10 && rows[0] > 75, "{rows:?}");
    assert!(w.cells.iter().all(|c| c.mat == WATER || c.flags & FALLING == 0));
    // A blast beside something that still stands leaves it standing.
    let mut w = World::new(160, 160, false);
    fill(&mut w, 0, 150, 160, 160, STONE);
    fill(&mut w, 60, 100, 100, 150, IRON);
    w.blast(140 * w.w + 40, 20.);
    run(&mut w, 100);
    assert_eq!(at(&w, 80, 100).mat, IRON);
}

#[test]
fn nothing_hangs_in_the_air_after_a_blast() {
    for seed in 1..8u32 {
        let mut w = World::new(200, 160, false);
        w.rng = seed * 104729;
        fill(&mut w, 0, 140, 200, 160, STONE);
        fill(&mut w, 60, 50, 66, 140, BRICK); fill(&mut w, 110, 50, 116, 140, WOOD); fill(&mut w, 50, 44, 126, 50, CONCRETE); fill(&mut w, 60, 90, 116, 94, IRON);
        fill(&mut w, 80, 130, 80 + (seed as usize % 12) + 1, 140, TNT);
        w.cells[139 * w.w + 82].t = 600.;
        run(&mut w, 900);
        for _ in 0..60 { if w.cells.iter().any(|c| c.flags & BURNING != 0) || !w.pieces.is_empty() { run(&mut w, 300); } }
        assert!(w.pieces.is_empty() && w.flying.is_empty());
        let mut reached = vec![false; w.cells.len()];
        let mut todo: Vec<usize> = (0..200).map(|x| 160 * w.w + x + 1).collect();
        while let Some(i) = todo.pop() {
            if reached[i] || matches!(MATS[w.cells[i].mat as usize].kind, Kind::Empty | Kind::Gas | Kind::Fire | Kind::Wall) { continue; }
            reached[i] = true;
            for dy in [-1, 0, 1] { for dx in [-1, 0, 1] { todo.push((i as isize + dy * w.w as isize + dx) as usize); } }
        }
        let hanging: Vec<_> = (0..w.cells.len()).filter(|&i| !reached[i] && MATS[w.cells[i].mat as usize].kind == Kind::Solid).map(|i| (i % w.w, i / w.w, w.cells[i].mat)).collect();
        assert!(hanging.is_empty(), "seed {seed}: {} hang, such as {:?}", hanging.len(), hanging[0]);
    }
}

/// A level field with one creature on it.
fn field(kind: u8) -> (World, usize) {
    let mut w = World::new(200, 100, false);
    fill(&mut w, 0, 90, 200, 100, DIRT);
    let id = w.spawn(kind, 100., 70.);
    assert!(id > 0);
    (w, id - 1)
}
fn bodies(w: &World) -> usize { w.cells.iter().filter(|c| c.mat == BODY && c.flags & LOOSE == 0).count() }

#[test]
fn creatures_live_and_leave_nothing_behind() {
    for kind in [HUMAN, COW, ANT, BUTTERFLY, FIREFLY] {
        let (mut w, id) = field(kind);
        let mut most = 0;
        let start = w.creatures[id].x;
        let mut far = 0;
        for _ in 0..12000 { w.step(); most = most.max(bodies(&w)); far = far.max((w.creatures[id].x - start).abs()); }
        assert_eq!(w.creatures[id].kind, kind, "kind {kind} should be fine by itself, hp {}", w.creatures[id].hp);
        assert!(w.creatures[id].hp > 95.);
        assert!(most < 190 && far > 3, "kind {kind}: {most} cells, went {far}");
        assert_eq!(count(&w, DIRT) + (w.creatures[id].carry.mat == DIRT) as usize, 2000, "kind {kind} changed the ground");
        w.remove(id);
        assert_eq!(count(&w, BODY), 0, "kind {kind} left bits behind");
    }
}

#[test]
fn creatures_stand_every_way_round() {
    for g in 0..5 { for kind in 1..=ROCKET {
        let mut w = World::new(80, 80, false);
        w.gravity = g;
        let id = w.spawn(kind, 40., 40.) - 1;
        run(&mut w, 40);
        for turn in 0..5 { w.gravity = (g + turn) % 5; run(&mut w, 60); }
        w.remove(id);
        assert!(w.cells.iter().all(|c| c.mat != BODY || c.flags & LOOSE != 0), "gravity {g} kind {kind}");
    }}
    // At the very edges and corners, with and without walls.
    for open in [false, true] { for kind in 1..=ROCKET { for (x, y) in [(0., 0.), (79., 0.), (0., 79.), (79., 79.), (40., 0.), (40., 79.)] {
        let mut w = World::new(80, 80, open);
        w.spawn(kind, x, y);
        run(&mut w, 300);
    }}}
}

#[test]
fn people_swim_drown_burn_and_fall() {
    // Afloat in deep water with the head out.
    let mut w = World::new(120, 100, false);
    fill(&mut w, 0, 40, 120, 100, WATER);
    let id = w.spawn(HUMAN, 60., 30.) - 1;
    run(&mut w, 4000);
    assert_eq!(count(&w, WATER), 7200, "swimming must not make or destroy water");
    assert!(w.creatures[id].kind == HUMAN && w.creatures[id].hp > 90., "{:?}", w.creatures[id]);
    let y = w.creatures[id].y;
    assert!((38..60).contains(&y), "feet at {y}, the surface is at 41");
    // Held under a lid.
    let mut w = World::new(120, 100, false);
    fill(&mut w, 0, 0, 120, 100, WATER);
    let id = w.spawn(HUMAN, 60., 60.) - 1;
    run(&mut w, 1200);
    assert_eq!(w.creatures[id].kind, 0, "nobody breathes water");
    // Lava, acid and heights.
    let fate = |f: &dyn Fn(&mut World)| { let mut w = World::new(120, 200, false); fill(&mut w, 0, 190, 120, 200, STONE); f(&mut w); let id = w.spawn(HUMAN, 60., 178.) - 1; run(&mut w, 900); w.creatures[id].kind == 0 };
    assert!(!fate(&|_| {}));
    assert!(fate(&|w| fill(w, 0, 180, 120, 190, LAVA)));
    assert!(fate(&|w| { fill(w, 0, 175, 120, 190, WATER); for c in &mut w.cells { if c.mat == WATER { c.ph = -120; } } }));
    let fall = |high: f32| { let mut w = World::new(60, 260, false); let id = w.spawn(HUMAN, 30., 259. - high) - 1; run(&mut w, 400); (w.creatures[id].kind, w.creatures[id].hp) };
    println!("falls: 20 {:?} 60 {:?} 100 {:?} 240 {:?}", fall(20.), fall(60.), fall(100.), fall(240.));
    assert!(fall(20.).1 > 99. && fall(60.).0 == HUMAN && fall(60.).1 < 99. && fall(240.).0 == 0);
}

#[test]
fn people_climb_out_of_sand_and_flee_fire() {
    let (mut w, id) = field(HUMAN);
    run(&mut w, 60);
    fill(&mut w, 70, 10, 130, 60, SAND);
    let sand = count(&w, SAND);
    run(&mut w, 3000);
    assert!(w.creatures[id].kind == HUMAN && w.creatures[id].hp > 50., "{:?}", w.creatures[id]);
    assert_eq!(count(&w, SAND), sand, "digging must not make or destroy sand");
    let (mut w, id) = field(HUMAN);
    run(&mut w, 30);
    let x = w.creatures[id].x;
    for _ in 0..200 { w.paint(x as f32 + 14., 85., x as f32 + 14., 85., 4., false, false, 0.5, Cell { mat: FIRE, t: 900., ..AIR }); w.step(); }
    assert!(w.creatures[id].kind == HUMAN && w.creatures[id].x < x - 20, "ran from {x} to {}", w.creatures[id].x);
}

#[test]
fn cows_graze_butterflies_pollinate_ants_dig_people_snack() {
    let mut w = World::new(200, 80, false);
    fill(&mut w, 0, 60, 200, 80, DIRT);
    for c in &mut w.cells { if c.mat == DIRT { c.wet = 120; } }
    fill(&mut w, 0, 57, 200, 60, GRASS);
    for x in [60, 110] { w.spawn(COW, x as f32, 45.); }
    run(&mut w, 9000);
    assert!(found(&w, F_GRAZING) && count(&w, GRASS) > 150, "{} grass left", count(&w, GRASS));
    let mut w = garden(DIRT, 160, [0; 3], SEED, 12, 6000);
    for k in 0..5 { w.spawn(BUTTERFLY, 40. + 20. * k as f32, 50.); }
    run(&mut w, 15000);
    assert!(found(&w, F_POLLEN));
    let mut w = World::new(120, 100, false);
    fill(&mut w, 0, 40, 120, 100, DIRT);
    for k in 0..12 { w.spawn(ANT, 10. + 8. * k as f32, 38.); }
    run(&mut w, 15000);
    let holes = (0..120 * 45).filter(|i| at(&w, i % 120, 55 + i / 120).mat == EMPTY).count();
    snap(&mut w, "ants", 6);
    let carried = w.creatures.iter().filter(|c| c.kind != 0 && c.carry.mat == DIRT).count();
    // A dead ant turns into a little soil.
    let extra = count(&w, DIRT) + carried - 7200;
    assert!(extra <= 4 * (12 - w.population()), "{extra} grains from nowhere");
    println!("{holes} deep tunnel cells, {} ants", w.population());
    assert!(found(&w, F_ANTS) && holes > 60 && w.population() >= 8);
    let (mut w, _) = field(HUMAN);
    for x in (60..140).step_by(12) { fill(&mut w, x, 88, x + 1, 89, FRUIT); }
    run(&mut w, 3000);
    assert!(found(&w, F_SNACK));
}

#[test]
fn undo_brings_creatures_and_debris_back() {
    let (mut w, id) = field(HUMAN);
    w.spawn(COW, 40., 70.);
    w.blast(92 * w.w + 180, 15.);
    run(&mut w, 5);
    let (cells, flying) = (w.cells.clone(), w.flying.len());
    assert!(flying > 0);
    w.pack_extras();
    let bytes = w.extras.clone();
    run(&mut w, 500);
    let mut n = World::new(200, 100, false);
    n.cells = cells.clone();
    n.extras = bytes.clone();
    n.unpack_extras();
    assert_eq!((n.population(), n.flying.len(), n.creatures[id].kind), (2, flying, HUMAN));
    n.step();
    assert!(n.cells.iter().all(|c| c.mat != BODY || c.flags & LOOSE == 0), "nobody should fall apart");
    // Damaged or missing data is ignored, and bodies without an owner crumble.
    for cut in [0, 3, 10, bytes.len() / 2, bytes.len() - 1] { n.extras = bytes[..cut].to_vec(); n.unpack_extras(); n.step(); }
    n.extras = vec![255; 4000];
    n.unpack_extras();
    n.cells = cells;
    n.wake_all();
    run(&mut n, 3);
    assert_eq!(n.population(), 0);
    assert!(n.cells.iter().all(|c| c.mat != BODY || c.flags & LOOSE != 0));
    // And a new canvas size keeps everybody.
    let r = w.resized(300, 160);
    assert_eq!(r.population(), w.population());
    let mut r = r;
    run(&mut r, 5);
    assert_eq!(r.population(), w.population());
}

#[test]
#[ignore = "timing, run with --release -- --ignored --nocapture"]
fn busy_speed() {
    let time = |w: &mut World, n: usize| { let t = std::time::Instant::now(); let mut worst = 0f64; for _ in 0..n { let s = std::time::Instant::now(); w.step(); worst = worst.max(s.elapsed().as_secs_f64()); } (t.elapsed().as_secs_f64() * 1000. / n as f64, worst * 1000.) };
    let mut w = World::new(640, 360, false);
    fill(&mut w, 0, 300, 640, 360, DIRT);
    println!("empty field {:?} ms (mean, worst)", time(&mut w, 300));
    for k in 0..60 { w.spawn(HUMAN + (k % 2) as u8, 10. + k as f32 * 10., 280.); }
    println!("60 people and cows {:?}", time(&mut w, 300));
    for k in 0..300 { w.spawn(ANT + (k % 3) as u8, 5. + k as f32 * 2., 250.); }
    println!("and {} in all {:?}", w.population(), time(&mut w, 300));
    let mut w = World::new(640, 360, false);
    fill(&mut w, 0, 200, 640, 360, STONE);
    fill(&mut w, 200, 200, 440, 260, TNT);
    w.cells[230 * w.w + 210].t = 500.;
    println!("14400 cells of TNT {:?}", time(&mut w, 300));
    let mut w = World::new(640, 360, false);
    fill(&mut w, 100, 100, 540, 300, GUNPOWDER);
    w.cells[200 * w.w + 300].t = 500.;
    println!("88000 cells of gunpowder {:?}", time(&mut w, 300));
}

#[test]
fn a_crowd_and_a_barrage_never_crash() {
    for seed in 1..5u32 {
        let mut w = World::new(200, 120, seed & 1 == 0);
        w.rng = seed * 7919;
        fill(&mut w, 0, 90, 200, 120, [DIRT, STONE, WATER, SAND][seed as usize - 1]);
        for k in 0..2500 {
            if k % 9 == 0 { let (a, b, c) = (w.unit() * 200., w.unit() * 120., w.unit()); w.spawn(1 + (c * 7.) as u8, a, b); }
            if k % 70 == 0 { let (a, b) = (w.unit() * 200., w.unit() * 120.); let mat = [TNT, NITRO, GUNPOWDER, LAVA, STONE, WATER, FIRE][k / 70 % 7]; w.paint(a, b, a, b, 8., false, k % 140 == 0, 1., Cell { mat, t: MATS[mat as usize].temp, ..AIR }); }
            if k % 400 == 0 { w.gravity = (k / 400 % 5) as u8; }
            if k % 333 == 0 { let i = 60 * w.w + 100; w.blast(i, 30.); }
            w.step();
            if k % 100 == 0 { w.draw(false); w.pack_extras(); w.unpack_extras(); }
        }
        assert!(w.cells.iter().all(|c| c.t.is_finite()));
    }
}

#[test]
fn ponds_freeze_in_the_cold_and_thaw_in_the_warm() {
    let mut w = World::new(60, 40, false);
    fill(&mut w, 10, 30, 50, 40, WATER);
    w.ambient = -15.;
    run(&mut w, 9000);
    assert!(count(&w, ICE) > 380, "{} ice", count(&w, ICE));
    w.ambient = 20.;
    w.wake_all();
    run(&mut w, 9000);
    assert_eq!((count(&w, ICE), count(&w, WATER)), (0, 400));
    // Brine needs it colder.
    let mut w = World::new(60, 40, false);
    fill(&mut w, 0, 30, 60, 40, WATER);
    for c in &mut w.cells { if c.mat == WATER { c.salt = 255; } }
    w.ambient = -10.;
    run(&mut w, 6000);
    assert_eq!(count(&w, ICE), 0);
    // Snow melts to water, of which only a touch freezes again on the way.
    let mut w = World::new(60, 40, false);
    fill(&mut w, 0, 36, 60, 40, SNOW);
    for _ in 0..4000 { w.step(); assert!(count(&w, ICE) < 20); }
    assert_eq!((count(&w, ICE), count(&w, SNOW)), (0, 0));
}

#[test]
fn wood_chars_in_lava_and_charcoal_heaps_burn_through() {
    let mut w = World::new(60, 60, false);
    fill(&mut w, 0, 20, 60, 60, LAVA);
    fill(&mut w, 25, 40, 35, 50, WOOD);
    run(&mut w, 1500);
    assert!(count(&w, WOOD) < 10, "{} wood left in lava", count(&w, WOOD));
    let mut w = World::new(100, 60, false);
    fill(&mut w, 30, 40, 70, 60, CHARCOAL);
    for _ in 0..200 { w.paint(50., 38., 50., 38., 8., false, false, 0.5, Cell { mat: FIRE, t: 950., ..AIR }); w.step(); }
    let glowing = |w: &World| w.cells.iter().filter(|c| c.mat == CHARCOAL && c.flags & BURNING != 0).count();
    let mut most = 0;
    for _ in 0..20 { run(&mut w, 1000); most = most.max(glowing(&w)); }
    assert!(most > 250, "{most} glowing at once");
    assert!(count(&w, CHARCOAL) < 250, "{} left", count(&w, CHARCOAL));
}

#[test]
fn heavy_liquids_sink_through_still_water() {
    for (mat, t) in [(NITRO, 20.), (WATER, 20.)] {
        let under = if mat == WATER { OIL } else { WATER };
        let mut w = World::new(40, 60, false);
        fill(&mut w, 0, 20, 40, 60, under);
        run(&mut w, 300);
        w.paint(20., 30., 20., 30., 3., false, false, 1., Cell { mat, t, ..AIR });
        let n = count(&w, mat);
        run(&mut w, 700);
        let low = (0..40 * 60).filter(|k| k / 40 >= 55 && at(&w, k % 40, k / 40).mat == mat).count();
        assert_eq!((count(&w, mat), low), (n, n), "{}", MATS[mat as usize].id);
    }
}
