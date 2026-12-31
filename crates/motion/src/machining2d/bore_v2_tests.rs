//! Unit tests of the V2 Bore (#4889): the refusals of a setting, a tool and a
//! hole, the order of the holes, the notes and the work bound. The paths are
//! read by the independent measure in `tests/kernel_laws/bore_v2.rs`.
//! Provenance: our own tests.

use super::way::box_gap;
use super::*;
use crate::links::Link;

pub(super) const HELICAL: BoreStrategy = BoreStrategy::Helical { spring_pass: false };

pub(super) fn band(name: &str, lo: f64, hi: f64, r: f64) -> Band {
    Band { name: name.into(), lo, hi, r }
}

pub(super) fn hole(x: f64, y: f64, d: f64, mouth: f64, floor: f64, through: bool) -> BoreHole {
    BoreHole { xy: Point2::new(x, y), radius: 0.5 * d, top_z: mouth, floor_z: floor, through, stepped: false }
}

/// A Ø16 hole through a block of 20 with a tool of 10 mm, the numbers of the page.
pub(super) fn params(strategy: BoreStrategy) -> BoreParams {
    let mut links = Links::PLANAR;
    (links.approach.stock_top, links.approach.center_cutting) = (Some(20.0), true);
    BoreParams {
        holes: vec![hole(4.0, -7.0, 16.0, 20.0, 0.0, true)],
        tool_diameter: 10.0,
        corner_radius: 0.0,
        stock_to_leave: 0.0,
        stepdown: if strategy == BoreStrategy::Rings { 5.0 } else { 1.0 },
        through_allowance: 1.0,
        clearance_z: 40.0,
        retract_z: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        tolerance: 0.01,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        strategy,
        links,
    }
}

/// A plan in a block with its top at `raw`, with the stock at each hole up to there.
pub(super) fn plan_in<'a>(p: &BoreParams, raw: f64, edit: impl Fn(&mut BoreV2Job<'a>), open: f64) -> Result<Toolpath, String> {
    // The few bands and facts of a test may stay in memory.
    let bands: &'static [Band] = vec![band("shank", 22.0, 62.0, 5.0), band("holder", 62.0, 97.0, 22.0)].leak();
    let facts: &'static [HoleFacts] = p.holes.iter().map(|_| HoleFacts { stands: raw, beside: vec![raw, raw], open }).collect::<Vec<_>>().leak();
    let mut job = BoreV2Job { raw_top: raw, stock_bottom: 0.0, max_ramp: None, flute: Some(band("flute", 0.0, 22.0, 5.0)), bands, holes: facts, obstacles: &[], meshes: &[] };
    edit(&mut job);
    bore_v2(p, PassStart::Auto, &job).map_err(|e| e.to_string())
}

pub(super) fn plan(p: &BoreParams) -> Result<Toolpath, String> {
    plan_in(p, 20.0, |_| (), 0.0)
}

pub(super) fn with(strategy: BoreStrategy, edit: impl Fn(&mut BoreParams)) -> BoreParams {
    let mut p = params(strategy);
    edit(&mut p);
    p
}

type Edit = fn(&mut BoreParams);

#[test]
fn each_setting_that_is_not_planned_is_refused_by_name_on_both_strategies() {
    let both: [(&str, Edit); 9] = [
        ("flat bottom", |p| p.corner_radius = 0.5),
        ("keep-down link", |p| p.links.level = Link::KeepDown),
        ("retract-plane", |p| p.links.level = Link::Retract),
        ("cutter compensation", |p| p.links.approach.compensation = crate::approach::Compensation::Control),
        ("Lead out", |p| p.links.approach.lead_out = Some(crate::machining2d::Lead::Perpendicular { length: 2.0 })),
        ("level transition", |p| p.links.transition = Some(Entry3D::Helix)),
        ("Entry Ramp|Ramp entry", |p| p.entry = Entry3D::Ramp),
        ("above the top of the stock", |p| p.clearance_z = 20.0),
        ("carries a counterbore fold", |p| p.holes[0].stepped = true),
    ];
    for strategy in [BoreStrategy::Rings, HELICAL] {
        assert!(plan(&params(strategy)).is_ok());
        for (words, edit) in both {
            let p = with(strategy, edit);
            let why = plan(&p).expect_err(words);
            assert!(words.split('|').any(|w| why.contains(w)), "{words}: {why}");
            assert!(!why.contains("V2 circular"), "{why}");
        }
        // These are the settings that keep the old path current; the tool and the holes are not settings.
        assert!(both[1..7].iter().all(|(_, edit)| !bore_v2_settings(&with(strategy, *edit), PassStart::Auto)));
        assert!(bore_v2_settings(&with(strategy, both[0].1), PassStart::Auto) && bore_v2_settings(&params(strategy), PassStart::Auto));
        assert!(!bore_v2_settings(&params(strategy), PassStart::Outside));
    }
    assert!(bore_v2_settings(&params(BoreStrategy::Rings), PassStart::Inside));
    assert!(bore_v2_settings(&with(BoreStrategy::Rings, |p| p.entry = Entry3D::Helix), PassStart::Auto));
    assert!(!bore_v2_settings(&with(HELICAL, |p| p.entry = Entry3D::Helix), PassStart::Auto));
    assert!(!bore_v2_settings(&params(HELICAL), PassStart::Inside));
}

/// Each refusal of the level path reaches the user as one of Bore, with the hole, and names no field that Bore has not.
#[test]
fn each_refusal_of_a_hole_names_the_hole_and_only_fields_of_the_page() {
    let rings = |edit: Edit| with(BoreStrategy::Rings, edit);
    let cases: [(&str, BoreParams); 9] = [
        ("Use Drill, or a smaller tool", rings(|p| p.holes[0].radius = 5.04)),
        ("Use a smaller stepdown, or a smaller Break-through", rings(|p| p.stepdown = 22.5)),
        ("does not cut at its centre", rings(|p| p.links.approach.center_cutting = false)),
        ("no room to enter by a helix", rings(|p| (p.entry, p.links.approach.center_cutting, p.holes[0].radius) = (Entry3D::Helix, false, 6.0))),
        ("use a larger helix angle, a smaller stepdown", rings(|p| (p.entry, p.links.approach.helix_angle, p.holes[0].radius) = (Entry3D::Helix, 0.05, 5.1))),
        ("is under the bottom of the stock (Z0.000): give the hole its true floor, and use Break-through", rings(|p| p.holes[0].floor_z = -0.1)),
        ("no depth to cut", rings(|p| (p.holes[0].through, p.holes[0].floor_z) = (false, 20.0 - 1e-7))),
        ("the clearance plane must be above", rings(|p| p.holes[0].top_z = 40.0)),
        ("steeper than the 15.0 deg", with(HELICAL, |p| p.stepdown = 6.0)),
    ];
    for (words, p) in cases {
        let raw = if words.starts_with("Use a smaller stepdown") { 23.0 } else { 20.0 };
        let why = plan_in(&p, raw, |_| (), 0.0).expect_err(words);
        assert!(why.contains(words) && why.contains("V2 bore, the hole at (4.000, -7.000): "), "{words}: {why}");
        assert!(["V2 circular", "stepover", "helix radius"].iter().all(|w| !why.contains(w)) && why.matches("turn DEBUGGING V2 PATHS off").count() == 1, "{why}");
    }
    let shank = [band("shank", 15.0, 60.0, 6.0)];
    for strategy in [BoreStrategy::Rings, HELICAL] {
        let why = plan_in(&params(strategy), 20.0, |j| j.bands = &shank, 0.0).expect_err("the shank");
        assert!(why.contains("Use a tool with a longer flute or a neck, or a smaller Break-through"), "{why}");
        assert!(why.contains("the shank (Ø12.0) is 1.000 mm too wide") && why.contains("the hole at (4.000, -7.000)"), "{why}");
        assert!(plan_in(&params(strategy), 20.0, |j| j.flute = None, 0.0).expect_err("no flute").contains("needs the flute"));
        assert!(plan_in(&params(strategy), 20.0, |j| j.holes = &[], 0.0).expect_err("no facts").contains("the stock at each hole"));
        assert!(plan_in(&params(strategy), 20.0, |j| j.raw_top = 41.0, 0.0).expect_err("a rib over the clearance").contains("Z41.000"));
    }
}

/// The holes are cut as they are given, each at its own axis, mouth and floor, and joined at the clearance plane.
#[test]
fn several_holes_are_cut_in_their_order_and_joined_at_the_clearance_plane() {
    for strategy in [BoreStrategy::Rings, HELICAL] {
        let p = with(strategy, |p| p.holes = vec![hole(50.0, 0.0, 16.0, 20.0, 8.0, false), hole(0.0, 0.0, 12.0, 14.0, 0.0, true), hole(20.0, 30.0, 16.0, 20.0, 8.0, false)]);
        let path = plan(&p).unwrap_or_else(|e| panic!("{e}"));
        let across: Vec<&crate::cl::Move> = path.moves.iter().filter(|m| m.kind == MoveKind::Rapid && (m.to.x - m.from.x).hypot(m.to.y - m.from.y) > 10.0).collect();
        assert!(across.len() == 2 && across.iter().all(|m| m.from.z == 40.0 && m.to.z == 40.0));
        let low = |x: f64| path.moves.iter().filter(|m| (m.to.x - x).abs() < 9.0).map(|m| m.to.z).fold(f64::INFINITY, f64::min);
        assert_eq!([low(50.0), low(0.0), low(20.0)], [8.0, -1.0, 8.0], "break-through only under the through hole");
        // Two holes with one text have one note.
        let said = |w: &str| path.notes.iter().filter(|n| n.contains(w)).count();
        assert!(said(V2_BORE) >= 1 && path.notes.iter().all(|n| said(n) == 1), "{:?}", path.notes);
        let two = with(strategy, |p| p.holes.push(p.holes[0]));
        assert!(plan(&two).is_ok(), "one hole two times");
    }
}

#[test]
fn a_fixture_on_the_way_or_in_the_reach_is_refused_by_its_name() {
    let two = |strategy| with(strategy, |p| p.holes = vec![hole(0.0, 0.0, 16.0, 20.0, 8.0, false), hole(80.0, 0.0, 16.0, 20.0, 8.0, false)]);
    let run = |p: &BoreParams, bx: [f64; 6]| {
        let jaw = [Obstacle { who: "fixture 'jaw'".into(), bx }];
        plan_in(p, 20.0, |j| j.obstacles = &jaw, 0.0).map(|_| ())
    };
    for strategy in [BoreStrategy::Rings, HELICAL] {
        let p = two(strategy);
        // Higher than the clearance plane (Z40), between the two holes; as high as it: contact; lower: free.
        for (top, free) in [(41.0, false), (40.0, false), (39.9, true)] {
            let got = run(&p, [35.0, -3.0, 20.0, 45.0, 3.0, top]);
            assert_eq!(got.is_ok(), free, "{top}: {got:?}");
            assert!(got.err().is_none_or(|e| e.contains("fixture 'jaw'") && e.contains("raise the clearance plane")));
        }
        assert!(run(&p, [35.0, 5.1, 20.0, 45.0, 9.0, 41.0]).is_ok(), "0.1 beside the way of the cutter");
        assert!(run(&p, [35.0, 5.1, 20.0, 45.0, 9.0, 103.0]).is_err_and(|e| e.contains("the holder (Ø44.0) would meet")));
        let one = params(strategy);
        let why = run(&one, [-10.0, -20.0, -30.0, 20.0, 20.0, 0.0]).expect_err("under the hole");
        assert!(why.contains("fixture 'jaw', which stands under the hole up to Z0.000: lift the part, or set a smaller Break-through"), "{why}");
        assert!(run(&one, [-10.0, -20.0, -30.0, 20.0, 20.0, -1.0]).is_ok(), "the tip may stand on it");
        assert!(run(&one, [-10.0, -20.0, -30.0, 20.0, 20.0, -0.99]).is_err());
        let why = run(&one, [12.0, -20.0, -30.0, 20.0, 20.0, 30.0]).expect_err("contact beside the hole");
        assert!(why.contains("read as one box up to Z30.000"), "{why}");
        assert!(run(&one, [12.01, -20.0, -30.0, 20.0, 20.0, 30.0]).is_ok());
        assert!(run(&one, [f64::NAN, -20.0, -30.0, 20.0, 20.0, -9.0]).is_err(), "a box that is no number is never free");
    }
}

#[test]
fn the_distance_of_a_box_from_a_way_is_exact() {
    let at = |x: f64, y: f64| Point2::new(x, y);
    let bx = [0.0, 0.0, 10.0, 4.0];
    for (a, b, want) in [
        (at(-5.0, 2.0), at(15.0, 2.0), 0.0),
        (at(5.0, -3.0), at(5.0, 9.0), 0.0),
        (at(-5.0, -1.0), at(15.0, -1.0), 1.0),
        (at(-3.0, 0.0), at(0.0, -3.0), 4.5f64.sqrt()),
        (at(13.0, 8.0), at(20.0, 8.0), 5.0),
        (at(4.0, 2.0), at(4.0, 2.0), 0.0),
    ] {
        assert!((box_gap(bx, a, b) - want).abs() < 1e-12, "{a:?} {b:?}: {}", box_gap(bx, a, b));
    }
}

#[test]
fn settings_with_no_use_are_named_and_change_nothing() {
    for strategy in [BoreStrategy::Rings, HELICAL] {
        let p = with(strategy, |p| (p.retract_z, p.links.max_stay_down, p.tolerance) = (Some(25.0), 4.0, 0.002));
        let (path, plain) = (plan(&p).expect("planned"), plan(&params(strategy)).expect("planned"));
        assert!(path.notes.iter().any(|n| n.contains("Retract Z, the longest stay-down link, the tolerance (the arcs are exact) set and not used")), "{:?}", path.notes);
        assert_eq!(path.moves, plain.moves);
        assert!(plain.notes.iter().all(|n| !n.contains("not used")));
    }
    let equal = with(HELICAL, |p| p.links.approach.equal_steps = true);
    assert!(plan(&equal).expect("planned").notes.iter().any(|n| n.contains("equal depth steps set and not used")));
}

/// The bound counts all holes together, and nothing is planned before it.
#[test]
fn the_work_of_all_holes_is_bounded_before_a_path_is_made() {
    let quick = std::time::Instant::now();
    let many = |n: usize, pitch: f64| with(HELICAL, |p| (p.stepdown, p.holes) = (pitch, (0..n).map(|k| hole(20.0 * k as f64, 0.0, 16.0, 20.0, 0.0, true)).collect()));
    let why = plan(&many(1, 0.001)).expect_err("one hole");
    assert!(why.contains("too much work (21002 turns"), "{why}");
    // 500 holes of 42 turns each are too many; one of them is not.
    assert!(plan(&many(500, 0.5)).expect_err("all holes").contains("too much work (22000 turns in all holes)"));
    assert!(plan(&many(1, 0.5)).is_ok());
    assert!(plan(&many(1, 0.02)).expect_err("one helix").contains("needs 1075 turns of the helix"));
    assert!(quick.elapsed().as_millis() < 500);
}
