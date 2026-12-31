//! A real click in the view for a start point, in the frame in which an agent
//! turns the part. The user sees the turned part, so the start is where the
//! click is.
//! Gate map: covers ui::start_exit_pick, ui::op_draft.
//! Provenance: our own page law; no vendor material.

use super::*;

use crate::op_draft::tests::open;
use crate::op_draft::tests::turn_doors::{ask, milled};
use crate::start_exit_pick::{self, StartExitRole};

/// The start after a click on X20 Y8 of the top of the plate (Z2).
fn clicked(turn: bool) -> [f64; 2] {
    let mut h = shell_harness();
    {
        let st = &mut h.state_mut().state;
        *st = milled(camcraft_app::operation::OpType::Contour);
        open(st, "Cut");
        st.op_tab = start_exit_pick::pick_tab(&st.op_ui.params).expect("a contour takes a start");
        (st.properties_shown, st.panels_open.properties) = (true, true);
        st.op_groups.show_only(st.op_ui.params.kind(), st.op_tab);
        st.pending.push_back(CommandKind::FrameAll);
    }
    h.run_steps(4);
    start_exit_pick::toggle(&mut h.state_mut().state, StartExitRole::Start);
    h.run_steps(2);
    let st = &h.state().state;
    assert!(start_exit_pick::collecting(st), "{}", *st.status);
    let ([x0, y0], [x1, y1]) = st.viewport_rect;
    let uv = interact::project_uv(&st.cam.mvp(f64::from((x1 - x0) / (y1 - y0))), [20.0, 8.0, 2.0]).expect("in the view");
    let p = egui::pos2(x0 + uv[0] * (x1 - x0), y0 + uv[1] * (y1 - y0));
    let button = |pressed| Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
    h.input_mut().events.push(Event::PointerMoved(p));
    h.run_steps(2);
    h.input_mut().events.push(button(true));
    h.step();
    let answer = turn.then(|| ask(&mut h.state_mut().state, "turn_part", serde_json::json!({ "setup": "Setup1", "deg": [0.0, 0.0, 180.0] })));
    h.input_mut().events.push(button(false));
    h.step();
    if let Some(answer) = answer {
        assert!(answer.try_recv().is_ok(), "the part turns in the frame of the click");
    }
    h.run_steps(3);
    let st = &h.state().state;
    assert_eq!(camcraft_app::setup_align::stored(&st.world, "Setup1").is_some(), turn);
    assert_eq!(st.op_page.late, 0, "the part moves inside the commands only");
    let start = st.op_ui.params.path_picks().start;
    assert_eq!(start.len(), 1, "{}", *st.status);
    [start[0].xy.x, start[0].xy.y]
}

#[test]
fn a_click_in_the_frame_of_a_turn_is_turned_no_second_time() {
    for turn in [false, true] {
        let [x, y] = clicked(turn);
        assert!((x - 20.0).hypot(y - 8.0) < 0.2, "turn {turn}: clicked X20 Y8, start at X{x} Y{y}");
    }
}
