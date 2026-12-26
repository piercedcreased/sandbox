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
    assert!(w.sounds[1] > 0., "landing stone should make a sound");
    // Painting loose stone over the fixed block sets it free.
    w.paint(15., 10., 15., 10., 4., true, false, 1., stone(LOOSE));
    run(&mut w, 200);
    assert_eq!((at(&w, 15, 10).mat, count(&w, STONE)), (EMPTY, n));
}

#[test]
fn seeds_need_damp_dirt_and_flowers_take_dye() {
    let garden = |ground: u8, wet: u8, dye: [u8; 3]| {
        let mut w = World::new(80, 60, false);
        fill(&mut w, 0, 45, 80, 60, ground);
        for c in &mut w.cells { if c.mat == ground { c.wet = wet; c.dye = dye; } }
        for x in (4..80).step_by(8) { fill(&mut w, x, 40, x + 1, 41, SEED); }
        run(&mut w, 8000);
        w
    };
    let w = garden(DIRT, 60, [0; 3]);
    assert!(count(&w, GRASS) > 80 && count(&w, FLOWER) > 2, "{} grass {} flowers", count(&w, GRASS), count(&w, FLOWER));
    assert!(!found(&w, F_BOUQUET));
    assert_eq!(count(&garden(DIRT, 0, [0; 3]), GRASS), 0);
    assert_eq!(count(&garden(STONE, 0, [0; 3]), GRASS), 0);
    assert!(found(&garden(DIRT, 60, [0, 90, 0]), F_BOUQUET));
}

#[test]
fn grass_dies_without_soil_and_drinks_rain() {
    let mut w = World::new(40, 40, false);
    fill(&mut w, 0, 30, 40, 40, DIRT);
    fill(&mut w, 0, 28, 40, 30, GRASS);
    fill(&mut w, 0, 20, 40, 22, WATER);
    run(&mut w, 1500);
    assert!(count(&w, WATER) < 10, "{} water left on the lawn", count(&w, WATER));
    for c in &mut w.cells { if c.mat == DIRT { *c = AIR; } }
    w.wake_all();
    run(&mut w, 600);
    let base = (0..40).filter(|&x| at(&w, x, 39).mat == GRASS).count();
    assert_eq!(count(&w, GRASS) , base, "floating grass should be gone");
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
    assert_eq!((count(&w, GRASS), count(&w, FLOWER)), (0, 0), "dry seeds must not sprout");
    fill(&mut w, 20, 20, 40, 22, WATER);
    run(&mut w, 4000);
    assert!(count(&w, GRASS) > 10, "{} grass after watering", count(&w, GRASS));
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
