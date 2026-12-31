//! #9675: the ways out that a refused Auto side names, in each drawing of `common/dxf_layouts.rs`, with
//! an engraving line and with closed frames. The pins read the ways out in the text and follow each one
//! up to the post, with the lead that a new operation has. The measure reads each plunge and each feed.
//! A stated side of a 2D Contour keeps clear of the closed contours (#10214), but not of an open one
//! (#10249), and the text speaks of a drawing that has one. So it must not name a side as the way out
//! (reviews 6566180687 and 5103135411 of #9707); the guide does, for a line that is no part of an outline.
//! Gate map: covers app::operation (dxf_way_out, dxf_outline, contour_sketch_pick, chamfer_sketch).
//! Provenance: our own tests over our own made-up drawings.

use super::broken_outline::{chamfer, cut, sheet, CONE};
use super::layouts::{faults, layouts, the_measure_finds_a_bad_cut, Form, Layout, Shape, PART};
use super::open_contours::{circle, drawing, lines, mixed, sides, stands, FRAME, RINGS};
use super::*;
use camcraft_app::cl::Toolpath;

/// The operations of one job: the layers, the Side of the operation, and if each chain has its own side.
type Ops = Vec<(Vec<&'static str>, Side, bool)>;

fn layers(names: &[&str]) -> SrcRef {
    SrcRef::Selection(names.iter().map(|n| GeoSel { entity: "plate".into(), feature: FeatureSel::SketchLayer((*n).into()) }).collect())
}

fn with_side(contour: bool, to: Side) -> OpParams {
    let mut params = if contour { stock_contour_params() } else { chamfer() };
    match &mut params {
        // The lead of a new operation: without a lead, no pin sees where it goes.
        OpParams::Contour { side, lead, .. } => (*side, *lead) = (to, Lead::Linear { length: 8.0 }),
        OpParams::Chamfer2D { side, .. } => *side = to,
        _ => unreachable!(),
    }
    params
}

/// Where the feeds stand beside each contour. The contour tool stands 2 mm off its line, and the
/// centre of the cone less.
fn off(path: &Toolpath) -> [Option<f64>; 5] {
    let feeds: Vec<_> = path.moves.iter().filter(|m| m.kind == MoveKind::Feed).map(|m| [m.to.x, m.to.y]).collect();
    stands(&feeds, 2.5)
}

fn why(made: Result<Toolpath, String>, tag: &str) -> String {
    made.err().unwrap_or_else(|| panic!("{tag}: it is cut"))
}

/// The side of ring `i`, or of the plate (4), as a person states it.
fn right_side(i: usize) -> Side {
    if RINGS.get(i).is_some_and(|r| r.2) { Side::Inside } else { Side::Outside }
}

fn post(world: &World) -> Result<(), String> {
    posting::post_set(world, &camcraft_app::schema::PostRef::Named("Haas".into()));
    posting::post_setup_unwritten(world).map(|_| ())
}

/// What is wrong with the job `ops` in `dxf`: with its cuts, with their status, and with its post.
fn wrong_with(tag: &str, dxf: &str, l: &Layout, contour: bool, ops: &Ops) -> Vec<String> {
    let (dir, world, mut h) = sheet(tag, dxf);
    let _ = std::fs::remove_dir_all(&dir);
    let mut wrong = Vec::new();
    for (i, (of, side, each)) in ops.iter().enumerate() {
        let mut params = with_side(contour, *side);
        if let (OpParams::Contour { chain_overrides, .. }, true) = (&mut params, *each) {
            let (_, sketch) = sketch::find(&world, "plate").expect("plate");
            let own = |layer: &str| if layer == "holes" { ChainSide::Inside } else { ChainSide::Outside };
            *chain_overrides = sketch.data.chains().closed.iter()
                .filter(|c| of.contains(&c.layer.as_str()))
                .map(|c| ChainOverride { entity: "plate".into(), chain: c.id, side: Some(own(&c.layer)), reverse: false })
                .collect();
        }
        let name = format!("Cut{i}");
        run(&world, &mut h, CreateOperation::new(&world, &name, if contour { TOOL } else { CONE }, layers(of), params), "operation");
        run(&world, &mut h, GenerateOperation::new(&world, &name), tag);
        let op = model::find_by_name(&world, &name).expect("op");
        // The cutter is 2 mm in radius. The cone rides 0.6 mm from its edge, and cuts 0.5 mm farther.
        let (r, clear) = if contour { (2.0, 2.0) } else { (0.6, 1.1) };
        wrong.extend(faults(&model::toolpath_of(&world, &op).expect("toolpath").path.moves, &l.shapes, of, r, clear));
        let status = operation::status_of(&world, &op);
        if status != OpStatus::Ok {
            wrong.push(format!("{name} is {status:?}"));
        }
    }
    wrong.extend(post(&world).err().map(|e| format!("it does not post: {e}")));
    wrong
}

/// The holes with Inside, and each other contour with Outside.
fn two_operations(l: &Layout) -> Ops {
    vec![(l.layers(&["holes"]), Side::Inside, false), (l.layers(&["cut", "stays"]), Side::Outside, false)]
}

/// Follow each way out that `text` names, and give what is wrong with it.
fn follow(tag: &str, text: &str, l: &Layout, contour: bool, frames: usize) -> Vec<String> {
    let all = l.layers(&PART);
    // The drawing, without the line and without each line of the frames, and all contours in one operation.
    let mut ways: Vec<(&str, String, Ops)> = vec![("the drawing", l.dxf(false, 0), vec![(all.clone(), Side::Auto, false)])];
    if text.contains("in two operations") {
        ways.push(("two operations", l.dxf(true, frames), two_operations(l)));
    }
    if text.contains("(per-chain side)") {
        ways.push(("a side on each chain", l.dxf(true, frames), vec![(all, Side::Auto, true)]));
    }
    let mut wrong = Vec::new();
    for (way, dxf, ops) in &ways {
        wrong.extend(wrong_with(tag, dxf, l, contour, ops).into_iter().map(|w| format!("{tag}, {way}: {w}")));
    }
    wrong
}

#[test]
fn each_way_out_of_a_text_cuts_each_contour_right_and_posts() {
    the_measure_finds_a_bad_cut();
    for (kind, contour) in [("contour", true), ("chamfer", false)] {
        let mut wrong = Vec::new();
        for l in layouts() {
            for frames in 0..3 {
                let tag = format!("{kind}-{}-{frames}", l.tag);
                let auto = cut(&tag, &l.dxf(true, frames), |_| (layers(&l.layers(&PART)), with_side(contour, Side::Auto)));
                let text = why(auto, &tag);
                assert_eq!(text.matches("Closed loop").count(), 1, "{tag}: the chain is named one time: {text}");
                wrong.extend(follow(&tag, &text, &l, contour, frames));
            }
        }
        assert!(wrong.is_empty(), "a text names a bad way out:\n{}", wrong.join("\n"));
    }
}

/// What the guide says of a 2D Contour. Beside a line that is no part of an outline, and in closed
/// frames, two operations and a side on each chain are right. In a closed drawing the holes alone
/// are right too, on Auto and with Inside.
#[test]
fn a_stated_side_is_right_when_each_outline_is_closed() {
    let mut wrong = Vec::new();
    for l in layouts() {
        let each = vec![(l.layers(&PART), Side::Auto, true)];
        let mut jobs = vec![("holes", false, 0, vec![(vec!["holes"], Side::Auto, false)]), ("holes in", false, 0, vec![(vec!["holes"], Side::Inside, false)])];
        for (mark, frames) in [(false, 0), (true, 0), (true, 1), (true, 2)] {
            jobs.push(("two operations", mark, frames, two_operations(&l)));
            jobs.push(("a side on each chain", mark, frames, each.clone()));
        }
        for (way, mark, frames, ops) in &jobs {
            let tag = format!("own-{}-{frames}", l.tag);
            wrong.extend(wrong_with(&tag, &l.dxf(*mark, *frames), &l, true, ops).into_iter().map(|w| format!("{tag}, {way}, line {mark}: {w}")));
        }
    }
    assert!(wrong.is_empty(), "the guide names a bad way out:\n{}", wrong.join("\n"));
}

/// A part in a window that has a gap. A stated side cuts the part, and its lead can go through the
/// wall of the window with no word (#10249). While it does, the text must say that a side is not safe.
#[test]
fn a_text_offers_no_side_beside_a_window_with_a_gap() {
    let (outer, window) = ([20.0, 20.0, 180.0, 140.0], [50.0, 40.0, 150.0, 120.0]);
    for room in [3.0, 6.0] {
        let part = [50.0 + room, 40.0 + room, 150.0 - room, 120.0 - room];
        let shape = |layer, r| Shape { layer, form: Form::Rect(r) };
        let l = Layout { tag: "gap", shapes: vec![shape("cut", outer), shape("stays", part), shape("window", window)] };
        let dxf = drawing(&(sides("cut", outer, 0.0) + &sides("stays", part, 0.0) + &sides("window", window, 0.025)));
        let of = l.layers(&["cut", "stays"]);
        let text = why(cut("gap", &dxf, |_| (layers(&of), with_side(true, Side::Auto))), "gap");
        for ops in [vec![(of.clone(), Side::Outside, false)], vec![(of.clone(), Side::Auto, true)]] {
            let wrong = wrong_with("gap-side", &dxf, &l, true, &ops);
            assert!(wrong.is_empty() || text.contains("is no safe way out while a contour is open"), "{room}: {wrong:?}: {text}");
        }
        assert!(!text.contains("in two operations") && !text.contains("(per-chain side)"), "{room}: {text}");
    }
}

#[test]
fn a_text_says_what_to_change_in_the_drawing_and_offers_no_unsafe_side() {
    let text = |contour| why(cut("words", &mixed(true, true), |_| (layers(&PART), with_side(contour, Side::Auto))), "words");
    let (contour, chamfer) = (text(true), text(false));
    for says in ["Close the gap in the drawing. ", "no part of an outline", "each closed contour of the part in one operation",
        "is no safe way out while a contour is open: the cut keeps clear of the closed contours of the drawing, but it can go through an open one", FRAME] {
        assert!(contour.contains(says), "'{says}' is not in: {contour}");
    }
    // The words of a Plasma Profile: this cut does keep clear of a closed contour that is not picked.
    for not in ["does not keep clear of the other contours", "two operations", "per-chain", "Inside or Outside", "set the Side"] {
        assert!(!contour.contains(not), "'{not}' is in: {contour}");
    }
    for says in ["Close the gap in the drawing, or", "in two operations", "the outlines and the islands that stay", "no part of an outline", FRAME] {
        assert!(chamfer.contains(says), "'{says}' is not in: {chamfer}");
    }
    assert!(!chamfer.contains("per-chain"), "a 2D Chamfer has no side for a chain: {chamfer}");
}

/// The refusal of a whole drawing. Beside other contours, an open run and its lead can cross them.
/// Only a run that is the whole drawing is offered as a pick, and that job posts.
#[test]
fn a_run_is_offered_as_a_pick_only_when_nothing_else_is_in_the_drawing() {
    let whole = |dxf: &str| why(cut("run", dxf, |_| (SrcRef::Entity("plate".into()), with_side(true, Side::Auto))), "run");
    let one = lines("mark", &[[40.0, 60.0, 140.0, 60.0]]);
    let text = whole(&drawing(&one));
    assert!(text.contains("no outline, pick it by itself") && !text.contains("in one operation"), "{text}");
    let (dir, world, mut h) = sheet("run-alone", &drawing(&one));
    let _ = std::fs::remove_dir_all(&dir);
    let id = sketch::find(&world, "plate").expect("plate").1.data.chains().open[0].id;
    let src = SrcRef::Selection(vec![GeoSel { entity: "plate".into(), feature: FeatureSel::SketchChain(id) }]);
    run(&world, &mut h, CreateOperation::new(&world, "Cut", TOOL, src, with_side(true, Side::Auto)), "operation");
    run(&world, &mut h, GenerateOperation::new(&world, "Cut"), "the run");
    post(&world).expect("the run posts");
    for more in [lines("mark", &[[80.0, 40.0, 80.0, 80.0]]), circle("holes", [80.0, 60.0, 9.0])] {
        let text = whole(&drawing(&(one.clone() + &more)));
        assert!(!text.contains("by itself") && text.contains("no part of an outline"), "{text}");
    }
    assert!(whole(&mixed(true, false)).contains("each closed contour of the part in one operation"));
}

/// Two holes that cross. With Inside for the two, one of them is cut through the other one. Outside refuses (#10214).
#[test]
fn holes_that_cross_are_a_fault_of_the_drawing() {
    let holes = circle("holes", [80.0, 70.0, 15.0]) + &circle("holes", [100.0, 70.0, 14.0]);
    let dxf = drawing(&(sides("cut", [20.0, 20.0, 180.0, 120.0], 0.0) + &holes));
    let text = why(cut("cross", &dxf, |_| (layers(&["cut", "holes"]), with_side(true, Side::Auto))), "cross");
    for says in ["crosses or touches a loop", "Correct the drawing there", FRAME] {
        assert!(text.contains(says), "'{says}' is not in: {text}");
    }
    assert!(!text.contains("per-chain") && !text.contains("A side that you choose"), "{text}");
}

/// What the text of a 2D Chamfer said before: one Side for the whole job is wrong for a part of it.
#[test]
fn one_side_for_a_job_that_needs_two_is_wrong_for_a_part_of_it() {
    for contour in [true, false] {
        for side in [Side::Outside, Side::Inside] {
            let mut params = with_side(contour, side);
            if let OpParams::Contour { lead, .. } = &mut params {
                *lead = Lead::None;
            }
            let made = cut("one-side", &mixed(true, false), |_| (layers(&["cut", "holes"]), params)).expect("a stated side");
            let off = off(&made);
            let wrong = [0, 1, 2, 4].into_iter().filter(|&i| off[i].is_some_and(|d| (d > 0.0) != (right_side(i) == Side::Outside))).count();
            assert_eq!(wrong, if side == Side::Outside { 3 } else { 1 }, "{contour} {side:?}: {off:?}");
        }
    }
}

/// A drawing or a layer with a gap says it too: with the gap closed, a frame turns the sides round.
#[test]
fn a_broken_outline_and_an_open_chamfer_chain_name_the_frame() {
    let open = drawing(&lines("cut", &[[0.0, 0.0, 100.0, 0.0], [100.0, 0.0, 100.0, 60.0], [100.0, 60.0, 0.0, 0.05]]));
    for contour in [true, false] {
        let text = why(cut("frame-gap", &open, |_| (layers(&["cut"]), with_side(contour, Side::Auto))), "frame-gap");
        assert!(text.contains("0.050 mm") && text.contains(FRAME), "{contour}: {text}");
    }
}

/// Review 6560590978: a centre mark has its ends nearer to each other than the two halves of the
/// outline have theirs. The gap that the person must close is the one between the halves. The layer of
/// the mark sorts before the one of the outline, so the first fault of the drawing is not the answer.
#[test]
fn the_smallest_gap_is_named_and_not_the_shortest_contour() {
    let halves = lines("cut", &[[0.0, 0.05, 0.0, 60.0], [0.0, 60.0, 100.0, 60.0], [100.0, 60.0, 100.0, 0.05], [100.0, 0.0, 0.0, 0.0]]);
    let mark = lines("axis", &[[48.5, 30.0, 51.5, 30.0], [50.0, 28.5, 50.0, 31.5]]);
    let dxf = drawing(&(mark + &halves + &sides("ring", [30.0, 20.0, 70.0, 40.0], 0.0)));
    let text = why(cut("smallest", &dxf, |_| (layers(&["ring"]), with_side(true, Side::Auto))), "smallest");
    assert!(text.contains("on layer 'cut'") && text.contains("a gap of 0.050 mm") && text.contains("3 more contours"), "{text}");
}
