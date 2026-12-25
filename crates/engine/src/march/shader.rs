//! The shader of a list of steps ([`super::steps`]), written out from its arithmetic: only the operations that the list
//! has, each a line of GLSL by the same rule [`Math`] works it out by in Rust, and only the numbers of the camera's orbit
//! that those rules ask for.

use super::steps::{AROUND, Formula, HELD, MOST_AFTER, MOST_KEPT, MOST_SPLITS, Math, Next, Node, Op, Round, Tone};
use super::{SHELLS, steps};
use std::fmt::Write;

/// A number of the camera's orbit an offset's rule asks for: an operation's own, or one of a clamp's three
#[derive(Clone, Copy, Debug, PartialEq)]
enum Told {
    At(Node),
    /// What an absolute value is taken of, as exactly as its distance from 0 is known
    Signed(Node),
    Clamp(Node, usize),
}

/// How a round of the camera's orbit is handed to the shader: which numbers, in which order; the point itself is the vec4
/// at `point`
#[derive(Clone, Debug)]
pub struct Layout {
    told: Vec<Told>,
    point: usize,
}

/// An operation whose number is a multiple of another's: that one, and how many times it
fn multiple(math: &Math, mut node: Node) -> (Node, f64) {
    let mut by = 1.0;
    while let Op::Times(a, x) = math.ops[node] {
        (node, by) = (a, by * x);
    }
    (node, by)
}

impl Layout {
    pub fn new(formula: &Formula) -> Layout {
        let math = &formula.math;
        let mut told = Vec::new();
        let mut ask = |t: Told| {
            let t = if let Told::At(node) = t { Told::At(multiple(math, node).0) } else { t };
            // (a constant is written out where it's used)
            if !told.contains(&t) && !matches!(t, Told::At(node) if matches!(math.ops[node], Op::Of(_))) {
                told.push(t);
            }
        };
        ask(Told::At(formula.stretch));
        for (node, op) in math.ops.iter().enumerate() {
            match *op {
                Op::Mul(a, b) => {
                    ask(Told::At(a));
                    ask(Told::At(b));
                }
                Op::Over(a, b) => {
                    ask(Told::At(node));
                    if math.constant_over(a, b).is_none() {
                        ask(Told::At(b));
                    }
                }
                Op::Root(_) => ask(Told::At(node)),
                Op::Abs(_) => ask(Told::Signed(node)),
                Op::Clamp(..) => (0..3).for_each(|k| ask(Told::Clamp(node, k))),
                _ => {}
            }
        }
        // (the point itself last, on its own: only a point's last round by its offset asks for it)
        let point = told.len().div_ceil(4);
        told.resize(4 * point, Told::At(0));
        told.extend([0, 1, 2].map(Told::At));
        Layout { told, point }
    }

    /// The vec4s a round takes
    pub fn stride(&self) -> usize {
        self.told.len().div_ceil(4)
    }

    /// A round's numbers
    pub fn round(&self, math: &Math, round: &Round) -> Vec<[f64; 4]> {
        let numbers = self.told.iter().map(|told| match *told {
            Told::At(node) => round.at[node],
            Told::Signed(node) => round.ends[node][0].float(),
            Told::Clamp(node, k) => {
                let Op::Clamp(_, low, high) = math.ops[node] else { unreachable!() };
                round.clamp(node, high - low)[k]
            }
        });
        let numbers: Vec<f64> = numbers.collect();
        let four = |c: &[f64]| std::array::from_fn(|k| c.get(k).copied().unwrap_or(0.0));
        numbers.chunks(4).map(four).collect()
    }

    /// An operation's own number at the orbit's round, in the shader
    fn at(&self, math: &Math, node: Node) -> String {
        let (of, by) = multiple(math, node);
        match math.ops[of] {
            Op::Of(x) => number(by * x),
            _ if by == 1.0 => self.name(Told::At(of)),
            _ => format!("{} * {}", number(by), self.name(Told::At(of))),
        }
    }

    /// The name of one in the shader
    fn name(&self, told: Told) -> String {
        let at = self.told.iter().position(|t| *t == told).expect("asked for");
        format!("o{}.{}", at / 4, ["x", "y", "z", "w"][at % 4])
    }
}

/// A number as GLSL has it
fn number(x: f64) -> String {
    let text = format!("{:?}", x as f32);
    if text.contains(['.', 'e']) { text } else { format!("{text}.0") }
}

/// One operation after another as GLSL: each operation's number by its name (n<node>)
struct Lines<'a> {
    math: &'a Math,
    layout: &'a Layout,
    text: String,
}

impl Lines<'_> {
    /// The offsets from the camera's orbit (Math::apart()), or with plain the numbers themselves (Math::plainly())
    fn write(&mut self, plain: bool) {
        for (node, op) in self.math.ops.iter().enumerate() {
            let at = |a: Node| self.layout.at(self.math, a);
            // (a number itself at the point)
            let whole = |a: Node| if plain { format!("n{a}") } else { format!("({} + n{a})", at(a)) };
            let xyz = ["x", "y", "z"];
            let mut before = String::new();
            let value = match *op {
                Op::Z(k) => format!("d.{}", xyz[k]),
                Op::C(k) => format!("c.{}", xyz[k]),
                Op::Of(x) => number(if plain { x } else { 0.0 }),
                Op::Add(a, b) => format!("n{a} + n{b}"),
                Op::Sub(a, b) => format!("n{a} - n{b}"),
                Op::Mul(a, b) if plain => format!("n{a} * n{b}"),
                Op::Mul(a, b) if a == b => format!("n{a} * (2.0 * {} + n{a})", at(a)),
                Op::Mul(a, b) => format!("{} * n{b} + n{a} * ({} + n{b})", at(a), at(b)),
                Op::Times(a, x) => format!("{} * n{a}", number(x)),
                Op::Plus(a, x) if plain => format!("n{a} + {}", number(x)),
                Op::Plus(a, _) => format!("n{a}"),
                Op::Over(a, b) if plain && self.math.never_0(b) => format!("n{a} / n{b}"),
                Op::Over(a, b) if plain => format!("n{b} == 0.0 ? n{a} : n{a} / n{b}"),
                Op::Over(a, b) => {
                    let q = at(node);
                    if let Some(x) = self.math.constant_over(a, b) {
                        format!("-{q} * {q} * n{b} / ({} + {q} * n{b})", number(x))
                    } else {
                        let own = if matches!(self.math.ops[a], Op::Of(_)) { "" } else { &format!("n{a} ") };
                        format!("{0} == 0.0 ? 0.0 : ({own}- {q} * n{b}) / {0}", whole(b))
                    }
                }
                Op::Root(a) if plain => format!("sqrt(max(n{a}, 0.0))"),
                Op::Root(a) => {
                    let r = at(node);
                    format!("n{a} / max({r} + sqrt(max({r} * {r} + n{a}, 0.0)), TINY)")
                }
                Op::Abs(a) if plain => format!("abs(n{a})"),
                Op::Abs(a) => {
                    let s = self.layout.name(Told::Signed(node));
                    before = format!("\tfloat s{node} = {s} < 0.0 ? -n{a} : n{a};\n");
                    format!("max(s{node}, -s{node} - 2.0 * abs({s}))")
                }
                Op::Clamp(a, low, high) if plain => format!("clamp(n{a}, {}, {})", number(low), number(high)),
                Op::Clamp(a, ..) => {
                    let [off, down, up] = [0, 1, 2].map(|k| self.layout.name(Told::Clamp(node, k)));
                    before = format!("\tfloat s{node} = n{a} + {off};\n");
                    format!("clamp(s{node}, {down}, {up})")
                }
            };
            writeln!(self.text, "{before}\tfloat n{node} = {value};").unwrap();
        }
    }
}

/// The function of one round: of an offset from the camera's round i, or (plain) of a point itself; by how much it
/// stretches there, and what it adds to the point's color
fn round(formula: &Formula, layout: &Layout, plain: bool) -> String {
    let mut lines = Lines { math: &formula.math, layout, text: String::new() };
    let (name, first) = if plain { ("round_plain", "") } else { ("round_from", "int i, ") };
    if !plain {
        for k in 0..layout.stride() {
            writeln!(lines.text, "\tvec4 o{k} = orbit[{} * i + {k}];", layout.stride()).unwrap();
        }
    }
    lines.write(plain);
    let text = lines.text;
    let tone = match formula.tone {
        Tone::Held(node) => {
            let Op::Clamp(a, low, _) = formula.math.ops[node] else { unreachable!() };
            let low = if plain { number(low) } else { layout.name(Told::Clamp(node, 1)) };
            format!("{} <= {low} ? {} : 0.0", if plain { format!("n{a}") } else { format!("s{node}") }, number(HELD))
        }
        Tone::Around => {
            let at = if plain { String::from("d") } else { format!("(o{}.xyz + d)", layout.point) };
            format!("{} * {at}.x / max(length({at}), TINY)", number(AROUND))
        }
    };
    let [x, y, z] = formula.out;
    let by = if plain { String::new() } else { format!("{} + ", layout.at(&formula.math, formula.stretch)) };
    format!(
        "void {name}({first}inout vec3 d, vec3 c, out float by, out float tone) {{\n{text}\tby = {by}n{};\n\ttone = {tone};\n\t\
         d = vec3(n{x}, n{y}, n{z});\n}}\n",
        formula.stretch
    )
}

/// What a fractal's shader draws: over the view itself, into a picture of its own first, or that picture's first pass
/// (march_bulb.gdshader, march_bulb_low.gdshader and march_bulb_first.gdshader are the bulb's)
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pass {
    Main,
    Low,
    First,
}

impl Pass {
    /// Its fragment(), a file of the game's
    fn include(self) -> &'static str {
        match self {
            Pass::Main => "march_main",
            Pass::Low => "march_low",
            Pass::First => "march_first",
        }
    }
}

/// The whole shader: march_steps.gdshaderinc about the list's own rounds
pub fn write(formula: &Formula, pass: Pass) -> String {
    let layout = Layout::new(formula);
    let stride = layout.stride();
    let left = if formula.power > 1.0 { "0.5 * r * log(r)" } else { "(r - WITHIN)" };
    let cube = formula.cube.unwrap_or(steps::Cube { share: 0.0, half: 0.0 });
    let numbers = [
        ("BAILOUT", formula.bailout),
        ("WITHIN", formula.within),
        ("TOLD", formula.told),
        ("PLAIN", formula.plain),
        ("NEARER", formula.nearer()),
        ("CLEAR", steps::CLEAR),
        ("CAREFUL", steps::CAREFUL),
        ("SHARE", cube.share),
        ("HALF", cube.half),
        ("GROWN", formula.adds as u8 as f64),
    ];
    let mut text = String::from(if pass != Pass::Main {
        "shader_type canvas_item;\nrender_mode unshaded, blend_disabled;\n"
    } else {
        "shader_type spatial;\nrender_mode unshaded, cull_disabled, depth_draw_never, fog_disabled, shadows_disabled;\n"
    });
    text += "#include \"res://march_head.gdshaderinc\"\n";
    for (name, value) in numbers {
        writeln!(text, "const float {name} = {};", number(value)).unwrap();
    }
    writeln!(text, "const bool GROWS = {};\nconst bool CUBED = {};", formula.grows(), formula.cube.is_some()).unwrap();
    writeln!(text, "const int MOST_AFTER = {MOST_AFTER};").unwrap();
    text += "// The camera's place in the fractal and how big the drawn world's unit is there; the rounds of its orbit handed\n\
             // over; and whether its first round is among them (a point far outside is told by the ball the fractal is in)\n\
             uniform vec3 at_camera;\nuniform float unit = 1.0;\nuniform int orbit_length = 1;\n\
             uniform bool from_first = false;\n";
    writeln!(text, "uniform vec4 orbit[{}];", stride * MOST_KEPT).unwrap();
    writeln!(text, "uniform vec4 splits[{}];\nuniform vec4 starts[{}];", 2 * MOST_SPLITS, 4 * MOST_STARTS).unwrap();
    writeln!(text, "vec3 orbit_at(int i) {{\n\treturn orbit[{stride} * i + {}].xyz;\n}}", layout.point).unwrap();
    writeln!(text, "float left(float r) {{\n\treturn {left};\n}}").unwrap();
    text += &round(formula, &layout, false);
    text += &round(formula, &layout, true);
    let main = pass.include();
    writeln!(text, "#include \"res://march_steps.gdshaderinc\"\n#include \"res://{main}.gdshaderinc\"").unwrap();
    text
}

/// The most starts a view has: a ball's each and one more a cut
pub const MOST_STARTS: usize = SHELLS + MOST_SPLITS;

/// A view's numbers for the shader: the camera's orbit; the cuts, two vec4s each (the plane, then where its two sides go
/// on); the starts, four each (the offset's rows, then the round, the stretch and the color); the balls' first. Where one
/// goes on: a start's index, or -1 less a cut's.
pub struct Numbers {
    pub orbit: Vec<[f64; 4]>,
    pub splits: Vec<[f64; 4]>,
    pub starts: Vec<[f64; 4]>,
    pub shells: Vec<[f64; 4]>,
}

pub fn numbers(view: &steps::View, layout: &Layout) -> Numbers {
    let next = |next: Next| match next {
        Next::Start(at) => at as f64,
        Next::Split(at) => -1.0 - at as f64,
    };
    let math = &view.formula.math;
    let sides = |s: &steps::Split| [s.cut, [next(s.sides[0]), next(s.sides[1]), 0.0, 0.0]];
    let start = |s: &steps::Start| [s.turn[0], s.turn[1], s.turn[2], [s.round as f64, s.stretch, s.tone, 0.0]];
    Numbers {
        orbit: view.orbit.iter().flat_map(|round| layout.round(math, round)).collect(),
        splits: view.splits.iter().flat_map(sides).collect(),
        starts: view.starts.iter().flat_map(start).collect(),
        shells: view.shells.iter().map(|&s| [next(s), 0.0, 0.0, 0.0]).collect(),
    }
}
