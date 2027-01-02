//! #9675, #9642: Auto gives a side only while each contour of the drawing is closed. A 2D Contour
//! and a 2D Chamfer of a closed ring ask for the side in each drawing of the two issues and of the
//! reviews of #9707, however much the open contour looks like marks, and however large the drawing
//! is. The same outlines, closed, give the side that they gave before; a stated side is cut.
//! Gate map: covers app::operation (dxf_outline, contour_sketch_pick, chamfer_sketch).
//! Provenance: our own tests over our own made-up drawings.

use super::broken_outline::{chamfer, cut, layer, refuses};
use super::open_contours::{beside_a_large_sheet, broken, circle, drawing, eight_sides, good_with_lines, lines, met_corners, sides, Job, FRAME};
use super::*;
use camcraft_app::cl::Toolpath;

const ASKS: [&str; 4] =
    ["cannot determine inside vs outside automatically", "the drawing has a contour that is not closed", "Close the gap in the drawing", FRAME];

/// The largest radius at which the tool goes round the ring.
fn radius(path: &Toolpath, [x, y, _]: [f64; 3]) -> f64 {
    let arcs = path.moves.iter().filter(|m| m.kind == MoveKind::Feed && m.arc.is_some());
    arcs.map(|m| (m.to.x - x).hypot(m.to.y - y)).fold(0.0, f64::max)
}

/// The contour stands the radius of its tool, 2 mm, beside the ring; the cone rides beside the edge.
fn on_its_side(tag: &str, job: &Job, contour: bool, path: &Toolpath) {
    let (at, r) = (radius(path, job.ring), job.ring[2]);
    let right = match (contour, job.hole) {
        (true, hole) => (at - r - if hole { -2.0 } else { 2.0 }).abs() < 0.02,
        (false, hole) => (at > r) != hole && at > 0.0,
    };
    assert!(right, "{tag}: a ring of radius {r} is cut at radius {at}");
}

fn asks(job: &Job) {
    for (kind, params) in [("contour", stock_contour_params()), ("chamfer", chamfer())] {
        let tag = format!("asks-{kind}-{}", job.tag);
        refuses(&tag, cut(&tag, &job.open, |_| (layer("ring"), params)), &ASKS);
    }
}

/// Auto on the closed drawing, and a stated side on the open one, cut the ring on its side.
pub(super) fn cuts_right(job: &Job) {
    for contour in [true, false] {
        let auto = if contour { stock_contour_params() } else { chamfer() };
        let mut stated = auto.clone();
        if let OpParams::Contour { side, .. } | OpParams::Chamfer2D { side, .. } = &mut stated {
            *side = if job.hole { Side::Inside } else { Side::Outside };
        }
        for (how, dxf, params) in [("closed", &job.closed, auto), ("stated", &job.open, stated)] {
            let tag = format!("{how}-{contour}-{}", job.tag);
            let path = cut(&tag, dxf, |_| (layer("ring"), params)).unwrap_or_else(|e| panic!("{tag}: {e}"));
            on_its_side(&tag, job, contour, &path);
        }
    }
}

#[test]
fn a_ring_in_an_open_contour_asks_for_its_side() {
    broken().iter().for_each(asks);
}

#[test]
fn a_ring_is_cut_on_its_side_when_the_contour_is_closed_or_the_side_is_stated() {
    broken().iter().chain(&good_with_lines()).for_each(cuts_right);
}

/// Review 6555423074: one corner is met, and each side has a mark of its own length. The island
/// was cut 2 mm into itself on each side.
#[test]
fn an_island_in_a_window_with_a_corner_that_is_met_asks() {
    for job in met_corners() {
        asks(&job);
        cuts_right(&job);
    }
    asks(&eight_sides("no-marks", 0.0, 4.0, false));
}

/// Review 6555076744: the size of the drawing has no part in the answer. The island was cut at
/// radius 3 in place of 7.
#[test]
fn a_large_sheet_beside_the_part_does_not_change_the_answer() {
    let first = beside_a_large_sheet("sheet-900", 4.0, 30, 1000);
    asks(&first);
    cuts_right(&first);
}

#[test]
fn a_large_sheet_beside_sides_that_go_past_their_corners_asks() {
    asks(&beside_a_large_sheet("sheet-1600", -5.0, 40, 600));
}

#[test]
fn a_sheet_of_many_holes_asks() {
    asks(&beside_a_large_sheet("sheet-3600", 4.0, 60, 250));
}

/// The price of the rule: a line that is no outline asks too.
#[test]
fn a_good_drawing_with_marks_or_lines_asks() {
    good_with_lines().iter().for_each(asks);
}

/// The text names the layer of the open contour, its ends and its gap, and counts the others.
#[test]
fn the_question_names_the_open_contour_and_its_gap() {
    let ring = circle("ring", [50.0, 30.0, 8.0]);
    let mut plate = [[0.0, 0.0, 100.0, 0.0], [100.0, 0.0, 100.0, 60.0], [100.0, 60.0, 0.0, 60.0], [0.0, 60.0, 0.0, 0.05]];
    let one = drawing(&(lines("outer", &plate) + &ring));
    let says = ["layer 'outer'", "X0.000 Y0.000", "X0.000 Y0.050", "0.050 mm"];
    let made = cut("names-one", &one, |_| (layer("ring"), stock_contour_params()));
    let why = made.as_ref().err().cloned().unwrap_or_default();
    refuses("names-one", made, &says);
    assert!(!why.contains("more contour"), "{why}");
    // The smallest gap is named, not the first line of the file.
    let two = drawing(&(lines("marks", &[[-20.0, -20.0, 80.0, -20.0]]) + &lines("outer", &plate) + &ring));
    refuses("names-two", cut("names-two", &two, |_| (layer("ring"), stock_contour_params())), &[says.as_slice(), &["One more contour is not closed."]].concat());
    plate[3][3] = 0.0;
    let four = drawing(&(lines("outer", &plate) + &sides("window", [20.0, 10.0, 80.0, 50.0], 3.0) + &ring));
    refuses("names-four", cut("names-four", &four, |_| (layer("ring"), stock_contour_params())), &["layer 'window'", "3 more contours are not closed."]);
}

/// A stated side goes all the way to a program.
#[test]
fn a_stated_side_in_a_drawing_with_an_open_contour_posts() {
    let job = broken().remove(1);
    let dir = tmp_dir("stated-posts");
    let world = new_world();
    let mut h = History::default();
    run(&world, &mut h, SetStock::new(&world, StockShape::Box { dx: 300.0, dy: 240.0, dz: 10.0 }, Location::default()), "stock");
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).expect("catalog tool").1;
    run(&world, &mut h, AddTool::new(&world, TOOL, tool), "tool");
    let path = write_dxf(&dir, "plate.dxf", &job.open);
    run(&world, &mut h, ImportDxf::new(&world, None, &path, &DxfOptions::default()), "dxf");
    let ring = sketch::find(&world, "plate").expect("plate").1.data.chains().by_layer("ring")[0].id();
    let mut params = stock_contour_params();
    if let OpParams::Contour { chain_overrides, .. } = &mut params {
        *chain_overrides = vec![ChainOverride { entity: "plate".into(), chain: ring, side: Some(ChainSide::Outside), reverse: false }];
    }
    run(&world, &mut h, CreateOperation::new(&world, "Cut", TOOL, layer("ring"), params), "operation");
    run(&world, &mut h, GenerateOperation::new(&world, "Cut"), "generate");
    posting::post_set(&world, &camcraft_app::schema::PostRef::Named("Haas".into()));
    let posted = posting::post_setup_unwritten(&world).unwrap_or_else(|e| panic!("a stated side posts: {e}"));
    assert!(posted.program.contains("G2") || posted.program.contains("G3"), "{}", posted.program);
    let _ = std::fs::remove_dir_all(&dir);
}
