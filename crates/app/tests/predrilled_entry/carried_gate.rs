//! #9224: the carried-stock gate of #7469 (`proved_holes_stageable` in
//! the generate arms). A tool that is not centre-cutting goes straight
//! down a hole that a Drill ahead proved open, and the law (d4)
//! conviction of that plunge stands down only where the proved holes are
//! staged - and they are staged only where the program ahead has a sure
//! grid. A carried stock that an earlier setup cut has none (#7236), so
//! there the plunge keeps its conviction and the post is refused, also
//! down a hole that the same setup drilled (the cost that #9201 names).
//!
//! The job is the two-setup one of the review of #9154: Setup1 drills a
//! hole, Setup2 ("Same as" Setup1) takes the stock, drills the Ø6 hole at
//! the pocket's centre and cuts the pocket with the Ø4 end mill that is
//! not centre-cutting. Each pin beside it changes one thing: the stock is
//! the setup's own, nothing cut the carried stock, the tool is
//! centre-cutting, or the hole is the earlier setup's.
//!
//! Gate map (#9224): covers app::operation (the Pocket and Adaptive2D
//! arms of generate, prior_reread, drill_prior, predrilled_entry) and
//! app::rest (the sure grid of a carried stock).
//! Provenance: our own fixtures (the block of the parent suite) over our
//! own design notes; no vendor material consulted.

use super::super::super::*;
use super::world_nc;
use camcraft_app::commands::{CreateSetup, SetSetupRelative};
use camcraft_app::machining2d::AdaptiveMethod;
use camcraft_app::verify::Warning;

const NC: &str = "EM-0400-NC";

/// Where the pocket's setup gets its stock from.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Stock {
    /// One setup: the declared block is the setup's own stock.
    Own,
    /// Setup2 "Same as" Setup1, and Setup1 cut the stock.
    Carried,
    /// Setup2 "Same as" Setup1, and Setup1 holds no operation.
    CarriedUncut,
}

/// What Setup1 drills, in the pocket's air.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Earlier {
    /// `DR-0400` to Z 14 at (6, 6): away from the plunge.
    Away,
    /// `DR-0400` to Z 14 at the pocket's centre: where the plunge goes down.
    AtThePlunge,
    /// `DR-0600` to Z 5 at the pocket's centre: the hole of the proof itself.
    TheWideHole,
}

/// The generated operation `P1` and what the post says to the job.
struct Run {
    path: Toolpath,
    warnings: Vec<Warning>,
    post: Result<String, String>,
}

fn generated(world: &World, h: &mut History, name: &str) -> (Toolpath, Vec<Warning>) {
    h.execute(world, GenerateOperation::new(world, name).expect("generate"));
    let e = model::find_by_name(world, name).expect("op");
    let tp = model::toolpath_of(world, &e).unwrap_or_else(|| panic!("{name} generated no path"));
    (tp.path.clone(), tp.warnings.clone())
}

fn drilled(world: &World, h: &mut History, name: &str, tool: &str, p: OpParams) {
    create(world, h, name, tool, p);
    let (_, w) = generated(world, h, name);
    assert!(w.is_empty(), "{name}: the drill is clean: {w:?}");
}

fn earlier_drill(at: Earlier) -> OpParams {
    let mut p = drill(14.0, 2.0);
    if let (OpParams::Drill { holes, .. }, Earlier::Away) = (&mut p, at) {
        holes[0].xy = Point2::new(6.0, 6.0);
    }
    p
}

/// The job: Setup1 with its drill (not for [`Stock::CarriedUncut`]).
/// Then, in the same setup or in Setup2 "Same as" Setup1, the Ø6 drill
/// at the centre (`centre_drill`) and the operation `p` with `tool`.
fn run(stock: Stock, earlier: Earlier, centre_drill: bool, tool: &str, p: OpParams) -> Run {
    let (world, mut h) = world_nc();
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    if stock != Stock::CarriedUncut {
        let (tool, p) = if earlier == Earlier::TheWideHole { ("DR-0600", drill(5.0, 3.0)) } else { ("DR-0400", earlier_drill(earlier)) };
        drilled(&world, &mut h, "D0", tool, p);
    }
    if stock != Stock::Own {
        h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
        h.execute(&world, SetSetupRelative::link(&world, "Setup2", "Setup1", [0.0; 3]).expect("same as"));
    }
    if centre_drill {
        // DR-0600 to Z 5: full Ø6 by Z 6.8, far under the floor at Z 12.
        drilled(&world, &mut h, "D1", "DR-0600", drill(5.0, 3.0));
    }
    create(&world, &mut h, "P1", tool, p);
    let (path, warnings) = generated(&world, &mut h, "P1");
    let setup = model::find_by_name(&world, "P1").and_then(|e| model::operation_of(&world, &e)).and_then(|o| o.setup);
    let want = if stock == Stock::Own { "Setup1" } else { "Setup2" };
    assert_eq!(setup.as_deref(), Some(want), "{stock:?}: the setup of the operation");
    Run { path, warnings, post: posted(&world) }
}

/// The posted program of the job, or the refusal of the post.
fn posted(world: &World) -> Result<String, String> {
    let nc = std::env::temp_dir().join(format!("camcraft-9224-{}-{:?}.nc", std::process::id(), std::thread::current().id()));
    let post = posting::post_script(world, &nc, FANUC).map(|p| p.program).map_err(|e| e.to_string());
    let _ = std::fs::remove_file(&nc);
    post
}

/// One setup on its own stock: a drill of the proof's smallest width
/// (Ø4.2 = the Ø4 tool plus 0.1 mm a side) at the centre, then `p` with
/// the tool that is not centre-cutting.
fn run_on_the_narrowest_proved_hole(p: OpParams) -> Run {
    let (world, mut h) = world_nc();
    let mut tool = catalog().into_iter().find(|(n, _)| *n == "DR-0600").map(|(_, t)| t).expect("catalog");
    tool.diameter = 4.2;
    h.execute(&world, AddTool::new(&world, "DR-0420", tool).expect("tool"));
    drilled(&world, &mut h, "D1", "DR-0420", drill(5.0, 2.1));
    create(&world, &mut h, "P1", NC, p);
    let (path, warnings) = generated(&world, &mut h, "P1");
    Run { path, warnings, post: posted(&world) }
}

fn pocket_of(how: PocketStrategy) -> OpParams {
    let mut p = pocket(true);
    if let OpParams::Pocket { strategy, .. } = &mut p {
        *strategy = how;
    }
    p
}

/// The 2D Adaptive of the sibling suite `adaptive` (Spiral, pre-drilled
/// entry on), on this file's tool.
fn adaptive() -> OpParams {
    let mut p = camcraft_app::operation::seed_params(kind_of("Adaptive2D"));
    let OpParams::Adaptive2D { stock_to_leave, clearance_z, retract_z, top_z, bottom_z, stepdown, feed, plunge_feed, climb, entry, helix_radius, links, method, .. } = &mut p else {
        panic!("the seed of Adaptive2D is an Adaptive2D");
    };
    (*stock_to_leave, *stepdown, *feed, *plunge_feed, *helix_radius) = (0.0, 4.0, 900.0, 200.0, 1.0);
    (*clearance_z, *retract_z) = (Height::fixed(TOP + 15.0), Some(Height::fixed(TOP + 2.0)));
    (*top_z, *bottom_z) = (Height::fixed(TOP), Height::fixed(FLOOR));
    (*climb, *entry, *method) = (true, Entry3D::Helix, AdaptiveMethod::Spiral);
    *links = Links { approach: Approach { predrilled: true, ..Approach::DEFAULT }, ..Links::PLANAR };
    p
}

/// The Slot of `operations/predrilled_slot.rs` (10 mm wide, along X
/// through the centre, flat floor, pre-drilled entry on).
fn slot() -> OpParams {
    let mut p = camcraft_app::operation::seed_params(kind_of("Slot"));
    let OpParams::Slot { a, b, width, stock_to_leave, clearance_z, retract_z, top_z, bottom_z, stepdown, stepover, entry, helix_radius, links, floor_radius, .. } = &mut p else {
        panic!("the seed of Slot is a Slot");
    };
    (*a, *b, *width, *stock_to_leave) = (Point2::new(-5.0, 0.0), Point2::new(5.0, 0.0), 10.0, 0.0);
    (*clearance_z, *retract_z) = (Height::fixed(TOP + 15.0), Some(Height::fixed(TOP + 2.0)));
    (*top_z, *bottom_z, *stepdown, *stepover) = (Height::fixed(TOP), Height::fixed(FLOOR), 4.0, 1.6);
    (*entry, *helix_radius, *floor_radius) = (Entry3D::Helix, 1.0, 0.0);
    links.approach.predrilled = true;
    p
}

/// The tip Z of each plunge that the law (d4) convicted. Panics when a
/// warning is of another kind, or names a move that is not a straight
/// feed down at the pocket's centre.
fn refused_centre_plunges(r: &Run) -> Vec<f64> {
    r.warnings
        .iter()
        .map(|w| {
            let Warning::CenterCutPlunge { at } = w else { panic!("only the plunge law speaks: {:?}", r.warnings) };
            let m = &r.path.moves[*at];
            let axial = [m.from.x, m.from.y, m.to.x, m.to.y].iter().all(|v| v.abs() < 1e-9);
            assert!(m.kind != MoveKind::Rapid && m.arc.is_none() && axial && m.to.z < m.from.z, "move {at} is the plunge down the hole: {m:?}");
            m.to.z
        })
        .collect()
}

/// The path goes straight down the proved hole to each level, with no helix.
fn plunges_down_the_hole(r: &Run) -> bool {
    centre_plunges(&r.path) == vec![16.0, FLOOR] && helix_moves(&r.path) == 0 && noted(&r.path, "down the pre-drilled hole at (0.000, 0.000)")
}

/// The pin of #9224. With `prior.sure().is_some()` taken out of
/// `proved_holes_stageable`, the holes are staged, the two convictions
/// stand down and the job posts: this test is red.
#[test]
fn on_a_carried_stock_the_plunge_down_a_hole_of_the_same_setup_is_refused() {
    for how in [PocketStrategy::Zigzag, PocketStrategy::Waterline] {
        // Where the earlier setup cut - at the plunge or away from it -
        // changes nothing: the carried stock has no sure grid at all.
        for earlier in [Earlier::Away, Earlier::AtThePlunge] {
            let r = run(Stock::Carried, earlier, true, NC, pocket_of(how));
            let what = format!("{how:?}, Setup1 drills {earlier:?}");
            assert!(plunges_down_the_hole(&r), "{what}: the planner still plunges down the hole: {:?}", r.path.notes);
            assert_eq!(refused_centre_plunges(&r), vec![16.0, FLOOR], "{what}: each plunge down the hole keeps its conviction");
            let err = r.post.expect_err(&format!("{what}: the post is refused"));
            assert!(err.contains("post blocked - 2 warning(s)"), "{what}: {err}");
            assert!(err.contains("a tool that is not centre-cutting plunges into stock"), "{what}: {err}");
            for place in ["tool EM-0400-NC, plunge at X0.000 Y0.000 Z16.000", "tool EM-0400-NC, plunge at X0.000 Y0.000 Z12.000"] {
                assert!(err.contains(place), "{what}: the refusal names the tool and the place ({place}): {err}");
            }
        }
    }
}

/// The same operations in one setup: the stock is the setup's own, the
/// sure grid is there, and the job posts. This pin alone does not hold
/// the gate open: under the Ø4 disc the sure grid reads the Ø6 hole as
/// cut, so the acquittal by the program ahead clears these plunges also
/// when no hole is staged. The next pin holds that side.
#[test]
fn on_its_own_stock_the_same_job_posts() {
    for how in [PocketStrategy::Zigzag, PocketStrategy::Waterline] {
        let r = run(Stock::Own, Earlier::Away, true, NC, pocket_of(how));
        assert!(plunges_down_the_hole(&r), "{how:?}: {:?}", r.path.notes);
        assert_eq!(r.warnings, vec![], "{how:?}: the plunges down the proved hole are clean");
        let text = r.post.unwrap_or_else(|e| panic!("{how:?} posts: {e}"));
        assert!(text.lines().map(str::trim).any(|l| l == "G01 X0. Y0. Z12. F200."), "{how:?}: the plunge down the hole to the floor\n{text}");
    }
}

/// The other side of the gate: on its own stock a proved hole is staged.
/// The hole is the narrowest that the proof takes, so the sure grid (an
/// upper bound of each cell) still reads metal under the rim of the
/// tool's disc, and only the staged hole clears the two plunges. With
/// the gate always shut, or the staged holes not read, this test is
/// red, in the Pocket arm and in the 2D Adaptive arm.
#[test]
fn on_its_own_stock_the_narrowest_proved_hole_posts_by_the_staged_hole_alone() {
    for (arm, p) in [("Pocket", pocket_of(PocketStrategy::Zigzag)), ("Adaptive2D", adaptive())] {
        let r = run_on_the_narrowest_proved_hole(p);
        assert!(plunges_down_the_hole(&r), "{arm}: {:?}", r.path.notes);
        assert_eq!(r.warnings, vec![], "{arm}: the plunges down the staged hole are clean");
        let text = r.post.unwrap_or_else(|e| panic!("{arm} posts: {e}"));
        assert!(text.lines().map(str::trim).any(|l| l == "G01 X0. Y0. Z12. F200."), "{arm}: the plunge down the hole to the floor\n{text}");
    }
}

/// "Same as" alone does not shut the gate: while nothing cut the stock in
/// the earlier setup, the program ahead still has its sure grid, and the
/// plunge down the hole of the setup posts.
#[test]
fn a_carried_stock_that_nothing_cut_keeps_the_sure_grid_and_posts() {
    let r = run(Stock::CarriedUncut, Earlier::Away, true, NC, pocket_of(PocketStrategy::Zigzag));
    assert!(plunges_down_the_hole(&r), "{:?}", r.path.notes);
    assert_eq!(r.warnings, vec![]);
    let text = r.post.unwrap_or_else(|e| panic!("posts: {e}"));
    assert!(text.lines().map(str::trim).any(|l| l == "G01 X0. Y0. Z12. F200."), "the plunge down the hole to the floor\n{text}");
}

/// The refusal is the law of the tool that is not centre-cutting, and of
/// nothing else: the same carried job with the centre-cutting Ø4 end
/// mill plunges down the hole and posts.
#[test]
fn a_centre_cutting_tool_on_the_carried_stock_posts() {
    let r = run(Stock::Carried, Earlier::Away, true, "EM-0400-2FL", pocket_of(PocketStrategy::Zigzag));
    assert!(plunges_down_the_hole(&r), "{:?}", r.path.notes);
    assert_eq!(r.warnings, vec![]);
    assert!(r.post.is_ok(), "{:?}", r.post);
}

/// A hole that only the earlier setup drilled is no proved hole (the
/// proof reads the drills of the operation's own setup): nothing is
/// staged, no plunge goes down it, and the helix job posts as on `main`.
/// The hole is the Ø6 one, wide enough for the proof: were the earlier
/// setup's drill read, the planner would plunge down it.
#[test]
fn a_hole_that_only_the_earlier_setup_drilled_is_not_plunged() {
    let r = run(Stock::Carried, Earlier::TheWideHole, false, NC, pocket_of(PocketStrategy::Zigzag));
    assert!(centre_plunges(&r.path).is_empty(), "{:?}", r.path.notes);
    assert!(helix_moves(&r.path) > 0, "{:?}", r.path.notes);
    assert!(noted(&r.path, "no drilling operation ahead of this operation in its setup has made a hole"), "{:?}", r.path.notes);
    assert_eq!(r.warnings, vec![]);
    assert!(r.post.is_ok(), "{:?}", r.post);
}

/// The 2D Adaptive arm has its own call of the gate: the same two jobs.
#[test]
fn the_adaptive_arm_holds_the_same_gate() {
    an_arm_holds_the_gate(adaptive());
}

/// The Slot arm has its own call of the gate: the same two jobs.
#[test]
fn the_slot_arm_holds_the_same_gate() {
    an_arm_holds_the_gate(slot());
}

/// The carried job with `p` is refused for its two plunges down the hole
/// of the same setup; the same operations on their own stock post.
fn an_arm_holds_the_gate(p: OpParams) {
    let carried = run(Stock::Carried, Earlier::Away, true, NC, p.clone());
    assert!(plunges_down_the_hole(&carried), "{:?}", carried.path.notes);
    assert_eq!(refused_centre_plunges(&carried), vec![16.0, FLOOR], "carried: each plunge down the hole keeps its conviction");
    let err = carried.post.expect_err("carried: the post is refused");
    assert!(err.contains("post blocked - 2 warning(s)") && err.contains("tool EM-0400-NC, plunge at X0.000 Y0.000 Z16.000"), "{err}");
    let own = run(Stock::Own, Earlier::Away, true, NC, p);
    assert!(plunges_down_the_hole(&own), "{:?}", own.path.notes);
    assert_eq!(own.warnings, vec![], "own stock: the plunges down the proved hole are clean");
    assert!(own.post.is_ok(), "{:?}", own.post);
}
