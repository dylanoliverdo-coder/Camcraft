//! #6018: a playing run in a window with no room for the card keeps Pause
//! and Stop on screen. Behaviour only: labels and roles, no positions or colours.

use super::*;

use crate::egui_app::playback_card::PAUSE;

/// Too short for the card: its back button (PREV_OP) is not drawn.
const NO_ROOM: Vec2 = Vec2::new(1024.0, 200.0);

#[test]
fn a_playing_run_without_room_for_the_card_has_pause_and_stop() {
    let mut h = armed(NO_ROOM);
    assert!(h.query_by_role_and_label(Role::Button, PREV_OP).is_none(), "no card at {NO_ROOM:?}");
    h.state_mut().state.sim.as_mut().expect("armed").playing = true;
    h.run_steps(2);
    assert_eq!(h.query_all_by_role_and_label(Role::Button, PAUSE).count(), 1, "one Pause while playing");
    assert_eq!(h.query_all_by_role_and_label(Role::Button, STOP).count(), 1, "one Stop while playing");
    assert!(h.query_by_role_and_label(Role::Button, PLAY).is_none(), "Play is not offered while it runs");
}
