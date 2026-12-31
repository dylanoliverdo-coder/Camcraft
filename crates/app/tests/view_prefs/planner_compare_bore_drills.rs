//! #4889: the V2 Bore after an operation ahead: a drill that opened the core or
//! the place of the tool, a face, a lowered block and a block from an earlier
//! setup. Each path is read by the independent measure with the stock that the
//! operation ahead left.
//! Provenance: our own tests, specced from the jobs of the plan of the issue.

use super::*;
use camcraft_app::commands::{AlignPartToSetup, CreateSetup};
use camcraft_app::operation::Height;
use camcraft_app::setup_align::AlignPreset;
use circular_measure::{Job, Patch};

/// A drill of `d` ahead of the Bore: its axis, the floor of its hole and how far its tip goes under that.
#[derive(Clone, Copy)]
pub(super) struct Drilled {
    pub d: f64,
    pub x: f64,
    pub floor: f64,
    pub run: f64,
    /// The run is that of the tip, not of the whole width.
    pub tip: bool,
    /// The drill has a flat bottom and no point.
    pub flat: bool,
}

/// The hole through its depth with the whole width of the drill.
pub(super) const fn through(d: f64) -> Drilled {
    Drilled { d, x: 0.0, floor: 0.0, run: 5.0, tip: false, flat: false }
}

/// The Bore of `f` on V2 after the drill.
fn after(f: &Fix, drill: Drilled) -> (World, Planned) {
    let (world, mut h) = base(f);
    drilled(&world, &mut h, f, "Ahead", drill);
    add(&world, &mut h, f);
    let planned = generated(&world, &mut h, true);
    (world, planned)
}

/// The generated operation `name` with this drill.
pub(super) fn drilled(world: &World, h: &mut History, f: &Fix, name: &str, drill: Drilled) {
    let tool = format!("DRILL-{name}");
    let like = catalog().into_iter().find(|(n, _)| *n == "DR-1200").map(|(_, t)| t).expect("drill");
    let t = Tool { diameter: drill.d, tip_angle: if drill.flat { 180.0 } else { like.tip_angle }, ..like };
    h.execute(world, AddTool::new(world, &tool, t.clone()).expect("drill"));
    let mut p = operation::seed_params(OpType::Drill.ordinal());
    operation::seed_for_tool(world, &mut p, &t);
    if let OpParams::Drill { top_z, clearance_z, holes, break_through, break_through_from, .. } = &mut p {
        (*clearance_z, *top_z) = (Height::fixed(CLEAR), Height::fixed(f.top.max(20.0) + 2.0));
        *holes = vec![Hole { through: drill.floor <= 0.0, ..hole(drill.x, 0.0, drill.d, f.top, drill.floor) }];
        *break_through = Some(drill.run);
        if drill.tip {
            *break_through_from = camcraft_app::drilling::BreakThroughFrom::Tip;
        }
    }
    h.execute(world, CreateOperation::new(world, name, &tool, SrcRef::Entity(PART.into()), p).expect("create the drill"));
    h.execute(world, GenerateOperation::new(world, name).unwrap_or_else(|e| panic!("the drill: {e}")));
}

/// The jobs of the measure with a hole of radius `r` open through the stock.
fn opened(f: &Fix, r: f64) -> Vec<bore_measure::Hole> {
    holes_of(f).into_iter().map(|h| bore_measure::Hole { job: Job { patches: vec![Patch::Disc([0.0, 0.0, r], -50.0)], ..h.job }, ..h }).collect()
}

/// Jobs 14 and 15: Ø30 by one helix of a 10 mm mill needs 10.2 mm open through its whole depth.
#[test]
fn a_drill_opens_the_core_of_a_wide_helix_only_with_its_whole_width_and_depth() {
    let f = Fix { edit: helical, ..Fix::one(EM10, 30.0, 20.0, 0.0) };
    let why = refusal(under(&f, true).1, "14: no drill");
    assert!(why.contains("a core of 10.000 mm would stay. Drill 10.200 mm or more"), "{why}");
    for (d, r) in [(10.2, 5.1), (12.0, 6.0)] {
        clean(&format!("14: after a drill of {d}"), after(&f, through(d)), &opened(&f, r));
    }
    clean("14: after a flat drill of 12", after(&f, Drilled { flat: true, run: 1.0, ..through(12.0) }), &opened(&f, 6.0));
    let bad = [
        ("0.1 too thin", through(10.1)),
        ("a tip 2 mm short of the bottom", Drilled { floor: 2.0, run: 0.0, ..through(12.0) }),
        ("a flat drill that ends 2 mm short", Drilled { floor: 2.0, run: 0.0, flat: true, ..through(12.0) }),
        ("only the point goes through", Drilled { run: 1.0, tip: true, ..through(12.0) }),
        ("beside the axis", Drilled { x: 0.01, ..through(12.0) }),
    ];
    for (what, drill) in bad {
        let why = refusal(after(&f, drill).1, what);
        assert!(why.contains("a core of 10.000 mm would stay"), "{what}: {why}");
    }
}

/// A drill that is suppressed drills nothing in the program: its hole opens no core.
#[test]
fn a_suppressed_drill_opens_nothing() {
    let f = Fix { edit: helical, ..Fix::one(EM10, 30.0, 20.0, 0.0) };
    let (world, planned) = after(&f, through(12.0));
    path_of(planned, "the drill is in the program");
    let mut h = History::default();
    h.execute(&world, camcraft_app::commands::EditOperationParams::with_suppressed(&world, "Ahead", true).expect("suppress"));
    let why = refusal(generated(&world, &mut h, true), "the drill is suppressed");
    assert!(why.contains("a core of 10.000 mm would stay"), "{why}");
}

/// Jobs 16 and 17: a tool that does not cut at its centre goes where a drill was, and nowhere else.
#[test]
fn a_tool_with_a_dead_centre_needs_a_drill_or_a_wide_helix() {
    let small = Fix { edit: helical, centre: false, ..Fix::one(EM10, 12.0, 20.0, 0.0) };
    let why = refusal(under(&small, true).1, "16: no drill");
    assert!(why.contains("does not cut at its centre"), "{why}");
    clean("16: after a drill of 8", after(&small, through(8.0)), &opened(&small, 4.0));
    let rings = Fix { centre: false, ..Fix::one(EM10, 20.0, 20.0, 0.0) };
    let why = refusal(under(&rings, true).1, "17: a plunge");
    assert!(why.contains("Set Entry to Helix. Drill 10.200 mm or more") && why.contains("use Helical"), "{why}");
    let why = refusal(after(&rings, through(10.1)).1, "17: after 10.1");
    assert!(why.contains("cannot plunge there"), "{why}");
    clean("17: after a drill of 12, on the axis", after(&rings, through(12.0)), &opened(&rings, 6.0));
    clean("17: after a drill of 13.5", after(&rings, through(13.5)), &opened(&rings, 6.75));
    let helix = Fix { edit: |p| if let OpParams::Bore { entry, .. } = p { *entry = camcraft_app::machining3d::Entry3D::Helix }, ..rings };
    clean("17: rings by a helix", under(&helix, true), &holes_of(&helix));
    let cuts = Fix { centre: true, ..helix };
    clean("rings by a helix, a tool that cuts at its centre", under(&cuts, true), &holes_of(&cuts));
}

/// An operation ahead with the 10 mm mill: a Face to `z`, or a Circular of this radius down to `z`.
fn mill(world: &World, z: f64, radius_to: Option<f64>) -> OpParams {
    let kind = if radius_to.is_some() { OpType::Circular } else { OpType::Face };
    let mut p = operation::seed_params(kind.ordinal());
    let t = catalog().into_iter().find(|(n, _)| *n == EM10).map(|(_, t)| t).expect("tool");
    operation::seed_for_tool(world, &mut p, &t);
    match &mut p {
        OpParams::Face { cut_z, clearance_z, top_z, stepdown, .. } => (*cut_z, *clearance_z, *top_z, *stepdown) = (Height::fixed(z), Height::fixed(CLEAR), None, None),
        OpParams::Circular { radius, clearance_z, bottom_z, top_z, .. } => {
            (*radius, *clearance_z, *bottom_z, *top_z) = (radius_to.unwrap_or(0.0), Height::fixed(CLEAR), Height::fixed(z), Height::fixed(22.0));
        }
        _ => {}
    }
    p
}

fn milled(f: &Fix, z: f64, radius_to: Option<f64>) -> (World, Planned) {
    let (world, mut h) = base(f);
    if f.tool != EM10 {
        let t = catalog().into_iter().find(|(n, _)| *n == EM10).map(|(_, t)| t).expect("tool");
        h.execute(&world, AddTool::new(&world, EM10, t).expect("tool"));
    }
    set_planner_choice(&world, true);
    let p = mill(&world, z, radius_to);
    h.execute(&world, CreateOperation::new(&world, "Ahead", EM10, SrcRef::Stock, p).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "Ahead").unwrap_or_else(|e| panic!("ahead: {e}")));
    add(&world, &mut h, f);
    let planned = generated(&world, &mut h, true);
    (world, planned)
}

/// Job 22: the block of 22 was faced to 20. The hole starts there, and the shank is read at the face.
#[test]
fn a_faced_block_starts_the_hole_at_the_face() {
    let at = |f: &Fix, top: f64| holes_of(f).into_iter().map(|h| bore_measure::Hole { job: Job { top, ..h.job }, ..h }).collect::<Vec<_>>();
    let f = Fix { edit: helical, ..Fix::one(EM10, 16.0, 20.0, 0.0) }.with(|f| f.stock[2] = 22.0);
    let (_, r) = clean("22: faced 22 to 20, helical", milled(&f, 20.0, None), &at(&f, 20.0));
    assert_eq!(r.holes[0].1.start, Some(20.5));
    let f = Fix { edit: |_| {}, ..f };
    let (_, r) = clean("22: faced 22 to 20, rings", milled(&f, 20.0, None), &at(&f, 20.0));
    assert_eq!(r.holes[0].0.levels, vec![15.0, 10.0, 5.0, -1.0]);
    // The shank of the 6 mm mill starts 15 mm up: free over a block that was faced to 14.
    for edit in [(|_| {}) as Edit, helical] {
        let f = Fix { edit, ..Fix::one(EM6, 11.0, 14.0, 1.0) }.with(|f| f.stock[2] = 22.0);
        let why = refusal(under(&f, true).1, "no Face");
        assert!(why.contains("the shank (Ø8.0)") && why.contains("stands up to Z22.000"), "{why}");
        clean("22: the shank over the face", milled(&f, 14.0, None), &at(&f, 14.0));
        // Only a disc was lowered: with R20 the reach of the shank is free. With R8.7 only that of the cutter is: the corner of
        // its box is 7.8 from the axis, the one of the shank 9.2.
        let low = |r: f64| milled(&f, 14.0, Some(r));
        let ribbed: Vec<_> = holes_of(&f).into_iter().map(|h| bore_measure::Hole { job: Job { patches: vec![Patch::Disc([0.0, 0.0, 20.0], 14.0)], ..h.job }, ..h }).collect();
        let (world, planned) = low(20.0);
        let path = path_of(planned, "11: a rib at R20");
        let r = measure_bore(&path.moves, &ribbed);
        assert!(!r.has(&ribbed, "band") && !r.has(&ribbed, "rapid") && !r.has(&ribbed, "wall"), "{}", r.line());
        assert!(warnings(&world).is_empty(), "{:?}", warnings(&world));
        let why = refusal(low(8.7).1, "11: a rib at R8.7");
        assert!(why.contains("the shank (Ø8.0)") && why.contains("stands up to Z22.000"), "{why}");
    }
}

/// Job 30: the second setup gets the block turned over as the first one left it: 2 mm stand over the part.
#[test]
fn a_block_from_a_first_setup_starts_at_its_true_top() {
    for edit in [(|_| {}) as Edit, helical] {
        let f = Fix { edit, ..Fix::one(EM10, 16.0, 20.0, 0.0) }.with(|f| f.stock[2] = 22.0);
        let (world, mut h) = base(&Fix { z0: -2.0, ..f.clone() });
        set_planner_choice(&world, true);
        h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
        h.execute(&world, CreateOperation::new(&world, "Face", EM10, SrcRef::Stock, mill(&world, 20.0, None)).expect("create"));
        h.execute(&world, GenerateOperation::new(&world, "Face").expect("face"));
        h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
        h.execute(&world, AlignPartToSetup::preset(&world, "Setup2", AlignPreset::FlipX).expect("flip"));
        add(&world, &mut h, &f);
        let planned = generated(&world, &mut h, true);
        clean("30: carried", (world, planned), &holes_of(&f));
    }
}
