//! #4889: the V2 Bore and the V2 Circular where the grid of the program ahead
//! does not tell the stock of each place: past the edge of the plate of the first
//! one, and after an operation that the program does not cut. And what the stamp
//! holds of the program ahead.
//! Provenance: our own tests.

use super::drills::{Drilled, drilled, through};
use super::places::{change, circular, core, folder, touch};
use super::*;
use camcraft_app::cl::Toolpath;
use camcraft_app::commands::{ActivateSetup, CreateSetup, EditOperationParams, ReorderOperation, SetSetupStockSource};
use camcraft_app::operation::OpStatus;
use camcraft_app::schema::PatternKind;
use camcraft_app::setup_stock::StockSource;

fn row(spacing: f64) -> PatternKind {
    PatternKind::Linear { dir: [1.0, 0.0, 0.0], count: 2, spacing }
}

/// A plate from X-50 to X50 up to Z26 with a hole at `x`, and the operation "Low" that takes a disc round `low` down to Z20.
fn lowered(kind: OpType, edit: Edit, x: f64, low: f64) -> (World, History) {
    let f = Fix { edit, holes: vec![hole(x, 0.0, 16.0, 20.0, 8.0)], ..Fix::one(EM10, 16.0, 20.0, 8.0) }.with(|f| f.stock = [100.0, 100.0, 26.0]);
    let (world, mut h) = base(&f);
    set_planner_choice(&world, true);
    let at = |r: f64, top: f64, bottom: f64, x: f64| {
        let mut p = circular(&world, r, top, bottom);
        if let OpParams::Circular { center, .. } = &mut p {
            *center = Point2::new(x, 0.0);
        }
        p
    };
    h.execute(&world, CreateOperation::new(&world, "Low", EM10, SrcRef::Stock, at(21.0, 26.0, 20.0, low)).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "Low").unwrap_or_else(|e| panic!("ahead: {e}")));
    if kind == OpType::Bore {
        add(&world, &mut h, &f);
    } else {
        h.execute(&world, CreateOperation::new(&world, OP, EM10, SrcRef::Entity(PART.into()), at(8.0, 20.0, 8.0, x)).expect("create"));
    }
    (world, h)
}

/// The highest start of a feed move, and of an arc.
fn starts(planned: Planned, what: &str) -> (f64, f64) {
    let path = path_of(planned, what);
    let high = |arc: bool| path.moves.iter().filter(|m| m.feed.is_some() && (!arc || m.arc.is_some())).map(|m| m.from.z).fold(f64::NEG_INFINITY, f64::max);
    (high(false), high(true))
}

const KINDS: [(OpType, Edit); 3] = [(OpType::Bore, |_| {}), (OpType::Bore, helical), (OpType::Circular, |_| {})];

/// The first place hangs over the edge of the plate, and a copy of it does not: the stock beside the lowered disc of the copy stands
/// where the first place has none. A copy past the plate, or on a plate of its own, has the raw top too.
#[test]
fn a_copy_that_the_plate_of_the_first_place_does_not_tell_has_the_raw_stock() {
    for (kind, edit) in KINDS {
        // The hole, the lowered disc, the shift of the copy, and if the grid tells the copy.
        for (x, low, by, told) in [(-20.0, -20.0, 45.0, true), (-49.0, -33.0, 50.0, false), (0.0, 0.0, 60.0, false), (0.0, 0.0, 400.0, false)] {
            for off in [vec![], vec![1]] {
                let (world, mut h) = lowered(kind, edit, x, low);
                folder(&world, &mut h, &row(by), &["Low", OP]);
                change(&world, OP, |d| d.disabled_instances = off.clone());
                let what = format!("{kind}, a hole at X{x}, a copy at +{by}, off {off:?}");
                let (feed, arc) = starts(generated(&world, &mut h, true), &what);
                if told {
                    assert!(feed < 23.0, "{what}: each copy is lowered: Z{feed}");
                } else {
                    assert!(feed >= 26.0 && arc >= 20.9, "{what}: the raw stock stands there: Z{feed}, Z{arc}");
                }
            }
        }
    }
}

/// A suppressed operation ahead cuts nothing in the program: the hole starts at the raw stock.
#[test]
fn a_suppressed_operation_ahead_lowers_no_stock() {
    let status = |world: &World| operation::status_of(world, &model::find_by_name(world, OP).expect("op"));
    let check = |world: &World, h: &mut History, ahead: &str| {
        let (feed, _) = starts(generated(world, h, true), ahead);
        assert!(feed < 23.0, "{ahead} lowers the stock: Z{feed}");
        h.execute(world, EditOperationParams::with_suppressed(world, ahead, true).expect("suppress"));
        assert_eq!(status(world), OpStatus::Stale, "{ahead} is suppressed");
        let (feed, arc) = starts(generated(world, h, true), ahead);
        assert!(feed >= 26.0 && arc >= 20.9, "{ahead} is suppressed: Z{feed}, Z{arc}");
    };
    for (kind, edit) in KINDS {
        let (world, mut h) = lowered(kind, edit, 0.0, 0.0);
        check(&world, &mut h, "Low");
    }
    for edit in [(|_| {}) as Edit, helical] {
        let f = Fix { edit, ..Fix::one(EM10, 16.0, 20.0, 8.0) }.with(|f| f.stock[2] = 26.0);
        let (world, mut h) = base(&f);
        drilled(&world, &mut h, &Fix { top: 26.0, ..f.clone() }, "D1", Drilled { floor: 20.0, run: 0.0, flat: true, ..through(30.0) });
        add(&world, &mut h, &f);
        check(&world, &mut h, "D1");
    }
}

/// The stamp has each operation ahead with its side of the probe, and the copies of a folder that holds the drill too.
#[test]
fn the_stamp_has_all_that_the_reader_uses() {
    let status = |world: &World| operation::status_of(world, &model::find_by_name(world, OP).expect("op"));
    let f = Fix { edit: helical, ..Fix::one(EM10, 30.0, 20.0, 0.0) }.with(|f| f.stock = [300.0, 300.0, 20.0]);
    let (world, mut h) = base(&f);
    // A drill that was never generated, a probe, a drill: then the two drills change places.
    drilled(&world, &mut h, &f, "D1", through(12.0));
    let like = model::operation_of(&world, &model::find_by_name(&world, "D1").expect("D1")).expect("a drill");
    h.execute(&world, CreateOperation::new(&world, "U", &like.tool, like.src.clone(), like.params.clone()).expect("create"));
    touch(&world, &mut h, Some(0));
    h.execute(&world, ReorderOperation::new(&world, "D1", "Touch", true).expect("reorder"));
    add(&world, &mut h, &f);
    let order = || camcraft_app::setup::operation_order(&world).into_iter().map(|(n, _)| n).collect::<Vec<String>>();
    assert_eq!(order(), ["U", "Touch", "D1", OP]);
    path_of(generated(&world, &mut h, true), "the drill is after the probe");
    assert_eq!(status(&world), OpStatus::Ok);
    h.execute(&world, ReorderOperation::new(&world, "D1", "Touch", false).expect("reorder"));
    h.execute(&world, ReorderOperation::new(&world, "U", "Touch", true).expect("reorder"));
    assert_eq!(order(), ["D1", "Touch", "U", OP]);
    assert_eq!(status(&world), OpStatus::Stale, "the drill is before the probe");
    core(generated(&world, &mut h, true), "the drill is before the probe");

    // One folder: the number of its copies decides how much is read, so it is in the stamp.
    let (world, mut h) = base(&f);
    drilled(&world, &mut h, &f, "D1", through(12.0));
    add(&world, &mut h, &f);
    folder(&world, &mut h, &row(60.0), &["D1", OP]);
    path_of(generated(&world, &mut h, true), "two copies");
    assert_eq!(status(&world), OpStatus::Ok);
    change(&world, OP, |d| d.kind = PatternKind::Linear { dir: [1.0, 0.0, 0.0], count: 3, spacing: 60.0 });
    assert_eq!(status(&world), OpStatus::Stale, "a copy more in the folder of the two");
}

/// The shank is wider than the cutter: at a copy where the cutter is inside the plate and the shank hangs past its edge, the grid does
/// not tell what stands beside the shank.
#[test]
fn a_copy_whose_shank_hangs_past_the_plate_has_the_raw_stock_beside_it() {
    for (by, clear) in [(30.0, true), (56.0, false)] {
        let f = Fix::one(EM6, 11.0, 14.0, 1.0).with(|f| f.stock = [100.0, 100.0, 22.0]);
        let (world, mut h) = base(&f);
        let wide = catalog().into_iter().find(|(n, _)| *n == EM10).map(|(_, t)| t).expect("tool");
        h.execute(&world, AddTool::new(&world, EM10, wide).expect("tool"));
        set_planner_choice(&world, true);
        h.execute(&world, CreateOperation::new(&world, "Low", EM10, SrcRef::Stock, circular(&world, 20.0, 22.0, 14.0)).expect("create"));
        h.execute(&world, GenerateOperation::new(&world, "Low").unwrap_or_else(|e| panic!("ahead: {e}")));
        let mut p = circular(&world, 5.5, 14.0, 1.0);
        if let OpParams::Circular { stepdown, .. } = &mut p {
            *stepdown = 2.0;
        }
        h.execute(&world, CreateOperation::new(&world, OP, EM6, SrcRef::Entity(PART.into()), p).expect("create"));
        folder(&world, &mut h, &row(by), &["Low", OP]);
        let planned = generated(&world, &mut h, true);
        if clear {
            path_of(planned, "each shank is over the plate");
        } else {
            let why = refusal(planned, "the shank of the copy is past the plate");
            assert!(why.contains("the shank (Ø8.0)") && why.contains("Z22.000"), "{why}");
        }
    }
}

/// "Low" in Setup1, and the Circular in Setup2 that starts from what Setup1 leaves. The probe stands at the end of Setup1, or at the
/// start of Setup2.
fn carried(probe_first_setup: bool, slot: Option<u8>) -> (World, History) {
    let (world, mut h) = lowered(OpType::Circular, |_| {}, 0.0, 0.0);
    let p = model::operation_of(&world, &model::find_by_name(&world, OP).expect("op")).expect("op").params;
    h.execute(&world, camcraft_app::commands::DeleteEntity::new(&world, OP).expect("delete"));
    h.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("Setup1"));
    if probe_first_setup {
        touch(&world, &mut h, slot);
    }
    h.execute(&world, CreateSetup::new(&world, Some("Setup2"), Some("Setup1")).expect("Setup2"));
    h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("carried"));
    h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate"));
    if !probe_first_setup {
        touch(&world, &mut h, slot);
    }
    h.execute(&world, CreateOperation::new(&world, OP, EM10, SrcRef::Entity(PART.into()), p).expect("create"));
    (world, h)
}

/// A probe that sets the work offset after a cut of an earlier setup, on each side of the change of setup, and a cut there that the
/// program does not make: the ladder starts at the raw stock, and each switch makes the path out of date.
#[test]
fn a_carried_cut_before_a_probe_lowers_no_stock() {
    let status = |world: &World| operation::status_of(world, &model::find_by_name(world, OP).expect("op"));
    let set = |world: &World, slot: Option<u8>| {
        let e = model::find_by_name(world, "Touch").expect("probe");
        let mut op = model::operation_of(world, &e).expect("probe");
        let OpParams::Probe { set_wcs, .. } = &mut op.params else { panic!("a probe") };
        *set_wcs = slot;
        e.entity_view(world).set(op);
    };
    for first in [true, false] {
        let (world, mut h) = carried(first, None);
        let what = format!("the probe in setup {}", if first { 1 } else { 2 });
        let (_, arc) = starts(generated(&world, &mut h, true), &what);
        assert!(arc < 20.5, "{what}: the cut of Setup1 lowers the ladder: Z{arc}");
        assert_eq!(status(&world), OpStatus::Ok);
        set(&world, Some(0));
        assert_eq!(status(&world), OpStatus::Stale, "{what} sets the offset");
        let (feed, arc) = starts(generated(&world, &mut h, true), &what);
        assert!(feed >= 26.0 && arc >= 20.9, "{what}: the zero moved after the cut: Z{feed}, Z{arc}");
        set(&world, None);
        assert_eq!(status(&world), OpStatus::Stale, "{what} sets the offset no more");
    }
    let (world, mut h) = carried(true, None);
    path_of(generated(&world, &mut h, true), "the cut of Setup1 is made");
    h.execute(&world, EditOperationParams::with_suppressed(&world, "Low", true).expect("suppress"));
    assert_eq!(status(&world), OpStatus::Stale, "the cut of Setup1 is suppressed");
    let (feed, arc) = starts(generated(&world, &mut h, true), "suppressed in Setup1");
    assert!(feed >= 26.0 && arc >= 20.9, "the cut of Setup1 is suppressed: Z{feed}, Z{arc}");
}

/// A drill whose moves get a rotary angle, with the same points: it opens nothing for an upright hole, and the path is out of date.
#[test]
fn the_stamp_has_the_poses_of_a_drill_ahead() {
    let status = |world: &World| operation::status_of(world, &model::find_by_name(world, OP).expect("op"));
    let f = Fix { edit: helical, ..Fix::one(EM10, 30.0, 20.0, 0.0) }.with(|f| f.stock = [300.0, 300.0, 20.0]);
    let (world, mut h) = base(&f);
    drilled(&world, &mut h, &f, "D1", through(12.0));
    add(&world, &mut h, &f);
    path_of(generated(&world, &mut h, true), "an upright drill");
    assert_eq!(status(&world), OpStatus::Ok);
    let e = model::find_by_name(&world, "D1").expect("D1");
    let old = model::toolpath_of(&world, &e).expect("path");
    let mut path: Toolpath = old.path.clone();
    path.moves.iter_mut().for_each(|m| m.rotary = Some(90.0));
    let new = camcraft_app::schema::Toolpath::new(path, Vec::new());
    assert_eq!((new.path_sig(), new.pose_sig() == old.pose_sig()), (old.path_sig(), false));
    e.entity_view(&world).set(new);
    assert_eq!(status(&world), OpStatus::Stale, "the drill has a rotary angle");
    core(generated(&world, &mut h, true), "the drill has a rotary angle");
}

/// The cut of an earlier setup gets another tool axis, with the same points: the stock that is carried in is not the same, so the path
/// is out of date.
#[test]
fn the_stamp_has_the_poses_of_an_earlier_setup() {
    let status = |world: &World| operation::status_of(world, &model::find_by_name(world, OP).expect("op"));
    let (world, mut h) = carried(true, None);
    path_of(generated(&world, &mut h, true), "an upright cut in Setup1");
    assert_eq!(status(&world), OpStatus::Ok);
    let e = model::find_by_name(&world, "Low").expect("Low");
    let old = model::toolpath_of(&world, &e).expect("path");
    let mut path: Toolpath = old.path.clone();
    path.moves.iter_mut().for_each(|m| m.axis = Some([1.0, 0.0, 0.0]));
    let new = camcraft_app::schema::Toolpath::new(path, Vec::new());
    assert_eq!((new.path_sig(), new.pose_sig() == old.pose_sig()), (old.path_sig(), false));
    e.entity_view(&world).set(new);
    assert_eq!(status(&world), OpStatus::Stale, "the cut of Setup1 has another axis");
}
