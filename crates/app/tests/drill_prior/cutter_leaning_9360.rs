//! #9360: a low hop takes the CUTTER along the widest line of a stock that does not stand square to the tool. The outline of
//! the stock is joined from slices and ends inside the metal there, so the hop read as air and the program posted.
//! Provenance: our own synthetic fixtures; the job of the issue.

use camcraft_app::geometry::Mesh;
use camcraft_app::schema::Location;

use super::*;

// #9581: a contact beside what a cut ahead took.
#[path = "contact_beside_cut_9581.rs"]
mod contact_beside_cut;

const EDGE: f64 = 30.0 * std::f64::consts::SQRT_2;
/// Over each stock here: a first rapid under the top has its own finding.
const OVER: f64 = 400.0;
/// The hop, 2 mm under the widest line at Z26.
const HOP: f64 = 24.0;

fn standing(shape: StockShape, about_x: f64, pos: Point3, setup: &str) -> Doc {
    let (s, c) = (about_x.to_radians() * 0.5).sin_cos();
    standing_at(shape, Location { pos, rot: [s, 0.0, 0.0, c] }, setup)
}

fn standing_at(shape: StockShape, at: Location, setup: &str) -> Doc {
    let mut d = Doc::carrying(None, shape, at);
    d.activate(setup);
    d
}

/// A round of 300 mm that lies along X, its axis at Z26.
fn lying_round() -> Doc {
    standing_at(StockShape::Cylinder { diameter: 300.0, height: 100.0 }, Location { pos: Point3::new(-50.0, 0.0, 26.0), rot: [0.5; 4] }, "Setup1")
}

/// The stock of `d` as a model that is the raw stock, and not the finished part.
fn as_model(d: &Doc) -> Doc {
    let facets = camcraft_app::setup_stock::effective_stock_facets(&d.world, Some("Setup1")).expect("stock");
    let mesh = Mesh::from_facets(facets.to_vec());
    let mut d = Doc::carrying(Some(mesh), StockShape::FromModel { source: "blank".into() }, Location::default());
    d.activate("Setup1");
    let w = &d.world;
    d.history.execute(w, camcraft_app::commands::SetStockSourceOnly::new(w, true).expect("raw stock"));
    d
}

/// The block of the issue on its edge; its widest line is at Z26. Its own origin is the middle of its bottom.
fn on_edge(setup: &str) -> Doc {
    standing(full(100.0, 60.0, 60.0), 45.0, Point3::new(0.0, EDGE * 0.5, 26.0 - EDGE * 0.5), setup)
}

/// A hop at Z`tip` along the front of a stock that ends at Y`edge`, with the cutter `deep` mm in it. The holes are past the box
/// round each stock here, the turned one too (X64.5). Of the tool only the holder is wider than the cutter, and it is 20 mm wide
/// from 12 mm over the tip, or `slim`: as wide as the cutter.
fn hop(d: &mut Doc, (edge, tip, deep): (f64, f64, f64), slim: bool) -> (Vec<Warning>, usize, Result<(), String>) {
    let w = &d.world;
    let holder_d = if slim { 6.0 } else { 20.0 };
    let tool = Tool { diameter: 6.0, flute_len: 8.0, shank_d: 6.0, shank_len: 4.0, holder_d, holder_len: 25.0, ..catalog_tool("DR-0600") };
    d.history.execute(w, AddTool::new(w, "Drill", tool).expect("tool"));
    let mut params = drill(0.0, tip, 3.0);
    if let OpParams::Drill { holes, clearance_z, .. } = &mut params {
        *clearance_z = Height::fixed(OVER);
        for (hole, x) in holes.iter_mut().zip([-71.0, 71.0]) {
            hole.xy = Point2::new(x, edge + 3.0 - deep);
        }
    }
    d.add("Drill1", "Drill", SrcRef::Entity("part".into()), params);
    let tp = model::toolpath_of(&d.world, &model::find_by_name(&d.world, "Drill1").expect("op")).expect("path");
    let long = |m: &camcraft_app::cl::Move| m.kind == MoveKind::Rapid && (m.to.x - m.from.x).abs() > 20.0;
    let link = tp.path.moves.iter().position(long).expect("a hole-to-hole rapid");
    (tp.warnings.clone(), link, posting::post_setup_unwritten(&d.world).map(|_| ()).map_err(|e| format!("{e:?}")))
}

fn held(what: &str, (warns, link, posted): (Vec<Warning>, usize, Result<(), String>)) {
    assert_eq!(warns, vec![Warning::RapidInStock { at: link }], "{what}");
    assert!(posted.is_err_and(|e| e.contains(&format!("rapid move {link} travels through stock"))), "{what}");
}

fn clear(what: &str, (warns, _, posted): (Vec<Warning>, usize, Result<(), String>)) {
    assert_eq!(warns, vec![], "{what}");
    assert!(posted.is_ok(), "{what}: {posted:?}");
}

#[test]
fn a_cutter_in_a_block_on_its_edge_holds_the_post() {
    for setup in ["Setup1", "Setup2"] {
        for deep in [0.1, 1.0, 2.0, 2.5, 3.0] {
            held(&format!("{setup}, {deep}"), hop(&mut on_edge(setup), (EDGE, HOP, deep), false));
        }
        clear(&format!("{setup}, 0.3 mm clear"), hop(&mut on_edge(setup), (EDGE, HOP, -0.3), false));
    }
}

/// 1 mm past the edge the metal ends at Z27. A hop at Z28 is over it, although the block goes up to Z68.
#[test]
fn a_hop_over_the_widest_line_still_posts() {
    clear("over the metal", hop(&mut on_edge("Setup1"), (EDGE, 28.0, 1.0), false));
}

/// The front of the stock in `setup`: the corner of its widest line.
fn front(d: &Doc, setup: &str) -> f64 {
    let stock = camcraft_app::setup_stock::effective_stock_facets(&d.world, Some(setup)).expect("stock");
    stock.iter().flat_map(|t| [t.a.y, t.b.y, t.c.y]).fold(f64::NEG_INFINITY, f64::max)
}

/// A block on its edge that also is turned by 30 degrees about Z: no edge of it is along an axis.
#[test]
fn a_block_that_leans_two_ways_holds_the_post() {
    let turned = |deep: f64| {
        let ((sx, cx), (sz, cz)) = (22.5_f64.to_radians().sin_cos(), 15.0_f64.to_radians().sin_cos());
        let (half, (s, c)) = (EDGE * 0.5, 30.0_f64.to_radians().sin_cos());
        let at = Location { pos: Point3::new(-half * s, half * c, 26.0 - half), rot: [cz * sx, sz * sx, sz * cx, cz * cx] };
        let mut d = Doc::carrying(None, full(100.0, 60.0, 60.0), at);
        d.activate("Setup1");
        let edge = front(&d, "Setup1");
        assert!((edge - (50.0 * s + EDGE * c)).abs() < 1e-6, "the corner is at Y{edge}");
        hop(&mut d, (edge, HOP, deep), true)
    };
    held("1 mm in the corner", turned(1.0));
    clear("0.3 mm clear", turned(-0.3));
}

/// The block in a setup that is turned by 30 degrees. This hop was held before #9360 too.
#[test]
fn a_block_in_a_turned_setup_stays_held() {
    let turned = |deep: f64| {
        let mut d = on_edge("Setup2");
        let w = &d.world;
        d.history.execute(w, AlignPartToSetup::angles(w, "Setup2", [0.0, 0.0, 30.0]).expect("turn"));
        let edge = front(&d, "Setup2");
        hop(&mut d, (edge, HOP, deep), true)
    };
    held("0.1 mm in the corner", turned(0.1));
    clear("0.3 mm clear", turned(-0.3));
}

/// A round of 100 mm length along X, with a corner of its mesh at the front. The true round of #9335 holds the declared one too.
/// The same mesh as a model has no true round, so only the reading of #9360 holds it.
#[test]
fn a_cutter_in_a_round_that_lies_holds_the_post() {
    let model = || as_model(&lying_round());
    for (what, lying) in [("declared", &lying_round as &dyn Fn() -> Doc), ("a model", &model)] {
        for deep in [0.1, 0.25, 1.0] {
            held(&format!("{what}, {deep}"), hop(&mut lying(), (150.0, HOP, deep), true));
        }
        clear(&format!("{what}, 0.3 mm clear"), hop(&mut lying(), (150.0, HOP, -0.3), true));
    }
}

#[test]
fn an_upright_block_reads_as_before() {
    let upright = || standing(full(100.0, 60.0, 60.0), 0.0, Point3::ZERO, "Setup1");
    held("0.1 mm in it", hop(&mut upright(), (30.0, HOP, 0.1), true));
    clear("0.1 mm clear", hop(&mut upright(), (30.0, HOP, -0.1), true));
}

/// An upright block of 100 x 60 x 60 in a plane that leans by 45 degrees is on its edge there too. A disc beside its widest
/// line goes down at rapid to a Retract 4 mm under that line.
#[test]
fn a_rapid_down_in_a_leaning_plane_is_read_against_the_block() {
    let lean = Tilt { basis_version: 1, a_deg: 45.0, b_deg: 0.0, origin: [0.0; 3] };
    let frame = lean.frame().expect("frame");
    // The four long edges of the block; the one that is farthest in Y of the plane is the widest line.
    let edges = [(-30.0, 0.0), (30.0, 0.0), (30.0, 60.0), (-30.0, 60.0)].map(|(y, z)| frame.to_local(Point3::new(0.0, y, z)));
    let wide = edges.into_iter().max_by(|a, b| a.y.total_cmp(&b.y)).expect("an edge");
    let named = |deep: f64| {
        let mut d = standing(full(100.0, 60.0, 60.0), 0.0, Point3::ZERO, "Setup1");
        let w = &d.world;
        let slim = Tool { diameter: 6.0, flute_len: 30.0, shank_d: 6.0, shank_len: 30.0, holder_d: 6.0, holder_len: 25.0, ..catalog_tool("EM-0600-4FL") };
        d.history.execute(w, AddTool::new(w, "Slim", slim).expect("tool"));
        // The path has a radius of 3 mm, so its first point is that far from the centre at most.
        let mut params = disc_at(0.0, wide.y + 3.0 - deep);
        if let OpParams::Circular { tilt, clearance_z, retract_z, top_z, bottom_z, .. } = &mut params {
            (*tilt, *clearance_z) = (Some(lean), Height::fixed(OVER));
            (*retract_z, *top_z, *bottom_z) = (Some(Height::fixed(wide.z - 4.0)), Height::fixed(wide.z - 5.0), Height::fixed(wide.z - 6.0));
        }
        d.add("Disc", "Slim", SrcRef::Entity("part".into()), params);
        d.verdict().1.iter().any(|w| matches!(w, Warning::RapidInStock { .. }))
    };
    assert!(named(2.0), "the cutter goes down into the edge");
    assert!(!named(-3.3), "the whole disc is clear of the block");
}

/// One pass of a mill of `dia` mm along X at Y`y`, `width` mm wide, from Z`top` down to Z`floor`. The rapid down ends at Z`rapid`.
/// A cut ahead goes through both ends of the stock.
fn pass(d: &mut Doc, name: &str, dia: f64, across: (f64, f64), heights: (f64, f64, f64)) {
    let half = if name == "Ahead" { 70.0 } else { 20.0 };
    pass_from(d, name, dia, (-half, half), across, heights);
}

/// [`pass`] from X`from` to X`to`.
fn pass_from(d: &mut Doc, name: &str, dia: f64, (from, to): (f64, f64), (y, width): (f64, f64), (rapid, top, floor): (f64, f64, f64)) {
    let w = &d.world;
    let mill = format!("{name} mill");
    let slim = Tool { diameter: dia, flute_len: 200.0, shank_d: dia, shank_len: 30.0, holder_d: dia, holder_len: 25.0, ..catalog_tool("EM-0600-4FL") };
    d.history.execute(w, AddTool::new(w, &mill, slim).expect("tool"));
    let mut params = crate::low_hop_beside_9001::slot(0.0, width);
    if let OpParams::Slot { a, b, clearance_z, retract_z, top_z, bottom_z, stepdown, stepover, .. } = &mut params {
        (*a, *b) = (Point2::new(from, y), Point2::new(to, y));
        (*clearance_z, *retract_z) = (Height::fixed(OVER), Some(Height::fixed(rapid)));
        (*top_z, *bottom_z, *stepdown, *stepover) = (Height::fixed(top), Height::fixed(floor), top - floor, dia * 0.4);
    }
    d.add(name, &mill, SrcRef::Entity("part".into()), params);
}

/// Whether a rapid of the operation "Disc" is named, and whether the post is refused.
fn down(d: &Doc) -> (bool, bool) {
    let (_, warns, posted) = d.verdict();
    (warns.iter().any(|w| matches!(w, Warning::RapidInStock { .. })), posted.is_err())
}

/// The block on its edge and the round that lies, each as a model, with the Y of its widest line and its top.
fn models() -> [(Doc, f64, f64); 2] {
    [(as_model(&on_edge("Setup1")), EDGE, 26.0 + EDGE), (as_model(&lying_round()), 150.0, 176.0)]
}

/// A rapid down along the widest line of each model, `deep` mm in it, with a cut of a mill of `ahead` mm at the top of the stock.
fn beside(k: usize, dia: f64, ahead: Option<f64>, deep: f64) -> (bool, bool) {
    let (mut d, edge, top) = models().into_iter().nth(k).expect("a model");
    if let Some(a) = ahead {
        pass(&mut d, "Ahead", a, (0.0, a), (top + 5.0, top, top - 3.0));
    }
    pass(&mut d, "Disc", dia, (edge + dia * 0.5 - deep, dia), (HOP, HOP - 1.0, HOP - 2.0));
    down(&d)
}

/// A rapid down in a channel of `width` mm that a cut ahead opened in the block, its middle at Y`y`.
fn in_channel(y: f64, width: f64) -> (bool, bool) {
    let mut d = as_model(&on_edge("Setup1"));
    pass(&mut d, "Ahead", 6.0, (y, width), (45.0, 40.0, 20.0));
    pass(&mut d, "Disc", 6.0, (y, 6.0), (HOP, HOP - 1.0, HOP - 2.0));
    down(&d)
}

/// The grid of a cut ahead has no column in a contact thinner than its cell. That metal is uncut, so the cut does not clear the
/// rapid down into it: not with a small mill, not with a large one, ahead or after.
#[test]
fn a_cut_ahead_does_not_clear_a_rapid_down_into_uncut_metal() {
    for (k, model) in ["block", "round"].into_iter().enumerate() {
        for (dia, ahead) in [6.0, 20.0].into_iter().flat_map(|dia| [None, Some(6.0), Some(20.0)].map(|a| (dia, a))) {
            for deep in [0.05, 0.15, 0.4, 0.6] {
                assert_eq!(beside(k, dia, ahead, deep), (true, true), "{model}, mill {dia}, ahead {ahead:?}, {deep} mm in it");
            }
            assert_eq!(beside(k, dia, ahead, -0.05), (false, false), "{model}, mill {dia}, ahead {ahead:?}, clear");
        }
    }
}

/// A channel that a cut ahead opened stays clear, 0.2 mm wider than the tool on each side in the middle of the block, and at its
/// widest line. So the wider read is for the thin contact only.
#[test]
fn a_rapid_down_an_open_channel_still_posts() {
    assert_eq!(in_channel(30.0, 6.4), (false, false), "in the middle of the slope");
    assert_eq!(in_channel(EDGE + 2.7, 12.0), (false, false), "at the widest line");
}

/// The path of a document that was saved before is out of date when the stock is made to lean.
#[test]
fn a_stock_that_is_made_to_lean_reads_stale() {
    let mut d = standing(full(100.0, 60.0, 60.0), 0.0, Point3::ZERO, "Setup1");
    clear("beside the upright block", hop(&mut d, (EDGE, HOP, 1.0), false));
    assert!(d.fresh("Drill1"));
    let (s, c) = 22.5_f64.to_radians().sin_cos();
    let at = Location { pos: Point3::new(0.0, EDGE * 0.5, 26.0 - EDGE * 0.5), rot: [s, 0.0, 0.0, c] };
    let w = &d.world;
    d.history.execute(w, camcraft_app::commands::SetStock::new(w, full(100.0, 60.0, 60.0), at).expect("stock"));
    assert!(!d.fresh("Drill1"));
}
