//! #9347: a feed straight down at a copy of a pattern folder, with a tool that does not cut at its centre. The first place is off the
//! block, so the planner permits the plunge there. At a copy it can go into solid, and that holds the post.
//! Provenance: our own synthetic fixtures.

use camcraft_app::commands::{CreateOperation, CreatePatternFolder, GenerateOperation, ImportModel, SetPatternInstanceEnabled, SetStock};
use camcraft_app::geometry::cube;
use camcraft_app::operation::{OpType, seed_params, status_of};
use camcraft_app::pattern_folder::folder_of_member;
use camcraft_app::schema::{Location, PatternKind, PatternOrder};

use super::*;

// #9367: beside a block that only another folder shows.
#[path = "plunge_of_others_9367.rs"]
mod of_others;

const BACK: [f64; 3] = [0.0, -1.0, 0.0];
/// Where the seed contour goes down, from the middle of the coupon.
const DOWN: [f64; 2] = [18.292, -7.058];

/// The block of 100 x 40 x 30, in Setup1 or carried into Setup2, and a coupon of 20 x 10 from Z24 to Z30 with its middle at `at`.
fn coupon(setup: &str, at: [f64; 2], center_cutting: bool) -> Doc {
    coupon_to(30.0, setup, at, center_cutting)
}

fn coupon_to(top: f64, setup: &str, at: [f64; 2], center_cutting: bool) -> Doc {
    let mut d = Doc::new(30.0, None);
    d.activate(setup);
    let w = &d.world;
    let mill = Tool { center_cutting, flute_len: 20.0, shank_d: 6.0, holder_d: 20.0, ..catalog_tool("EM-0600-4FL") };
    d.history.execute(w, AddTool::new(w, "Flat", mill).expect("tool"));
    let part = cube(Point3::new(at[0] - 10.0, at[1] - 5.0, 24.0), Point3::new(at[0] + 10.0, at[1] + 5.0, top));
    d.history.execute(w, ImportModel::from_mesh("coupon", part));
    d
}

/// The seed contour from Z30 to Z27 in one level.
fn contour() -> OpParams {
    let mut p = seed_params(OpType::Contour.ordinal());
    if let OpParams::Contour { top_z, bottom_z, retract_z, clearance_z, stepdown, entry, .. } = &mut p {
        (*top_z, *bottom_z, *stepdown) = (Height::fixed(30.0), Height::fixed(27.0), 3.0);
        (*retract_z, *clearance_z) = (Height::fixed(40.0), Height::fixed(55.0));
        *entry = camcraft_app::machining3d::Entry3D::Plunge;
    }
    p
}

fn on_coupon() -> SrcRef {
    SrcRef::Entity("coupon".into())
}

/// A slot along X from Z30 to Z10, 12 wide about Y `y`. It starts at X12, beside the coupon and under the plunge.
fn slot(y: f64) -> OpParams {
    let mut p = super::super::declared_over_9073::channel();
    if let OpParams::Slot { a, b, width: w, .. } = &mut p {
        (*a, *b, *w) = (Point2::new(18.0, y), Point2::new(45.0, y), 12.0);
    }
    p
}

type Row = ([f64; 3], u32, f64);

fn put_in_folder(d: &mut Doc, members: &[&str], (dir, count, spacing): Row, order: PatternOrder, off: &[u32]) {
    let w = &d.world;
    let names: Vec<String> = members.iter().map(|m| (*m).to_owned()).collect();
    d.history.execute(w, CreatePatternFolder::new(w, &PatternKind::Linear { dir, count, spacing }, order, &names).expect("folder"));
    let key = folder_of_member(w, members[0]).expect("a folder").0;
    for n in off {
        d.history.execute(w, SetPatternInstanceEnabled::new(w, &key, *n, false).expect("copy"));
    }
    members.iter().for_each(|m| d.generate(m));
}

/// The folder of "Op" can show a block to the slot ahead of it, so that one is made again (#9299).
fn after_a_later_folder(d: &mut Doc) {
    d.generate("Slot");
    assert!(d.fresh("Op"), "the slot is as it was");
}

/// `None`: "Op" has no finding and the program posts. Else its plunge is the one finding, and this is the refusal.
fn held(d: &Doc) -> Option<String> {
    let tp = model::toolpath_of(&d.world, &model::find_by_name(&d.world, "Op").expect("op")).expect("path");
    let posted = posting::post_setup_unwritten(&d.world).map(|_| ()).map_err(|e| format!("{e:?}"));
    if tp.warnings.is_empty() {
        assert_eq!(posted, Ok(()));
        return None;
    }
    assert!(tp.warnings.iter().all(|w| matches!(w, Warning::CenterCutPlunge { .. })), "{:?}", tp.warnings);
    let said = tp.path.notes.iter().find(|n| n.contains("does not cut at its centre")).expect("a note");
    let refusal = posted.expect_err("a named plunge holds the post");
    assert!(refusal.contains(said.as_str()), "{refusal}");
    Some(refusal)
}

/// The contour with its first place at `at`, in a folder.
fn job(setup: &str, at: [f64; 2], row: Row, off: &[u32]) -> Doc {
    let mut d = coupon(setup, at, false);
    d.add("Op", "Flat", on_coupon(), contour());
    put_in_folder(&mut d, &["Op"], row, PatternOrder::ByTool, off);
    d
}

/// The four rows of the issue, and the copies on and off.
#[test]
fn a_plunge_into_the_block_at_a_copy_holds_the_post_and_names_the_copy() {
    for setup in ["Setup1", "Setup2"] {
        let into = held(&job(setup, [0.0, 80.0], (BACK, 2, 75.0), &[])).expect("copy 2 is in the block");
        assert!(into.contains("copy 2 of the pattern folder"), "{setup}: {into}");
        assert_eq!(held(&job(setup, [0.0, 80.0], (BACK, 2, 20.0), &[])), None, "{setup}: copy 2 is off the block");
        assert_eq!(held(&job(setup, [0.0, 80.0], (BACK, 2, 75.0), &[2])), None, "{setup}: only copy 1 on");
        assert!(held(&job(setup, [0.0, 80.0], (BACK, 2, 75.0), &[1])).is_some(), "{setup}: only copy 2 on");
        let third = held(&job(setup, [0.0, 80.0], (BACK, 3, 37.5), &[])).expect("copy 3 is in the block");
        assert!(third.contains("copy 3 of the pattern folder"), "{setup}: {third}");

        let mut d = coupon(setup, [0.0, 80.0], false);
        d.add("Op", "Flat", on_coupon(), contour());
        assert_eq!(held(&d), None, "{setup}: in no folder, off the block");
        let mut d = coupon(setup, [0.0, 5.0], false);
        let w = &d.world;
        d.history.execute(w, CreateOperation::new(w, "Op", "Flat", on_coupon(), contour()).expect("create"));
        let said = match GenerateOperation::new(w, "Op") {
            Err(e) => format!("{e:?}"),
            Ok(c) => {
                d.history.execute(w, c);
                format!("{:?}", status_of(w, &model::find_by_name(w, "Op").expect("op")))
            }
        };
        assert!(said.contains("not centre-cutting"), "{setup}: in no folder, in the block: {said}");
    }
}

#[test]
fn a_tool_that_cuts_at_its_centre_posts() {
    let mut d = coupon("Setup1", [0.0, 80.0], true);
    d.add("Op", "Flat", on_coupon(), contour());
    put_in_folder(&mut d, &["Op"], (BACK, 2, 75.0), PatternOrder::ByTool, &[]);
    assert_eq!(held(&d), None);
}

/// A Face goes down beside its area, in air at the first place.
#[test]
fn a_face_is_read_too() {
    let at = |spacing: f64| {
        let mut d = coupon_to(27.0, "Setup1", [0.0, 80.0], false);
        let mut p = seed_params(OpType::Face.ordinal());
        if let OpParams::Face { cut_z, clearance_z, .. } = &mut p {
            (*cut_z, *clearance_z) = (Height::fixed(27.0), Height::fixed(55.0));
        }
        d.add("Op", "Flat", on_coupon(), p);
        put_in_folder(&mut d, &["Op"], (BACK, 2, spacing), PatternOrder::ByTool, &[]);
        held(&d)
    };
    assert!(at(75.0).is_some(), "copy 2 is in the block");
    assert_eq!(at(10.0), None, "copy 2 is off the block");
}

/// A slot ahead that is under the whole plunge at copy 2: in one folder with the contour, by itself at that place, and as a copy of its own folder.
/// One that is under a part of it, or at the place of copy 1 only, leaves stock at copy 2.
#[test]
fn a_copy_where_the_stock_is_cut_down_ahead_posts() {
    for order in [PatternOrder::ByTool, PatternOrder::ByPart] {
        for (y, stands) in [(73.0, false), (68.0, true)] {
            let mut d = coupon("Setup1", [0.0, 80.0], false);
            d.add("Slot", "Mill", SrcRef::Entity("part".into()), slot(y));
            d.add("Op", "Flat", on_coupon(), contour());
            put_in_folder(&mut d, &["Slot", "Op"], (BACK, 2, 75.0), order, &[]);
            assert_eq!(held(&d).is_some(), stands, "in one folder, {order:?}, the slot at Y{y}");
        }
    }
    for (y, folder, stands) in [(-2.0, false, false), (-7.0, false, true), (73.0, false, true), (58.0, true, false)] {
        let mut d = coupon("Setup1", [0.0, 80.0], false);
        d.add("Slot", "Mill", SrcRef::Entity("part".into()), slot(y));
        if folder {
            put_in_folder(&mut d, &["Slot"], (BACK, 2, 60.0), PatternOrder::ByTool, &[]);
        }
        d.add("Op", "Flat", on_coupon(), contour());
        put_in_folder(&mut d, &["Op"], (BACK, 2, 75.0), PatternOrder::ByTool, &[]);
        after_a_later_folder(&mut d);
        assert_eq!(held(&d).is_some(), stands, "the slot at Y{y}, folder {folder}");
    }
}

/// Copy 1 goes down past the end of the block and cuts into it from the side. Copy 2 goes down in the middle of that kerf, on the far
/// side of the coupon, so the two coupons stand 11 mm apart (#9434). With copy 1 off, or with copy 2 at a different place, the stock stands.
#[test]
fn a_copy_that_goes_down_in_the_kerf_of_the_copy_before_it_posts() {
    let v = [-13.0 - DOWN[0], -DOWN[1]];
    let far = v[0].hypot(v[1]);
    let at = |row: Row, off: &[u32]| held(&job("Setup1", [36.0, 0.0], row, off));
    let kerf = ([v[0] / far, v[1] / far, 0.0], 2, far);
    assert_eq!(at(kerf, &[]), None, "in the kerf of copy 1");
    assert!(at(kerf, &[1]).is_some(), "copy 1 is off");
    assert!(at(([-1.0, 0.0, 0.0], 2, 35.0), &[]).is_some(), "beside the kerf");
}

/// The mesh of a round bar of 100 mm ends 0.24 mm inside of the bar at the middle of a flat. The cutter is 0.14 mm in the true bar, and
/// clear of the mesh.
#[test]
fn a_plunge_between_the_mesh_and_the_true_side_of_a_round_bar_is_held() {
    let at = |from_the_axis: f64| {
        let turn = 5.625_f64.to_radians();
        let (x, y) = (from_the_axis * turn.sin() - DOWN[0], from_the_axis * turn.cos() - DOWN[1]);
        let mut d = coupon("Setup1", [x, y + 100.0], false);
        let w = &d.world;
        d.history.execute(w, SetStock::new(w, StockShape::Cylinder { diameter: 100.0, height: 30.0 }, Location::default()).expect("bar"));
        d.add("Op", "Flat", on_coupon(), contour());
        put_in_folder(&mut d, &["Op"], (BACK, 2, 100.0), PatternOrder::ByTool, &[]);
        held(&d)
    };
    assert!(at(52.86).is_some(), "in the true bar");
    assert_eq!(at(53.5), None, "0.5 mm beside it");
}

/// The copies are too many to be read one by one, so nothing proves the plunge clear. The row goes along X, beside
/// each block, with room between the coupons for the lead-in of the mill (#9434).
#[test]
fn a_plunge_at_more_than_256_copies_is_held() {
    let row = |count: u32| held(&job("Setup1", [0.0, 80.0], ([1.0, 0.0, 0.0], count, 40.0), &[]));
    assert_eq!(row(256), None);
    assert!(row(257).expect("held").contains("cannot be read"));
}
