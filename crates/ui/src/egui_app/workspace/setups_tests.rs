//! Pre-review of #5484, should-fix 1: a saved setup in this build's form
//! that names a panel kind or an instance this build does not have is
//! refused by name; its card is never dropped without a word.
//! Gate map: covers ui::egui_app::workspace::setups.
//! Provenance: our own tests over our own setup files.

use serde_json::Value;

use super::super::Workspace;

/// `value` with each string equal to `from` replaced by `to`.
fn swap(value: &mut Value, from: &str, to: &str) {
    match value {
        Value::String(s) if s == from => *s = to.to_owned(),
        Value::Array(a) => a.iter_mut().for_each(|v| swap(v, from, to)),
        Value::Object(o) => o.values_mut().for_each(|v| swap(v, from, to)),
        _ => {}
    }
}

fn saved() -> Value {
    Workspace::default_layout().save().expect("the default layout saves")
}

#[test]
fn a_saved_setup_with_an_unknown_panel_kind_is_refused_by_name() {
    assert!(Workspace::load(&saved()).is_ok(), "the setup as saved loads");
    let mut v = saved();
    swap(&mut v, "camcraft.browser", "camcraft.spindle");
    let Err(why) = Workspace::load(&v) else { panic!("a setup with an unknown panel kind loaded") };
    assert!(why.contains("camcraft.spindle"), "the refusal names the kind: {why}");
}

#[test]
fn a_saved_setup_with_an_unknown_panel_instance_is_refused_by_name() {
    let mut v = saved();
    swap(&mut v, "browser", "spindle");
    let Err(why) = Workspace::load(&v) else { panic!("a setup with an unknown panel instance loaded") };
    assert!(why.contains("spindle"), "the refusal names the instance: {why}");
}
