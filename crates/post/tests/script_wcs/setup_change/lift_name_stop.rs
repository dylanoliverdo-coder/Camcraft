//! #9835: the marker of a setup change alone makes LinuxCNC, Tormach, Fanuc
//! and Mach4 lift Z, name the next setup and stop. With no safe Z each of the
//! four refuses by name and writes neither the name nor the stop (#9867).
//! Provenance: our synthetic streams; the orders on #9835 and #9867. The heights
//! are those of the streams and of the machine in `setup_change.rs`.
//! Gate map: covers assets/posts/linuxcnc.cps, assets/posts/tormach.cps,
//! assets/posts/fanuc.cps, assets/posts/mach4.cps.

use super::{gap, machine, read, records, words};
use camcraft_post::post::{AfterOperation, cnc, engine};
use serde_json::{Value, json};

fn run(stem: &str, m: &Value, r: &[cnc::Record], options: &Value) -> engine::PostOutput {
    engine::run_with(&read(&format!("assets/posts/{stem}.cps")), m, &cnc::serialize(r), options)
        .unwrap_or_else(|why| panic!("{stem}: {why}"))
}

/// The job of the suite with a setup change after the first operation, and
/// `ask` as its `AfterOperation` (`None` leaves the record out).
fn change(ask: Option<&str>, next: &str) -> Vec<cnc::Record> {
    let mut r = records(AfterOperation::default(), Some(next));
    assert!(!r.iter().any(|v| matches!(v, cnc::Record::Param { name, .. } if name == "AfterOperation")));
    if let Some(ask) = ask {
        r.insert(1, cnc::Record::Param { name: "AfterOperation".into(), value: json!(ask) });
    }
    r
}

fn stops(text: &str) -> Vec<&str> {
    text.lines().flat_map(words).filter(|w| ["M0", "M1", "M00", "M01"].contains(w)).collect()
}

fn assert_lift_name_stop(stem: &str, out: &engine::PostOutput, next: &str, stop: &str) {
    assert!(out.warnings.is_empty(), "{stem}: {:?}", out.warnings);
    let first = gap(&out.program, "Cut2").to_uppercase();
    let at = |what: &str, f: &dyn Fn(&str) -> bool| {
        first.lines().position(f).unwrap_or_else(|| panic!("{stem}: no {what}\n{first}"))
    };
    let lift = at("Z lift", &|l| {
        let w = words(l);
        w.iter().any(|w| ["G53", "G28", "G30"].contains(w)) && w.iter().any(|w| w.starts_with('Z'))
    });
    let note = at("name of the next setup", &|l| l.contains(&format!("SETUP CHANGE - NEXT: {next}")));
    let end = at("stop", &|l| !stops(l).is_empty());
    assert!(lift < note && note < end, "{stem}: lift, name, stop in this order\n{first}");
    assert_eq!(stops(&first).first(), Some(&stop), "{stem}\n{first}");
}

fn marker_alone(stem: &str) {
    for (ask, stop) in [(None, "M0"), (Some("none"), "M0"), (Some("stop"), "M0"), (Some("optional-stop"), "M1")] {
        let out = run(stem, &machine(), &change(ask, "Flip B"), &Value::Null);
        assert_lift_name_stop(stem, &out, "FLIP B", stop);
        assert_eq!(out.program.to_uppercase().matches("SETUP CHANGE").count(), 1, "{stem}: one change\n{}", out.program);
    }
}

/// A name with no character that the comment can hold is still a change.
fn unnamed(stem: &str) {
    for (ask, stop) in [(None, "M0"), (Some("stop"), "M0"), (Some("optional-stop"), "M1")] {
        let out = run(stem, &machine(), &change(ask, "()"), &Value::Null);
        assert_lift_name_stop(stem, &out, "UNNAMED SETUP", stop);
    }
}

/// #9867: a setup named `0` or `false` reaches the script as a number or a
/// truth value. It is a name.
fn value_name(stem: &str) {
    for (value, name) in [(json!(0), "0"), (json!(false), "FALSE")] {
        let mut r = change(Some("stop"), "Flip B");
        for v in &mut r {
            if let cnc::Record::Param { name: key, value: v } = v
                && key == "SetupChange"
            {
                *v = value.clone();
            }
        }
        assert_lift_name_stop(stem, &run(stem, &machine(), &r, &Value::Null), name, "M0");
    }
}

fn unstated() -> Value {
    let mut m = machine();
    m.as_object_mut().expect("machine object").remove("safeRetractZ");
    m
}

fn no_safe_z(stem: &str, m: &Value, options: &Value) {
    for ask in [None, Some("stop"), Some("optional-stop"), Some("home")] {
        let mut r = change(ask, "Flip B");
        for v in &mut r {
            // No height of the job is above this stock top.
            if let cnc::Record::Param { name, value } = v
                && name == "StockZTop"
            {
                *value = json!(100.0);
            }
        }
        let out = run(stem, m, &r, options);
        assert!(!out.warnings.is_empty(), "{stem} {ask:?}: a refusal\n{}", out.program);
        if options["retractMode"] == "none" && ask != Some("home") {
            let named = |w: &String| w.contains("Flip B") && w.contains("Retract option None");
            assert!(out.warnings.iter().any(named), "{ask:?}: {:?}", out.warnings);
        }
        let first = gap(&out.program, "Cut2");
        assert!(!first.contains("SETUP CHANGE"), "{stem} {ask:?}: no invitation to change the setup\n{first}");
        assert!(stops(&first).is_empty(), "{stem} {ask:?}: no stop with the tool in the part\n{first}");
    }
}

/// An operation's own stop is not a setup change, and the marker does not
/// reach the operation after it.
fn others_unchanged(stem: &str) {
    let plain = run(stem, &machine(), &records(AfterOperation::ProgramStop, None), &Value::Null);
    assert!(!plain.program.to_uppercase().contains("SETUP CHANGE"), "{stem}");
    let marked = run(stem, &machine(), &records(AfterOperation::ProgramStop, Some("Flip B")), &Value::Null);
    let tail = |p: &str| gap(p, "Cut3").lines().map(|l| words(l).join(" ")).collect::<Vec<_>>();
    assert_eq!(tail(&marked.program), tail(&plain.program), "{stem}");
}

macro_rules! pins {
    ($($post:ident = $stem:literal),* $(,)?) => { $(
        mod $post {
            #[test] fn the_marker_alone_lifts_names_and_stops() { super::marker_alone($stem); }
            #[test] fn a_name_that_cleans_to_nothing_lifts_and_stops() { super::unnamed($stem); }
            #[test] fn a_name_that_reads_as_a_value_is_named() { super::value_name($stem); }
            #[test] fn other_operations_are_not_changed() { super::others_unchanged($stem); }
        }
    )* };
}
// The posts that #9835 changes. The walk over the built-in list is
// `between_setups/every_mill_post.rs` of camcraft-app.
pins! { linuxcnc = "linuxcnc", tormach = "tormach", fanuc = "fanuc", mach4 = "mach4" }

#[test]
fn linuxcnc_with_retract_none_is_refused_with_no_stop() {
    no_safe_z("linuxcnc", &machine(), &json!({ "retractMode": "none" }));
}

#[test]
fn linuxcnc_with_g53_and_no_safe_z_is_refused_with_no_stop() {
    no_safe_z("linuxcnc", &unstated(), &json!({ "retractMode": "g53" }));
}

#[test]
fn tormach_with_no_safe_z_is_refused_with_no_stop() {
    no_safe_z("tormach", &unstated(), &Value::Null);
}

#[test]
fn fanuc_with_g53_and_no_safe_z_is_refused_with_no_stop() {
    no_safe_z("fanuc", &unstated(), &json!({ "safeRetract": "G53" }));
}

#[test]
fn mach4_with_g53_and_no_safe_z_is_refused_with_no_stop() {
    no_safe_z("mach4", &unstated(), &json!({ "safeRetract": "G53" }));
}
