//! No post writes the same point twice (#3454): a straight move that ends
//! where the tool stands is not given to the script.
//! Provenance: RS-274 / ISO 6983 absolute positioning. Our own streams.
//!
//! Gate map (M4.4): covers camcraft_post::post::engine, assets/posts/*.cps.

use camcraft_post::post::engine;
use serde_json::{json, Value};

/// One line for each motion hook, with no modal words of its own.
const ECHO: &str = r#"
var programUnits = "mm inch";
function w(k) { var p = properties; writeln(k + " " + p.X + " " + p.Y + " " + p.Z); }
function onRapid() { w("R"); }
function onLinear() { w("L"); }
function onCircular() { w("A"); }
function onParameter() {}
function onSection() {}
function onSectionEnd() {}
"#;

fn moves(script: &str, body: &str, options: &Value) -> Vec<String> {
    let stream = format!("; HSMW-CNC v1\nSECTION\n{body}ENDSECTION\n");
    let out = engine::run_with(script, &Value::Null, &stream, options).expect("posts");
    out.program
        .lines()
        .filter(|l| l.starts_with("R ") || l.starts_with("L ") || l.starts_with("A "))
        .map(str::to_owned)
        .collect()
}

fn echo(body: &str) -> Vec<String> {
    moves(ECHO, body, &Value::Null)
}

#[test]
fn a_straight_move_to_the_same_point_is_not_written() {
    let got = echo(
        "Rapid X 0 Y 0 Z 5000\nRapid X 0 Y 0 Z 5000\nPlunge X 0 Y 0 Z 0 F 300000\n\
         Feed X 1000 Y 0 Z 0 F 800000\nFeed X 1000 Y 0 Z 0 F 900000\n\
         Arc CCW X 0 Y 1000 Z 0 F 800000 I 0 J 0\nFeed X 0 Y 1000 Z 0 F 800000\n\
         Plunge X 0 Y 1000 Z 0 F 300000\n",
    );
    assert_eq!(got, ["R 0 0 5", "L 0 0 0", "L 1 0 0", "A 0 1 0"]);
}

#[test]
fn a_full_circle_and_the_first_cut_after_a_rapid_stay() {
    let got = echo(
        "Rapid X 1000 Y 0 Z 0\nFeed X 1000 Y 0 Z 0 F 800000\n\
         Arc CCW X 1000 Y 0 Z 0 F 800000 I 0 J 0\nRapid X 1000 Y 0 Z 0\n",
    );
    assert_eq!(got, ["R 1 0 0", "L 1 0 0", "A 1 0 0", "R 1 0 0"]);
}

#[test]
fn another_record_or_a_silent_move_ends_the_repeat() {
    let split = echo("Feed X 1000 Y 0 Z 0 F 800000\nPARAM FeedMode 1.000000\nFeed X 1000 Y 0 Z 0 F 800000\n");
    assert_eq!(split.len(), 2, "{split:?}");
    // The first call writes nothing, so the second one is not a repeat.
    let late = ECHO.replace("function onLinear() { w(\"L\"); }", "var n = 0; function onLinear() { if (n++) w(\"L\"); }");
    let got = moves(&late, "Feed X 1000 Y 0 Z 0 F 800000\nFeed X 1000 Y 0 Z 0 F 800000\n", &Value::Null);
    assert_eq!(got, ["L 1 0 0"]);
}

#[test]
fn inch_output_compares_on_the_inch_digit_and_does_not_drift() {
    let body: String = (0..6).map(|um| format!("Feed X {} Y 0 Z 0 F 800000\n", 25400 + um)).collect();
    assert_eq!(echo(&body).len(), 6, "each micrometre is a step in mm");
    let got = moves(ECHO, &body, &json!({ "Units": "inch" }));
    // 0.0001 in is 2.54 um: the steps add up against the written point.
    assert_eq!(got, ["L 25.4 0 0", "L 25.402 0 0", "L 25.404 0 0"]);
}

#[test]
fn a_new_rotary_angle_at_the_same_point_is_written() {
    let abc = ECHO.replace(
        "function w(k) { var p = properties; writeln(k + \" \" + p.X + \" \" + p.Y + \" \" + p.Z); }",
        "function w(k) { var p = properties; writeln(k + \" \" + p.X + \" \" + p.Y + \" \" + p.Z + \" \" + p.A + \" \" + p.B + \" \" + p.C); }",
    );
    let got = moves(
        &abc,
        "Feed X 1000 Y 0 Z 0 F 800000 A 0 B 0 C 0\nFeed X 1000 Y 0 Z 0 F 800000 A 10000 B 0 C 0\n\
         Feed X 1000 Y 0 Z 0 F 800000 A 10000 B 0 C 5000\nFeed X 1000 Y 0 Z 0 F 800000 A 10000 B 0 C 5000\n",
        &Value::Null,
    );
    assert_eq!(got, ["L 1 0 0 0 0 0", "L 1 0 0 10 0 0", "L 1 0 0 10 0 5"]);
}

/// A dropped move that carried a new feed loses nothing: the next move
/// carries its own feed, and the post writes it there.
#[test]
fn the_feed_of_a_dropped_move_is_written_on_the_next_move() {
    let head = "; HSMW-CNC v1\nPARAM OperationName Feeds\nPARAM SpindleSpeed 8000.000000\n\
                PARAM WorkOffset 1.000000\nPARAM ClearancePlane 50.000000\n\
                PARAM RetractPlane 5.000000\nTOOL 1 FLAT-6\nSECTION\n\
                Rapid X 0 Y 0 Z 5000\nPlunge X 0 Y 0 Z 0 F 300000\n";
    let posts = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/posts");
    let cps = std::fs::read_to_string(posts.join("fanuc.cps")).expect("fanuc");
    let run = |body: &str| {
        engine::run(&cps, &Value::Null, &format!("{head}{body}ENDSECTION\n")).map(|o| o.program).expect("posts")
    };
    let doubled = run("Feed X 10000 Y 0 Z 0 F 800000\nFeed X 10000 Y 0 Z 0 F 1200000\nFeed X 20000 Y 0 Z 0 F 1200000\n");
    let clean = run("Feed X 10000 Y 0 Z 0 F 800000\nFeed X 20000 Y 0 Z 0 F 1200000\n");
    assert_eq!(doubled, clean);
    let Some(last) = doubled.lines().find(|l| l.contains("X20")) else {
        panic!("no X20 line in:\n{doubled}");
    };
    assert!(last.contains("F1200"), "{last}");
}

/// The same program with and without its repeats, on shipped mill posts.
#[test]
fn shipped_posts_write_the_program_without_the_repeats() {
    let head = "; HSMW-CNC v1\nPARAM OperationName Repeats\nPARAM SpindleSpeed 8000.000000\n\
                PARAM WorkOffset 1.000000\nPARAM ClearancePlane 50.000000\n\
                PARAM RetractPlane 5.000000\nTOOL 1 FLAT-6\nSECTION\n";
    let clean = [
        "Rapid X 10000 Y 0 Z 5000",
        "Plunge X 10000 Y 0 Z 0 F 300000",
        "Arc CCW X 0 Y 10000 Z 0 F 800000 I 0 J 0",
        "Feed X 0 Y 20000 Z 0 F 800000",
        "Feed X 10000 Y 20000 Z 0 F 800000",
        "Rapid X 10000 Y 20000 Z 5000",
    ];
    // The arc is followed by a feed to its own end, as a short arc leaves it.
    let doubled: Vec<&str> = clean
        .iter()
        .enumerate()
        .flat_map(|(i, l)| match i {
            2 => vec![*l, "Feed X 0 Y 10000 Z 0 F 800000"],
            3 | 5 => vec![*l, *l],
            _ => vec![*l],
        })
        .collect();
    let stream = |lines: &[&str]| format!("{head}{}\nENDSECTION\n", lines.join("\n"));
    let posts = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/posts");
    for name in ["grbl", "grblhal", "linuxcnc", "tormach", "mach3", "mach4", "fanuc", "haas", "mazak", "sinumerik", "heidenhain", "richauto"] {
        let cps = std::fs::read_to_string(posts.join(format!("{name}.cps"))).expect(name);
        let run = |s: &str| engine::run(&cps, &Value::Null, s).map(|o| o.program).expect(name);
        assert_eq!(run(&stream(&doubled)), run(&stream(&clean)), "{name}");
    }
}
