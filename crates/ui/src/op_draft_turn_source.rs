//! The places of a page belong to the source that the page shows, all of them
//! together: two plates and a DXF profile that move one by one.
//! Gate map: covers ui::op_draft, ui::mcp_host.
//! Provenance: our own page law; the places are worked out by hand beside the
//! program, in whole millimetres.

use camcraft_app::commands::turn_places::Lost;
use camcraft_app::commands::{AlignPartToSetup, Command, ImportDxf, ImportModel, MoveChainsToLayer, MoveModel, MoveSketch, UpdateModel};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Mesh, Point3, cube};
use camcraft_app::operation::{OpParams, OpType, SrcRef, Tilt};
use camcraft_app::schema::Location;
use camcraft_app::setup_turn::TurnPivot;

use super::turn_doors::{ask, milled, nc_points};
use super::{live, open};
use crate::state::{CommandKind, State};

const DXF: &str = "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n0\nLWPOLYLINE\n8\n0\n90\n4\n70\n1\n10\n-30\n20\n-15\n10\n30\n20\n-15\n10\n30\n20\n15\n10\n-30\n20\n15\n0\nENDSEC\n0\nEOF\n";
const SOURCES: [&str; 3] = ["Plate", "B", "P"];

fn src(name: &str) -> SrcRef {
    SrcRef::Entity(name.into())
}

/// A slot from X5 to X20 on `source`; two plates and a profile at the origin.
pub(super) fn bench(source: &str) -> State {
    let mut st = milled(OpType::Slot);
    st.execute_edit(ImportModel::from_mesh("B", Mesh::from_facets(cube(Point3::new(-30.0, -15.0, -5.0), Point3::new(30.0, 15.0, 2.0)).facets.to_vec())));
    st.execute_edit(ImportDxf::from_bytes(&st.world, Some("Setup1"), "P.dxf", DXF.as_bytes(), &Default::default()).unwrap());
    let mut params = live(&st, "Cut").params;
    put(&mut params, [5.0, 0.0, 20.0, 0.0]);
    st.run(CommandKind::EditOperationParams { name: "Cut".into(), params });
    open(&mut st, "Cut");
    st.op_ui.set_src(&src(source));
    st.apply_operation_params("Cut");
    st.drain_actions();
    st.sync_ops_ui();
    assert_eq!((live(&st, "Cut").src, ends(&live(&st, "Cut").params)), (src(source), [5.0, 0.0, 20.0, 0.0]), "{}", *st.status);
    st.history.clear();
    st
}

pub(super) fn put(params: &mut OpParams, to: [f64; 4]) {
    let OpParams::Slot { a, b, .. } = params else { panic!("a slot") };
    (*a, *b) = (Point2::new(to[0], to[1]), Point2::new(to[2], to[3]));
}

pub(super) fn ends(params: &OpParams) -> [f64; 4] {
    let OpParams::Slot { a, b, .. } = params else { panic!("a slot") };
    [a.x, a.y, b.x, b.y]
}

fn near(got: [f64; 4], want: [f64; 4], what: &str) {
    assert!(got.iter().zip(want).all(|(g, w)| (g - w).abs() < 1e-6), "{what}: must be {want:?}, is {got:?}");
}

/// One command, with the first and the last step of the commands round it.
fn command(st: &mut State, c: impl Command + 'static) {
    st.page_before_commands();
    st.execute_edit(c);
    st.page_to_the_part();
}

fn place(st: &mut State, name: &str, (x, y): (f64, f64)) {
    if name == "P" {
        command(st, MoveSketch::new(&st.world, name, x, y, 0.0).unwrap());
    } else {
        let to = Location { pos: Point3::new(x, y, 0.0), ..Default::default() };
        command(st, MoveModel::new(&st.world, name, to).unwrap());
    }
}

/// The stored slot stays when its profile moves. The page has one new end: both
/// ends are of one slot, so both go along.
#[test]
fn both_ends_of_a_pending_slot_go_with_the_profile() {
    let mut st = bench("P");
    put(&mut st.op_ui.params, [5.0, 0.0, 25.0, 0.0]);
    place(&mut st, "P", (10.0, 0.0));
    st.sync_ops_ui();
    near(ends(&st.op_ui.params), [15.0, 0.0, 35.0, 0.0], "page");
    st.apply_operation_params("Cut");
    st.drain_actions();
    near(ends(&live(&st, "Cut").params), [15.0, 0.0, 35.0, 0.0], "stored");
}

#[test]
fn a_page_follows_the_source_that_it_shows() {
    let mut st = bench("Plate");
    place(&mut st, "B", (10.0, 0.0));
    st.sync_ops_ui();
    st.op_ui.set_src(&src("B"));
    st.drain_actions();
    put(&mut st.op_ui.params, [5.0, 0.0, 15.0, 0.0]);
    st.pending.push_back(CommandKind::Undo);
    st.drain_actions();
    st.sync_ops_ui();
    near(ends(&st.op_ui.params), [-5.0, 0.0, 5.0, 0.0], "page");
    st.apply_operation_params("Cut");
    st.drain_actions();
    assert_eq!(live(&st, "Cut").src, src("B"));
    near(ends(&live(&st, "Cut").params), [-5.0, 0.0, 5.0, 0.0], "stored");
}

/// Each tool that is not on the list of the read-only ones waits, also one that
/// nobody knows; so a new mover cannot be missing.
#[test]
fn a_tool_that_can_change_the_document_waits_for_a_typed_number() {
    for (tool, waits) in [("face_to_size", true), ("import_model", true), ("repair_model", true), ("set_vise", true), ("a_tool_of_tomorrow", true), ("get_job", false), ("list_features", false)] {
        let mut st = bench("Plate");
        (st.op_page.typing, st.op_page.typing_here) = (true, true);
        let answer = ask(&mut st, tool, serde_json::json!({}));
        st.drain_actions();
        assert_eq!((answer.try_recv().is_err(), st.op_page.end_typing), (waits, waits), "{tool}");
    }
}

/// The page has no tilted plane when the end is typed, and Undo brings the
/// plane back: the number means another place there.
#[test]
fn a_plane_that_comes_back_takes_the_pending_places_back() {
    let mut st = milled(OpType::Slot);
    let mut params = live(&st, "Cut").params;
    *params.tilt_slot().unwrap() = Some(Tilt { a_deg: 0.0, b_deg: 0.0, origin: [10.0, 0.0, 0.0], basis_version: 1 });
    st.run(CommandKind::EditOperationParams { name: "Cut".into(), params: params.clone() });
    open(&mut st, "Cut");
    *st.op_ui.params.tilt_slot().unwrap() = None;
    st.apply_operation_params("Cut");
    st.drain_actions();
    st.sync_ops_ui();
    assert!(live(&st, "Cut").params.tilt().is_none(), "{}", *st.status);
    let OpParams::Slot { b, plunge_feed, .. } = &mut st.op_ui.params else { panic!("a slot") };
    (*b, *plunge_feed) = (Point2::new(20.0, 6.0), 137.0);
    st.pending.push_back(CommandKind::Undo);
    st.drain_actions();
    assert!(st.status.contains("could not follow"), "{}", *st.status);
    st.sync_ops_ui();
    assert_eq!(st.op_ui.params.tilt(), params.tilt());
    near(ends(&st.op_ui.params), ends(&params), "page");
    let OpParams::Slot { plunge_feed, .. } = &st.op_ui.params else { panic!("a slot") };
    assert_eq!(*plunge_feed, 137.0, "a feed is no place");
}

/// An empty layer comes and goes: the outline is the same.
#[test]
fn a_layer_without_an_outline_changes_no_place() {
    let mut st = bench("P");
    let layer = MoveChainsToLayer::new(&st.world, "P", &[], "marks").unwrap();
    command(&mut st, layer);
    st.sync_ops_ui();
    put(&mut st.op_ui.params, [5.0, 0.0, 25.0, 0.0]);
    st.pending.push_back(CommandKind::Undo);
    st.drain_actions();
    st.sync_ops_ui();
    assert!(!st.status.contains("could not follow"), "{}", *st.status);
    near(ends(&st.op_ui.params), [5.0, 0.0, 25.0, 0.0], "page");
}

/// Another drawing in the place of a profile: two outlines, the lower one from
/// X-30 to `right`, and the upper one from X-30 to `beside`.
fn redraw(st: &mut State, right: i32, beside: i32) {
    let square = |x: i32, y: i32| format!("0\nLWPOLYLINE\n8\n0\n90\n4\n70\n1\n10\n-30\n20\n{}\n10\n{x}\n20\n{}\n10\n{x}\n20\n{}\n10\n-30\n20\n{}\n", y - 15, y - 15, y + 15, y + 15);
    let dxf = format!("0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n{}{}0\nENDSEC\n0\nEOF\n", square(right, 0), square(beside, 40));
    let mut other = milled(OpType::Slot);
    other.execute_edit(ImportDxf::from_bytes(&other.world, Some("Setup1"), "N.dxf", dxf.as_bytes(), &Default::default()).unwrap());
    let data = camcraft_app::sketch::find(&other.world, "N").unwrap().1.data;
    st.page_before_commands();
    let (e, sketch) = camcraft_app::sketch::find(&st.world, "P").unwrap();
    e.entity_view(&st.world).set(camcraft_app::schema::Sketch { data, ..sketch });
    st.doc_version += 1;
    st.page_to_the_part();
}

/// Only the outline that a place lies on counts, by its lines: not its layer, and
/// not another outline of the same drawing.
#[test]
fn an_outline_counts_by_its_lines_and_only_where_the_place_is() {
    let mut st = bench("P");
    redraw(&mut st, 30, 30);
    st.sync_ops_ui();
    put(&mut st.op_ui.params, [5.0, 0.0, 25.0, 0.0]);
    let stays = |st: &State, what: &str| {
        assert!(!st.status.contains("could not follow"), "{what}: {}", *st.status);
        near(ends(&st.op_ui.params), [5.0, 0.0, 25.0, 0.0], what);
    };
    for n in [1, 0] {
        let id = camcraft_app::sketch::find(&st.world, "P").unwrap().1.data.chains().closed[n].id;
        let layer = MoveChainsToLayer::new(&st.world, "P", &[id], "marks").unwrap();
        command(&mut st, layer);
        stays(&st, "another layer");
    }
    redraw(&mut st, 30, 50);
    stays(&st, "another outline beside it");
    // The outline of the slot is 5 mm shorter: the stored ends are back, and the
    // post waits for a look at them.
    redraw(&mut st, 25, 50);
    assert!(st.status.contains("could not follow"), "{}", *st.status);
    near(ends(&st.op_ui.params), [5.0, 0.0, 20.0, 0.0], "page");
    assert!(st.has_page_edits(), "the loss is an edit, so no way out goes past it");
    st.generate_operation("Cut");
    st.settle();
    let notes = |st: &State| camcraft_app::model::operation_meta_of(&st.world, &camcraft_app::model::find_by_name(&st.world, "Cut").unwrap()).needs_review;
    assert_eq!(notes(&st), [Lost::NOTES[4]]);
    assert!(camcraft_app::posting::post_setup_unwritten(&st.world).is_err());
    // New ends are the answer.
    put(&mut st.op_ui.params, [5.0, 0.0, 22.0, 0.0]);
    st.apply_operation_params("Cut");
    st.drain_actions();
    assert!(notes(&st).is_empty() && !st.has_page_edits(), "{:?}", notes(&st));
}

/// The page says "1 edit" for one end, also after turns that leave a hair in the
/// numbers of the other one.
#[test]
fn a_turn_makes_no_second_edit() {
    let mut st = bench("Plate");
    put(&mut st.op_ui.params, [5.0, 0.0, 25.0, 0.0]);
    let edits = st.page_edits().len();
    for deg in [30.0, 50.0, 7.0, 133.0] {
        st.run(CommandKind::TurnPart { setup: "Setup1".into(), angles: [0.0, 0.0, deg], pivot: TurnPivot::PartCentre });
        assert_eq!(st.page_edits().len(), edits, "{deg}");
        st.sync_ops_ui();
        assert_eq!(st.page_edits().len(), edits, "{deg}");
    }
    assert_eq!(edits, 1);
}

/// A window that is hidden lands an import with no frame round it. The next
/// frame takes the page along before it does anything else.
#[test]
fn a_door_outside_the_commands_is_caught_up() {
    let mut st = bench("Plate");
    put(&mut st.op_ui.params, [5.0, 0.0, 25.0, 0.0]);
    st.execute_edit(AlignPartToSetup::turn_by(&st.world, "Setup1", [0.0, 0.0, 180.0], TurnPivot::WcsOrigin).unwrap());
    st.drain_actions();
    assert_eq!(st.op_page.late, 1, "the doors outside the commands are counted");
    near(ends(&st.op_ui.params), [-5.0, 0.0, -25.0, 0.0], "page");
}

#[derive(Clone, Copy, Debug)]
struct Doc {
    at: [(f64, f64); 3],
    src: usize,
    ends: [f64; 4],
}

fn moved(e: [f64; 4], (x, y): (f64, f64)) -> [f64; 4] {
    [e[0] + x, e[1] + y, e[2] + x, e[3] + y]
}

/// The slot that is posted: the tool of 6 mm goes 2 mm beside the line between
/// the two ends in the slot of 10 mm. Or nothing is posted.
fn posts_or_waits(st: &mut State, e: [f64; 4], what: &str) -> bool {
    st.generate_operation("Cut");
    st.settle();
    let posted = camcraft_app::posting::post_setup_unwritten(&st.world);
    if let Ok(p) = &posted {
        let at = nc_points(&p.program);
        let reach = |f: fn(f64, f64) -> f64, i: usize| at.iter().map(|p| if i == 0 { p.0 } else { p.1 }).reduce(f).unwrap();
        near([reach(f64::min, 0), reach(f64::min, 1), reach(f64::max, 0), reach(f64::max, 1)], [e[0].min(e[2]) - 2.0, e[1] - 2.0, e[0].max(e[2]) + 2.0, e[1] + 2.0], what);
    }
    posted.is_ok()
}

/// Random moves of the two plates and the profile, new versions of the plates,
/// another layer for the outline, a source and ends that are chosen and not
/// applied, Apply, undo and redo. What is posted is what the page showed.
#[test]
fn chains_of_sources_and_moves() {
    let (mut pending_moves, mut programs) = ([0; 3], 0);
    let mut layer = 0;
    for seed in 0..60_u32 {
        let mut x = 0x37a5_efe2 ^ seed.wrapping_mul(0x9e37_79b9);
        let mut roll = |n: usize| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            x as usize % n
        };
        let mut doc = Doc { at: [(0.0, 0.0); 3], src: roll(3), ends: [5.0, 0.0, 20.0, 0.0] };
        let mut st = bench(SOURCES[doc.src]);
        // `owner`: the source on which the ends of the page were typed.
        let (mut page_src, mut page_ends, mut owner): (Option<usize>, Option<[f64; 4]>, usize) = (None, None, doc.src);
        let (mut done, mut undone): (Vec<Doc>, Vec<Doc>) = (Vec::new(), Vec::new());
        let (mut applied, mut said) = (false, Vec::new());
        for step in 0..16 {
            let before = doc;
            match roll(10) {
                0..=2 => {
                    let (n, to) = (roll(3), (roll(9) as f64 - 4.0, roll(9) as f64 - 4.0));
                    if to == doc.at[n] {
                        continue;
                    }
                    said.push(format!("{} to {to:?}", SOURCES[n]));
                    place(&mut st, SOURCES[n], to);
                    doc.at[n] = to;
                    if doc.src == n && n < 2 {
                        doc.ends = moved(doc.ends, (to.0 - before.at[n].0, to.1 - before.at[n].1));
                    }
                    done.push(before);
                    undone.clear();
                }
                3 => {
                    let n = roll(3);
                    said.push(format!("source {}", SOURCES[n]));
                    st.op_ui.set_src(&src(SOURCES[n]));
                    page_src = Some(n);
                }
                4 => {
                    // One end; both when an Undo can bring other ends back.
                    let shown = page_ends.unwrap_or(doc.ends);
                    let new = [if applied { shown[0] + 0.25 } else { shown[0] }, shown[1], shown[2] + 0.5 + f64::from(step), shown[3]];
                    said.push(format!("ends {new:?}"));
                    put(&mut st.op_ui.params, new);
                    page_ends = Some(new);
                    owner = page_src.unwrap_or(doc.src);
                }
                5 if page_src.is_some_and(|n| n != doc.src) || page_ends.is_some() => {
                    said.push("apply".into());
                    st.apply_operation_params("Cut");
                    st.drain_window_commands();
                    doc.src = page_src.take().unwrap_or(doc.src);
                    doc.ends = page_ends.take().unwrap_or(doc.ends);
                    applied = true;
                    done.push(before);
                    undone.clear();
                }
                8 => {
                    said.push("another layer".into());
                    layer += 1;
                    let id = camcraft_app::sketch::find(&st.world, "P").unwrap().1.data.chains().closed[0].id;
                    let c = MoveChainsToLayer::new(&st.world, "P", &[id], &format!("L{layer}")).unwrap();
                    command(&mut st, c);
                    done.push(before);
                    undone.clear();
                }
                // A pad far from the slot, of another height each time.
                9 => {
                    let n = roll(2);
                    said.push(format!("new version of {}", SOURCES[n]));
                    layer += 1;
                    let pad = cube(Point3::new(-28.0, -13.0, -6.0 - f64::from(layer) * 0.01), Point3::new(-26.0, -11.0, -5.0));
                    let plate = cube(Point3::new(-30.0, -15.0, -5.0), Point3::new(30.0, 15.0, 2.0));
                    let mesh = Mesh::from_facets([plate.facets.to_vec(), pad.facets.to_vec()].concat());
                    let c = UpdateModel::new(&st.world, SOURCES[n], mesh).unwrap();
                    command(&mut st, c);
                    done.push(before);
                    undone.clear();
                }
                6 if !done.is_empty() => {
                    said.push("undo".into());
                    st.run(CommandKind::Undo);
                    undone.push(doc);
                    doc = done.pop().unwrap();
                }
                7 if !undone.is_empty() => {
                    said.push("redo".into());
                    st.run(CommandKind::Redo);
                    done.push(doc);
                    doc = undone.pop().unwrap();
                }
                _ => continue,
            }
            // The page's own ends go with the source on which they were typed.
            if let Some(e) = &mut page_ends {
                let by = (doc.at[owner].0 - before.at[owner].0, doc.at[owner].1 - before.at[owner].1);
                *e = moved(*e, by);
                pending_moves[owner] += usize::from(by != (0.0, 0.0));
            }
            // What the document has now is no edit any more.
            page_src = page_src.filter(|n| *n != doc.src);
            st.page_before_commands();
            st.sync_ops_ui();
            let what = format!("seed {seed}: {said:?}: {}", *st.status);
            assert_eq!(st.history.done_len(), done.len(), "{what}");
            let stored = live(&st, "Cut");
            assert_eq!((stored.src, st.op_ui.src()), (src(SOURCES[doc.src]), src(SOURCES[page_src.unwrap_or(doc.src)])), "{what}");
            near(ends(&stored.params), doc.ends, &format!("stored, {what}"));
            near(ends(&st.op_ui.params), page_ends.unwrap_or(doc.ends), &format!("page, {what}"));
            if said.last().is_some_and(|s| s == "apply") {
                programs += usize::from(posts_or_waits(&mut st, doc.ends, &what));
                st.run(CommandKind::Undo);
                st.sync_ops_ui();
                assert_eq!(st.history.done_len(), done.len(), "{what}");
            }
        }
    }
    assert!(pending_moves.iter().all(|n| *n > 5) && programs > 5, "each source moves under pending ends: {pending_moves:?}, {programs}");
}
