//! #9139: a round, a stepped model or a turned box does not fill its bounds.
//! A setup that takes it and declares a full block of the same height has
//! material in the empty part. A disc there feeds with its holder in that
//! material: verify must name it and the post must refuse it. The cuts of the
//! earlier setup stay air where the carried stock was.
//!
//! Provenance: the jobs of the issue, our own synthetic fixtures; no
//! vendor material.
//!
//! Gate map (#9139): covers app::rest (declared_past, declared_over,
//! staged), app::operation (carried_stock, stamp_9073), app::posting (the gate).
//! Lane shape: all tests here run in seconds.

use camcraft_app::commands::{AddTool, AlignPartToSetup, CreateOperation};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Mesh, Point3};
use camcraft_app::model;
use camcraft_app::operation::{DECLARED_GAPS_NOTED, SrcRef};
use camcraft_app::rest::{self, DeclaredReach, declared_reach};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::verify::Warning;

use super::declared_over_9073::{Doc, block, channel, disc, disc_at, posts, probe, refused, sources};

pub(super) const ROUND: StockShape = StockShape::Cylinder { diameter: 100.0, height: 30.0 };

pub(super) fn full(dx: f64, dy: f64, dz: f64) -> StockShape {
    StockShape::Box { dx, dy, dz }
}

/// 100 x 40, 30 mm high at X < 0 and 10 mm high at X > 0.
pub(super) fn stepped() -> Mesh {
    let outline = [(-50.0, 0.0), (0.0, 0.0), (50.0, 0.0), (50.0, 10.0), (0.0, 10.0), (0.0, 30.0), (-50.0, 30.0)];
    extruded(&outline, &[[0, 1, 4], [0, 4, 5], [0, 5, 6], [1, 2, 3], [1, 3, 4]])
}

/// The outline (X, Z), counterclockwise and cut into `caps`, from Y-20 to Y20.
pub(super) fn extruded(outline: &[(f64, f64)], caps: &[[usize; 3]]) -> Mesh {
    let p = |i: usize, y: f64| Point3::new(outline[i].0, y, outline[i].1);
    let mut f = Vec::new();
    for i in 0..outline.len() {
        let n = (i + 1) % outline.len();
        super::quad(p(i, -20.0), p(i, 20.0), p(n, 20.0), p(n, -20.0), &mut f);
    }
    for &[a, b, c] in caps {
        f.push(super::Triangle::new(p(a, -20.0), p(b, -20.0), p(c, -20.0)));
        f.push(super::Triangle::new(p(a, 20.0), p(c, 20.0), p(b, 20.0)));
    }
    Mesh::from_facets(f)
}

pub(super) fn round() -> Doc {
    Doc::carrying(None, ROUND, Location::default())
}

pub(super) fn from_step() -> Doc {
    Doc::carrying(Some(stepped()), StockShape::FromModel { source: "blank".into() }, Location::default())
}

/// A box of 100 x 40 x 30 that Setup2 sees turned 45 degrees about Z.
fn turned() -> Doc {
    let mut d = Doc::new(30.0, None);
    let w = &d.world;
    d.history.execute(w, AlignPartToSetup::angles(w, "Setup2", [0.0, 0.0, 45.0]).expect("turn"));
    d
}

/// A bar of 30 mm that lies along X, from Z0 to Z30.
fn laid() -> Doc {
    let s = std::f64::consts::FRAC_1_SQRT_2;
    let at = Location { pos: Point3::new(-50.0, 0.0, 15.0), rot: [0.0, s, 0.0, s] };
    Doc::carrying(None, StockShape::Cylinder { diameter: 30.0, height: 100.0 }, at)
}

pub(super) fn holder_hits(d: &Doc) -> bool {
    d.verdict().1.iter().any(|w| matches!(w, Warning::ShankHit { .. }))
}

pub(super) fn reach(d: &Doc, setup: &str) -> Option<DeclaredReach> {
    declared_reach(&d.world, "Disc", Some(setup))
}

type Job = (&'static str, fn() -> Doc, StockShape, (f64, f64));

/// Each job has the disc beside the declared block and far from the carried
/// stock.
pub(super) fn jobs() -> [Job; 4] {
    [
        ("a round", round, full(100.0, 100.0, 30.0), (44.0, 58.0)),
        ("a stepped model", from_step, full(100.0, 40.0, 30.0), (25.0, 28.0)),
        ("a turned box", turned, full(90.0, 90.0, 30.0), (38.0, 53.0)),
        // A hair under the top of the bar: its facets do not reach Z30.
        ("a lying bar", laid, full(100.0, 40.0, 29.0), (0.0, 28.0)),
    ]
}

/// The jobs of the issue: the holder feeds through the declared material. A
/// path that was made before the block was declared reads Stale one time.
#[test]
fn a_block_over_an_empty_part_of_the_carried_stock_holds_the_post() {
    for (what, doc, declared, (x, y)) in jobs() {
        for src in sources() {
            let mut d = doc();
            d.add("Disc", "Short", src.clone(), disc_at(x, y));
            assert_eq!(reach(&d, "Setup2"), None, "{what}: nothing is declared");
            d.declare(declared.clone());
            assert!(!d.fresh("Disc"), "{what}, {src:?}: the declared block is judged: stale");
            d.generate("Disc");
            assert!(d.fresh("Disc"), "{what}, {src:?}: stale one time only");
            assert_eq!(reach(&d, "Setup2"), Some(DeclaredReach::Gaps), "{what}");
            refused(&format!("{what}, {src:?}"), &d);
        }
    }
}

/// A lying bar under a taller block is the case of #9073. The section of the
/// bar is pinned in `stock_sim::declared_gaps`: the holder law does not read it.
#[test]
fn a_taller_block_over_a_lying_bar_holds_the_post() {
    let mut d = laid();
    d.declare(full(100.0, 40.0, 40.0));
    d.add("Disc", "Short", SrcRef::Stock, disc(28.0));
    assert_eq!(reach(&d, "Setup2"), Some(DeclaredReach::Over));
    refused("40 mm over a bar of 30 mm", &d);
}

#[test]
fn a_disc_clear_of_the_declared_block_posts() {
    for (what, doc, declared, (x, y)) in jobs() {
        for src in sources() {
            let mut d = doc();
            d.declare(declared.clone());
            d.add("Disc", "Short", src.clone(), disc_at(x, y + 30.0));
            posts(&format!("{what}, {src:?}"), &d);
        }
    }
    // The holder just clear of the block.
    for src in sources() {
        let mut d = round();
        d.declare(full(100.0, 100.0, 30.0));
        d.add("Disc", "Short", src.clone(), disc_at(44.0, 65.0));
        assert!(!holder_hits(&d), "{src:?}: {:?}", d.verdict().1);
    }
}

/// A pocket that Setup1 cut in the round is air for Setup2, in the two grids
/// of the program ahead; the corner that only Setup2 declares is material, and
/// the cut of Setup2 itself goes through it.
#[test]
fn a_cut_of_the_earlier_setup_stays_air_where_the_carried_stock_was() {
    let mut d = round();
    d.activate("Setup1");
    d.add("Before", "Mill", SrcRef::Stock, channel());
    d.activate("Setup2");
    d.declare(full(100.0, 100.0, 30.0));
    d.add("Own", "Mill", SrcRef::Stock, {
        let mut own = channel();
        if let camcraft_app::operation::OpParams::Slot { a, b, width, .. } = &mut own {
            (*a, *b, *width) = (Point2::new(-46.0, -46.0), Point2::new(-46.0, -30.0), 8.0);
        }
        own
    });
    d.add("Disc", "Short", SrcRef::Stock, disc_at(44.0, 58.0));
    let left = rest::prior_plan(&d.world, "Disc", Some("Setup2"), 3.0).expect("readable").expect("a plan").simulate().expect("left");
    let mask = rest::stage_prior(&d.world, "Disc", Some("Setup2"), 3.0).expect("staged").simulate().expect("cut").grid.expect("a mask");
    for (what, grid) in [("left", &left), ("mask", &mask)] {
        let top = |x: f64, y: f64| grid.top_at(grid.col(Point2::new(x, y)).expect("on the grid"));
        assert_eq!(top(0.0, 15.0), 10.0, "{what}: Setup1 cut it");
        assert_eq!(top(-35.0, 0.0), 30.0, "{what}: carried and uncut");
        assert_eq!(top(46.0, 46.0), 30.0, "{what}: declared and uncut");
        assert_eq!(top(-46.0, -46.0), 10.0, "{what}: Setup2 cut it");
    }
    refused("the corner that is not cut", &d);
}

/// The same shape declared again has no gap: its grid is the grid with no
/// declared stock. A box that is square to the two setups is not read at all:
/// its stamp has no salt.
#[test]
fn a_declared_stock_equal_to_the_carried_one_changes_nothing() {
    let same = StockShape::FromModel { source: "blank".into() };
    for (what, doc, declared, (x, y)) in [
        ("a round", round as fn() -> Doc, ROUND, (44.0, 44.0)),
        ("a stepped model", from_step, same, (25.0, 0.0)),
    ] {
        let mut read = Vec::new();
        for own in [None, Some(declared)] {
            let mut d = doc();
            if let Some(shape) = own {
                d.declare(shape);
            }
            d.add("Channel", "Mill", SrcRef::Stock, channel());
            d.add("Disc", "Short", SrcRef::Stock, disc_at(x, y + 30.0));
            assert_eq!(notes(&d), Vec::<String>::new(), "{what}");
            let left = rest::prior_plan(&d.world, "Disc", Some("Setup2"), 3.0).expect("readable").expect("a plan").simulate().expect("left");
            let in_the_empty_part = left.col(Point2::new(x, y)).map(|c| left.top_at(c));
            assert!(in_the_empty_part.is_none_or(|top| top < 29.0), "{what}: {in_the_empty_part:?}");
            read.push((left.stock_z, left.tops().collect::<Vec<_>>()));
        }
        assert!(read[0] == read[1], "{what}: the two grids are equal");
    }
    let mut d = Doc::new(30.0, Some(block(100.0, 30.0)));
    d.add("Disc", "Short", SrcRef::Stock, disc(28.0));
    assert_eq!(reach(&d, "Setup2"), None, "a square box fills its bounds");
    assert_eq!(notes(&d), Vec::<String>::new());
}

pub(super) fn notes(d: &Doc) -> Vec<String> {
    let tp = model::toolpath_of(&d.world, &model::find_by_name(&d.world, "Disc").expect("op")).expect("path");
    tp.path.notes.iter().filter(|n| n.starts_with(DECLARED_GAPS_NOTED)).cloned().collect()
}

#[test]
fn the_path_names_the_two_setups_of_the_gap() {
    let mut d = round();
    d.declare(full(100.0, 100.0, 30.0));
    d.add("Disc", "Short", SrcRef::Stock, disc_at(44.0, 58.0));
    let said = notes(&d);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].contains("'Setup1'") && said[0].contains("'Setup2'"), "{}", said[0]);
}

/// An edit of the declared block after the path was made is read.
#[test]
fn an_edit_of_the_declared_block_reads_stale() {
    for src in sources() {
        let mut d = round();
        // The two blocks are inside the bounds of the round.
        d.declare(full(100.0, 60.0, 30.0));
        d.add("Disc", "Short", src.clone(), disc_at(44.0, 58.0));
        assert!(!holder_hits(&d), "{src:?}: 60 wide: {:?}", d.verdict().1);
        d.declare(full(100.0, 100.0, 30.0));
        assert!(!d.fresh("Disc"), "{src:?}: a wider block: stale");
        d.generate("Disc");
        refused(&format!("{src:?}: 100 wide"), &d);
    }
}

/// The same round, or a smaller one on its axis, has no gap at each turn about
/// Z. The facets of the two agree only at a step of 11.25 degrees, so 30 and 60
/// degrees left slivers at the rim. A round that stands past it is read.
#[test]
fn an_equal_round_has_no_gap_after_a_turn_about_z() {
    let wide = |diameter: f64| StockShape::Cylinder { diameter, height: 30.0 };
    for turn in [30.0, 45.0, 60.0, 90.0] {
        let doc = || {
            let mut d = round();
            let w = &d.world;
            d.history.execute(w, AlignPartToSetup::angles(w, "Setup2", [0.0, 0.0, turn]).expect("turn"));
            d
        };
        for same in [ROUND, wide(90.0)] {
            let mut d = doc();
            d.declare(same.clone());
            d.add("Disc", "Short", SrcRef::Stock, disc_at(0.0, 90.0));
            assert_eq!(reach(&d, "Setup2"), None, "{turn} degrees, {same:?}");
            assert_eq!(notes(&d), Vec::<String>::new(), "{turn} degrees, {same:?}");
        }
        let mut d = doc();
        d.declare(wide(104.0));
        d.add("Disc", "Short", SrcRef::Stock, disc_at(0.0, 90.0));
        assert_eq!(reach(&d, "Setup2"), Some(DeclaredReach::Gaps), "{turn} degrees: 2 mm past the carried round");
    }
}

/// A smaller round beside the axis is not a bar in the bar: it is inside the
/// bounds of the carried round and stands 5.5 mm past it on the diagonal. The
/// holder is 0.6 mm clear of the carried round, so only the gap can name it.
#[test]
fn a_smaller_round_beside_the_axis_is_read() {
    for src in sources() {
        let mut d = round();
        d.declare_at(StockShape::Cylinder { diameter: 60.0, height: 30.0 }, Point3::new(18.0, 18.0, 0.0));
        d.add("Disc", "Short", src.clone(), disc_at(45.0, 45.0));
        assert_eq!(reach(&d, "Setup2"), Some(DeclaredReach::Gaps), "{src:?}");
        refused(&format!("{src:?}"), &d);
    }
}

/// The holder is 0.1 mm in the side of a block that is narrower than the carried
/// model, over its low half. That is less than half a column, so the disc of the
/// holder can hold no column centre of the block: the columns beside it name it.
#[test]
fn a_holder_just_in_the_side_of_the_declared_block_is_refused() {
    for i in 0..8 {
        // The holder is 13 mm about the centre of the disc.
        let side = 14.0 + 0.05 * f64::from(i);
        let mut d = from_step();
        d.declare(full(100.0, 2.0 * side, 30.0));
        d.add("Disc", "Short", SrcRef::Stock, disc_at(25.0, side + 12.9));
        refused(&format!("0.1 mm in the side at Y{side}"), &d);
    }
}

/// A probe ahead cuts nothing and must not refuse the read of the gap.
#[test]
fn a_probe_ahead_does_not_refuse_the_gap() {
    let mut d = round();
    d.declare(full(100.0, 100.0, 30.0));
    let w = &d.world;
    d.history.execute(w, AddTool::new(w, "PROBE-4", camcraft_app::tools::probe_tool(4.0, 30.0)).expect("probe"));
    d.history.execute(w, CreateOperation::new(w, "Probe", "PROBE-4", SrcRef::Stock, probe()).expect("probe op"));
    d.add("Disc", "Short", SrcRef::Stock, disc_at(44.0, 58.0));
    // The probe has no path here, and that alone holds the post.
    let (feed, warns, _) = d.verdict();
    assert!(feed && d.fresh("Disc"), "{warns:?}");
    assert_eq!(notes(&d).len(), 1);
}

/// #9091 Row 4 (comment 8080945542): a carried round bar D40 x 30 in a declared
/// box 40 x 40 x 30 with a disc at X27 Y27 already refuses the holder in the
/// corner on `main` via `#9139`.
#[test]
fn a_carried_round_bar_in_a_declared_box_of_equal_height_refuses_on_main() {
    let mut d = Doc::carrying(None, StockShape::Cylinder { diameter: 40.0, height: 30.0 }, Location::default());
    d.declare(full(40.0, 40.0, 30.0));
    d.add("Disc", "Short", SrcRef::Stock, disc_at(27.0, 27.0));
    assert_eq!(reach(&d, "Setup2"), Some(DeclaredReach::Gaps));
    refused("D40x30 bar in 40x40x30 declared box at X27 Y27", &d);
}
