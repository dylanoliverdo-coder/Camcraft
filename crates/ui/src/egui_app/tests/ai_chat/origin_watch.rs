//! #8281 r4 BLOCKER 1: an AI turn that carries a WCS origin anchored on a
//! stock point names it on the status line, and the panel's Undo Turn
//! (which takes the turn back outside the command queue) names it too.
//! Provenance: our own tests over our own shell and egui_kittest.

use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;
use serde_json::json;

use camcraft_app::commands::{SetStock, SetWcsOrigin};
use camcraft_app::geometry::{IDENTITY_Q, Point3};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;

use super::super::super::ai_chat::TransportOutput;
use super::{
    ScriptedTransport, blank_harness, pump_until_idle, submit_prompt, toggle_ai_chat_via_view_door,
};

fn g54(state: &crate::state::State) -> [f64; 3] {
    let e = camcraft_app::setup::wcs_entity(&state.world, None).expect("G54");
    let p = camcraft_app::model::transform_of(&state.world, &e)
        .expect("placed")
        .pos;
    [p.x, p.y, p.z]
}

#[test]
fn undo_turn_names_the_origin_the_turn_carried() {
    let mut h = blank_harness();
    h.run();
    {
        let st = &mut h.state_mut().state;
        let at = Location {
            pos: Point3::new(30.0, 20.0, -2.0),
            rot: IDENTITY_Q,
        };
        let stock = SetStock::new(
            &st.world,
            StockShape::Box {
                dx: 64.0,
                dy: 44.0,
                dz: 34.0,
            },
            at,
        )
        .expect("stock");
        st.history.execute(&st.world, stock);
        st.history.execute(
            &st.world,
            SetWcsOrigin::on_stock_point(&st.world, None, [0, 0, 2], IDENTITY_Q).expect("SW top"),
        );
    }
    let before = g54(&h.state().state);
    toggle_ai_chat_via_view_door(&mut h);
    let transport = ScriptedTransport::new(vec![
        Ok(TransportOutput::AssistantResponse {
            text: String::new(),
            envelope: json!({ "content": [
                { "type": "tool_use", "id": "u1", "name": "set_stock", "input": { "box": { "dx": 80.0, "dy": 60.0, "dz": 40.0 }, "origin": [30.0, 20.0, -2.0] } }
            ] }),
            fallback_override: None,
        }),
        Ok(TransportOutput::AssistantResponse {
            text: "Stock set.".to_owned(),
            envelope: json!({ "content": [{ "type": "text", "text": "Stock set." }] }),
            fallback_override: None,
        }),
    ]);
    h.state_mut().state.ai_chat.set_transport(transport);
    submit_prompt(&mut h, "Make the stock bigger");
    pump_until_idle(&mut h);
    assert_eq!(
        g54(&h.state().state),
        [-10.0, -10.0, 38.0],
        "the turn carried G54 (precondition)"
    );
    *h.state_mut().state.status = String::from("before the undo");
    h.get_by_role_and_label(Role::Button, "Undo Turn").click();
    h.run_steps(2);
    let st = &h.state().state;
    assert_eq!(g54(st), before, "Undo Turn returns G54 with the stock");
    assert!(st.status.starts_with("undid AI turn"), "{}", st.status);
    assert!(
        st.status.contains(
            "G54 moved with the stock from X-10.000 Y-10.000 Z38.000 to X-2.000 Y-2.000 Z32.000"
        ),
        "{}",
        st.status
    );
}
