//! #9675, #9642: drawings in which a closed ring stands in a contour that is not closed, for the
//! 2D Contour, 2D Chamfer, Plasma Profile and Laser Profile suites. The nesting reads each such
//! hole as an outside, or each such island as an inside. The ring is on the layer `ring`.
//! Provenance: our own made-up drawings in public ASCII DXF group codes, after the two issues and
//! the reviews of #9707; no drawing of another person is used.

#![allow(dead_code)] // each test binary uses part of the drawings

use camcraft_app::geometry::sketch_chains::{ClosedChain, LoopRole};
use camcraft_app::operation::{ChainOverride, ChainSide};
use flecs_ecs::prelude::World;

/// A row for each closed chain of `profile` with the side that its nesting gives: what a person
/// states in a good drawing with an open line, where Auto asks.
pub fn stated_sides(world: &World, profile: &str) -> Vec<ChainOverride> {
    let (_, sketch) = camcraft_app::sketch::find(world, profile).expect("the profile");
    let side = |c: &ClosedChain| {
        if c.nesting.as_ref().expect("a sure nesting").role == LoopRole::Outer { ChainSide::Outside } else { ChainSide::Inside }
    };
    let row = |c: &ClosedChain| ChainOverride { entity: profile.into(), chain: c.id, side: Some(side(c)), reverse: false };
    sketch.data.chains().closed.iter().map(row).collect()
}

/// One drawing in millimetres.
pub struct Job {
    pub tag: &'static str,
    /// The drawing with an open contour.
    pub open: String,
    /// The same outlines, closed, and without the lines that are no outline.
    pub closed: String,
    /// The ring: its centre and its radius.
    pub ring: [f64; 3],
    /// The ring is a hole: it is cut inside. If not, it is an island that is cut outside.
    pub hole: bool,
}

pub fn lines(layer: &str, all: &[[f64; 4]]) -> String {
    all.iter().map(|[x, y, u, v]| format!("0\nLINE\n8\n{layer}\n10\n{x}\n20\n{y}\n11\n{u}\n21\n{v}\n")).collect()
}

pub fn circle(layer: &str, [x, y, r]: [f64; 3]) -> String {
    format!("0\nCIRCLE\n8\n{layer}\n10\n{x}\n20\n{y}\n40\n{r}\n")
}

pub fn drawing(entities: &str) -> String {
    format!("0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n{entities}0\nENDSEC\n0\nEOF\n")
}

/// The four sides from (`x`, `y`) to (`u`, `v`), which stop `gap` before each corner; a gap below
/// zero goes past it.
pub fn sides(layer: &str, [x, y, u, v]: [f64; 4], gap: f64) -> String {
    let g = gap;
    lines(layer, &[[x + g, y, u - g, y], [u, y + g, u, v - g], [u - g, v, x + g, v], [x, v - g, x, y + g]])
}

/// A HATCH on `layer` whose boundary is the rectangle from (`x`, `y`) to (`u`, `v`).
pub fn hatch(layer: &str, [x, y, u, v]: [f64; 4]) -> String {
    format!(
        "0\nHATCH\n8\n{layer}\n10\n0\n20\n0\n30\n0\n2\nSOLID\n70\n1\n71\n0\n91\n1\n92\n3\n72\n0\n73\n1\n93\n4\n\
         10\n{x}\n20\n{y}\n10\n{u}\n20\n{y}\n10\n{u}\n20\n{v}\n10\n{x}\n20\n{v}\n97\n0\n75\n0\n76\n1\n98\n0\n"
    )
}

/// #10168: a plate whose outline is only a HATCH, with its hole. `closed` has the outline in
/// lines too, with the same HATCH as its section fill.
pub fn hatch_only() -> Job {
    let (plate, ring) = ([0.0, 0.0, 100.0, 60.0], [50.0, 30.0, 8.0]);
    let part = hatch("fill", plate) + &circle("ring", ring);
    Job { tag: "hatch-only", open: drawing(&part), closed: drawing(&(part.clone() + &sides("outer", plate, 0.0))), ring, hole: true }
}

/// The two lines of a cross of half length `half` at (`x`, `y`).
fn cross([x, y]: [f64; 2], half: f64) -> String {
    lines("marks", &[[x - half, y, x + half, y], [x, y - half, x, y + half]])
}

/// Review 6555076744 of #9707: an island in a window whose sides stop `gap` before each corner,
/// each side with a mark of its own length across its middle. Beside the plate stands a sheet of
/// `n` x `n` holes whose outline is in `4 * pieces` equal pieces, with one gap of 0.5 mm. The
/// proofs that the earlier heads read had a limit of steps, and such a sheet went past it.
pub fn beside_a_large_sheet(tag: &'static str, gap: f64, n: u32, pieces: u32) -> Job {
    let (plate, window) = ([10.0, 10.0, 140.0, 140.0], [45.0, 45.0, 105.0, 105.0]);
    let ring = [90.0, 90.0, 5.0];
    let half = 30.0 - gap;
    let marks = lines("marks", &[
        [75.0, 45.0 - half, 75.0, 45.0 + half], [75.0, 105.0 - half, 75.0, 105.0 + half],
        [45.0 - half, 75.0, 45.0 + half, 75.0], [105.0 - half, 75.0, 105.0 + half, 75.0],
    ]);
    let size = 20.0 * f64::from(n);
    let holes: String = (0..n * n).map(|i| circle("holes", [200.0 + 20.0 * f64::from(i % n), 10.0 + 20.0 * f64::from(i / n), 5.0])).collect();
    let step = size / f64::from(pieces);
    let at = |side: u32, i: u32| {
        let along = f64::from(i) * step;
        let (x, y) = [(along, 0.0), (size, along), (size - along, size), (0.0, size - along)][side as usize];
        [190.0 + x, y]
    };
    let outline: String = (0..4 * pieces)
        .map(|k| {
            let ([x, y], [u, v]) = (at(k / pieces, k % pieces), at(k / pieces, k % pieces + 1));
            // The first piece starts late: the one gap.
            lines("sheet", &[[if k == 0 { x + 0.5 } else { x }, y, u, v]])
        })
        .collect();
    let part = sides("outer", plate, 0.0) + &circle("ring", ring);
    Job {
        tag,
        open: drawing(&(part.clone() + &sides("window", window, gap) + &marks + &holes + &outline)),
        closed: drawing(&(part + &sides("window", window, 0.0))),
        ring,
        hole: false,
    }
}

/// Review 6555423074 of #9707: an island in a window of eight sides, with one corner whose
/// two sides stop `met` / 2 before it. The sides stop `gap` before each other corner. With `marks`, each side has a
/// mark of its own length across its middle.
pub fn eight_sides(tag: &'static str, met: f64, gap: f64, marks: bool) -> Job {
    let corner = |i: usize| (i as f64 * 45.0).to_radians().sin_cos();
    let side = |i: usize, start: f64, end: f64| {
        let ((ys, xs), (ye, xe)) = (corner(i), corner(i + 1));
        let ([a, b], [c, d]) = ([40.0 * xs, 40.0 * ys], [40.0 * xe, 40.0 * ye]);
        let len = (c - a).hypot(d - b);
        let (dx, dy) = ((c - a) / len, (d - b) / len);
        [a + dx * start, b + dy * start, c - dx * end, d - dy * end]
    };
    let ends = |i: usize| if i % 8 == 1 { met / 2.0 } else { gap };
    let open: Vec<_> = (0..8).map(|i| side(i, ends(i), ends(i + 1))).collect();
    let across = |[a, b, c, d]: [f64; 4]| {
        let (x, y, dx, dy) = ((a + c) / 2.0, (b + d) / 2.0, (c - a) / 2.0, (d - b) / 2.0);
        [x - dy, y + dx, x + dy, y - dx]
    };
    let across: Vec<_> = open.iter().copied().map(across).collect();
    let closed: Vec<_> = (0..8).map(|i| side(i, 0.0, 0.0)).collect();
    let ring = [-21.213, 21.213, 4.0];
    let part = sides("outer", [-75.0, -75.0, 75.0, 75.0], 0.0) + &circle("ring", ring);
    Job {
        tag,
        open: drawing(&(part.clone() + &lines("window", &open) + &lines("marks", if marks { &across } else { &[] }))),
        closed: drawing(&(part + &lines("window", &closed))),
        ring,
        hole: false,
    }
}

/// The two drawings with a corner that is met, and the one whose ends stand 3 mm apart.
pub fn met_corners() -> [Job; 3] {
    [
        eight_sides("met-0", 0.0, 4.0, true), eight_sides("met-2", 2.0, 4.0, true),
        // Two ends that stop `g` before a corner of 135 degrees stand 2 g sin(67.5 degrees) apart.
        eight_sides("ends-3", 3.0 / 67.5_f64.to_radians().sin(), 1.5 / 67.5_f64.to_radians().sin(), true),
    ]
}

/// The jobs of the two issues, and the forms of a broken outline that the earlier reviews found.
pub fn broken() -> Vec<Job> {
    let (plate, window) = ([0.0, 0.0, 120.0, 90.0], [20.0, 20.0, 100.0, 70.0]);
    let island = [60.0, 45.0, 10.0];
    let outer = sides("outer", plate, 0.0);
    let job = |tag, open: String, closed: String, ring, hole| {
        let ring_of = circle("ring", ring);
        Job { tag, open: drawing(&(open + &ring_of)), closed: drawing(&(closed + &ring_of)), ring, hole }
    };
    let framed = |tag, gap| job(tag, outer.clone() + &sides("window", window, gap), outer.clone() + &sides("window", window, 0.0), island, false);
    let three = [[10.0, 10.0, 110.0, 10.0], [10.0, 10.0, 60.0, 80.0], [60.0, 80.0, 110.0, 10.0]];
    let small = [0.0, 0.0, 100.0, 60.0];
    let hole = [50.0, 30.0, 8.0];
    let whole = sides("window", small, 0.0);
    let arc = |from: i32| format!("0\nARC\n8\nwindow\n10\n60\n20\n60\n40\n50\n50\n{from}\n51\n{}\n", from + 180);
    let halves = lines("window", &[[0.0, 0.0, 100.0, 0.0], [0.0, 0.0, 0.0, 60.0]]);
    // A plate with a notch at its corner, of which the notch is lost.
    let notch = [[0.0, 0.0, 100.0, 0.0], [100.0, 0.0, 100.0, 40.0], [80.0, 60.0, 0.0, 60.0], [0.0, 60.0, 0.0, 0.0]];
    let cut_off = lines("window", &[[100.0, 40.0, 80.0, 40.0], [80.0, 40.0, 80.0, 60.0]]);
    vec![
        framed("corners-0.4", 0.4),
        framed("corners-5", 5.0),
        framed("corners-20", 20.0),
        framed("past-corners", -5.0),
        job("lost-side", outer.clone() + &lines("window", &three[..2]), outer.clone() + &lines("window", &three), [50.0, 32.0, 8.0], false),
        job("fillets", sides("window", small, 10.0) + &circle("side", [50.0, 0.0, 6.0]), whole.clone(), hole, true),
        job("half-round", arc(180), arc(180) + &arc(0), [60.0, 80.0, 8.0], true),
        job("half-sides", halves.clone(), whole.clone(), [60.0, 35.0, 8.0], true),
        job("one-side", lines("window", &[[0.0, 0.0, 100.0, 0.0]]), whole, hole, true),
        job("notch", lines("window", &notch), lines("window", &notch) + &cut_off, hole, true),
    ]
}

/// Good drawings with a line that is no outline. No reading of the lines can tell each of them
/// from a side, so they ask too.
pub fn good_with_lines() -> Vec<Job> {
    let (small, hole) = ([0.0, 0.0, 100.0, 60.0], [50.0, 30.0, 8.0]);
    let whole = sides("window", small, 0.0) + &circle("ring", hole);
    let job = |tag, more: String| Job { tag, open: drawing(&(whole.clone() + &more)), closed: drawing(&whole), ring: hole, hole: true };
    vec![
        job("centre-marks", cross([50.0, 30.0], 12.0)),
        job("bend-line", lines("marks", &[[20.0, 0.0, 20.0, 60.0]])),
        job("line-beside", lines("marks", &[[0.0, 80.0, 100.0, 80.0]])),
    ]
}

/// The plate of [`mixed`], and its rings: the layer, the circle, and if it is a hole. The ring that
/// is no hole is an island that stays in the third hole.
pub const PLATE: [f64; 4] = [20.0, 20.0, 140.0, 100.0];
pub const RINGS: [(&str, [f64; 3], bool); 4] = [
    ("holes", [40.0, 60.0, 8.0], true),
    ("holes", [120.0, 60.0, 9.0], true),
    ("holes", [80.0, 60.0, 14.0], true),
    ("stays", [80.0, 60.0, 5.0], false),
];

/// A job that needs both sides: the plate on the layer `cut`, its holes on `holes`, the island on
/// `stays`. `mark` adds an engraving line, and `frame` a closed frame round all.
pub fn mixed(mark: bool, frame: bool) -> String {
    let rings: String = RINGS.iter().map(|(layer, c, _)| circle(layer, *c)).collect();
    let mark = lines("mark", if mark { &[[30.0, 90.0, 70.0, 90.0]] } else { &[] });
    let frame = if frame { sides("frame", [2.0, 2.0, 290.0, 230.0], 0.0) } else { String::new() };
    drawing(&(sides("cut", PLATE, 0.0) + &rings + &mark + &frame))
}

/// What the text of each cut says about a closed frame.
pub const FRAME: &str = "A closed frame round the part turns the sides round: take each line of it out of the drawing";

/// How far the points of `cut` stand outside their contour of [`mixed`], less than `near` away: for
/// each ring, then for the plate. A value below zero is inside. A contour that nothing is near to has none.
pub fn stands(cut: &[[f64; 2]], near: f64) -> [Option<f64>; 5] {
    let [x0, y0, x1, y1] = PLATE;
    let plate = |[x, y]: [f64; 2]| {
        let (dx, dy) = ((x0 - x).max(x - x1), (y0 - y).max(y - y1));
        if dx > 0.0 && dy > 0.0 { dx.hypot(dy) } else { dx.max(dy) }
    };
    let mean = |off: &dyn Fn([f64; 2]) -> f64| {
        let all: Vec<f64> = cut.iter().map(|p| off(*p)).filter(|d| d.abs() < near).collect();
        (!all.is_empty()).then(|| all.iter().sum::<f64>() / all.len() as f64)
    };
    let ring = |i: usize| {
        let [cx, cy, r] = RINGS[i].1;
        mean(&move |[x, y]| (x - cx).hypot(y - cy) - r)
    };
    [ring(0), ring(1), ring(2), ring(3), mean(&plate)]
}
