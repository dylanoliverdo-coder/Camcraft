//! #3597: a machine file marks its example guide heights and AWT with
//! `edm.example_values`; a post that uses a marked value writes a warning
//! line in the program. Provenance: our own tests over our own fixture.

use super::*;

const GUIDES: &str = "WARNING GUIDE HEIGHTS ARE EXAMPLE VALUES";
const AWT: &str = "WARNING AUTOMATIC WIRE THREADING IS AN EXAMPLE VALUE";

fn marked(values: &[&str]) -> String {
    let mut m: serde_json::Value = serde_json::from_str(FIXTURE).expect("fixture json");
    m["edm"]["example_values"] = serde_json::json!(values);
    m.to_string()
}

fn posted_lines(machine: &str, taper: f64) -> Vec<String> {
    let world = punch_doc_with(machine, Vec::new(), taper, AfterOperation::None);
    post_text(&world).lines().map(str::to_owned).collect()
}

fn warned(lines: &[String], start: &str) -> bool {
    lines.iter().any(|l| l.starts_with(&format!("({start}")))
}

#[test]
fn a_taper_through_wire_iso_reads_the_example_guide_and_awt_warnings() {
    let lines = posted_lines(&marked(&["lower_guide_z", "upper_guide_z", "awt"]), 3.0);
    assert!(warned(&lines, GUIDES), "{lines:?}");
    assert!(warned(&lines, AWT), "{lines:?}");
}

#[test]
fn an_unmarked_file_and_a_vertical_cut_write_no_guide_warning() {
    let plain = posted_lines(FIXTURE, 3.0);
    assert!(!warned(&plain, GUIDES) && !warned(&plain, AWT), "{plain:?}");
    let vertical = posted_lines(&marked(&["lower_guide_z", "upper_guide_z", "awt"]), 0.0);
    assert!(!warned(&vertical, GUIDES), "{vertical:?}");
    assert!(warned(&vertical, AWT), "AWT still threads: {vertical:?}");
}

/// The AQ600L starter file with `edit` applied to its `edm` section.
fn aq600l(edit: impl Fn(&mut serde_json::Value)) -> String {
    let mut m: serde_json::Value = serde_json::from_str(sodick_aq600l::text()).expect("aq600l json");
    edit(&mut m["edm"]);
    m.to_string()
}

/// Each guide mark alone warns on a taper: a file that marks only one
/// guide height still has an example value under the U V words.
#[test]
fn one_marked_guide_alone_warns_on_a_taper_through_wire_iso_and_ln2w() {
    for guide in ["lower_guide_z", "upper_guide_z"] {
        let iso = posted_lines(&marked(&[guide]), 3.0);
        assert!(warned(&iso, GUIDES), "wire-iso, {guide}: {iso:?}");
        let machine = aq600l(|e| e["example_values"] = serde_json::json!([guide]));
        let ln2w = sodick_aq600l::post_ln2w_taper(&sodick_aq600l::taper_on(&machine), &format!("mark-{guide}"));
        let ln2w: Vec<String> = ln2w.lines().map(str::to_owned).collect();
        assert!(warned(&ln2w, GUIDES), "ln2w, {guide}: {ln2w:?}");
    }
}

/// A marked AWT that the file turns off is not used: the program does not
/// thread, so no post says that it threads with an example value.
#[test]
fn a_marked_awt_that_is_off_writes_no_awt_warning_in_any_wire_post() {
    let mut m: serde_json::Value = serde_json::from_str(&marked(&["lower_guide_z", "upper_guide_z", "awt"])).expect("json");
    m["edm"]["awt"] = serde_json::json!(false);
    let iso = posted_lines(&m.to_string(), 3.0);
    assert!(!warned(&iso, AWT), "wire-iso: {iso:?}");
    assert!(warned(&iso, GUIDES), "the guides are still marked: {iso:?}");
    let machine = aq600l(|e| e["awt"] = serde_json::json!(false));
    let world = sodick_aq600l::square_on(&machine);
    for script in [sodick_aq600l::LN2W, sodick_aq600l::MARK21] {
        let text = sodick_aq600l::post(&world, script, "awt-off").expect("the square posts");
        let lines: Vec<String> = text.lines().map(str::to_owned).collect();
        assert!(!warned(&lines, AWT), "{script}: {text}");
        assert!(!lines.iter().any(|l| l == "T91"), "no threading: {text}");
    }
}

/// The LN2W and Mark 21 posts write no example warning for a file that
/// marks nothing, on a taper and on a vertical cut.
#[test]
fn an_unmarked_aq600l_writes_no_example_warning_through_the_sodick_posts() {
    let machine = aq600l(|e| {
        e.as_object_mut().expect("edm").remove("example_values");
    });
    let taper: Vec<String> = sodick_aq600l::post_ln2w_taper(&sodick_aq600l::taper_on(&machine), "unmarked").lines().map(str::to_owned).collect();
    assert!(!warned(&taper, GUIDES) && !warned(&taper, AWT), "{taper:?}");
    assert!(taper.iter().any(|l| l == "T91"), "the file still threads: {taper:?}");
    let world = sodick_aq600l::square_on(&machine);
    for script in [sodick_aq600l::LN2W, sodick_aq600l::MARK21] {
        let text = sodick_aq600l::post(&world, script, "unmarked").expect("the square posts");
        let lines: Vec<String> = text.lines().map(str::to_owned).collect();
        assert!(!warned(&lines, GUIDES) && !warned(&lines, AWT), "{script}: {text}");
    }
}

#[test]
fn an_unknown_example_value_is_refused_by_the_file_reader() {
    for bad in [r#"["wire_diameters"]"#, r#""awt""#, "[1]"] {
        let mut m: serde_json::Value = serde_json::from_str(FIXTURE).expect("json");
        m["edm"]["example_values"] = serde_json::from_str(bad).expect("bad json");
        let err = parse_mch(&m.to_string()).expect_err(bad);
        assert!(err.contains("edm.example_values"), "{err}");
    }
}

#[test]
fn the_shipped_sodick_starter_files_mark_their_example_values() {
    // #7248: the AQ600L's AWT has a maker source (the cover of Sodick's
    // training manual P/N 6300015), so only its guide heights are examples.
    for (name, want) in [("Sodick ALC400G", &["lower_guide_z", "upper_guide_z", "awt"][..]), ("Sodick AQ600L", &["lower_guide_z", "upper_guide_z"][..])] {
        let text = posting::builtin_machine_text(name).expect("shipped");
        let m = parse_mch(text).expect("parses");
        let marks = &m.edm.expect("edm").example_values;
        assert_eq!(marks, want, "{name}");
    }
}
