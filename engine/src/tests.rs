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
fn lava_makes_stone_obsidian_and_glass() {
    let mut w = World::new(60, 60, false);
    fill(&mut w, 0, 50, 60, 60, SAND);
    fill(&mut w, 10, 30, 50, 45, LAVA);
    run(&mut w, 1500);
    let hottest = w.cells.iter().filter(|c| c.mat == SAND).map(|c| c.t).fold(0., f32::max);
    assert!(found(&w, F_GLASS), "{hottest} lava should glaze a beach");
    run(&mut w, 8000);
    assert!(found(&w, F_ROCK));
    let mut w = World::new(60, 60, false);
    fill(&mut w, 0, 40, 60, 60, WATER);
    fill(&mut w, 20, 10, 40, 20, LAVA);
    run(&mut w, 1000);
    assert!(found(&w, F_OBSIDIAN) && count(&w, OBSIDIAN) > 10);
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
    for _ in 0..500 { w.tool(2, 20., 35., 20., 35., 30., true, 0.6); w.step(); }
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
    run(&mut w, 3000);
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
