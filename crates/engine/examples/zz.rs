use eternal_tide_engine::copies::*;
fn main() {
    let path = std::env::args().nth(1).unwrap();
    let file: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let began = std::time::Instant::now();
    let rules = Rules::from_settings(&file["rules"]).unwrap();
    println!("rules in {:?}", began.elapsed());
    let c = |k: usize| file["center"][k].as_str().unwrap().to_string();
    let place = Place::new(&rules, [&c(0), &c(1), &c(2)], file["unit"].as_f64().unwrap()).unwrap();
    for thin in [4e-3, 3e-3, 2e-3, 1.5e-3] {
        let ask = Ask { place: place.clone(), eye: [0.0; 3], reach: 5e4, thin, least: 1e-2, most: 120_000 };
        let began = std::time::Instant::now();
        let picked = pick(&rules, &ask);
        let took = began.elapsed();
        let mut by = std::collections::BTreeMap::<u32, (usize, usize)>::new();
        let (mut behind, mut facing) = (0, 0);
        for s in &picked.solids {
            let e = by.entry(s.color).or_default();
            e.0 += 1;
            if let Form::Block(h) = s.form {
                if 2.0 * h[0].min(h[1]).min(h[2]).max(0.0) / s.distance() > 0.02 {
                    e.1 += 1
                };
                let _ = (&mut behind, &mut facing);
            }
        }
        if std::env::args().count() > 2 {
            println!("{by:x?}");
        }
        let mut sum = 0u64;
        for s in &picked.solids {
            for w in s.shows {
                for x in w {
                    sum = sum.wrapping_mul(31).wrapping_add(x as u64)
                }
            }
            for b in s.bare {
                sum = sum.wrapping_mul(31).wrapping_add(b.to_bits())
            }
        }
        println!(
            "{thin}: {} solids {} pieces at {:.2e} {took:?} sum {sum:x}",
            picked.solids.len(),
            picked.pieces,
            picked.thin
        );
    }
}
