//! Each hole keeps its identity while the part turns under a page with edits,
//! also when two equal holes change places: random turns, undo, redo, edits,
//! Apply and a move between two setups.
//! Gate map: covers ui::op_draft, ui::state_history, ui::mcp_host.
//! Provenance: our own plate with two holes, and quarter turns worked out in
//! whole numbers beside the program.

use camcraft_app::commands::{AlignPartToSetup, CreateSetup, GenerateOperation, History, SetOperationSetup};
use camcraft_app::operation::{OpParams, SrcRef};
use camcraft_app::setup_turn::TurnPivot;
use camcraft_app::{operation, posting};

use super::turn_doors::{XY, agent, drill, plunges};
use super::{live, open};
use crate::state::{CommandKind, State};

const SETUPS: [&str; 2] = ["Setup1", "Setup2"];
/// The second setup holds the part a quarter turn on.
const QUARTER: fn(XY) -> XY = |(x, y)| (-y, x);

/// What the job has to be, by hand: a hole is its index for all time.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Job {
    centres: [[XY; 2]; 2],
    setup: usize,
    stored: [bool; 2],
    feed: f64,
}

/// The edits of the page that are not applied.
#[derive(Clone, Copy, Debug, Default)]
struct Pending {
    keep: Option<[bool; 2]>,
    feed: Option<f64>,
}

struct Dice(u32);
impl Dice {
    fn roll(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as usize % n
    }
}

fn check(params: &OpParams, centres: [XY; 2], keep: [bool; 2], feed: f64, context: &str) {
    let OpParams::Drill { holes, plunge_feed, .. } = params else { panic!("a drill") };
    let want: Vec<XY> = centres.into_iter().zip(keep).filter(|(_, k)| *k).map(|(c, _)| c).collect();
    assert_eq!((holes.len(), *plunge_feed), (want.len(), feed), "{context}");
    for (h, (x, y)) in holes.iter().zip(want) {
        assert!((h.xy.x - x).hypot(h.xy.y - y) < 1e-6, "{context}: must be ({x}, {y}), is {h:?}");
        assert!((h.entry_z - 5.0).abs() < 1e-6 && (h.floor_z + 5.0).abs() < 1e-6, "{context}: {h:?}");
    }
}

/// Generate a copy of the job as it is stored, and read the holes in the NC text.
fn check_program(st: &mut State, job: Job, context: &str) {
    let mut h = History::default();
    h.execute(&st.world, camcraft_app::commands::ActivateSetup::new(&st.world, Some(SETUPS[job.setup])).unwrap());
    h.execute(&st.world, GenerateOperation::new(&st.world, "Cut").unwrap());
    let nc = posting::post_setup_unwritten(&st.world).unwrap_or_else(|e| panic!("{context}: {e}")).program;
    let got = plunges(&nc);
    let want: Vec<XY> = job.centres[job.setup].into_iter().zip(job.stored).filter(|(_, k)| *k).map(|(c, _)| c).collect();
    assert!(got.len() == want.len() && got.iter().zip(&want).all(|(a, b)| (a.0 - b.0).hypot(a.1 - b.1) < 0.002), "{context}: must drill {want:?}, drills {got:?}");
    while h.can_undo() {
        assert!(h.undo(&st.world));
    }
}

fn chains(centres: [XY; 2], seeds: std::ops::Range<u32>) {
    let (mut turned_dirty, mut programs) = (0, 0);
    for seed in seeds {
        let mut dice = Dice(0x37a5_efe2 ^ seed.wrapping_mul(0x9e37_79b9));
        let mut st = drill(centres);
        st.execute_edit(CreateSetup::new(&st.world, None, Some(SETUPS[0])).unwrap());
        st.execute_edit(AlignPartToSetup::turn_by(&st.world, SETUPS[1], [0.0, 0.0, 90.0], TurnPivot::WcsOrigin).unwrap());
        st.history.clear();
        open(&mut st, "Cut");
        let feed = match live(&st, "Cut").params { OpParams::Drill { plunge_feed, .. } => plunge_feed, _ => panic!("a drill") };
        let mut job = Job { centres: [centres, centres.map(QUARTER)], setup: 0, stored: [true; 2], feed };
        let mut page = Pending::default();
        let (mut done, mut undone): (Vec<Job>, Vec<Job>) = (Vec::new(), Vec::new());
        let mut said = Vec::new();
        for step in 0..14 {
            let before = job;
            // The page looks at the document only after some of the commands.
            let looks = dice.roll(3) > 0;
            match dice.roll(8) {
                0..=2 => {
                    let n = 1 + dice.roll(4);
                    let deg = if n == 4 { [180.0, 0.0, 0.0] } else { [0.0, 0.0, 90.0 * n as f64] };
                    let setup = dice.roll(2);
                    said.push(format!("turn {} by {deg:?}", SETUPS[setup]));
                    if dice.roll(2) == 0 {
                        agent(&mut st, "turn_part", serde_json::json!({ "setup": SETUPS[setup], "deg": deg, "by": true }));
                    } else {
                        st.run(CommandKind::TurnPart { setup: SETUPS[setup].into(), angles: deg, pivot: TurnPivot::WcsOrigin });
                    }
                    job.centres[setup] = job.centres[setup].map(|c| if n == 4 { (c.0, -c.1) } else { (0..n).fold(c, |c, _| QUARTER(c)) });
                    turned_dirty += u32::from(page.keep.is_some() && setup == job.setup);
                }
                3 => {
                    job.setup = 1 - job.setup;
                    said.push(format!("move to {}", SETUPS[job.setup]));
                    // A direct command: the two steps of the commands stand round it.
                    st.page_before_commands();
                    st.execute_edit(SetOperationSetup::new(&st.world, "Cut", Some(SETUPS[job.setup])).unwrap());
                    st.page_to_the_part();
                }
                4 => {
                    // The user sees the page, then edits it.
                    st.sync_ops_ui();
                    let OpParams::Drill { holes, plunge_feed, .. } = &mut st.op_ui.params else { panic!("a drill") };
                    let shown = page.keep.unwrap_or(job.stored);
                    if shown == [true; 2] {
                        let id = dice.roll(2);
                        said.push(format!("keep hole {id}"));
                        holes.remove(1 - id);
                        page.keep = Some([id == 0, id == 1]);
                    } else {
                        let v = 100.0 + dice.roll(50) as f64;
                        said.push(format!("feed {v}"));
                        *plunge_feed = v;
                        page.feed = Some(v);
                    }
                }
                5 => {
                    // With an undo that is in the queue before it, or alone.
                    st.sync_ops_ui();
                    let undo = dice.roll(2) == 0 && !done.is_empty() && (page.keep.is_some() || page.feed.is_some());
                    said.push(format!("apply, after a queued undo: {undo}"));
                    if undo {
                        st.pending.push_back(CommandKind::Undo);
                        undone.push(job);
                        job = done.pop().unwrap();
                    }
                    let at = job;
                    st.apply_operation_params("Cut");
                    st.drain_window_commands();
                    job.stored = page.keep.take().unwrap_or(job.stored);
                    job.feed = page.feed.take().unwrap_or(job.feed);
                    if job != at {
                        done.push(at);
                        undone.clear();
                    }
                    if step % 3 == 0 {
                        check_program(&mut st, job, &format!("seed {seed}: {said:?}"));
                        programs += 1;
                    }
                }
                6 if !done.is_empty() => {
                    said.push("undo".into());
                    if dice.roll(2) == 0 { agent(&mut st, "undo", serde_json::json!({})) } else { st.run(CommandKind::Undo) }
                    undone.push(job);
                    job = done.pop().unwrap();
                }
                7 if !undone.is_empty() => {
                    said.push("redo".into());
                    st.run(CommandKind::Redo);
                    done.push(job);
                    job = undone.pop().unwrap();
                }
                _ => continue,
            }
            if said.last().is_some_and(|s| s.starts_with("turn") || s.starts_with("move")) {
                done.push(before);
                undone.clear();
            }
            let context = format!("seed {seed}: {said:?}: {}", *st.status);
            assert_eq!(st.history.done_len(), done.len(), "{context}");
            check(&live(&st, "Cut").params, job.centres[job.setup], job.stored, job.feed, &format!("stored, {context}"));
            if looks {
                st.sync_ops_ui();
                check(&st.op_ui.params, job.centres[job.setup], page.keep.unwrap_or(job.stored), page.feed.unwrap_or(job.feed), &format!("page, {context}"));
            }
        }
    }
    assert!(turned_dirty > 20 && programs > 5, "the chains reach the case: {turned_dirty}, {programs}");
}

#[test]
fn chains_on_a_plate_whose_holes_change_places() {
    chains([(-15.0, -3.0), (15.0, 3.0)], 0..50);
}

#[test]
fn chains_on_a_plate_with_unlike_places() {
    chains([(-17.0, 3.0), (14.0, 1.0)], 1000..1050);
}

/// An entry that no turn can carry: the pending places go back to the stored
/// ones, a line says so, and the feed stays.
#[test]
fn a_place_that_cannot_follow_is_taken_back_and_said() {
    let mut st = drill([(-15.0, -3.0), (15.0, 3.0)]);
    let turn = |st: &mut State| st.run(CommandKind::TurnPart { setup: SETUPS[0].into(), angles: [0.0, 0.0, 180.0], pivot: TurnPivot::WcsOrigin });
    turn(&mut st);
    for queued in [false, true] {
        open(&mut st, "Cut");
        let OpParams::Drill { holes, plunge_feed, .. } = &mut st.op_ui.params else { panic!("a drill") };
        // No hole of the part is here.
        holes[0].xy.x += 2.0;
        *plunge_feed = 137.0;
        if queued {
            st.pending.push_back(CommandKind::Undo);
            st.apply_operation_params("Cut");
            st.drain_actions();
        } else {
            st.run(CommandKind::Undo);
            st.sync_ops_ui();
        }
        assert!(st.status.contains("could not follow"), "queued {queued}: {}", *st.status);
        let stored = live(&st, "Cut").params;
        let read = if queued { &stored } else { &st.op_ui.params };
        let OpParams::Drill { holes, plunge_feed, .. } = read else { panic!("a drill") };
        assert_eq!((holes.len(), *plunge_feed), (2, 137.0), "queued {queued}");
        // The stored holes, as the undo left them.
        let source = operation::holes_of(&st.world, Some(SETUPS[0]), &live(&st, "Cut").src).unwrap();
        assert!(holes.iter().all(|h| source.iter().any(|s| s.xy == h.xy)), "queued {queued}: {holes:?}");
        if !queued {
            st.discard_page_edits();
            st.run(CommandKind::Redo);
            st.sync_ops_ui();
        }
    }
}

/// The page shows the stock as its Source. The list is on the part in the stock,
/// so it goes along; and the Source stays chosen.
#[test]
fn a_list_under_the_stock_as_source_goes_with_the_part() {
    let mut st = drill([(-15.0, -3.0), (15.0, 3.0)]);
    st.run(CommandKind::TurnPart { setup: SETUPS[0].into(), angles: [0.0, 0.0, 180.0], pivot: TurnPivot::WcsOrigin });
    open(&mut st, "Cut");
    st.op_ui.set_src(&SrcRef::Stock);
    let OpParams::Drill { holes, plunge_feed, .. } = &mut st.op_ui.params else { panic!("a drill") };
    holes.remove(0);
    *plunge_feed = 137.0;
    st.run(CommandKind::Undo);
    st.sync_ops_ui();
    assert!(!st.status.contains("could not follow"), "{}", *st.status);
    assert_eq!(st.op_ui.src(), SrcRef::Stock);
    check(&st.op_ui.params, [(-15.0, -3.0), (15.0, 3.0)], [false, true], 137.0, "page");
}

/// The part is laid on its side, so its stored holes cannot follow and wait for
/// new ones. The page has a feed only: it lost no place, and says so.
#[test]
fn a_page_without_a_pending_place_loses_nothing() {
    let mut st = drill([(-15.0, -3.0), (15.0, 3.0)]);
    open(&mut st, "Cut");
    let OpParams::Drill { plunge_feed, .. } = &mut st.op_ui.params else { panic!("a drill") };
    *plunge_feed = 137.0;
    agent(&mut st, "turn_part", serde_json::json!({ "setup": SETUPS[0], "deg": [90.0, 0.0, 0.0] }));
    st.sync_ops_ui();
    assert!(camcraft_app::setup_align::stored(&st.world, SETUPS[0]).is_some());
    assert!(!st.status.contains("could not follow"), "{}", *st.status);
    let OpParams::Drill { holes, plunge_feed, .. } = &st.op_ui.params else { panic!("a drill") };
    let OpParams::Drill { holes: stored, .. } = live(&st, "Cut").params else { panic!("a drill") };
    assert_eq!((holes, *plunge_feed), (&stored, 137.0));
}

/// The stored holes wait for a new pick, and they lie on holes by chance. To
/// take one off the list is no new pick, also when the part turns before Apply:
/// the operation waits as it did.
#[test]
fn a_shorter_list_that_followed_a_turn_is_no_new_pick() {
    use camcraft_app::commands::turn_places::REPICK;
    for deg in [30.0, 90.0, 180.0] {
        let mut st = drill([(-17.0, 3.0), (14.0, 1.0)]);
        let turn = |st: &mut State, deg: [f64; 3]| agent(st, "turn_part", serde_json::json!({ "setup": SETUPS[0], "deg": deg, "by": true }));
        let waits = |st: &State| camcraft_app::model::operation_meta_of(&st.world, &camcraft_app::model::find_by_name(&st.world, "Cut").unwrap()).needs_review.iter().any(|n| n == REPICK);
        turn(&mut st, [90.0, 0.0, 0.0]);
        turn(&mut st, [-90.0, 0.0, 0.0]);
        assert!(waits(&st));
        open(&mut st, "Cut");
        let OpParams::Drill { holes, .. } = &mut st.op_ui.params else { panic!("a drill") };
        holes.remove(0);
        turn(&mut st, [0.0, 0.0, deg]);
        st.sync_ops_ui();
        st.apply_operation_params("Cut");
        st.drain_actions();
        let OpParams::Drill { holes, .. } = live(&st, "Cut").params else { panic!("a drill") };
        assert_eq!(holes.len(), 1, "{deg}: {}", *st.status);
        assert!(waits(&st), "{deg}: it waits for a new pick");
    }
}

/// The document refuses the edits after the part turned under them: the page
/// comes back with its hole where the part lies now, and turns it only once.
#[test]
fn a_refused_page_does_not_turn_twice() {
    let mut st = drill([(-15.0, -3.0), (15.0, 3.0)]);
    st.run(CommandKind::TurnPart { setup: SETUPS[0].into(), angles: [0.0, 0.0, 180.0], pivot: TurnPivot::WcsOrigin });
    open(&mut st, "Cut");
    let OpParams::Drill { holes, plunge_feed, .. } = &mut st.op_ui.params else { panic!("a drill") };
    holes.remove(0);
    *plunge_feed = -1.0;
    // The user leaves the page, and the turn goes back before the edits land.
    crate::actions::target(&mut st, crate::state::UiTarget::SetupNode("Setup1".into(), crate::state::SetupPage::Settings));
    st.park_left_page();
    st.run(CommandKind::Undo);
    st.drain_actions();
    st.sync_ops_ui();
    assert_eq!(st.open_operation(), Some("Cut"), "{}", *st.status);
    let OpParams::Drill { holes, plunge_feed, .. } = &st.op_ui.params else { panic!("a drill") };
    assert_eq!((holes.len(), *plunge_feed), (1, -1.0), "{}", *st.status);
    assert!((holes[0].xy.x - 15.0).hypot(holes[0].xy.y - 3.0) < 1e-6, "{holes:?}");
}
