//! The 2D Pocket's start and exit picks (#3325) through the application:
//! the first pass descends at the start pick - on its point nearest the
//! pick under a ring plan, at its nearer end under a zigzag plan - and the
//! operation ends at the exit pick. A module of the `start_exit_shared`
//! suite.

use super::*;

const MILL: &str = "EM-0600-4FL";

/// A 10 mm square block (z 0..10) in a 40 x 40 box of stock, with a
/// 6 mm end mill: the pocket clears the stock round the block.
fn block_world() -> flecs_ecs::prelude::World {
    use camcraft_app::commands::{AddTool, History, ImportModel, SetStock};
    use camcraft_app::geometry::{cube, Point3};
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("block", cube(Point3::new(-5.0, -5.0, 0.0), Point3::new(5.0, 5.0, 10.0))));
    let shape = camcraft_app::stock::StockShape::Box { dx: 40.0, dy: 40.0, dz: 10.0 };
    h.execute(&world, SetStock::new(&world, shape, camcraft_app::schema::Location::default()).expect("stock"));
    let t = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == MILL).map(|(_, t)| t).expect("catalog mill");
    h.execute(&world, AddTool::new(&world, MILL, t).expect("tool"));
    world
}

type Pick = Option<(f64, f64)>;

/// Rings round the block, two levels (z 6 and z 2), plunge entry, on the
/// seeded strategy (Auto: the square boundary resolves to Zigzag, so the
/// first pass of every level is an open row - #3325 seats a pick at its
/// nearer end).
fn pocket(start: Pick, exit: Pick) -> camcraft_app::schema::Operation {
    pocket_with(start, exit, None)
}

/// The same pocket on a ring plan (strategy Waterline stated): every
/// level's first and last passes are closed rings.
fn pocket_rings(start: Pick, exit: Pick) -> camcraft_app::schema::Operation {
    pocket_with(start, exit, Some(camcraft_app::machining2d::PocketStrategy::Waterline))
}

fn pocket_with(
    start: Pick,
    exit: Pick,
    strategy: Option<camcraft_app::machining2d::PocketStrategy>,
) -> camcraft_app::schema::Operation {
    let pick = |(x, y)| camcraft_app::path_picks::PathPick::xy(Point2::new(x, y));
    let mut params = camcraft_app::operation::seed_params(OpType::Pocket.ordinal());
    if let OpParams::Pocket { entry, stepdown, top_z, bottom_z, clearance_z, picks, strategy: strat, .. } = &mut params {
        *entry = camcraft_app::machining3d::Entry3D::Plunge;
        *stepdown = 4.0;
        *top_z = Height::fixed(10.0);
        *bottom_z = Height::fixed(2.0);
        *clearance_z = Height::fixed(25.0);
        *picks = camcraft_app::path_picks::PathPicks { start: start.map(pick).into_iter().collect(), exit: exit.map(pick).into_iter().collect(), tabs: Vec::new() };
        if let Some(s) = strategy {
            *strat = s;
        }
    }
    camcraft_app::schema::Operation {
        tool: MILL.into(),
        src: camcraft_app::operation::SrcRef::Entity("block".into()),
        params,
        stamp: None,
        setup: None,
        area: Default::default(),
        coolant: Default::default(),
        after: Default::default(),
        suppressed: false,
        spindle_rpm: None,
    }
}

/// Where each level's first cut starts, and where its last cut ends.
fn level_ends(t: &camcraft_app::cl::Toolpath) -> Vec<(f64, Point2, Point2)> {
    let mut out: Vec<(f64, Point2, Point2)> = Vec::new();
    for m in t.moves.iter().filter(|m| m.kind == camcraft_app::cl::MoveKind::Feed && (m.from.z - m.to.z).abs() < 1e-9) {
        let (from, to) = (Point2::new(m.from.x, m.from.y), Point2::new(m.to.x, m.to.y));
        match out.iter_mut().find(|(z, _, _)| (z - m.from.z).abs() < 1e-6) {
            Some(level) => level.2 = to,
            None => out.push((m.from.z, from, to)),
        }
    }
    out
}

/// The unbroken feed run at level `z0`: every feed move of the level in
/// order. The links between the level's passes are feed moves too, so the
/// run joins every pass of the level - a caller that wants one pass takes
/// its prefix (a ring closes at its start; an open pass ends where its
/// link begins).
fn first_pass_points(t: &camcraft_app::cl::Toolpath, z0: f64) -> Vec<Point2> {
    let feed = |m: &camcraft_app::cl::Move| m.kind == camcraft_app::cl::MoveKind::Feed && (m.from.z - z0).abs() < 1e-6;
    let start = t.moves.iter().position(&feed).expect("a feed move at the first level");
    let mut pts = vec![Point2::new(t.moves[start].from.x, t.moves[start].from.y)];
    let mut k = start;
    while t.moves.get(k).is_some_and(&feed) {
        pts.push(Point2::new(t.moves[k].to.x, t.moves[k].to.y));
        k += 1;
    }
    pts
}

/// Where the descent of level `z` lands.
fn dive_at(t: &camcraft_app::cl::Toolpath, z: f64) -> Option<Point2> {
    t.moves
        .iter()
        .find(|m| m.kind == camcraft_app::cl::MoveKind::Plunge && (m.to.z - z).abs() < 1e-6)
        .map(|m| Point2::new(m.to.x, m.to.y))
}

fn near(a: Point2, x: f64, y: f64) -> bool {
    (a.x - x).hypot(a.y - y) < 0.05
}

#[test]
fn pocket_starts_and_ends_at_the_picks() {
    let world = block_world();
    let generate = |op| camcraft_app::operation::generate(&world, &op, "").map(|(t, _)| t);
    let auto = generate(pocket_rings(None, None)).expect("the automatic pocket");
    // The first ring of the automatic plan. The run at the first level
    // joins every ring of the level with feed links, so the first ring is
    // the prefix of the run up to its first revisit of the run's start.
    // The pick is one of the ring's vertices - the one farthest from the
    // automatic descent place - so the seat has an exact point to rotate
    // the ring onto.
    let (z0, from0, _) = *level_ends(&auto).first().expect("a level");
    let run = first_pass_points(&auto, z0);
    let mut ring = vec![run[0]];
    let mut closed = false;
    for p in run.iter().skip(1) {
        ring.push(*p);
        if near(*p, run[0].x, run[0].y) {
            closed = true;
            break;
        }
    }
    assert!(closed, "the first ring closes at its start: {ring:?}");
    let d2 = |p: &Point2| (p.x - from0.x).powi(2) + (p.y - from0.y).powi(2);
    let seat_at = ring.iter().skip(1).max_by(|a, b| d2(a).total_cmp(&d2(b))).copied().expect("a ring vertex");
    let t = generate(pocket_rings(Some((seat_at.x, seat_at.y)), None)).expect("the picked start");
    for (z, _, _) in level_ends(&t) {
        let dive = dive_at(&t, z);
        assert!(dive.is_some_and(|d| near(d, seat_at.x, seat_at.y)), "Z {z}: the level descends at the start pick: {dive:?}");
    }
    // The exit, on the last ring of the automatic plan, opposite its end:
    // the fixture is point-symmetric, so the opposite of a ring point is
    // a ring point, and the run-on ends beside it.
    let end = level_ends(&auto).last().map(|l| l.2).expect("a level");
    let want = (-end.x, -end.y);
    let t = generate(pocket_rings(None, Some(want))).expect("the picked exit");
    let got = level_ends(&t).last().map(|l| l.2).expect("a level");
    assert!((got.x - want.0).hypot(got.y - want.1) < 6.0 * 1.5, "the cut leaves beside the exit: {got:?} for {want:?}");
    assert!(got != end, "the exit moved: {got:?}");
    // Without a pick the path is the automatic one, move for move.
    assert_eq!(generate(pocket_rings(None, None)).expect("again"), auto, "no pick is the automatic path");
}

#[test]
fn pocket_seats_a_pick_at_the_end_of_its_first_zigzag_row() {
    let world = block_world();
    let generate = |op| camcraft_app::operation::generate(&world, &op, "").map(|(t, _)| t);
    // The seeded strategy is Auto: the square boundary resolves to
    // Zigzag, so the first pass of every level is an open row. Before
    // #3325's seat law every start pick was refused here ("closes no
    // ring there"); the pick now seats at the row's nearer end, the 3D
    // Pocket's law.
    let auto = generate(pocket(None, None)).expect("the automatic pocket");
    let (z0, from0, _) = *level_ends(&auto).first().expect("a level");
    let row = first_pass_points(&auto, z0);
    let end = *row.last().expect("a row");
    assert!(!near(end, from0.x, from0.y), "the first pass is an open row of a length: {row:?}");
    let t = generate(pocket(Some((end.x, end.y)), None)).expect("a pick at the row end");
    // The seat: the pick seats at the row's end and the row flips to
    // start there. The level's first feed run starts at the descent, and
    // its link lands at the seated row start - the pick.
    for (z, _, _) in level_ends(&t) {
        let run = first_pass_points(&t, z);
        let dive = dive_at(&t, z);
        assert!(dive.is_some_and(|d| near(run[0], d.x, d.y)), "Z {z}: the level's feed run starts at its descent: {run:?}");
        assert!(near(run[1], end.x, end.y), "Z {z}: the descent links to the seated row end - the row starts at the pick: {run:?}");
    }
    // The entry rule places the dive (M11.3, M8.1): at the pass start
    // where the start stands off the wall, else at the first point along
    // the pass that clears the wall and links back to the start at depth.
    // This pick stands one tool radius from the block corner - inside the
    // wall margin (the tool radius plus a twentieth of the tool) - so the
    // dive is substituted to the first clearing point along the row: half
    // a millimetre along it and a wall margin and a half to its side,
    // under a millimetre from the pick. The reach law (held) bounds every
    // entry: it begins within 1.5 tool diameters of the start.
    for (z, _, _) in level_ends(&t) {
        let dive = dive_at(&t, z).expect("the level descends");
        let gap = (dive.x - end.x).hypot(dive.y - end.y);
        assert!(gap <= 6.0 * 1.5, "Z {z}: the entry begins within the reach of the pick: {dive:?} is {gap:.3} from it");
    }
}

#[test]
fn pocket_refuses_an_impossible_pick_by_name() {
    let world = block_world();
    let e = camcraft_app::operation::generate(&world, &pocket(Some((60.0, 60.0)), None), "").err().map(|e| format!("{e:?}"));
    assert!(e.as_deref().is_some_and(|m| m.contains("start point (60.000, 60.000)") && m.contains("2D Pocket") && m.contains("farther than")), "{e:?}");
}

#[test]
fn pocket_refuses_a_pick_with_rest_machining_by_name() {
    let world = block_world();
    let mut op = pocket(Some((8.0, 0.0)), None);
    if let OpParams::Pocket { rest, .. } = &mut op.params {
        *rest = Some(camcraft_app::machining2d::RestParams { source: camcraft_app::machining2d::RestSource::EnteredTool, previous_tool_diameter: 12.0, previous_corner_radius: 0.0, previous_stock_to_leave: 0.0, allowance: 1.0 });
    }
    let e = camcraft_app::operation::generate(&world, &op, "").err().map(|e| format!("{e:?}"));
    assert!(e.as_deref().is_some_and(|m| m.contains("2D Pocket") && m.contains("Rest machining")), "{e:?}");
    // The command door refuses the pair too, in the same words.
    let mut s = job();
    let (err, r) = call(&mut s, "add_operation", json!({ "kind": "2D Pocket", "tool": "EM-1000-4FL", "name": "Pk" }));
    assert!(!err, "{r}");
    let patch = json!({ "name": "Pk", "params": { "rest": { "previous_tool_diameter": 12.0, "previous_corner_radius": 0.0, "previous_stock_to_leave": 0.0, "allowance": 1.0 }, "picks": { "start": [[8.0, 0.0]] } } });
    let (err, r) = call(&mut s, "edit_operation", patch);
    let text = r.to_string();
    assert!(err && text.contains("2D Pocket") && text.contains("Rest machining"), "rest with a pick is refused by name: {text}");
}

#[test]
fn pocket_refuses_a_tilt_with_picks_by_name() {
    let world = block_world();
    let mut op = pocket(Some((8.0, 0.0)), None);
    if let OpParams::Pocket { tilt, .. } = &mut op.params {
        *tilt = Some(camcraft_app::operation::Tilt { basis_version: 1, a_deg: 15.0, b_deg: 0.0, origin: [0.0; 3] });
    }
    let e = camcraft_app::operation::generate(&world, &op, "").err().map(|e| format!("{e:?}"));
    assert!(e.as_deref().is_some_and(|m| m.contains("2D Pocket") && m.contains("tilted")), "{e:?}");
    // The command door refuses the pair too.
    let mut s = job();
    let (err, r) = call(&mut s, "add_operation", json!({ "kind": "2D Pocket", "tool": "EM-1000-4FL", "name": "Pk" }));
    assert!(!err, "{r}");
    let patch = json!({ "name": "Pk", "params": { "tilt": { "basis_version": 1, "a_deg": 15.0, "b_deg": 0.0, "origin": [0.0, 0.0, 0.0] }, "picks": { "start": [[8.0, 0.0]] } } });
    let (err, r) = call(&mut s, "edit_operation", patch);
    let text = r.to_string();
    assert!(err && text.contains("2D Pocket") && text.contains("tilted"), "tilt with a pick is refused by name: {text}");
}

#[test]
fn pocket_refuses_a_pick_with_predrilled_by_name() {
    let world = block_world();
    let mut op = pocket(Some((8.0, 0.0)), None);
    if let OpParams::Pocket { links, .. } = &mut op.params {
        links.approach.predrilled = true;
    }
    let e = camcraft_app::operation::generate(&world, &op, "").err().map(|e| format!("{e:?}"));
    assert!(e.as_deref().is_some_and(|m| m.contains("2D Pocket") && m.contains("Pre-drilled")), "{e:?}");
    // The command door refuses the pair too, in the same words.
    let mut s = job();
    let (err, r) = call(&mut s, "add_operation", json!({ "kind": "2D Pocket", "tool": "EM-1000-4FL", "name": "Pk" }));
    assert!(!err, "{r}");
    let patch = json!({ "name": "Pk", "params": { "links": { "approach": { "predrilled": true } }, "picks": { "start": [[8.0, 0.0]] } } });
    let (err, r) = call(&mut s, "edit_operation", patch);
    let text = r.to_string();
    assert!(err && text.contains("2D Pocket") && text.contains("Pre-drilled"), "predrilled with a pick is refused by name: {text}");
}

#[test]
fn pocket_picks_ride_edit_operation_and_undo_restores_them() {
    let mut s = job();
    let (err, r) = call(&mut s, "add_operation", json!({ "kind": "2D Pocket", "tool": "EM-1000-4FL", "name": "Pk" }));
    assert!(!err, "{r}");
    let patch = json!({ "name": "Pk", "params": { "picks": { "start": [[12.25, 5.75]], "exit": [[-7.75, 3.25]] } } });
    let (err, r) = call(&mut s, "edit_operation", patch);
    assert!(!err, "the 2D Pocket takes both picks: {r}");
    let held = |s: &mut Server| call(s, "get_job", json!({})).1.to_string();
    let text = held(&mut s);
    assert!(text.contains("12.25") && text.contains("-7.75"), "the job carries the picks: {text:.600}");
    assert!(!call(&mut s, "undo", json!({})).0);
    assert!(!held(&mut s).contains("12.25"), "undo restores the automatic entry");
    assert!(!call(&mut s, "redo", json!({})).0);
    assert!(held(&mut s).contains("12.25"), "redo states the picks again");
    let reply = s.handle(&json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list", "params": {} })).expect("an answer");
    let doc = reply["result"]["tools"]
        .as_array()
        .and_then(|t| t.iter().find(|t| t["name"] == "edit_operation"))
        .map(|t| t["inputSchema"]["properties"]["params"]["description"].as_str().unwrap_or_default().to_owned())
        .unwrap_or_default();
    assert!(doc.contains("2D Pocket"), "the schema names the pocket kind: {doc}");
}

/// The held law on the exit, on both plans: without it the operation ends
/// 50 mm from the point that the job states, and says nothing.
#[test]
fn pocket_refuses_a_far_exit_by_name() {
    let world = block_world();
    for op in [pocket(None, Some((60.0, 60.0))), pocket_rings(None, Some((60.0, 60.0)))] {
        let e = camcraft_app::operation::generate(&world, &op, "").err().map(|e| format!("{e:?}"));
        assert!(
            e.as_deref().is_some_and(|m| m.contains("exit point (60.000, 60.000)") && m.contains("the last pass of the 2D Pocket ends at")),
            "{e:?}"
        );
    }
}

/// A zigzag plan closes with the rings of the area's boundary: its last
/// pass is a ring, and it runs on to its point nearest the exit pick.
#[test]
fn a_zigzag_pocket_ends_at_the_exit_pick() {
    let world = block_world();
    let generate = |op| camcraft_app::operation::generate(&world, &op, "").map(|(t, _)| t);
    let auto = generate(pocket(None, None)).expect("the automatic pocket");
    let end = level_ends(&auto).last().map(|l| l.2).expect("a level");
    // The fixture is point-symmetric: the opposite of the end is on the
    // same ring.
    let t = generate(pocket(None, Some((-end.x, -end.y)))).expect("the picked exit");
    let got = level_ends(&t).last().map(|l| l.2).expect("a level");
    assert!(near(got, -end.x, -end.y), "the cut ends at the exit pick: {got:?}, automatic {end:?}");
}

#[test]
fn a_pocket_pick_with_a_z_says_that_the_z_is_not_read() {
    let world = block_world();
    let generate = |op| camcraft_app::operation::generate(&world, &op, "").map(|(t, _)| t).expect("the pocket");
    let from = level_ends(&generate(pocket_rings(None, None))).first().map(|l| l.1).expect("a level");
    let mut op = pocket_rings(Some((from.x, from.y)), None);
    let said = |t: &camcraft_app::cl::Toolpath| t.notes.iter().filter(|n| *n == camcraft_app::machining2d::POCKET_PICK_Z_UNREAD).count();
    assert_eq!(said(&generate(op.clone())), 0, "a pick without a Z has nothing to say");
    if let OpParams::Pocket { picks, .. } = &mut op.params {
        picks.start[0].z = Some(5.0);
    }
    assert_eq!(said(&generate(op)), 1, "a Z that is not read is said one time");
}

/// Each entry, on both plans: the pocket descends within the reach of the
/// start pick (1.5 tool diameters), or it is refused by the pick's name.
#[test]
fn every_entry_descends_by_the_pick_or_is_refused_by_name() {
    use camcraft_app::machining3d::Entry3D;
    let world = block_world();
    let mut held = 0;
    for base in [pocket(None, None), pocket_rings(None, None)] {
        for kind in [Entry3D::Plunge, Entry3D::Helix, Entry3D::Ramp, Entry3D::Arc] {
            let with = |at: Pick| {
                let mut op = base.clone();
                if let OpParams::Pocket { entry, picks, .. } = &mut op.params {
                    *entry = kind;
                    picks.start = at.map(|(x, y)| camcraft_app::path_picks::PathPick::xy(Point2::new(x, y))).into_iter().collect();
                }
                camcraft_app::operation::generate(&world, &op, "").map(|(t, _)| t)
            };
            let Ok(auto) = with(None) else { continue };
            let (_, from, _) = *level_ends(&auto).first().expect("a level");
            match with(Some((-from.x, -from.y))) {
                Ok(t) => {
                    held += 1;
                    // The entry rule's motion begins with the first feed: a
                    // ramp starts above the stock and runs along the ring.
                    let down = t.moves.iter().find(|m| m.feed.is_some()).expect("a descent");
                    let gap = (down.from.x + from.x).hypot(down.from.y + from.y);
                    assert!(gap <= 9.0 + 1e-6, "{kind:?}: the descent begins {gap:.3} mm from the pick");
                }
                Err(e) => assert!(format!("{e:?}").contains("start point ("), "{kind:?}: {e:?}"),
            }
        }
    }
    assert!(held >= 4, "most entries hold the pick: {held}");
}
