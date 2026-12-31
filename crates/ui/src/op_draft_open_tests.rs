//! #9636 with #9629: an open page with a pending place and a feed that nobody gave, while the part
//! turns, the tool changes and an agent gives a feed. The place follows the part, and the feed keeps
//! its stored number and its mark, or it is the given one.
//! Gate map: covers ui::op_draft, ui::op_draft_open, ui::op_draft_merge.
//! Provenance: our own page law; the turned points are by hand.

use camcraft_app::commands::{AddTool, FaceToSize, FaceToSizeSpec};
use camcraft_app::geo2d::Point2;
use camcraft_app::model;
use camcraft_app::open_feeds::{self, OpenFeeds, pair};
use camcraft_app::operation::{OpParams, OpType};
use camcraft_app::path_picks::PathPick;
use camcraft_app::tools::Tool;
use serde_json::json;

use super::new_source::{A, agent, frames, job, plate};
use super::{live, open};
use crate::state::State;

const BOTH: OpenFeeds = OpenFeeds { feed: true, plunge_feed: true };

/// A face to size whose feeds nobody gave: F1200 and F300 are stored, and its tool gives F400.
/// OTHER gives F240.
fn face() -> State {
    let mut st = job(OpType::Slot, plate(A, (0.0, 40.0)));
    let e = model::find_by_name(&st.world, "EM-0600-4FL").expect("tool");
    let tool = Tool { feed: 400.0, cutting: Vec::new(), ..model::tool_of(&st.world, &e).expect("tool") };
    st.execute_edit(camcraft_app::commands::ChangeTool::new(&st.world, "EM-0600-4FL", tool.clone()).expect("edit"));
    st.execute_edit(AddTool::new(&st.world, "OTHER", Tool { feed: 240.0, ..tool }).expect("tool"));
    let spec = FaceToSizeSpec::new(Some("Face".into()), "EM-0600-4FL".into(), None, 5.0, 4.0, 0.5, 4.0, true, None, None);
    st.execute_edit(FaceToSize::new(&st.world, &spec).expect("face"));
    st.doc_version += 1;
    open(&mut st, "Face");
    assert_eq!((pair(&st.op_ui.params), st.has_page_edits()), (Some((400.0, 100.0)), false));
    st
}

/// Where the face starts.
fn start(p: &OpParams) -> Vec<(f64, f64)> {
    let OpParams::Face { picks, .. } = p else { panic!("a Face: {p:?}") };
    picks.start.iter().map(|s| ((s.xy.x * 1000.0).round() / 1000.0, (s.xy.y * 1000.0).round() / 1000.0)).collect()
}

fn stored(st: &State) -> (Option<(f64, f64)>, OpenFeeds) {
    let e = model::find_by_name(&st.world, "Face").expect("Face");
    (pair(&model::stored_operation_of(&st.world, &e).expect("Face").params), open_feeds::of(&st.world, &e))
}

#[test]
fn a_pending_place_follows_the_part_and_an_open_feed_the_tool() {
    // What an agent gives while the page is open, and the feeds that are stored and that run then.
    for (given, want, open, runs) in [
        (json!({}), (1200.0, 300.0), BOTH, (240.0, 60.0)),
        (json!({ "feed": 333.0 }), (333.0, 300.0), OpenFeeds { feed: false, plunge_feed: true }, (333.0, 60.0)),
        (json!({ "feed": 1200.0, "plunge_feed": 300.0 }), (1200.0, 300.0), OpenFeeds::default(), (1200.0, 300.0)),
    ] {
        for tool_first in [false, true] {
            let mut st = face();
            let OpParams::Face { picks, .. } = &mut st.op_ui.params else { panic!("a Face") };
            picks.start = vec![PathPick::xy(Point2::new(90.0, 60.0))];
            if tool_first {
                st.put_tool_in_draft("OTHER");
            }
            assert!(agent(&mut st, "turn_part", json!({ "setup": "Setup1", "deg": [0.0, 0.0, 90.0] })), "{}", *st.status);
            if given.as_object().is_some_and(|g| !g.is_empty()) {
                assert!(agent(&mut st, "edit_operation", json!({ "name": "Face", "params": given })));
            }
            frames(&mut st, 2);
            if !tool_first {
                st.put_tool_in_draft("OTHER");
            }
            let what = format!("{given}, the tool first: {tool_first}");
            // A quarter turn: x, y is -y, x.
            let turned = vec![(-60.0, 90.0)];
            assert_eq!((start(&st.op_ui.params), pair(&st.op_ui.params)), (turned.clone(), Some(runs)), "{what}: the page");
            st.apply_operation_params("Face");
            frames(&mut st, 2);
            assert_eq!((start(&live(&st, "Face").params), pair(&live(&st, "Face").params)), (turned, Some(runs)), "{what}: it runs");
            assert_eq!(stored(&st), (Some(want), open), "{what}: it is stored");
            assert!(!st.has_page_edits(), "{what}");
        }
    }
}
