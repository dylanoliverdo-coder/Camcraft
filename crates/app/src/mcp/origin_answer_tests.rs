//! #8281 r6: a call refused after it carried an anchored origin says so
//! in its refusal text; a refusal that carried none keeps its text. No
//! tool refuses after a move today, so the refusing call is a test's.
//! Provenance: our own tests over our own WCS answer.

use serde_json::json;

use super::watched;
use crate::mcp::tools::call;
use crate::script::Env;

/// A box stock with G54 anchored on its min-min-top point.
fn anchored() -> Env {
    let mut env = Env::fresh();
    call(&mut env, "set_stock", &json!({ "box": { "dx": 80, "dy": 60, "dz": 20 } }), true).expect("the stock");
    call(&mut env, "set_wcs", &json!({ "stock_point": { "x": "min", "y": "min", "z": "max" } }), true).expect("the anchor");
    env
}

#[test]
fn a_refusal_that_carried_an_origin_names_it() {
    let mut env = anchored();
    let refused = watched(&mut env, |env| {
        call(env, "set_stock", &json!({ "box": { "dx": 90, "dy": 70, "dz": 30 } }), true)?;
        Err("refused after the move".into())
    });
    assert_eq!(refused, Err("refused after the move (G54 moved with the stock)".to_owned()));
}

#[test]
fn a_refusal_that_carried_nothing_keeps_its_text() {
    let mut env = anchored();
    let refused = watched(&mut env, |env| {
        call(env, "get_job", &json!({}), true)?;
        Err("refused".into())
    });
    assert_eq!(refused, Err("refused".to_owned()));
}
