//! #4889: the V2 Bore and the V2 Circular where the program writes one path at
//! more than one place (a pattern folder), or moves its zero (a probe). A drill
//! opens a hole, and an operation ahead lowers the stock, only where the program
//! really makes them, at each copy.
//! Provenance: our own tests.

use super::drills::{Drilled, drilled, through};
use super::*;
use camcraft_app::commands::{CreatePatternFolder, EditOperationParams, ReorderOperation};
use camcraft_app::operation::OpStatus;
use camcraft_app::pattern_folder::folder_of_member;
use camcraft_app::schema::{PatternDef, PatternKind, PatternOrder};

const ROW: PatternKind = PatternKind::Linear { dir: [1.0, 0.0, 0.0], count: 2, spacing: 60.0 };
const GRID: PatternKind = PatternKind::Grid { dir1: [1.0, 0.0, 0.0], count1: 2, spacing1: 60.0, dir2: [0.0, 1.0, 0.0], count2: 2, spacing2: 60.0 };

/// The wide helix that needs a drilled core, in a block that holds its copies.
fn wide() -> Fix {
    Fix { edit: helical, ..Fix::one(EM10, 30.0, 20.0, 0.0) }.with(|f| f.stock = [300.0, 300.0, 20.0])
}

/// The Bore after these drills: a name and the place in X.
fn bored(f: &Fix, drills: &[(&str, f64)]) -> (World, History) {
    let (world, mut h) = base(f);
    for (name, x) in drills {
        drilled(&world, &mut h, f, name, Drilled { x: *x, ..through(12.0) });
    }
    add(&world, &mut h, f);
    (world, h)
}

pub(super) fn folder(world: &World, h: &mut History, kind: &PatternKind, members: &[&str]) {
    let names: Vec<String> = members.iter().map(|m| (*m).to_string()).collect();
    h.execute(world, CreatePatternFolder::new(world, kind, Default::default(), &names).unwrap_or_else(|e| panic!("folder: {e}")));
}

/// The folder that holds `member`, changed.
pub(super) fn change(world: &World, member: &str, edit: impl Fn(&mut PatternDef)) {
    let (key, mut def) = folder_of_member(world, member).expect("a folder");
    edit(&mut def);
    model::find_by_name(world, &key).expect("the folder").entity_view(world).set(def);
}

pub(super) fn core(planned: Planned, what: &str) {
    let why = refusal(planned, what);
    assert!(why.contains("a core of 10.000 mm would stay"), "{what}: {why}");
}

/// The drill outside of the folder of the Bore, and the copies that the program makes.
#[test]
fn a_drill_outside_of_the_folder_opens_only_its_own_place() {
    let f = wide();
    let (world, mut h) = bored(&f, &[("D1", 0.0)]);
    path_of(generated(&world, &mut h, true), "no folder");
    for kind in [ROW, GRID] {
        let (world, mut h) = bored(&f, &[("D1", 0.0)]);
        folder(&world, &mut h, &kind, &[OP]);
        core(generated(&world, &mut h, true), "the drill is outside of the folder");
        change(&world, OP, |d| d.disabled_instances = vec![2, 3, 4]);
        path_of(generated(&world, &mut h, true), "one copy, at the drill");
        change(&world, OP, |d| d.disabled_instances = vec![1]);
        core(generated(&world, &mut h, true), "copy 1 is off: no copy stands at the drill");
        change(&world, OP, |d| (d.suppressed, d.disabled_instances) = (true, vec![]));
        path_of(generated(&world, &mut h, true), "a suppressed folder makes no copies");
    }
    // The second drill 0.1 mm beside its place, just wide enough, and 3 nm too thin.
    for (x, d, open) in [(60.0, 12.0, true), (59.9, 12.0, false), (60.0, 10.2, true), (60.0, 10.199_997, false)] {
        let (world, mut h) = base(&f);
        drilled(&world, &mut h, &f, "D1", through(12.0));
        drilled(&world, &mut h, &f, "D2", Drilled { x, ..through(d) });
        add(&world, &mut h, &f);
        folder(&world, &mut h, &ROW, &[OP]);
        let planned = generated(&world, &mut h, true);
        let what = format!("the second drill has {d} at X{x}");
        if open { drop(path_of(planned, &what)) } else { core(planned, &what) }
    }
}

/// The reader of the copies with what the program does not drill: a suppressed drill at the place of one copy, and a probe that sets the
/// offset after the drills. A probe that sets nothing changes nothing.
#[test]
fn a_copy_loses_its_hole_to_a_suppressed_drill_and_to_a_probe() {
    let f = wide();
    let (world, mut h) = bored(&f, &[("D1", 0.0), ("D2", 60.0)]);
    folder(&world, &mut h, &ROW, &[OP]);
    path_of(generated(&world, &mut h, true), "each place is drilled");
    for name in ["D1", "D2"] {
        h.execute(&world, EditOperationParams::with_suppressed(&world, name, true).expect("suppress"));
        core(generated(&world, &mut h, true), name);
        h.execute(&world, EditOperationParams::with_suppressed(&world, name, false).expect("back"));
    }
    for (slot, open) in [(None, true), (Some(0), false)] {
        let (world, mut h) = base(&f);
        for (name, x) in [("D1", 0.0), ("D2", 60.0)] {
            drilled(&world, &mut h, &f, name, Drilled { x, ..through(12.0) });
        }
        touch(&world, &mut h, slot);
        add(&world, &mut h, &f);
        folder(&world, &mut h, &ROW, &[OP]);
        let planned = generated(&world, &mut h, true);
        if open { drop(path_of(planned, "the zero stays")) } else { core(planned, "the zero moves after the drill, at each copy") }
    }
}

/// The drill in the folder of the Bore, and in a folder of its own.
#[test]
fn a_drill_in_a_folder_opens_the_places_of_its_copies() {
    let f = wide();
    for kind in [ROW, GRID] {
        for order in [PatternOrder::ByTool, PatternOrder::ByPart] {
            let (world, mut h) = bored(&f, &[("D1", 0.0)]);
            folder(&world, &mut h, &kind, &["D1", OP]);
            change(&world, OP, |d| d.order_mode = order);
            path_of(generated(&world, &mut h, true), "one folder");
        }
        let (world, mut h) = bored(&f, &[("D1", 0.0)]);
        folder(&world, &mut h, &kind, &["D1"]);
        folder(&world, &mut h, &kind, &[OP]);
        path_of(generated(&world, &mut h, true), "two folders with the same copies");
        change(&world, "D1", |d| d.disabled_instances = vec![2]);
        core(generated(&world, &mut h, true), "the drill has copy 2 off");
    }
}

/// The probe "Touch", which sets the work offset `slot`.
pub(super) fn touch(world: &World, h: &mut History, slot: Option<u8>) {
    let mut p = operation::seed_params(OpType::Probe.ordinal());
    let OpParams::Probe { set_wcs, .. } = &mut p else { panic!("a probe") };
    *set_wcs = slot;
    let (_, t) = catalog().into_iter().find(|(_, t)| t.kind == camcraft_app::tools::ToolKind::Probe).expect("a probe in the catalog");
    h.execute(world, AddTool::new(world, "PROBE", t).expect("tool"));
    h.execute(world, CreateOperation::new(world, "Touch", "PROBE", SrcRef::Entity(PART.into()), p).expect("create the probe"));
}

/// A probe that sets the work offset moves the zero: a drill before it opens no place that is known.
#[test]
fn a_probe_that_sets_the_offset_ends_the_credit_of_a_drill() {
    let f = wide();
    for (slot, first, open) in [(Some(0), true, false), (None, true, true), (Some(0), false, true)] {
        let (world, mut h) = base(&f);
        if !first {
            touch(&world, &mut h, slot);
        }
        drilled(&world, &mut h, &f, "D1", through(12.0));
        if first {
            touch(&world, &mut h, slot);
        }
        add(&world, &mut h, &f);
        let planned = generated(&world, &mut h, true);
        if open { drop(path_of(planned, "the zero stays")) } else { core(planned, "the zero moves after the drill") }
    }
}

/// A path is out of date when the copies change, or when the drill is suppressed.
#[test]
fn the_places_are_in_the_stamp() {
    let f = wide();
    let (world, mut h) = bored(&f, &[("D1", 0.0)]);
    path_of(generated(&world, &mut h, true), "alone");
    let status = || operation::status_of(&world, &model::find_by_name(&world, OP).expect("op"));
    assert_eq!(status(), OpStatus::Ok);
    h.execute(&world, EditOperationParams::with_suppressed(&world, "D1", true).expect("suppress"));
    assert_eq!(status(), OpStatus::Stale, "the drill is suppressed");
    h.execute(&world, EditOperationParams::with_suppressed(&world, "D1", false).expect("back"));
    assert_eq!(status(), OpStatus::Ok);
    folder(&world, &mut h, &ROW, &[OP]);
    assert_eq!(status(), OpStatus::Stale, "a folder with two copies");
    // A path of two copies: a copy more, and a copy of the drill that goes off.
    let (world, mut h) = bored(&f, &[("D1", 0.0), ("D2", 60.0)]);
    folder(&world, &mut h, &ROW, &[OP]);
    path_of(generated(&world, &mut h, true), "two copies");
    let status = || operation::status_of(&world, &model::find_by_name(&world, OP).expect("op"));
    assert_eq!(status(), OpStatus::Ok);
    change(&world, OP, |d| d.disabled_instances = vec![2]);
    assert_eq!(status(), OpStatus::Stale, "copy 2 is off");
    change(&world, OP, |d| d.disabled_instances = vec![]);
    assert_eq!(status(), OpStatus::Ok);
    h.execute(&world, EditOperationParams::with_suppressed(&world, "D2", true).expect("suppress"));
    assert_eq!(status(), OpStatus::Stale, "the drill of copy 2 is suppressed");
}

/// Two changes that leave the cuts ahead as they are and still take the credit of the drill away.
#[test]
fn a_drill_that_loses_its_place_makes_the_path_stale() {
    let f = wide();
    let status = |world: &World| operation::status_of(world, &model::find_by_name(world, OP).expect("op"));
    let (world, mut h) = bored(&f, &[("D1", 0.0)]);
    path_of(generated(&world, &mut h, true), "alone");
    folder(&world, &mut h, &ROW, &["D1"]);
    change(&world, "D1", |d| d.disabled_instances = vec![1, 2]);
    assert_eq!(status(&world), OpStatus::Stale, "each copy of the drill is off");
    core(generated(&world, &mut h, true), "each copy of the drill is off");

    // A Circular without a path, a probe, the drill: then the drill first.
    let (world, mut h) = base(&f);
    let p = circular(&world, 12.0, 20.0, 10.0);
    h.execute(&world, CreateOperation::new(&world, "Other", EM10, SrcRef::Entity(PART.into()), p).expect("create"));
    touch(&world, &mut h, Some(0));
    drilled(&world, &mut h, &f, "D1", through(12.0));
    add(&world, &mut h, &f);
    path_of(generated(&world, &mut h, true), "the drill is after the probe");
    assert_eq!(status(&world), OpStatus::Ok);
    h.execute(&world, ReorderOperation::new(&world, "D1", "Touch", false).expect("reorder"));
    h.execute(&world, ReorderOperation::new(&world, "Other", "Touch", true).expect("reorder"));
    let order: Vec<String> = camcraft_app::setup::operation_order(&world).into_iter().map(|(n, _)| n).collect();
    assert_eq!(order, ["D1", "Touch", "Other", OP]);
    assert_eq!(status(&world), OpStatus::Stale, "the drill is before the probe");
    core(generated(&world, &mut h, true), "the drill is before the probe");
}

fn mill(world: &World) -> OpParams {
    let mut p = operation::seed_params(OpType::Circular.ordinal());
    operation::seed_for_tool(world, &mut p, &catalog().into_iter().find(|(n, _)| *n == EM10).map(|(_, t)| t).expect("tool"));
    p
}

pub(super) fn circular(world: &World, r: f64, top: f64, bottom: f64) -> OpParams {
    let mut p = mill(world);
    if let OpParams::Circular { radius, clearance_z, bottom_z, top_z, .. } = &mut p {
        (*radius, *clearance_z, *bottom_z, *top_z) = (r, Height::fixed(CLEAR), Height::fixed(bottom), Height::fixed(top));
    }
    p
}

/// An operation ahead lowered the stock at the first copy only: each copy starts over the stock that stands there.
#[test]
fn the_stock_is_read_at_each_copy() {
    let lowered = |f: &Fix| {
        let (world, mut h) = base(f);
        set_planner_choice(&world, true);
        h.execute(&world, CreateOperation::new(&world, "Low", EM10, SrcRef::Stock, circular(&world, 40.0, 26.0, 20.0)).expect("create"));
        h.execute(&world, GenerateOperation::new(&world, "Low").unwrap_or_else(|e| panic!("ahead: {e}")));
        (world, h)
    };
    let high = |path: &Toolpath| path.moves.iter().filter(|m| m.feed.is_some()).map(|m| m.from.z).fold(f64::NEG_INFINITY, f64::max);
    for edit in [(|_| {}) as Edit, helical] {
        let f = Fix { edit, ..Fix::one(EM10, 16.0, 20.0, 8.0) }.with(|f| f.stock = [300.0, 300.0, 26.0]);
        let (world, mut h) = lowered(&f);
        add(&world, &mut h, &f);
        let alone = high(&path_of(generated(&world, &mut h, true), "alone"));
        assert!(alone < 23.0, "the hole starts at the lowered stock: Z{alone}");
        folder(&world, &mut h, &ROW, &[OP]);
        let both = high(&path_of(generated(&world, &mut h, true), "two copies"));
        assert!(both >= 26.0, "the second copy has the raw stock over it: Z{both}");
        // In the same folder the operation ahead lowers each copy before the hole is cut.
        let (world, mut h) = lowered(&f);
        add(&world, &mut h, &f);
        folder(&world, &mut h, &ROW, &["Low", OP]);
        let each = high(&path_of(generated(&world, &mut h, true), "one folder"));
        assert!(each < 23.0, "each copy is lowered: Z{each}");
        // A probe that moves the zero ends that: what it cut has no place that is known.
        let (world, mut h) = lowered(&f);
        touch(&world, &mut h, Some(0));
        add(&world, &mut h, &f);
        for members in [&[][..], &[OP], &["Low"]] {
            if !members.is_empty() {
                folder(&world, &mut h, &ROW, members);
            }
            let raw = high(&path_of(generated(&world, &mut h, true), "after the probe"));
            assert!(raw >= 26.0, "{members:?}: the zero moved after the stock was lowered: Z{raw}");
        }
    }
    let f = Fix::one(EM10, 40.0, 20.0, 0.0).with(|f| f.stock = [300.0, 300.0, 26.0]);
    let (world, mut h) = lowered(&f);
    let p = circular(&world, 20.0, 20.0, 0.0);
    h.execute(&world, CreateOperation::new(&world, OP, EM10, SrcRef::Entity(PART.into()), p).expect("create"));
    let first = |path: &Toolpath| path.moves.iter().filter(|m| m.arc.is_some()).map(|m| m.from.z).fold(f64::NEG_INFINITY, f64::max);
    assert!(first(&path_of(generated(&world, &mut h, true), "Circular alone")) < 20.0);
    folder(&world, &mut h, &ROW, &[OP]);
    let path = path_of(generated(&world, &mut h, true), "Circular, two copies");
    assert!(high(&path) >= 26.0 && first(&path) >= 20.9, "the first level is one stepdown under the raw stock: Z{}", first(&path));
    // A probe that moves the zero after the stock was lowered: the ladder starts at the raw stock at one place too.
    let (world, mut h) = lowered(&f);
    touch(&world, &mut h, Some(0));
    let p = circular(&world, 20.0, 20.0, 0.0);
    h.execute(&world, CreateOperation::new(&world, OP, EM10, SrcRef::Entity(PART.into()), p).expect("create"));
    let path = path_of(generated(&world, &mut h, true), "Circular, after the probe");
    assert!(high(&path) >= 26.0 && first(&path) >= 20.9, "the zero moved: Z{}, Z{}", high(&path), first(&path));
}

/// The shank of a V2 Circular clears a block that was lowered round the hole, and not after a probe that moves the zero.
#[test]
fn a_probe_ends_the_credit_of_a_lowered_block_for_the_shank_of_a_circular() {
    let f = Fix::one(EM6, 11.0, 14.0, 1.0).with(|f| f.stock = [300.0, 300.0, 22.0]);
    for slot in [None, Some(0)] {
        let (world, mut h) = base(&f);
        let wide = catalog().into_iter().find(|(n, _)| *n == EM10).map(|(_, t)| t).expect("tool");
        h.execute(&world, AddTool::new(&world, EM10, wide).expect("tool"));
        set_planner_choice(&world, true);
        h.execute(&world, CreateOperation::new(&world, "Low", EM10, SrcRef::Stock, circular(&world, 20.0, 22.0, 14.0)).expect("create"));
        h.execute(&world, GenerateOperation::new(&world, "Low").unwrap_or_else(|e| panic!("ahead: {e}")));
        touch(&world, &mut h, slot);
        let mut p = circular(&world, 5.5, 14.0, 1.0);
        if let OpParams::Circular { stepdown, .. } = &mut p {
            *stepdown = 2.0;
        }
        h.execute(&world, CreateOperation::new(&world, OP, EM6, SrcRef::Entity(PART.into()), p).expect("create"));
        let planned = generated(&world, &mut h, true);
        if slot.is_none() {
            path_of(planned, "the zero stays");
        } else {
            let why = refusal(planned, "the zero moved");
            assert!(why.contains("the shank (Ø8.0)") && why.contains("Z22.000"), "{why}");
        }
    }
}

/// The ramp limit of the tool reaches the wall helix through the application.
#[test]
fn the_ramp_limit_of_the_tool_holds_the_wall_helix() {
    let f = Fix { edit: helical, ..Fix::one(EM10, 12.0, 20.0, 0.0) };
    let run = |limit: Option<f64>| {
        let (world, mut h) = base(&f);
        let mut t = model::tool_of(&world, &model::find_by_name(&world, EM10).expect("tool entity")).expect("tool");
        t.catalog.max_ramp_deg = limit;
        h.execute(&world, AddTool::new(&world, "LIMITED", t).expect("tool"));
        h.execute(&world, CreateOperation::new(&world, OP, "LIMITED", SrcRef::Entity(PART.into()), params(&world, &f)).expect("create"));
        generated(&world, &mut h, true)
    };
    path_of(run(None), "no limit");
    path_of(run(Some(9.1)), "9.0 degrees under a limit of 9.1");
    let why = refusal(run(Some(4.0)), "9.0 degrees over a limit of 4");
    assert!(why.contains("a helix of 9.0 deg, steeper than the 4.0 deg that the maker of the tool allows: set the stepdown (the helix pitch) to 0.439 mm or less"), "{why}");
}

/// The steepest arc of a path (degrees).
fn steepest(path: &Toolpath) -> f64 {
    let slope = |m: &camcraft_app::cl::Move| {
        m.arc.map_or(0.0, |a| {
            let (r, sweep) = a.radius_sweep(m.from, m.to);
            (m.from.z - m.to.z).atan2(r * sweep).to_degrees()
        })
    };
    path.moves.iter().map(slope).fold(0.0, f64::max)
}

/// A 45 that was typed for a Ramp transition stays stored when its row is hidden, and a typed 3.0 in Helix angle is a typed
/// one: the entry helix of Rings and of Circular reads what the page shows.
#[test]
fn the_entry_helix_reads_the_rows_that_the_page_shows() {
    let f = Fix::one(EM10, 24.0, 20.0, 0.0);
    let run = |kind: OpType, edit: fn(&mut camcraft_app::links::Links)| {
        let (world, mut h) = base(&f);
        let mut p = if kind == OpType::Bore { params(&world, &f) } else { circular(&world, 12.0, 20.0, 0.0) };
        match &mut p {
            OpParams::Bore { entry, links, .. } => {
                *entry = camcraft_app::machining3d::Entry3D::Helix;
                edit(links);
            }
            OpParams::Circular { entry, helix_radius, links, .. } => {
                (*entry, *helix_radius) = (camcraft_app::machining3d::Entry3D::Helix, 3.0);
                edit(links);
            }
            _ => panic!("a hole"),
        }
        h.execute(&world, CreateOperation::new(&world, OP, EM10, SrcRef::Entity(PART.into()), p).expect("create"));
        generated(&world, &mut h, true)
    };
    for (kind, rule) in [(OpType::Bore, 10.0), (OpType::Circular, 3.0)] {
        let deg = |edit| steepest(&path_of(run(kind, edit), "planned"));
        assert!(deg(|_| ()) <= rule + 0.01);
        assert!(deg(|l| l.ramp_angle = 45.0) <= rule + 0.01, "{kind}: a hidden 45 drives the helix");
        let typed = deg(|l| l.approach.helix_angle = 3.0);
        assert!(typed <= 3.01 && typed > 2.7, "{kind}: 3.0 is typed, {typed}");
        let why = refusal(run(kind, |l| l.approach.helix_angle = 45.0), "45 typed");
        assert!(why.contains("set Helix angle over 0 and up to 15 degrees"), "{why}");
    }
}
