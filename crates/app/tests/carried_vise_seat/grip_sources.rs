//! #9489, review of head 8cde626388: what a contact is (a flat, the line of a round side,
//! the corner of a block) does not depend on where the stock comes from. One table: each
//! kind of contact, in the stock as it was set, taken over uncut, after one facing cut and
//! after two, and the same after a save and an open. A faced bar of 18 mm said `only 0.927
//! mm`, and the same bar uncut said nothing.
//! Provenance: our own fixtures; the diameters are those of the review and inch sizes.

use super::super::one_rule::framed;
use super::super::own_stock::{VISE, own};
use super::grip_material::{mesh_from, placed_block, polar_prism};
use super::*;

/// Where the stock in the vise comes from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum From {
    /// The setup's own stock.
    Own,
    /// From the setup before, which cut nothing.
    Taken,
    /// From the setup before, which faced it.
    Cut,
    /// From the setup before, which faced it two times.
    CutTwice,
}

pub(super) const EACH: [From; 4] = [From::Own, From::Taken, From::Cut, From::CutTwice];

/// The height of each stock here, mm.
const TALL: f64 = 29.0;

/// `shape` in the vise of the last setup, which closes on it.
pub(super) fn held_in_a_vise(shape: &StockShape, mesh: Option<&Mesh>, from: From) -> World {
    let (world, mut h) = if from == From::Own {
        own(false)
    } else {
        bare(None, Some(AlignPreset::FlipX), RAW)
    };
    if let Some(mesh) = mesh {
        h.execute(&world, ImportModel::from_mesh("billet", mesh.clone()));
    }
    if from != From::Own {
        activate(&world, &mut h, "Setup1");
    }
    h.execute(&world, SetStock::new(&world, shape.clone(), Location::default()).expect("stock"));
    if matches!(from, From::Cut | From::CutTwice) {
        op(&world, &mut h, "Top", SrcRef::Stock, face(TALL - 0.4));
    }
    if from == From::CutTwice {
        op(&world, &mut h, "Top again", SrcRef::Stock, face(TALL - 0.8));
    }
    let setup = (from != From::Own).then_some("Setup2");
    if let Some(s) = setup {
        activate(&world, &mut h, s);
    }
    // The stock is the one that the row names, as tall as the cuts leave it.
    let stands = held_stock::standing(&world, setup).expect("known").expect("stock");
    let (all, cuts) = (stands.whole().expect("whole"), f64::from(from as u32).max(1.0) - 1.0);
    assert!(stands.is_own() == (from == From::Own) && near(all.max.z - all.min.z, TALL - 0.4 * cuts), "{from:?}: {all:?}");
    assert!(!near(all.max.x - all.min.x, 64.0), "{from:?}: the raw block: {all:?}");
    let p = vise::size("125 mm").expect("125 mm").half_open();
    h.execute(&world, InsertVise::new(&world, &p, setup, VisePlacement::FitStock).expect("vise"));
    world
}

/// What the seat check says of it: the words, each a warning on the vise.
pub(super) fn said(world: &World, case: &str) -> Vec<String> {
    let all = seat_check::findings(world);
    assert!(all.iter().all(|f| f.fixture == VISE && f.level == Level::Unchecked), "{case}: {all:?}");
    all.into_iter().map(|f| f.what).collect()
}

/// A model stock.
pub(super) fn model_stock() -> StockShape {
    StockShape::FromModel { source: "billet".into() }
}

/// Each source, as it is and after a save and an open, gives `words`; `None`: nothing.
fn each(shape: &StockShape, mesh: Option<&Mesh>, words: Option<&str>, case: &str) {
    of_each(&EACH, shape, mesh, words, case);
}

fn of_each(sources: &[From], shape: &StockShape, mesh: Option<&Mesh>, words: Option<&str>, case: &str) {
    let mut wrong = Vec::new();
    for &from in sources {
        let world = held_in_a_vise(shape, mesh, from);
        let opened = new_world();
        project::open(&opened, &project::save_text(&world).expect("saves")).expect("opens");
        for (w, how) in [(&world, "as made"), (&opened, "opened")] {
            let said = said(w, &format!("{case}, {from:?}, {how}"));
            let right = match words {
                None => said.is_empty(),
                Some(words) => said.len() == 1 && said[0].contains(words),
            };
            if !right {
                wrong.push(format!("{case}, {from:?}, {how}: {words:?} and not {said:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

fn boxes(all: &[(Point3, Point3)]) -> Mesh {
    Mesh::from_facets(all.iter().flat_map(|(a, b)| cube(*a, *b).facets.to_vec()).collect::<Vec<_>>())
}

/// `mesh`, turned by `deg` about Z and moved in Y.
pub(super) fn turned(mesh: &Mesh, deg: f64, dy: f64) -> Mesh {
    let (sin, cos) = deg.to_radians().sin_cos();
    let to = |q: Point3| Point3::new(q.x * cos - q.y * sin, q.x * sin + q.y * cos + dy, q.z);
    Mesh::from_facets(mesh.facets.iter().map(|t| Triangle::new(to(t.a), to(t.b), to(t.c))).collect::<Vec<_>>())
}

pub(super) fn round_bar(d: f64) -> StockShape {
    StockShape::Cylinder { diameter: d, height: TALL }
}

/// The corners of a round of `d` as a model with `n` facets, turned by `turn` of a facet.
pub(super) fn round_ring(d: f64, n: u32, turn: f64) -> Vec<(f64, f64)> {
    (0..n).map(|k| (360.0 / f64::from(n) * (f64::from(k) + turn), 0.5 * d)).collect()
}

/// A round of `d` as a model, with a corner at each jaw or a flat (`half`).
fn round_model(d: f64, half: bool) -> Mesh {
    polar_prism(&round_ring(d, 180, if half { 0.5 } else { 0.0 }), 0.0, TALL)
}

/// `ring` as a bar of 60 mm that lies along X, with its lowest point at Z 0.
pub(super) fn lying(ring: &[(f64, f64)]) -> Mesh {
    let up = polar_prism(ring, -30.0, 30.0);
    let low = up.facets.iter().flat_map(|t| [t.a, t.b, t.c]).map(|q| q.y).fold(f64::INFINITY, f64::min);
    let to = |q: Point3| Point3::new(q.z, q.x, q.y - low);
    Mesh::from_facets(up.facets.iter().map(|t| Triangle::new(to(t.a), to(t.b), to(t.c))).collect::<Vec<_>>())
}

/// A wide bar at one jaw and `leg` at the other one. `back`: the leg is at the back jaw.
fn legged(leg: &[Triangle], back: bool) -> Mesh {
    let p = Point3::new;
    let mut all = cube(p(-25.0, 20.0, 0.0), p(25.0, 26.86, TALL)).facets.to_vec();
    all.extend_from_slice(leg);
    let mesh = Mesh::from_facets(all);
    if back { turned(&mesh, 180.0, 0.0) } else { mesh }
}

/// A straight leg from the front jaw to the bar.
fn leg(lo: f64, hi: f64) -> Vec<Triangle> {
    cube(Point3::new(lo, -26.86, 0.0), Point3::new(hi, 21.0, TALL)).facets.to_vec()
}

#[test]
fn the_line_of_a_round_bar_is_no_small_grip_from_any_source() {
    // By hand: an upright round touches each jaw in a line, whatever its size.
    for d in [6.0, 8.0, 12.0, 18.0, 20.0, 22.0, 40.0] {
        each(&round_bar(d), None, None, &format!("{d} mm"));
    }
}

#[test]
fn the_line_of_a_round_bar_in_inches_is_no_small_grip_from_any_source() {
    for inch in [0.25, 0.5, 0.75, 0.875, 1.0] {
        each(&round_bar(25.4 * inch), None, None, &format!("{inch} in"));
    }
}

#[test]
fn a_round_model_is_no_small_grip_from_any_source() {
    for d in [6.0, 19.05, 21.0] {
        for half in [false, true] {
            each(&model_stock(), Some(&round_model(d, half)), None, &format!("model {d} mm, a flat at the jaw: {half}"));
        }
    }
}

#[test]
fn a_round_model_of_any_size_facets_and_turn_is_no_small_grip() {
    // By hand: each is a round bar that stands right in the vise. 0.5 of a facet: a flat is
    // at each jaw; 0: a corner. The first three are those of the review.
    let sweep = [(25.0, 48), (20.0, 64), (40.0, 36), (6.0, 24), (6.0, 36), (8.0, 36), (10.0, 48), (12.7, 48), (17.0, 60), (25.4, 90), (60.0, 180)];
    let mut wrong = Vec::new();
    for (d, n) in sweep {
        for turn in [0.0, 0.23, 0.48, 0.5] {
            for from in [From::Own, From::Cut] {
                let world = held_in_a_vise(&model_stock(), Some(&polar_prism(&round_ring(d, n, turn), 0.0, TALL)), from);
                let case = format!("{d} mm, {n} facets, turned {turn}, {from:?}");
                let said = said(&world, &case);
                if !said.is_empty() {
                    wrong.push(format!("{case}: {said:?}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{} wrong: {wrong:#?}", wrong.len());
}

#[test]
fn a_round_bar_that_lies_on_a_block_is_no_small_grip() {
    // The same round side, at a top.
    let mut wrong = Vec::new();
    for (d, n) in [(6.0, 24), (6.0, 36), (10.0, 48), (20.0, 64), (25.0, 48), (40.0, 90), (40.0, 360)] {
        for turn in [0.0, 0.23, 0.5] {
            let mut j = own(false);
            mesh_from(&mut j, "billet", lying(&round_ring(d, n, turn)));
            placed_block(&mut j, at(20.0, 0.0, -20.0));
            let said: Vec<String> = seat_check::findings(&j.0).into_iter().map(|f| f.what).filter(|w| w.contains("the part")).collect();
            if !said.is_empty() {
                wrong.push(format!("{d} mm, {n} facets, turned {turn}: {said:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{} wrong: {wrong:#?}", wrong.len());
}

#[test]
fn a_block_on_its_corners_is_no_small_grip_from_any_source() {
    // By hand: a corner touches in a line too. That a jaw meets an edge is another word.
    for (x, y, deg) in [(40.0, 40.0, 45.0), (30.0, 20.0, 30.0), (25.4, 12.7, 60.0), (60.0, 30.0, 5.0), (10.0, 8.0, 4.0), (50.8, 50.8, 80.0)] {
        let plain = boxes(&[(Point3::new(-0.5 * x, -0.5 * y, 0.0), Point3::new(0.5 * x, 0.5 * y, TALL))]);
        each(&model_stock(), Some(&turned(&plain, deg, 0.0)), None, &format!("{x} x {y} at {deg}"));
    }
}

#[test]
fn a_narrow_flat_leg_says_its_width_at_each_jaw_from_any_source() {
    // Each leg is wider than one cell of the carried stock (0.625 mm after this tool): a
    // narrower one is dropped before this check. `grip_edges` has those of an own stock.
    for back in [false, true] {
        for (lo, hi) in [(0.0, 0.7), (0.113, 0.813), (-7.3, -6.35), (3.0, 3.66)] {
            let words = format!("only {:.3} mm", hi - lo);
            each(&model_stock(), Some(&legged(&leg(lo, hi), back)), Some(&words), &format!("{lo} to {hi}, back: {back}"));
        }
        // 1.1 mm is over the limit.
        each(&model_stock(), Some(&legged(&leg(2.0, 3.1), back)), None, &format!("1.1 mm, back: {back}"));
    }
}

#[test]
fn a_thin_leg_that_is_round_or_stands_on_its_corner_is_a_small_grip_from_any_source() {
    // By hand: a round of 1.0 mm does not fit in a round of 0.6 mm, and no side of a square
    // of 0.6 mm is as long as the limit. Each is a small rest. The number is that of a film.
    // After a cut a cell is 0.625 mm: a thinner leg is dropped before this check, and the
    // vise closes on the bar alone.
    for (d, sources) in [(0.3, &EACH[..2]), (0.6, &EACH[..2]), (0.9, &EACH[..])] {
        let leg = |ring: &[(f64, f64)], r: f64| {
            let mut all = turned(&polar_prism(ring, 0.0, TALL), 0.0, r - 26.86).facets.to_vec();
            all.extend(cube(Point3::new(-0.45 * d, r - 26.86, 0.0), Point3::new(0.45 * d, 21.0, TALL)).facets.iter().copied());
            legged(&all, false)
        };
        let round: Vec<(f64, f64)> = (0..64).map(|k| (5.625 * f64::from(k), 0.5 * d)).collect();
        of_each(sources, &model_stock(), Some(&leg(&round, 0.5 * d)), Some("the grip is too small"), &format!("round {d} mm"));
        let r = d * std::f64::consts::FRAC_1_SQRT_2;
        let square = [(0.0, r), (90.0, r), (180.0, r), (270.0, r)];
        if d < 0.6 {
            continue; // An own stock has a cell of 0.45 mm, and the vise is held off the stock.
        }
        of_each(sources, &model_stock(), Some(&leg(&square, r)), Some("the grip is too small"), &format!("square {d} mm"));
    }
}

#[test]
fn a_flat_with_bevelled_corners_says_its_width_from_any_source() {
    // 0.6 mm at the jaw, 1.2 mm from 0.3 mm behind it on.
    let ring: Vec<(f64, f64)> = [(0.6, 0.0), (0.6, 0.6), (-0.6, 0.6), (-0.6, 0.0), (-0.3, -0.3), (0.3, -0.3)]
        .iter()
        .map(|&(x, y): &(f64, f64)| ((y - 0.2).atan2(x).to_degrees().rem_euclid(360.0), x.hypot(y - 0.2)))
        .collect();
    let mut ring = ring;
    ring.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut all = turned(&polar_prism(&ring, 0.0, TALL), 0.0, -26.86 + 0.5).facets.to_vec();
    all.extend(cube(Point3::new(-0.5, -26.0, 0.0), Point3::new(0.5, 21.0, TALL)).facets.iter().copied());
    each(&model_stock(), Some(&legged(&all, false)), Some("only 0.6"), "a bevelled leg");
}

#[test]
fn an_own_stock_on_its_edge_on_a_block_says_its_small_grip() {
    // A square bar of 20 mm over its corners lies on one edge, 20 mm of it on the block. The
    // word for a line is not said for an own stock, so the small grip is the only word.
    let mut j = own(false);
    let ring = [(0.0, 10.0), (90.0, 10.0), (180.0, 10.0), (270.0, 10.0)];
    mesh_from(&mut j, "billet", lying(&ring));
    let name = placed_block(&mut j, at(20.0, 0.0, -20.0));
    let said = of(&j.0, Level::Unchecked);
    assert!(said.len() == 1 && said[0].fixture == name && said[0].what.contains("only 0.040 mm"), "{:?}", seat_check::findings(&j.0));
}

#[test]
fn a_frame_that_is_cut_free_is_no_grip_of_a_vise_or_a_block() {
    // The part (X -30 to 30) is cut free from its frame, 10 mm of air all round. Steel that
    // has 0.5 mm of the part also meets the frame from X 40 on. The frame is not held.
    let (world, mut h) = framed(None, 0);
    let p = low_vise(12.0).with_opening(48.0);
    let to = at(29.5 + 0.5 * p.jaw_width, 24.0, 0.0);
    let cmd = InsertVise::new(&world, &p, Some("Setup2"), VisePlacement::At(to)).expect("vise");
    let name = cmd.name().to_owned();
    h.execute(&world, cmd);
    let said = of(&world, Level::Unchecked);
    assert!(said.iter().any(|f| f.fixture == name && f.what.contains("only 0.500 mm")), "{:?}", seat_check::findings(&world));

    let (world, mut h) = framed(None, 0);
    let name = put(&world, &mut h, &block(20.0), at(29.5 + 10.0, 0.0, -20.0));
    let said = of(&world, Level::Unchecked);
    assert!(said.iter().any(|f| f.fixture == name && f.what.contains("only 0.500 mm")), "{:?}", seat_check::findings(&world));
}
