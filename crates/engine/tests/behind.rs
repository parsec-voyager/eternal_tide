//! What's wholly behind big triangles near an eye ([`eternal_return_engine::behind`]): never anything that a ray from
//! anywhere the eye may be finds a way to, and what a wall plainly hides.

use eternal_return_engine::behind::{Eye, Screen, Sight, Walls};
use eternal_return_engine::closest::ray_triangle;

type V3 = [f64; 3];

const AHEAD: Eye = Eye {
    at: [0.0; 3],
    axes: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
    sides: [-1.0, 1.0, -0.8, 0.8],
    start: 0.05,
};

fn a_box(middle: V3, half: V3) -> [V3; 4] {
    let way = |k: usize| std::array::from_fn(|i| if i == k { 2.0 * half[k] } else { 0.0 });
    [std::array::from_fn(|k| middle[k] - half[k]), way(0), way(1), way(2)]
}

/// A flat wall at z across x and y, in so many squares each way, but for one of them
fn wall(z: f64, reach: f64, squares: usize, without: Option<(usize, usize)>) -> Vec<[V3; 3]> {
    let at = |i: usize| reach * (2.0 * i as f64 / squares as f64 - 1.0);
    let mut made = Vec::new();
    for x in 0..squares {
        for y in 0..squares {
            if without == Some((x, y)) {
                continue;
            }
            let [a, b, c, d] = [(x, y), (x + 1, y), (x + 1, y + 1), (x, y + 1)].map(|(x, y)| [at(x), at(y), z]);
            made.extend([[a, b, c], [a, c, d]]);
        }
    }
    made
}

#[test]
fn a_wall_hides_whats_behind_it() {
    let small = a_box([0.0, 0.0, -10.0], [1.0; 3]);
    let sees = |walls: Vec<[V3; 3]>, slack, of: [V3; 4]| Screen::new(AHEAD, &Walls::new(walls), slack).sees(&of, 0.0);
    assert_eq!(sees(vec![], 0.0, small), Sight::Seen, "nothing in front of it");
    // (of one square, and of many: they share their sides)
    for squares in [1, 7, 20] {
        assert_eq!(sees(wall(-2.0, 1.0, squares, None), 0.01, small), Sight::Behind, "a wall of {squares}");
    }
    assert_eq!(sees(wall(-12.0, 9.0, 1, None), 0.0, small), Sight::Seen, "a wall behind it");
    assert_eq!(sees(wall(-10.0, 9.0, 1, None), 0.0, small), Sight::Seen, "a wall through it");
    assert_eq!(sees(wall(-2.0, 1.0, 7, Some((3, 3))), 0.0, small), Sight::Seen, "a hole before it");
    assert_eq!(sees(wall(-2.0, 1.0, 7, Some((0, 0))), 0.01, small), Sight::Behind, "a hole beside it");
    // A wall that ends just past it as the eye sees it: hidden from there, not from a little to the side
    let narrow = 2.0 * 1.0 / 9.0 + 0.05;
    assert_eq!(sees(wall(-2.0, narrow, 1, None), 0.0, small), Sight::Behind);
    assert_eq!(sees(wall(-2.0, narrow, 1, None), 0.05, small), Sight::Seen, "an eye that may be a little off");
    // A wall before where the view starts isn't drawn, so nothing's behind it
    assert_eq!(sees(wall(-0.04, 1.0, 1, None), 0.0, small), Sight::Seen);
    // Round about the eye, and out of its view
    assert_eq!(sees(wall(-2.0, 1.0, 1, None), 0.0, a_box([0.0; 3], [20.0; 3])), Sight::Seen);
    assert_eq!(sees(vec![], 0.0, a_box([0.0, 0.0, 10.0], [1.0; 3])), Sight::Outside, "behind the eye");
    assert_eq!(sees(vec![], 0.0, a_box([50.0, 0.0, -10.0], [1.0; 3])), Sight::Outside, "far to the side");
}

#[test]
fn a_wall_never_hides_itself() {
    // Its own box, a hair behind it by the numbers' last digits, looked at squarely
    let own = a_box([0.0, 0.0, -2.0 - 1e-5], [0.5, 0.5, 0.0]);
    let screen = Screen::new(AHEAD, &Walls::new(wall(-2.0, 1.0, 1, None)), 0.0);
    assert_eq!(screen.sees(&own, 0.0), Sight::Behind);
    assert_eq!(screen.sees(&own, 4e-5), Sight::Seen);
    assert_eq!(screen.sees(&a_box([0.0, 0.0, -2.1], [0.5, 0.5, 0.0]), 4e-5), Sight::Behind);
    assert_eq!(screen.sees(&own, 3.0), Sight::Seen, "it may be anywhere up to the eye");
}

#[test]
fn an_eye_misses_whats_out_of_its_view() {
    let of = |middle: V3, reach: f64| {
        [[-reach, 0.0], [reach, 0.0], [0.0, reach]].map(|[x, y]| [middle[0] + x, middle[1] + y, middle[2]])
    };
    assert!(!AHEAD.misses(&of([0.0, 0.0, -5.0], 1.0)));
    assert!(!AHEAD.misses(&of([5.5, 0.0, -5.0], 1.0)), "partly in it");
    assert!(AHEAD.misses(&of([7.0, 0.0, -5.0], 1.0)), "to the right");
    assert!(AHEAD.misses(&of([0.0, -6.0, -5.0], 1.0)), "under it");
    assert!(AHEAD.misses(&of([0.0, 0.0, 5.0], 100.0)), "behind it");
    assert!(AHEAD.misses(&of([0.0, 0.0, -0.04], 100.0)), "before its start");
    assert!(!AHEAD.misses(&[[-9.0, 0.0, -1.0], [9.0, 0.0, -1.0], [0.0, 9.0, 1.0]]), "right across it");
}

#[test]
fn a_corner_of_two_walls_hides_too() {
    // Two walls that meet before the box, slanting back from there: each hides half of it
    let (up, down) = ([0.0, 3.0, -2.0], [0.0, -3.0, -2.0]);
    let (left, right) = ([-4.0, 0.0, -5.0], [4.0, 0.0, -5.0]);
    let walls = vec![[up, down, left], [up, right, down]];
    let small = a_box([0.0, 0.0, -20.0], [1.0; 3]);
    assert_eq!(Screen::new(AHEAD, &Walls::new(walls.clone()), 0.01).sees(&small, 0.0), Sight::Behind);
    assert_eq!(Screen::new(AHEAD, &Walls::new(walls[..1].to_vec()), 0.01).sees(&small, 0.0), Sight::Seen);
}

#[test]
fn nothing_hidden_can_be_seen() {
    let mut seed = 11u64;
    let mut random = || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 11) as f64 / (1u64 << 53) as f64
    };
    let mut hidden = 0;
    for round in 0..300 {
        // Some big triangles, half of them a bent sheet of many that share their sides, and boxes behind them
        let mut walls: Vec<[V3; 3]> = Vec::new();
        for _ in 0..3 {
            let middle = [2.0 * random() - 1.0, 2.0 * random() - 1.0, -1.0 - 2.0 * random()];
            let mut corner = || std::array::from_fn(|k| middle[k] + 3.0 * (random() - 0.5));
            walls.push([corner(), corner(), corner()]);
        }
        let squares = [5, 12, 40][round / 3 % 3];
        let (wide, bumps) = (2.5 / squares as f64, 0.6 / (squares as f64 / 5.0));
        let sheet: Vec<Vec<V3>> = (0..=squares)
            .map(|x| {
                let at = |i: usize| wide * i as f64 - 1.2;
                (0..=squares).map(|y| [at(x), at(y), -1.5 - bumps * random()]).collect()
            })
            .collect();
        for x in 0..squares {
            for y in 0..squares {
                if random() > 0.5 / (squares * squares) as f64 * 5.0 {
                    walls.push([sheet[x][y], sheet[x + 1][y], sheet[x + 1][y + 1]]);
                    walls.push([sheet[x][y], sheet[x + 1][y + 1], sheet[x][y + 1]]);
                }
            }
        }
        let slack = [0.0, 0.01, 0.05][round % 3];
        let screen = Screen::new(AHEAD, &Walls::new(walls.clone()), slack);
        for _ in 0..40 {
            let ahead = 2.0 + 10.0 * random();
            let middle = [1.6 * ahead * (random() - 0.5), 1.6 * ahead * (random() - 0.5), -ahead];
            let half = [0.02 + random() * 0.5, 0.02 + random() * 0.5, 0.02 + random() * 0.5];
            if screen.sees(&a_box(middle, half), 0.0) != Sight::Behind {
                continue;
            }
            hidden += 1;
            for _ in 0..60 {
                let to: V3 = std::array::from_fn(|k| middle[k] + half[k] * (2.0 * random() - 1.0));
                let off: V3 = std::array::from_fn(|_| 2.0 * random() - 1.0);
                let long = off.iter().map(|x| x * x).sum::<f64>().sqrt();
                let eye = off.map(|x| x / long * slack);
                let way: V3 = std::array::from_fn(|k| to[k] - eye[k]);
                let blocked = walls.iter().any(|t| ray_triangle(eye, way, t[0], t[1], t[2]).is_some_and(|at| at < 1.0));
                // (what's out of the view shows no more than what's hidden)
                let out = (0..2).any(|k| (way[k] / way[2]).abs() > [1.0, 0.8][k]);
                assert!(blocked || out, "round {round}: {to:?} seen from {eye:?}");
            }
        }
    }
    assert!(hidden > 500, "enough of them hidden to tell: {hidden}");
}
