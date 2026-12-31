//! #8072: the note of a 3D Finish with a stock to leave, on ground that
//! takes the ball and not the ball with that stock around it. What the user
//! reads: the place, the amount and their unit. A slot that the pass stays
//! out of is named on its floor, by each pattern that would cut it. The
//! area of the operation and its filled openings are read as the pass reads
//! them. A lid is no ground to name, and a turned frame is said.
//!
//! Provenance: our own parts (plates with a closed slot, a bore, two open
//! slots); no vendor material, no user file.
//!
//! Gate map: covers app::operation (generate's Finish3D arm, finish3d_tool,
//! finish_clip), camcraft_motion::finishing3d (leave_tight).

use camcraft_app::cl::{MoveKind, Toolpath};
use camcraft_app::commands::{AddTool, History, ImportModel, SetStock, SetUnits, SetWcsOrigin};
use camcraft_app::finishing3d::FinishPattern::{self, Contour, Flow, MorphSpiral, Parallel, Radial, Scallop, Spiral, Waterline};
use camcraft_app::geometry::{Mesh, Point3, Triangle, cube, feature::FaceKind, quat_from_euler};
use camcraft_app::operation::{self, FeatureSel, GeoSel, Height, OpParams, OpType, SrcRef};
use camcraft_app::schema::{Location, Operation};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, ToolKind, catalog};
use camcraft_app::units::Unit;
use camcraft_app::{model, world};

const HX: f64 = 18.0;
const HY: f64 = 14.0;
const R: f64 = 3.0;

fn p3(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

fn quad(t: &mut Vec<Triangle>, a: Point3, b: Point3, c: Point3, d: Point3) {
    t.extend([Triangle::new(a, b, c), Triangle::new(a, c, d)]);
}

/// A closed plate 36 x 28, 14 high, with a pit of the `outline` (counter-
/// clockwise about the origin) down to `floor`.
fn pit(outline: &[(f64, f64)], floor: f64) -> Vec<Triangle> {
    holed(outline, floor, 0.0)
}

/// [`pit`] with a hole of radius `hole` in its floor, 4 deep (0: no hole).
fn holed(outline: &[(f64, f64)], floor: f64, hole: f64) -> Vec<Triangle> {
    let top = 14.0;
    let inner = |p: (f64, f64)| (p.0 * hole / p.0.hypot(p.1), p.1 * hole / p.0.hypot(p.1));
    // Each outline point seen from the origin, on the plate's edge.
    let edge: Vec<(f64, f64)> = outline
        .iter()
        .map(|&(x, y)| {
            let (s, c) = y.atan2(x).sin_cos();
            let k = (HX / c.abs().max(1e-12)).min(HY / s.abs().max(1e-12));
            (k * c, k * s)
        })
        .collect();
    let on_x = |p: (f64, f64)| (p.0.abs() - HX).abs() < 1e-9;
    let mut t = Vec::new();
    for (i, (&a, &fa)) in outline.iter().zip(&edge).enumerate() {
        let (b, fb) = (outline[(i + 1) % outline.len()], edge[(i + 1) % outline.len()]);
        quad(&mut t, p3(a.0, a.1, top), p3(fa.0, fa.1, top), p3(fb.0, fb.1, top), p3(b.0, b.1, top));
        quad(&mut t, p3(b.0, b.1, top), p3(b.0, b.1, floor), p3(a.0, a.1, floor), p3(a.0, a.1, top));
        // The floor: a fan, or a ring about the hole with the hole's wall and bottom.
        let (ia, ib, low) = if hole > 0.0 { (inner(a), inner(b), floor - 4.0) } else { (a, b, floor) };
        if hole > 0.0 {
            quad(&mut t, p3(ia.0, ia.1, floor), p3(a.0, a.1, floor), p3(b.0, b.1, floor), p3(ib.0, ib.1, floor));
            quad(&mut t, p3(ib.0, ib.1, floor), p3(ib.0, ib.1, low), p3(ia.0, ia.1, low), p3(ia.0, ia.1, floor));
        }
        t.push(Triangle::new(p3(0.0, 0.0, low), p3(ia.0, ia.1, low), p3(ib.0, ib.1, low)));
        // Where the edge turns a corner of the plate, the corner is a point of the rim.
        let mut rim = vec![fa];
        if on_x(fa) != on_x(fb) {
            rim.push(if on_x(fa) { (fa.0.signum() * HX, fb.1.signum() * HY) } else { (fb.0.signum() * HX, fa.1.signum() * HY) });
        }
        rim.push(fb);
        if let [p, q, r] = rim[..] {
            t.push(Triangle::new(p3(p.0, p.1, top), p3(q.0, q.1, top), p3(r.0, r.1, top)));
        }
        for w in rim.windows(2) {
            quad(&mut t, p3(w[0].0, w[0].1, top), p3(w[0].0, w[0].1, 0.0), p3(w[1].0, w[1].1, 0.0), p3(w[1].0, w[1].1, top));
            t.push(Triangle::new(p3(0.0, 0.0, 0.0), p3(w[1].0, w[1].1, 0.0), p3(w[0].0, w[0].1, 0.0)));
        }
    }
    t
}

/// The corner radius of the closed slot, 3.14 mm: a little under its half
/// width. Written as a quotient, since the lint reads the number as pi.
const CORNER: f64 = 314.0 / 100.0;

/// A rounded slot outline: half width `hw`, half length `hl`, corner radius
/// `r`, turned `deg` degrees.
fn stadium(hw: f64, hl: f64, r: f64, deg: f64) -> Vec<(f64, f64)> {
    let mut o: Vec<(f64, f64)> = Vec::new();
    for (cx, cy, a0) in [(hl - r, hw - r, 0.0), (-hl + r, hw - r, 90.0), (-hl + r, -hw + r, 180.0), (hl - r, -hw + r, 270.0)] {
        o.extend((0..=6).map(|k| f64::to_radians(a0 + 15.0 * f64::from(k))).map(|a| (cx + r * a.cos(), cy + r * a.sin())));
    }
    o.dedup_by(|a, b| (a.0 - b.0).hypot(a.1 - b.1) < 1e-9);
    if o.first().zip(o.last()).is_some_and(|(a, b)| (a.0 - b.0).hypot(a.1 - b.1) < 1e-9) {
        o.pop();
    }
    let (s, c) = deg.to_radians().sin_cos();
    o.iter().map(|&(x, y)| (x * c - y * s, x * s + y * c)).collect()
}

/// A closed block under the height field `z`, `nx` cells along X and 4 along Y.
fn field(nx: usize, z: impl Fn(f64) -> f64) -> Vec<Triangle> {
    let ny = 4;
    let xy = |i: usize, j: usize| (-HX + 2.0 * HX * i as f64 / nx as f64, -HY + 2.0 * HY * j as f64 / ny as f64);
    let top = |i, j| p3(xy(i, j).0, xy(i, j).1, z(xy(i, j).0));
    let bot = |i, j| p3(xy(i, j).0, xy(i, j).1, 0.0);
    let mut t = Vec::new();
    for i in 0..nx {
        for j in 0..ny {
            quad(&mut t, top(i, j), top(i + 1, j), top(i + 1, j + 1), top(i, j + 1));
            quad(&mut t, bot(i, j + 1), bot(i + 1, j + 1), bot(i + 1, j), bot(i, j));
        }
        quad(&mut t, bot(i, 0), bot(i + 1, 0), top(i + 1, 0), top(i, 0));
        quad(&mut t, bot(i + 1, ny), bot(i, ny), top(i, ny), top(i + 1, ny));
    }
    for j in 0..ny {
        quad(&mut t, bot(0, j + 1), bot(0, j), top(0, j), top(0, j + 1));
        quad(&mut t, bot(nx, j), bot(nx, j + 1), top(nx, j + 1), top(nx, j));
    }
    t
}

/// Two open slots 6.4 wide along Y at x -8 and 8, 5 deep, with walls 0.25 wide.
fn two_slots() -> Vec<Triangle> {
    let ramp = |a: f64| a.clamp(0.0, 1.0) * a.clamp(0.0, 1.0) * (3.0 - 2.0 * a.clamp(0.0, 1.0));
    let rib = |x: f64, c: f64| ramp(((x - c).abs() - 3.2) / 0.25);
    field(144, move |x| 9.0 + 5.0 * rib(x, -8.0).min(rib(x, 8.0)))
}

/// One open slot `w` wide along Y, 6 deep, with square walls.
fn open_slot(w: f64) -> Vec<Triangle> {
    let s = [(-HX, 14.0), (-w / 2.0, 14.0), (-w / 2.0, 8.0), (w / 2.0, 8.0), (w / 2.0, 14.0), (HX, 14.0)];
    let mut t = Vec::new();
    for k in s.windows(2) {
        let (a, b) = (k[0], k[1]);
        quad(&mut t, p3(a.0, -HY, a.1), p3(b.0, -HY, b.1), p3(b.0, HY, b.1), p3(a.0, HY, a.1));
        if a.0 != b.0 {
            quad(&mut t, p3(a.0, HY, 0.0), p3(b.0, HY, 0.0), p3(b.0, -HY, 0.0), p3(a.0, -HY, 0.0));
            quad(&mut t, p3(a.0, -HY, 0.0), p3(b.0, -HY, 0.0), p3(b.0, -HY, b.1), p3(a.0, -HY, a.1));
            quad(&mut t, p3(a.0, HY, a.1), p3(b.0, HY, b.1), p3(b.0, HY, 0.0), p3(a.0, HY, 0.0));
        }
    }
    quad(&mut t, p3(-HX, HY, 0.0), p3(-HX, -HY, 0.0), p3(-HX, -HY, 14.0), p3(-HX, HY, 14.0));
    quad(&mut t, p3(HX, -HY, 0.0), p3(HX, HY, 0.0), p3(HX, HY, 14.0), p3(HX, -HY, 14.0));
    t
}

/// What a job changes of the seeded 3D Finish.
#[derive(Clone, Copy)]
struct Job {
    pattern: FinishPattern,
    leave: f64,
    rings: bool,
    fill: Option<f64>,
    inch: bool,
    /// The work offset is turned this many degrees about Z.
    turn: f64,
}

fn job(pattern: FinishPattern, leave: f64) -> Job {
    Job { pattern, leave, rings: true, fill: None, inch: false, turn: 0.0 }
}

/// The path of the job on `part`, with the source `src` of the document.
fn generate(part: &[Triangle], j: Job, src: impl Fn(&flecs_ecs::prelude::World) -> SrcRef) -> Toolpath {
    generate_in(part, [2.0 * HX, 2.0 * HY, 17.0], [28.5, 16.5, 1.0], j, src)
}

/// [`generate`] in a stock box of the sizes `stock`, between the heights
/// `[clearance, top, bottom]`.
fn generate_in(part: &[Triangle], stock: [f64; 3], heights: [f64; 3], j: Job, src: impl Fn(&flecs_ecs::prelude::World) -> SrcRef) -> Toolpath {
    let world = world::new_world();
    let mut h = History::default();
    if j.inch {
        h.execute(&world, SetUnits::new(&world, Unit::Inches).expect("inch"));
    }
    h.execute(&world, ImportModel::from_mesh("PART", Mesh::from_facets(part.to_vec())));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: stock[0], dy: stock[1], dz: stock[2] }, Location::default()).expect("stock"));
    if j.turn != 0.0 {
        h.execute(&world, SetWcsOrigin::new(&world, Location { pos: p3(0.0, 0.0, 0.0), rot: quat_from_euler(0.0, 0.0, j.turn.to_radians()) }).expect("offset"));
    }
    let base = catalog().into_iter().next().map(|(_, t)| t).expect("catalog tool");
    let ball = Tool { kind: ToolKind::BallNose, diameter: 2.0 * R, flutes: Some(2), flute_len: 30.0, shank_d: 2.0 * R, shank_len: 40.0, holder_d: 44.0, holder_len: 35.0, corner_r: 0.0, nose_radius: 0.0, tip_angle: 0.0, rpm: 10000.0, ..base };
    h.execute(&world, AddTool::new(&world, "B", ball).expect("tool"));
    let mut params = operation::seed_params(OpType::Finish3D.ordinal());
    let OpParams::Finish3D { pattern, tolerance, stock_to_leave, clearance_z, top_z, bottom_z, waterlines, fill_openings, .. } = &mut params else { panic!("3D Finish seed") };
    (*pattern, *tolerance, *stock_to_leave, *waterlines, *fill_openings) = (j.pattern, 0.05, j.leave, j.rings, j.fill);
    (*clearance_z, *top_z, *bottom_z) = (Height::fixed(heights[0]), Height::fixed(heights[1]), Height::fixed(heights[2]));
    let op = Operation { tool: "B".into(), src: src(&world), params, stamp: None, setup: None, area: Default::default(), coolant: Default::default(), after: Default::default(), suppressed: false, spindle_rpm: None };
    operation::generate(&world, &op, "F").unwrap_or_else(|e| panic!("{:?} {}: {e}", j.pattern, j.leave)).0
}

fn whole(_: &flecs_ecs::prelude::World) -> SrcRef {
    SrcRef::Entity("PART".into())
}

/// The note on narrow ground, if the path has it.
fn narrow(path: &Toolpath) -> Option<&str> {
    let mut notes = path.notes.iter().filter(|n| n.contains("narrow ground keeps more than the"));
    let first = notes.next().map(String::as_str);
    assert!(notes.next().is_none(), "one note at most: {:?}", path.notes);
    first
}

/// The number that follows `key` in the note.
fn number(note: &str, key: &str) -> f64 {
    let rest = note.split_once(key).unwrap_or_else(|| panic!("'{key}' in: {note}")).1;
    rest.split([' ', ',']).next().and_then(|v| v.parse().ok()).unwrap_or_else(|| panic!("a number after '{key}' in: {note}"))
}

/// The place and the amount of the note, as printed.
fn said(note: &str) -> (Point3, f64) {
    (p3(number(note, "the tool's ball fits at X"), number(note, " Y"), number(note, " Z")), number(note, "this pass stays "))
}

/// How far the cutting moves of `path` stay off the model point `q`.
fn stays_off(path: &Toolpath, q: Point3) -> f64 {
    let d = |a: Point3, b: Point3| ((a.x - b.x).powi(2) + (a.y - b.y).powi(2) + (a.z - b.z).powi(2)).sqrt();
    let off = |a: Point3, b: Point3| {
        let (u, w) = (p3(b.x - a.x, b.y - a.y, b.z - a.z), p3(q.x - a.x, q.y - a.y, q.z - R - a.z));
        let l2 = u.x * u.x + u.y * u.y + u.z * u.z;
        let k = if l2 > 0.0 { ((u.x * w.x + u.y * w.y + u.z * w.z) / l2).clamp(0.0, 1.0) } else { 0.0 };
        d(p3(a.x + u.x * k, a.y + u.y * k, a.z + u.z * k + R), q) - R
    };
    path.moves.iter().filter(|m| m.kind != MoveKind::Rapid).flat_map(|m| m.segments3(1e-3)).map(|(a, b)| off(a, b)).fold(f64::INFINITY, f64::min)
}

/// The note of the job names ground at height `z` and at least `least` mm,
/// and its amount is what the path does leave at the place it prints.
fn names(part: &[Triangle], j: Job, z: f64, least: f64) -> (Point3, f64) {
    let path = generate(part, j, whole);
    let note = narrow(&path).unwrap_or_else(|| panic!("{:?} {}: no note in {:?}", j.pattern, j.leave, path.notes));
    let (at, amount) = said(note);
    assert!((at.z - z).abs() < 0.006 && amount >= least, "{:?} {}: {note}", j.pattern, j.leave);
    let off = stays_off(&path, at);
    assert!((amount - off).abs() < 0.02, "{:?} {}: the path stays {off} off the printed place: {note}", j.pattern, j.leave);
    (at, amount)
}

/// The jobs of the first review: the pass stays out of the slot, so no ball
/// of it stands over the floor. The floor keeps the most and is named.
#[test]
fn a_slot_that_the_pass_stays_out_of_is_named_on_its_floor() {
    // A closed slot 6.3 wide, 6 deep, straight and turned 40 degrees.
    let closed = pit(&stadium(3.15, 9.0, CORNER, 0.0), 8.0);
    let (at, _) = names(&closed, job(Parallel, 0.3), 8.0, 6.5);
    assert!(at.y.abs() < 3.15 && at.x.abs() < 9.0, "inside the slot: {at:?}");
    names(&pit(&stadium(3.15, 9.0, CORNER, 40.0), 8.0), job(Parallel, 0.3), 8.0, 6.5);
    // A bore of 6.5, 7 deep.
    names(&pit(&stadium(3.25, 3.25, 3.249, 0.0), 7.0), job(Radial, 0.3), 7.0, 7.0);
    // An open slot, by a pattern with no wall rings: the floor is shallow ground.
    names(&open_slot(6.4), Job { rings: false, ..job(Scallop, 0.3) }, 8.0, 3.0);
    // Waterline cuts walls: the slot's wall, where the ball on the floor touches it.
    let (wall, _) = names(&closed, job(Waterline, 0.3), 8.0 + R, 8.5);
    assert!(wall.y.abs() > 3.1 || wall.x.abs() > 8.5, "on the wall: {wall:?}");
}

/// Two slots, and 4 mm to leave: the ball of 14 mm stays far over them.
#[test]
fn two_slots_under_a_large_allowance_are_named_by_each_pattern() {
    let part = two_slots();
    for pattern in [Radial, Spiral, Contour, MorphSpiral, Flow] {
        let (at, _) = names(&part, job(pattern, 4.0), 9.0, 9.0);
        assert!((at.x.abs() - 8.0).abs() < 3.2, "{pattern:?}: in a slot: {at:?}");
    }
}

/// No allowance, or one that prints as 0.000 mm, gives no note. Nor does a slot that takes the ball with its allowance.
#[test]
fn no_allowance_and_a_wide_slot_give_no_note() {
    let closed = pit(&stadium(3.15, 9.0, CORNER, 0.0), 8.0);
    for leave in [0.0, -0.0, 1e-9, 1e-7, 0.0004] {
        assert_eq!(narrow(&generate(&closed, job(Parallel, leave), whole)), None, "{leave}");
    }
    assert_eq!(narrow(&generate(&open_slot(8.0), job(Parallel, 0.3), whole)), None);
}

/// The text itself, in each unit, for one place and for one of several, and
/// in a turned frame.
#[test]
fn the_text_of_the_note() {
    use camcraft_app::finishing3d::TightSpot;
    use camcraft_app::operation::finish3d_tool::narrow_note;
    let spot = TightSpot { at: p3(-8.62, 0.13, 8.0), kept: 6.9834, alike: true };
    assert_eq!(
        narrow_note(&spot, 0.3, Unit::Millimeters, false),
        "3D Finish: narrow ground keeps more than the 0.300 mm stock to leave - the tool's ball fits at X-8.62 Y0.13 Z8.00 (mm, model coordinates; one of the places that keep as much), but not with that stock around it: this pass stays 6.983 mm off the model there"
    );
    assert_eq!(
        narrow_note(&TightSpot { alike: false, ..spot }, 0.3, Unit::Inches, true),
        "3D Finish: narrow ground keeps more than the 0.01181 in stock to leave - the tool's ball fits at X-0.3394 Y0.0051 Z0.3150 (in, the turned frame of this operation), but not with that stock around it: this pass stays 0.27494 in off the model there"
    );
    // A length that rounds to zero is printed with no sign.
    let middle = TightSpot { at: p3(-0.004, -0.0001, 8.0), ..spot };
    assert!(narrow_note(&middle, 0.3, Unit::Millimeters, false).contains(" fits at X0.00 Y0.00 Z8.00 (mm"), "{}", narrow_note(&middle, 0.3, Unit::Millimeters, false));
    assert!(narrow_note(&middle, 0.3, Unit::Inches, false).contains(" fits at X-0.0002 Y0.0000 Z0.3150 (in"), "{}", narrow_note(&middle, 0.3, Unit::Inches, false));
}

/// The note in a millimetre and in an inch document: each length in the
/// document's unit, with the unit and the frame named.
#[test]
fn the_note_prints_the_place_and_the_amount_in_the_documents_unit() {
    // The slot lies along Y: the place has |x| under 3.15, and it is the one
    // read first, at the end of the slot with the least y.
    let closed = pit(&stadium(3.15, 9.0, CORNER, 90.0), 8.0);
    let mm = generate(&closed, job(Parallel, 0.3), whole);
    let note = narrow(&mm).expect("a note");
    let (at, amount) = said(note);
    assert!(note.starts_with("3D Finish: narrow ground keeps more than the 0.300 mm stock to leave - the tool's ball fits at X"), "{note}");
    assert!(note.contains(" (mm, model coordinates") && note.ends_with(&format!("), but not with that stock around it: this pass stays {amount:.3} mm off the model there")), "{note}");
    assert!(at.x.abs() < 3.15 && at.y < -3.5 && (at.z - 8.0).abs() < 0.006, "X and Y as they are: {note}");
    assert!((amount - stays_off(&mm, at)).abs() < 0.02, "{note}");
    let inch = generate(&closed, Job { inch: true, ..job(Parallel, 0.3) }, whole);
    let note_in = narrow(&inch).expect("a note");
    let (at_in, amount_in) = said(note_in);
    assert!(note_in.starts_with("3D Finish: narrow ground keeps more than the 0.01181 in stock to leave - the tool's ball fits at X"), "{note_in}");
    assert!(note_in.contains(" (in, model coordinates") && note_in.ends_with(&format!("this pass stays {amount_in:.5} in off the model there")), "{note_in}");
    for (shown, mm) in [(at_in.x, at.x), (at_in.y, at.y), (at_in.z, at.z), (amount_in, amount)] {
        assert!((shown * 25.4 - mm).abs() < 0.006, "{note_in} / {note}");
    }
}

/// The reading takes the area of the operation and its filled openings as
/// the pass does: a slot outside the picked faces, or under a lid, is not named.
#[test]
fn a_slot_outside_the_picks_or_under_a_lid_is_not_named() {
    // A slab with four pads along X. The two outer pads are picked. The two
    // inner ones, 1 mm lower, stand 6.4 apart: the slot, far from the picks.
    let mut part = cube(p3(-30.0, -10.0, 0.0), p3(30.0, 10.0, 40.0)).facets.to_vec();
    for (x0, x1, top) in [(-28.0, -20.0, 45.0), (-12.0, -3.2, 44.0), (3.2, 12.0, 44.0), (20.0, 28.0, 45.0)] {
        part.extend(cube(p3(x0, -10.0, 40.0), p3(x1, 10.0, top)).facets.iter().copied());
    }
    let outer_pads = |world: &flecs_ecs::prelude::World| {
        let e = model::find_by_name(world, "PART").expect("part");
        let feats = model::features_of(world, &e).expect("features");
        let tops: Vec<GeoSel> = feats.faces.iter().filter(|f| matches!(f.kind, FaceKind::Planar) && f.normal[2] > 0.9 && (f.offset - 45.0).abs() < 1e-3).map(|f| GeoSel { entity: "PART".into(), feature: FeatureSel::Face(f.id) }).collect();
        assert!(!tops.is_empty(), "the outer pads' tops");
        SrcRef::Selection(tops)
    };
    let run = |src: &dyn Fn(&flecs_ecs::prelude::World) -> SrcRef| generate_in(&part, [60.0, 20.0, 46.0], [60.0, 46.0, 40.0], job(Parallel, 0.3), src);
    let all = run(&whole);
    let (at, _) = said(narrow(&all).unwrap_or_else(|| panic!("the whole part names the slot: {:?}", all.notes)));
    assert!(at.x.abs() < 3.2 && (at.z - 40.0).abs() < 0.006, "{at:?}");
    let picked = run(&outer_pads);
    let reach = |x: f64| picked.moves.iter().filter(|m| m.kind != MoveKind::Rapid).any(|m| m.to.x * x > 19.0);
    assert!(reach(-1.0) && reach(1.0), "the pass cuts both outer pads, so the slot lies between its ends");
    assert_eq!(narrow(&picked), None, "the tool centre may not stand in the slot: {:?}", picked.notes);
    // A closed slot under a lid: the pass and the reading see the lid.
    let closed = pit(&stadium(3.15, 9.0, CORNER, 0.0), 8.0);
    let lidded = generate(&closed, Job { fill: Some(8.0), ..job(Parallel, 0.3) }, whole);
    assert!(lidded.notes.iter().any(|n| n.contains("opening")), "the slot is filled: {:?}", lidded.notes);
    assert_eq!(narrow(&lidded), None, "{:?}", lidded.notes);
}

/// A hole in the slot's floor under a lid: the ball stands on the lid, and
/// the lid is no ground. The place named lies on the model, not over the
/// hole. And under a work offset turned about Z the note says whose X and Y
/// it prints: those of the turned frame.
#[test]
fn a_lid_is_not_named_and_a_turned_frame_is_said() {
    // The part of the second review: a slot 6.29 wide and 6.08 deep along Y,
    // with a hole of 3.08 in its floor.
    let outline = stadium(3.144, 4.24, 3.08, 90.0);
    let part = holed(&outline, 7.92, 1.54);
    // Over the hole: inside each edge of its rim by more than 0.02 mm.
    let rim: Vec<(f64, f64)> = outline.iter().map(|p| (p.0 * 1.54 / p.0.hypot(p.1), p.1 * 1.54 / p.0.hypot(p.1))).collect();
    let over_hole = |q: Point3| rim.iter().zip(rim.iter().cycle().skip(1)).all(|(a, b)| ((b.0 - a.0) * (q.y - a.1) - (b.1 - a.1) * (q.x - a.0)) / (b.0 - a.0).hypot(b.1 - a.1) > 0.02);
    assert!(over_hole(p3(0.1, -0.1, 7.92)) && !over_hole(p3(1.6, 0.0, 7.92)));
    for fill in [None, Some(3.124)] {
        let path = generate(&part, Job { fill, ..job(Parallel, 0.3) }, whole);
        let (at, amount) = said(narrow(&path).unwrap_or_else(|| panic!("{fill:?}: {:?}", path.notes)));
        assert_eq!(path.notes.iter().any(|n| n.contains("opening")), fill.is_some(), "{:?}", path.notes);
        assert!(at.z > 7.9 && !over_hole(at), "{fill:?}: on the model, not over the hole: {at:?}");
        assert!((amount - stays_off(&path, at)).abs() < 0.02, "{fill:?}: {at:?} {amount}");
    }
    let closed = pit(&stadium(3.15, 9.0, CORNER, 0.0), 8.0);
    let turned = generate(&closed, Job { turn: 30.0, ..job(Parallel, 0.3) }, whole);
    let note = narrow(&turned).unwrap_or_else(|| panic!("{:?}", turned.notes));
    let (at, amount) = said(note);
    assert!(note.contains(" (mm, the turned frame of this operation"), "{note}");
    // The path comes back in model coordinates: the place, turned back by
    // the 30 degrees, is where the path leaves the amount, in the slot.
    let (sin, cos) = f64::to_radians(30.0).sin_cos();
    let back = p3(at.x * cos - at.y * sin, at.x * sin + at.y * cos, at.z);
    assert!((amount - stays_off(&turned, back)).abs() < 0.02 && (at.z - 8.0).abs() < 0.006 && back.y.abs() < 3.15, "{note}: {back:?} {}", stays_off(&turned, back));
}
