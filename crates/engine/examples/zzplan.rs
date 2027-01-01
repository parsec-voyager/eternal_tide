use eternal_tide_engine::{copies::*, surface::Surface};
use std::sync::Arc;
// zzplan <map> <half angle> <n> <levels> [u v]: rays round the look (center given by --look in file? no: args)
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let file: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&a[1]).unwrap()).unwrap();
    let rules = Arc::new(Rules::from_settings(&file["rules"]).unwrap());
    let c = |k: usize| file["center"][k].as_str().unwrap().to_string();
    let unit = file["unit"].as_f64().unwrap();
    let place = Place::new(&rules, [&c(0), &c(1), &c(2)], unit).unwrap();
    let f = |k: usize| a[k].parse::<f64>().unwrap();
    let look = [f(2), f(3), f(4)];
    let norm = |v: [f64; 3]| {
        let n = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        v.map(|x| x / n)
    };
    let cross =
        |a: [f64; 3], b: [f64; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let look = norm(look);
    let right = norm(cross(look, [0., 0., 1.]));
    let up = cross(right, look);
    let (half, n, levels) = (f(5), f(6) as i32, f(7) as i32);
    let flown = Flown::new(rules.clone(), place.clone());
    let mut all = vec![];
    let one = a.len() > 9;
    for i in 0..n {
        for j in 0..n {
            let t = |k: i32| half * (2.0 * (k as f64 + 0.5) / n as f64 - 1.0);
            let (u, v) = if one { (f(8), f(9)) } else { (t(i), t(j)) };
            let way = norm([0, 1, 2].map(|k| look[k] + u * right[k] + v * up[k]));
            let Some(far) = flown.seen([0.0; 3], way, if a.len() == 9 { 1e-5 } else { 1e-9 }, 1e5) else { continue };
            let (mut least, mut sum) = (1.0f64, 0.0);
            for k in 1..=levels * 2 {
                let left = 0.5f64.powf(0.5 * k as f64);
                let p = way.map(|x| x * far * (1.0 - left));
                let r = flown.step(p, 0.0) / (far * left);
                least = least.min(r);
                sum += r.max(1e-9).ln();
            }
            all.push((least, (sum / (2 * levels) as f64).exp(), u, v, far, way));
            if a.len() == 9 {
                // counts at a thin over the candidates: zzplan map look half n levels thin
                let mut counts: Vec<(usize, f64, usize)> = vec![];
                let mut took = 0.0f64;
                for (i, (_, _, _, _, far, way)) in all.iter().enumerate().filter(|(i, _)| i % 3 == 0) {
                    for k in [0, 3, 6, 9, 14] {
                        let left = 0.5f64.powi(k);
                        let eye = way.map(|x| x * far * (1.0 - left));
                        let began = std::time::Instant::now();
                        let p = pick(
                            &rules,
                            &Ask {
                                place: place.clone(),
                                eye,
                                reach: 5e4,
                                thin: f(8),
                                least: 1e-3 * left,
                                most: 800_000,
                            },
                        );
                        took = took.max(began.elapsed().as_secs_f64());
                        counts.push((p.solids.len(), left, i));
                    }
                }
                counts.sort_by_key(|c| c.0);
                let n = counts.len();
                println!(
                    "{n} picks: median {} 90% {} 99% {} most {:?}, slowest {took}",
                    counts[n / 2].0,
                    counts[n * 9 / 10].0,
                    counts[n * 99 / 100].0,
                    counts[n - 1]
                );
            }
            if one {
                break;
            }
        }
        if one {
            break;
        }
    }
    all.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (least, mean, u, v, far, way) in all.iter().take(12) {
        println!(
            "least {least:.3} mean {mean:.3} u {u:.5} v {v:.5} far {:.17} way {:.17},{:.17},{:.17}",
            far * unit,
            way[0],
            way[1],
            way[2]
        );
    }
    if one {
        let (_, _, _, _, far, way) = all[0];
        for k in 0..levels * 4 {
            let left = 0.5f64.powf(0.25 * k as f64);
            let eye = way.map(|x| x * far * (1.0 - left));
            let began = std::time::Instant::now();
            let p = pick(
                &rules,
                &Ask { place: place.clone(), eye, reach: 5e4, thin: 1.0 / f(10), least: 1e-2 * left, most: 80_000 },
            );
            println!(
                "{k} left {left:.2e} near {:.2} solids {} pieces {} thin {:.2e} {:?}",
                p.nearest / (far * left),
                p.solids.len(),
                p.pieces,
                p.thin,
                began.elapsed()
            );
        }
    }
}
