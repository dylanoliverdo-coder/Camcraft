//! A page with pending places gets another Source: what lands, what is posted
//! and what the user is told, for each number of frames between the clicks.
//! Gate map: covers ui::op_draft.
//! Provenance: our own page law on two plates; the hole centres are by hand.

use camcraft_app::commands::turn_places::{ELSEWHERE, Lost};
use camcraft_app::commands::{AddTool, CreateOperation, CreateSetup, ImportModel, SetStock};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Mesh, Point3, Triangle, cube, feature};
use camcraft_app::machining2d::Lead;
use camcraft_app::operation::{self, FeatureSel, GeoSel, Height, OpParams, OpType, SrcRef};
use camcraft_app::path_picks::PathPick;
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::{mcp, model, posting};

use super::{live, open};
use crate::state::{CommandKind, State};

pub(super) type XY = (f64, f64);

/// Two adjoining 30 mm squares with one round 8 mm hole in each, `off` away.
pub(super) fn plate(centres: [XY; 2], off: XY) -> Mesh {
    let mut faces = Vec::new();
    let mut quad = |a, b, c, d| {
        faces.push(Triangle::new(a, b, c));
        faces.push(Triangle::new(a, c, d));
    };
    for ((x, y), cell) in centres.into_iter().zip([-15.0, 15.0]) {
        let wall = |i: i32, z| {
            let angle = std::f64::consts::PI * (f64::from(i % 12) / 6.0 - 0.25);
            Point3::new(off.0 + x + 4.0 * angle.cos(), off.1 + y + 4.0 * angle.sin(), z)
        };
        let rim = |i: i32, z| {
            let t = -15.0 + 10.0 * f64::from(i % 3);
            let (x, y) = match (i % 12) / 3 {
                0 => (15.0, t),
                1 => (-t, 15.0),
                2 => (-15.0, -t),
                _ => (t, -15.0),
            };
            Point3::new(off.0 + cell + x, off.1 + y, z)
        };
        for i in 0..12 {
            let j = i + 1;
            quad(wall(i, 5.0), rim(i, 5.0), rim(j, 5.0), wall(j, 5.0));
            quad(wall(i, -5.0), wall(j, -5.0), rim(j, -5.0), rim(i, -5.0));
            quad(wall(i, 5.0), wall(j, 5.0), wall(j, -5.0), wall(i, -5.0));
            let inner = |p: Point3| (p.x - off.0).abs() < 1e-9;
            if !inner(rim(i, 5.0)) || !inner(rim(j, 5.0)) {
                quad(rim(i, -5.0), rim(j, -5.0), rim(j, 5.0), rim(i, 5.0));
            }
        }
    }
    Mesh::from_facets(faces)
}

pub(super) const A: [XY; 2] = [(-15.0, -3.0), (15.0, 3.0)];

/// Plate A at the origin and plate B, one stock round both.
pub(super) fn job(kind: OpType, b: Mesh) -> State {
    let mut st = State::new();
    let w = &st.world;
    let h = &mut st.history;
    let solid = |y: f64| Mesh::from_facets(cube(Point3::new(-30.0, y - 15.0, -5.0), Point3::new(30.0, y + 15.0, 2.0)).facets.to_vec());
    let (a, b) = if kind == OpType::Drill { (plate(A, (0.0, 0.0)), b) } else { (solid(0.0), solid(40.0)) };
    h.execute(w, ImportModel::from_mesh("A", a));
    h.execute(w, ImportModel::from_mesh("B", b));
    h.execute(w, CreateSetup::new(w, None, None).unwrap());
    let stock = StockShape::Box { dx: 200.0, dy: 200.0, dz: 10.0 };
    h.execute(w, SetStock::new(w, stock, Location { pos: Point3::new(0.0, 0.0, -5.0), ..Default::default() }).unwrap());
    for name in ["DR-0600", "EM-0600-4FL"] {
        let tool = camcraft_app::tools::catalog().into_iter().find(|(t, _)| *t == name).unwrap().1;
        h.execute(w, AddTool::new(w, name, tool).unwrap());
    }
    st.run(CommandKind::ActivateSetup(Some("Setup1".into())));
    let src = SrcRef::Entity("A".into());
    let mut params = operation::seed_params(kind.ordinal());
    let tool = if kind == OpType::Drill { "DR-0600" } else { "EM-0600-4FL" };
    let cutter = model::find_by_name(&st.world, tool).and_then(|e| model::tool_of(&st.world, &e)).unwrap();
    operation::seed_for_tool(&st.world, &mut params, &cutter);
    match &mut params {
        OpParams::Drill { holes, top_z, bottom_z, clearance_z, .. } => {
            *holes = operation::holes_of(&st.world, Some("Setup1"), &src).unwrap();
            holes.sort_by(|a, b| a.xy.x.total_cmp(&b.xy.x));
            (*top_z, *bottom_z, *clearance_z) = (Height::fixed(5.0), None, Height::fixed(25.0));
        }
        OpParams::Slot { a, b, width, top_z, bottom_z, clearance_z, .. } => {
            (*a, *b, *width) = (Point2::new(-10.0, 6.0), Point2::new(10.0, 6.0), 10.0);
            (*top_z, *bottom_z, *clearance_z) = (Height::fixed(5.0), Height::fixed(3.0), Height::fixed(25.0));
        }
        OpParams::Contour { lead, top_z, bottom_z, clearance_z, .. } => {
            *lead = Lead::None;
            (*top_z, *bottom_z, *clearance_z) = (Height::fixed(5.0), Height::fixed(3.0), Height::fixed(25.0));
        }
        other => panic!("{other:?}"),
    }
    let src = if kind == OpType::Contour { edges(&st, "A") } else { src };
    let made = CreateOperation::new(&st.world, "Cut", tool, src, params).unwrap();
    st.execute_edit(made);
    open(&mut st, "Cut");
    st
}

/// The four top edges of a solid plate.
fn edges(st: &State, name: &str) -> SrcRef {
    let e = model::find_by_name(&st.world, name).unwrap();
    let f = model::features_of(&st.world, &e).unwrap();
    SrcRef::Selection(feature::chains(&f).into_iter()
        .filter(|c| feature::chain_points(&f, c).iter().all(|p| (p[2] - 2.0).abs() < 1e-9))
        .map(|c| GeoSel { entity: name.into(), feature: FeatureSel::Chain(c.id) }).collect())
}

pub(super) fn agent(st: &mut State, name: &str, args: serde_json::Value) -> bool {
    let line = serde_json::json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": args } }).to_string();
    let (tx, inbox) = mcp::Inbox::channel();
    st.mcp = Some(inbox);
    let (req, rx) = mcp::Request::pair(line);
    tx.send(req).unwrap();
    st.drain_actions();
    let v: serde_json::Value = serde_json::from_str(&rx.try_recv().expect("answered").expect("line")).unwrap();
    v["result"]["isError"] == serde_json::json!(false)
}

pub(super) fn frames(st: &mut State, n: usize) {
    for _ in 0..n {
        st.drain_actions();
        st.sync_ops_ui();
    }
}

pub(super) fn places(p: &OpParams) -> Vec<XY> {
    let round = |v: f64| (v * 1000.0).round() / 1000.0;
    match p {
        OpParams::Drill { holes, .. } => holes.iter().map(|h| (round(h.xy.x), round(h.xy.y))).collect(),
        OpParams::Slot { a, b, .. } => vec![(round(a.x), round(a.y)), (round(b.x), round(b.y))],
        OpParams::Contour { picks, .. } => picks.start.iter().map(|s| (round(s.xy.x), round(s.xy.y))).collect(),
        other => panic!("{other:?}"),
    }
}

/// The first XY words under each approach of the program, or why it stops.
pub(super) fn post(st: &mut State) -> String {
    st.generate_operation("Cut");
    st.settle();
    match posting::post_setup_unwritten(&st.world) {
        Err(e) => {
            let e = e.to_string();
            format!("STOP {}", e.chars().take(160).collect::<String>())
        }
        Ok(p) => {
            let (mut x, mut y, mut z, mut cycle, mut above) = (None::<f64>, None::<f64>, 99.0, false, true);
            let mut out: Vec<XY> = Vec::new();
            for line in p.program.lines().filter(|l| !l.starts_with('(') && !l.contains("G28") && !l.contains("G53")) {
                for w in line.split_whitespace() {
                    match (w.split_at(1), w) {
                        (_, "G73" | "G81" | "G82" | "G83") => cycle = true,
                        (_, "G80") => (cycle, z) = (false, 99.0),
                        (("X", v), _) => x = v.parse().ok(),
                        (("Y", v), _) => y = v.parse().ok(),
                        (("Z", v), _) => z = v.parse().unwrap_or(z),
                        _ => {}
                    }
                }
                if let (Some(x), Some(y)) = (x, y) {
                    if (cycle || (above && z < 4.999)) && out.last() != Some(&(x, y)) {
                        out.push((x, y));
                    }
                    above = z > 4.999;
                }
            }
            format!("POST {out:?}")
        }
    }
}

pub(super) fn note(st: &State) -> Vec<String> {
    model::operation_meta_of(&st.world, &model::find_by_name(&st.world, "Cut").unwrap()).needs_review
}

pub(super) fn edit(kind: OpType, p: &mut OpParams) {
    match (kind, p) {
        (OpType::Drill, OpParams::Drill { holes, .. }) => drop(holes.remove(0)),
        (OpType::Slot, OpParams::Slot { b, .. }) => *b = Point2::new(20.0, 6.0),
        (OpType::Contour, OpParams::Contour { picks, .. }) => picks.start = vec![PathPick::xy(Point2::new(30.0, 0.0))],
        _ => panic!("{kind:?}"),
    }
}

/// What stands in the document, and what is posted.
#[derive(Clone, Debug, PartialEq)]
struct End {
    at: Vec<XY>,
    waits: bool,
    program: String,
    said: bool,
}

const TURNS: [&str; 12] = [
    "none", "A before", "B before", "A between", "B between", "A after", "B after", "turn before", "turn between",
    "undo of an earlier move of B between", "B and its undo between", "turn and its undo between",
];

/// Edit the page on plate A, take plate B as the Source, wait `n` frames, Apply
/// and post; an agent moves a plate by 10 mm, or turns the part, at `turn`. An
/// earlier move of plate B by 40 mm in Y can go back there too.
fn case(kind: OpType, b: Mesh, pending: bool, turn: &str, n: usize) -> End {
    let mut st = job(kind, b);
    if turn.starts_with("undo") {
        assert!(agent(&mut st, "move_model", serde_json::json!({ "name": "B", "position": [0.0, 40.0, 0.0] })));
        st.sync_ops_ui();
    }
    let go = |st: &mut State| {
        if turn.starts_with("undo") {
            return st.run(CommandKind::Undo);
        }
        let ok = match &turn[..1] {
            "t" => agent(st, "turn_part", serde_json::json!({ "setup": "Setup1", "deg": [0.0, 0.0, 180.0] })),
            body => agent(st, "move_model", serde_json::json!({ "name": body, "position": [10.0, 0.0, 0.0] })),
        };
        assert!(ok, "{turn}");
        if turn.contains("its undo") {
            assert!(agent(st, "undo", serde_json::json!({})));
        }
    };
    if pending {
        edit(kind, &mut st.op_ui.params);
    }
    if turn.ends_with("before") {
        go(&mut st);
        st.sync_ops_ui();
    }
    let to = if kind == OpType::Contour { edges(&st, "B") } else { SrcRef::Entity("B".into()) };
    st.op_ui.set_src(&to);
    if turn.ends_with("between") {
        go(&mut st);
        st.sync_ops_ui();
    }
    frames(&mut st, n);
    st.apply_operation_params("Cut");
    if turn.ends_with("after") {
        go(&mut st);
    }
    frames(&mut st, 1);
    let said = st.status.contains(ELSEWHERE);
    frames(&mut st, 2);
    let op = live(&st, "Cut");
    assert_eq!(op.src, to, "{turn}");
    assert!(!st.has_page_edits() && places(&st.op_ui.params) == places(&op.params), "{turn}: the page shows what is stored");
    End { at: places(&op.params), waits: note(&st).iter().any(|s| s == ELSEWHERE), program: post(&mut st), said }
}

/// The same result for 0, 1 and 5 frames between the Source and Apply.
fn each_frame(kind: OpType, b: &dyn Fn() -> Mesh, pending: bool, turn: &str) -> End {
    let [now, one, five] = [0, 1, 5].map(|n| case(kind, b(), pending, turn, n));
    assert_eq!((&now, &now), (&one, &five), "{kind:?} {turn}: the frames count");
    now
}

/// Plate B lies 40 mm on in Y and has no hole where the list has one. The hole
/// that the user took off (X-15 Y-3) never comes back, and nothing is posted. The
/// list is of plate A, so it goes along with plate A alone.
#[test]
fn a_list_that_is_not_on_the_new_source_waits() {
    let away = || plate(A, (0.0, 40.0));
    for turn in TURNS {
        let end = each_frame(OpType::Drill, &away, true, turn);
        // Plate A took the list along before the Source changed.
        let want = match turn {
            "A before" | "A between" => (25.0, 3.0),
            "turn before" | "turn between" => (-15.0, -3.0),
            _ => (15.0, 3.0),
        };
        assert!(end.program.starts_with("STOP"), "{turn}: {end:?}");
        assert_eq!(end.at, [want], "{turn}");
        assert!(end.waits && (end.said || turn.ends_with("after")), "{turn}: {end:?}");
    }
    // The stored list of plate A is not on plate B either.
    let end = each_frame(OpType::Drill, &away, false, "none");
    assert_eq!((end.at.len(), end.waits, end.said), (2, true, true), "{end:?}");
    assert!(end.program.starts_with("STOP"), "{end:?}");
}

/// Plate B has a hole of the same size at X15 Y3 and another one at X-10 Y0.
#[test]
fn a_list_that_is_on_the_new_source_too_stays_and_goes_with_it() {
    let same = || plate([(-10.0, 0.0), (15.0, 3.0)], (0.0, 0.0));
    let end = each_frame(OpType::Drill, &same, true, "none");
    assert_eq!((end.at.clone(), end.waits, end.said), (vec![(15.0, 3.0)], false, false), "{end:?}");
    assert_eq!(end.program, "POST [(15.0, 3.0)]");
    // The list is of plate A until Apply, so plate B takes it along only after it.
    for (turn, x, waits) in [("B between", 15.0, true), ("B after", 25.0, false)] {
        let end = each_frame(OpType::Drill, &same, true, turn);
        assert_eq!((end.at, end.waits), (vec![(x, 3.0)], waits), "{turn}");
    }
    // Plate A took the list from the place where plate B has its hole.
    let end = each_frame(OpType::Drill, &same, true, "A before");
    assert_eq!((end.at, end.waits), (vec![(25.0, 3.0)], true));
}

/// Picks that are made after the Source was chosen stay.
#[test]
fn holes_that_are_picked_on_the_new_source_stay() {
    for n in [0, 1, 5] {
        let mut st = job(OpType::Drill, plate(A, (0.0, 40.0)));
        let to = SrcRef::Entity("B".into());
        st.op_ui.set_src(&to);
        frames(&mut st, n);
        let found = operation::holes_of(&st.world, Some("Setup1"), &to).unwrap();
        let OpParams::Drill { holes, .. } = &mut st.op_ui.params else { panic!("a drill") };
        *holes = found.into_iter().filter(|h| h.xy.x > 0.0).collect();
        st.apply_operation_params("Cut");
        frames(&mut st, 1);
        assert_eq!((places(&live(&st, "Cut").params), note(&st)), (vec![(15.0, 43.0)], Vec::new()), "{n}");
        assert_eq!(post(&mut st), "POST [(15.0, 43.0)]", "{n}");
    }
}

/// The ends of a slot were typed on plate A: they go along with it, and not with
/// plate B before Apply. What the page shows is posted. The tool of 6 mm in the slot of 10 mm goes 2 mm beside
/// the line.
#[test]
fn the_ends_of_a_slot_stay_as_the_page_shows_them() {
    let away = || plate(A, (0.0, 40.0));
    for (turn, x) in [("none", 0.0), ("A before", 10.0), ("B before", 0.0), ("A between", 10.0), ("B between", 0.0), ("undo of an earlier move of B between", 0.0), ("B and its undo between", 0.0), ("A after", 0.0), ("B after", 10.0)] {
        let end = each_frame(OpType::Slot, &away, true, turn);
        assert_eq!((end.at, end.waits), (vec![(x - 10.0, 6.0), (x + 20.0, 6.0)], false), "{turn}");
        assert_eq!(end.program, format!("POST [({:?}, 4.0)]", x - 10.0), "{turn}");
    }
}

/// A start point of plate A is 22 mm or more from the path round plate B, and
/// Generate refuses it by name, as before.
#[test]
fn a_start_that_is_not_on_the_new_source_is_refused() {
    let away = || plate(A, (0.0, 40.0));
    for turn in TURNS {
        let end = each_frame(OpType::Contour, &away, true, turn);
        assert!(end.program.starts_with("STOP Cut: its last generation failed"), "{turn}: {end:?}");
    }
}

/// An agent gives the stored operation the other source under the open page.
#[test]
fn a_source_of_an_agent_makes_the_post_wait_too() {
    let mut st = job(OpType::Drill, plate(A, (0.0, 40.0)));
    edit(OpType::Drill, &mut st.op_ui.params);
    st.page_before_commands();
    let cmd = camcraft_app::commands::EditOperationLinks::new(&st.world, "Cut", None, Some(SrcRef::Entity("B".into()))).unwrap();
    st.execute_edit(cmd);
    st.page_to_the_part();
    assert!(note(&st).iter().any(|s| s == ELSEWHERE));
    frames(&mut st, 1);
    st.apply_operation_params("Cut");
    frames(&mut st, 1);
    // The list of the page is of plate A: it does not land on plate B, and says so.
    assert_eq!(places(&live(&st, "Cut").params), A);
    assert!([Lost::NOTES[0], ELSEWHERE].iter().all(|n| note(&st).iter().any(|s| s == n)), "{:?}", note(&st));
    assert!(post(&mut st).starts_with("STOP"));
    // The edges of plate B by the tool of the agent, on a slot.
    let mut st = job(OpType::Contour, plate(A, (0.0, 40.0)));
    edit(OpType::Contour, &mut st.op_ui.params);
    let SrcRef::Selection(items) = edges(&st, "B") else { panic!("edges") };
    let picks: Vec<_> = items.iter().map(|g| serde_json::json!({ "model": "B", "id": match &g.feature { FeatureSel::Chain(c) => format!("chain:{c:#018x}"), other => panic!("{other:?}") } })).collect();
    assert!(agent(&mut st, "set_operation_geometry", serde_json::json!({ "operation": "Cut", "picks": picks })));
    frames(&mut st, 1);
    st.apply_operation_params("Cut");
    frames(&mut st, 1);
    assert!(post(&mut st).starts_with("STOP") && note(&st) == [Lost::NOTES[1]], "{:?}", note(&st));
}
