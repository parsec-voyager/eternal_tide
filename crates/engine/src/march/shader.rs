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
    /// How far a wave's own is over its lower end, or under its upper
    Wave(Node, usize),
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
                Op::Wave(..) => (0..2).for_each(|k| ask(Told::Wave(node, k))),
                Op::Under(_, b, _) => [Told::Signed(node), Told::At(node), Told::At(b)].into_iter().for_each(&mut ask),
                _ => {}
            }
        }
        // (the point itself last, on its own: only a point's last round by its offset asks for it)
        let point = told.len().div_ceil(4);
        told.resize(4 * point, Told::At(0));
        told.extend([0, 1, 2].into_iter().chain(formula.slept).map(Told::At));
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
            Told::Wave(node, k) => round.ends[node][k].float(),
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
            let xyz = ["x", "y", "z", "w"];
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
                Op::Under(a, b, is) => {
                    let under =
                        if plain { String::new() } else { format!("{} + ", self.layout.name(Told::Signed(node))) };
                    let other = format!("{} {} 0.5", whole(b), if is { ">" } else { "<" });
                    let own = format!("({under}n{a} < 0.0 && {other} ? 1.0 : 0.0)");
                    if plain { own } else { format!("{own} - {}", at(node)) }
                }
                Op::Turned(b) => {
                    let a = self.math.asked(b);
                    let turned = format!("({} > 0.5 ? -n{a} : n{a})", whole(b));
                    if plain {
                        turned
                    } else {
                        format!("{turned} - 2.0 * n{b} * {}", self.layout.name(Told::Signed(b)))
                    }
                }
                Op::Clamp(a, low, high) if plain => format!("clamp(n{a}, {}, {})", number(low), number(high)),
                Op::Clamp(a, ..) => {
                    let [off, down, up] = [0, 1, 2].map(|k| self.layout.name(Told::Clamp(node, k)));
                    before = format!("\tfloat s{node} = n{a} + {off};\n");
                    format!("clamp(s{node}, {down}, {up})")
                }
                Op::Wave(a, low, high) => {
                    // (steps::waved())
                    let wide = number(high - low);
                    let [over, under] = if plain {
                        before = format!("\tfloat s{node} = n{a} - {};\n", number(low));
                        [String::from("0.0"), wide.clone()]
                    } else {
                        let [over, under] = [0, 1].map(|k| self.layout.name(Told::Wave(node, k)));
                        before = format!("\tfloat s{node} = min({over}, {under}) < 0.0 ? -n{a} : n{a};\n");
                        [format!("abs({over})"), format!("abs({under})")]
                    };
                    writeln!(
                        before,
                        "\tfloat w{node} = max(min(s{node}, 2.0 * {under} - s{node}), -s{node} - 2.0 * {over});"
                    )
                    .unwrap();
                    writeln!(before, "\tif (w{node} < -{over} || w{node} > {under}) {{").unwrap();
                    writeln!(
                        before,
                        "\t\tw{node} = {wide} - abs(mod(s{node} + {over}, 2.0 * {wide}) - {wide}) - {over};\n\t}}"
                    )
                    .unwrap();
                    format!("w{node}{}", if plain { format!(" + {}", number(low)) } else { String::new() })
                }
            };
            writeln!(self.text, "{before}\tfloat n{node} = {value};").unwrap();
        }
    }
}

/// The function of one round: of an offset from the camera's round i, or (plain) of a point itself; by how much it
/// stretches there, what it adds to the point's color and, with cube (the list's [`steps::Cube`]), where it folds
fn round(formula: &Formula, layout: &Layout, plain: bool, cube: Option<&steps::Cube>) -> String {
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
            let at = if plain { String::from("d.xyz") } else { format!("(o{}.xyz + d.xyz)", layout.point) };
            format!("{} * {at}.x / max(length({at}), TINY)", number(AROUND))
        }
        Tone::Inside(within) => {
            let at = if plain { String::from("d.xyz") } else { format!("(o{}.xyz + d.xyz)", layout.point) };
            format!("length({at}) < {} ? {} : 0.0", number(within), number(HELD))
        }
        Tone::Grown(by) => format!("by > {} ? {} : 0.0", number(by), number(HELD)),
    };
    let out: Vec<String> =
        formula.out.iter().take(if formula.slept.is_some() { 4 } else { 3 }).map(|n| format!("n{n}")).collect();
    let by = if plain { String::new() } else { format!("{} + ", layout.at(&formula.math, formula.stretch)) };
    let head = format!("void {name}({first}inout POINT d, vec3 c, out float by, out float tone");
    let text = format!("{text}\tby = {by}n{};\n\ttone = {tone};\n\td = POINT({});\n", formula.stretch, out.join(", "));
    let Some(cube) = cube else { return format!("{head}) {{\n{text}}}\n") };
    // (where it folds, for march_arcs.gdshaderinc: steps::View::folds())
    let three = |of: &dyn Fn(usize) -> String| format!("vec3({}, {}, {})", of(0), of(1), of(2));
    let held = |k: usize| if plain { format!("n{}", cube.held[k]) } else { format!("s{}", cube.clamps[k]) };
    let end = |k: usize, end: usize| {
        let Op::Clamp(_, low, high) = formula.math.ops[cube.clamps[k]] else { unreachable!() };
        if plain { number([low, high][end]) } else { layout.name(Told::Clamp(cube.clamps[k], 1 + end)) }
    };
    let to = |k: usize| {
        let n = cube.folded[k];
        if plain { format!("n{n}") } else { format!("{} + n{n}", layout.at(&formula.math, n)) }
    };
    format!(
        "{head}, out Folds folds) {{\n{text}\tfolds = Folds({}, {}, {}, {}, {}, {}, {});\n}}\n\
         {head}) {{\n\tFolds folds;\n\t{name}({}d, c, by, tone, folds);\n}}\n",
        three(&held),
        three(&|k| end(k, 0)),
        three(&|k| end(k, 1)),
        three(&to),
        held(3),
        end(3, 0),
        end(3, 1),
        if plain { "" } else { "i, " },
    )
}

/// How far a settled point is from the nearest mark, as far out as it is ([`steps::Settling`])
fn settled(formula: &Formula, layout: &Layout) -> String {
    let head =
        "float far_out(vec3 z) {\n\treturn max(1.0, 0.5 * length(z) / WITHIN);\n}\n\nfloat settled_at(vec3 d) {\n";
    let Some(settling) = &formula.settling else { return format!("{head}\treturn 0.0;\n}}\n") };
    let mut lines = Lines { math: &settling.math, layout, text: String::from(head) };
    lines.write(true);
    let mut text = lines.text;
    let [x, y, z] = settling.out;
    writeln!(text, "\tvec3 z = vec3(n{x}, n{y}, n{z});\n\tvec3 to;\n\tfloat near = 1e30;").unwrap();
    for mark in &settling.marks {
        let [x, y, z] = mark.map(number);
        writeln!(text, "\tto = z - vec3({x}, {y}, {z});\n\tnear = min(near, dot(to, to));").unwrap();
    }
    text + "\treturn MARKED * sqrt(near) * far_out(d);\n}\n"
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

/// By which steps a shader's rays go, of a list that has two sorts of them ([`super::arcs`]): by balls, by arcs, or by
/// whichever its `most_short` says, which costs: what a ray by arcs holds takes half as many registers again as one by
/// balls, and a GPU gives every pixel of a shader as many as its dearest part needs, so it works at fewer of them at once.
/// The Mac flew a dive by balls at 83 frames a second in a shader that could do both, at 102 in one that can't (1 January
/// 2027).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sort {
    Balls,
    Arcs,
    Either,
}

/// The whole shader: march_steps.gdshaderinc about the list's own rounds
pub fn write(formula: &Formula, pass: Pass, sort: Sort) -> String {
    let layout = Layout::new(formula);
    let stride = layout.stride();
    let arcs = formula.cube.as_ref().filter(|_| sort != Sort::Balls);
    let left = if formula.power > 1.0 { "0.5 * r * log(r)" } else { "(r - WITHIN)" };
    let cube = formula.cube.as_ref();
    let numbers = [
        ("BAILOUT", formula.bailout),
        ("WITHIN", formula.within),
        ("TOLD", formula.told),
        ("PLAIN", formula.plain),
        ("NEARER", formula.nearer()),
        ("CLEAR", steps::CLEAR),
        ("CAREFUL", steps::CAREFUL),
        ("SETTLED", steps::SETTLED),
        ("MARKED", steps::MARKED),
        ("OUTSIDE", steps::OUTSIDE),
        ("SHARE", cube.map_or(0.0, |cube| cube.share)),
        ("AGAINST", cube.map_or(0.0, |cube| cube.against())),
        ("HALF", cube.map_or(0.0, |cube| cube.half)),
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
    writeln!(text, "const bool SETTLES = {};", formula.settling.is_some()).unwrap();
    writeln!(text, "const int MOST_AFTER = {MOST_AFTER};").unwrap();
    text += "// The camera's place in the fractal and how big the drawn world's unit is there; the rounds of its orbit handed\n\
             // over; and whether its first round is among them (a point far outside is told by the ball the fractal is in)\n\
             uniform vec3 at_camera;\nuniform float unit = 1.0;\nuniform int orbit_length = 1;\n\
             uniform bool from_first = false;\n";
    writeln!(text, "uniform vec4 orbit[{}];", stride * MOST_KEPT).unwrap();
    writeln!(text, "uniform vec4 splits[{}];\nuniform vec4 starts[{}];", 2 * MOST_SPLITS, 4 * MOST_STARTS).unwrap();
    // (whether a point's asleep goes with it: Step::Sleep)
    let (point, its, with) =
        if formula.slept.is_some() { ("vec4", "xyzw", "vec4(d, asleep)") } else { ("vec3", "xyz", "d") };
    writeln!(text, "#define POINT {point}\nPOINT point_of(vec3 d, float asleep) {{\n\treturn {with};\n}}").unwrap();
    writeln!(text, "POINT orbit_at(int i) {{\n\treturn orbit[{stride} * i + {}].{its};\n}}", layout.point).unwrap();
    writeln!(text, "float left(float r) {{\n\treturn {left};\n}}").unwrap();
    if let Some(cube) = arcs {
        // Where a round folds: the numbers that its box does, and the crease under and over each (as if folded, by their
        // distance from anything near); what they're folded to; the square its ball goes by, and that one's rims
        text += "#define FOLDS\nstruct Folds {\n\tvec3 at;\n\tvec3 low;\n\tvec3 high;\n\tvec3 to;\n\tfloat square;\n\tfloat inner;\n\t\
                 float outer;\n};\n";
        writeln!(text, "const float SIGN = {};", number(cube.by.signum())).unwrap();
        writeln!(text, "const float SQUARE = {};", number(1.0 / (cube.by.abs() * cube.outer))).unwrap();
        writeln!(text, "const float RIMS = {};", number(1.0 / (3.0 * cube.outer.sqrt()))).unwrap();
    }
    text += &round(formula, &layout, false, arcs);
    text += &round(formula, &layout, true, arcs);
    text += &settled(formula, &layout);
    text += "#include \"res://march_steps.gdshaderinc\"\n";
    if arcs.is_some() {
        text += "#include \"res://march_near.gdshaderinc\"\n";
        text += "#include \"res://march_arcs.gdshaderinc\"\n";
        text += if sort == Sort::Arcs {
            "#define ONLY_ARCS\n"
        } else {
            "// How many steps of a ray go by balls before it goes by arcs (the engine's march::arcs::Tried)\n\
             uniform int most_short = 0;\n"
        };
    }
    writeln!(text, "#include \"res://{}.gdshaderinc\"", pass.include()).unwrap();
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
    let start = |s: &steps::Start| [s.turn[0], s.turn[1], s.turn[2], [s.round as f64, s.stretch, s.tone, s.asleep]];
    Numbers {
        orbit: view.orbit.iter().flat_map(|round| layout.round(math, round)).collect(),
        splits: view.splits.iter().flat_map(sides).collect(),
        starts: view.starts.iter().flat_map(start).collect(),
        shells: view.shells.iter().map(|&s| [next(s), 0.0, 0.0, 0.0]).collect(),
    }
}
