// Turns the shared JSON tables in /data into Rust constants, so materials and
// reactions stay plain data that both the engine and the interface read.
use serde_json::Value;
use std::{env, fmt::Write, fs, path::Path};

fn main() {
    let data = Path::new("../data");
    let load = |f: &str| -> Vec<Value> {
        println!("cargo:rerun-if-changed=../data/{f}");
        serde_json::from_str(&fs::read_to_string(data.join(f)).unwrap()).unwrap()
    };
    let mats = load("materials.json");
    let reactions = load("reactions.json");
    let finds = load("discoveries.json");
    let index = |list: &[Value], id: &str| {
        list.iter().position(|m| m["id"] == id).unwrap_or_else(|| panic!("unknown id {id}"))
    };
    let mat = |v: &Value| v.as_str().map_or(0, |s| index(&mats, s));
    let num = |v: &Value, d: f64| v.as_f64().unwrap_or(d);
    let mut o = String::new();

    for (i, m) in mats.iter().enumerate() {
        writeln!(o, "pub const {}: u8 = {i};", m["id"].as_str().unwrap().to_uppercase()).unwrap();
    }
    for (i, f) in finds.iter().enumerate() {
        writeln!(o, "pub const F_{}: u8 = {i};", f["id"].as_str().unwrap().to_uppercase()).unwrap();
    }
    writeln!(o, "pub const NMAT: usize = {};\npub static MATS: [Mat; NMAT] = [", mats.len()).unwrap();
    for m in &mats {
        let kind = match m["kind"].as_str().unwrap() {
            "empty" => "Empty", "wall" => "Wall", "solid" => "Solid", "powder" => "Powder",
            "liquid" => "Liquid", "gas" => "Gas", "fire" => "Fire",
            k => panic!("unknown kind {k}"),
        };
        let phase = |p: &Value| if p.is_null() { "None".into() } else {
            format!("Some(Phase{{t:{:?},to:{},latent:{:?}}})", num(&p["t"], 0.), mat(&p["to"]), num(&p["latent"], 0.))
        };
        let c = |i: usize| m["color"][i].as_i64().unwrap();
        writeln!(o, "Mat{{id:{},kind:Kind::{kind},density:{:?},cond:{:?},cap:{:?},slide:{:?},flow:{},visc:{:?},temp:{:?},color:[{},{},{}],vary:{},clear:{},absorb:{},hot:{},cold:{},ignite:{:?},burn_temp:{:?},burn_rate:{:?},flame:{:?},smoky:{:?},ash:{},charred:{},corrode:{:?},corrode_to:{},sticky:{},sound:{},tough:{:?}}},", m["id"],
            num(&m["density"], 0.), num(&m["cond"], 0.), num(&m["cap"], 1.), num(&m["slide"], 1.),
            num(&m["flow"], 0.) as i32, num(&m["visc"], 0.), num(&m["temp"], 20.), c(0), c(1), c(2),
            num(&m["vary"], 0.) as i32, m["clear"] == true, m["absorb"] == true,
            phase(&m["hot"]), phase(&m["cold"]), num(&m["ignite"], 0.), num(&m["burnTemp"], 0.),
            num(&m["burnRate"], 0.), num(&m["flame"], 0.), num(&m["smoky"], 0.),
            mat(&m["ash"]), mat(&m["char"]), num(&m["corrode"], 0.), mat(&m["corrodeTo"]), num(&m["sticky"], 0.) as u8,
            ["sand", "gravel", "rock", "leaf", "snow", "wood", "plain"].iter().position(|s| *s == m["sound"].as_str().unwrap_or(if m["kind"] == "solid" { "rock" } else { "sand" })).expect("unknown sound"), num(&m["tough"], 3.)).unwrap();
    }
    writeln!(o, "];\npub static REACTIONS: [Reaction; {}] = [", reactions.len()).unwrap();
    for r in &reactions {
        let find = r["find"].as_str().map_or(255, |f| index(&finds, f));
        writeln!(o, "Reaction{{a:{},b:{},to_a:{},to_b:{},chance:{:?},min:{:?},max:{:?},heat_a:{:?},heat_b:{:?},set_b:{:?},salt_boost:{:?},find:{find}}},",
            mat(&r["a"]), mat(&r["b"]), mat(&r["to"][0]), mat(&r["to"][1]), num(&r["chance"], 1.),
            num(&r["min"], -1e9), num(&r["max"], 1e9), num(&r["heatA"], 0.), num(&r["heatB"], 0.),
            num(&r["setB"], -999.), num(&r["saltBoost"], 0.)).unwrap();
    }
    writeln!(o, "];").unwrap();
    fs::write(Path::new(&env::var("OUT_DIR").unwrap()).join("tables.rs"), o).unwrap();
}
