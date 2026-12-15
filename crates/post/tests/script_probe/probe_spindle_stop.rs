//! #574: a touch probe section states its spindle stopped. After the
//! probe's tool change, and before its first move - a length-offset
//! block with an axis word is a move (#6510 review) -
//! every built-in mill post writes its dialect's spindle-stop word (M5 -
//! Mazak too since #1411) - so a control whose tool change leaves the spindle
//! turning (a manual change, a same-tool continuation) still brings the
//! probe to the part stopped. A cutting section posts no such word in
//! its preamble.
//!
//! Provenance: touch-probe practice (a probe is never rotated under
//! power); RS-274 / ISO 6983 M05 spindle stop; our own synthetic program.
//!
//! Gate map (M4.4): covers post::dump, post::engine, post::dialect and
//! every mill post script's preamble (assets/posts/*.cps startPreamble).
//! Since #6552 the post list is read off the scripts' manifests, not
//! written by hand: a new mill post joins the pin by itself.

use camcraft_post::cl::{MoveKind, PathBuilder, Toolpath};
use camcraft_post::geometry::Point3;
use camcraft_post::machine::Kind;
use camcraft_post::post::dialect::{declared_serves, work_voice, WorkVoice};
use camcraft_post::post::js::Script;
use camcraft_post::post::cnc::Record;
use camcraft_post::post::{cnc, dump, engine, Dump};
use std::path::Path;

/// Every mill post's spindle-stop word: M5 in each dialect (Mazak too
/// since #1411, Heidenhain's `M5` in its own block form).
const STOP: &str = "M5";

/// Mill posts that refuse a touch-probe section, by name, with the words
/// of their refusal: pinned as refusing, not skipped. Heidenhain Klartext
/// defines only cutting tool kinds; RichAuto's DSP starts the spindle in
/// every section (#1914), so a 0 rpm section is an invalid speed.
const REFUSES_PROBING: &[(&str, &str)] =
    &[("heidenhain-klartext", "unsupported tool kind touch probe"), ("richauto", "invalid spindle rpm")];

/// Whether `stem` is pinned as refusing a probe section.
fn refuses(stem: &str) -> bool {
    REFUSES_PROBING.iter().any(|(s, _)| *s == stem)
}

/// The machine a post is run on: the plain VMC, except a post that
/// refuses any machine without its controller profile.
fn machine_for(stem: &str) -> serde_json::Value {
    let file = match stem {
        // Klartext refuses a machine without its iTNC 530 controller profile.
        "heidenhain-klartext" => "fehlmann-picomax55.mch",
        _ => "3axis-vmc.mch",
    };
    serde_json::from_str(&read(&format!("assets/machines/{file}"))).expect("machine json")
}

/// Post `sections` probe (rpm 0) or cutting sections through `stem`.
fn run(stem: &str, rpm: f64, sections: usize) -> engine::PostOutput {
    let cps = read(&format!("assets/posts/{stem}.cps"));
    engine::run(&cps, &machine_for(stem), &probe_stream(rpm, sections)).unwrap_or_else(|e| panic!("{stem}: must post: {e}"))
}

/// #6552: every built-in mill post, read off `assets/posts/*.cps` by its
/// manifest's kind declaration, never by its name - the hand list of
/// #574 missed doosan-dnm (#1035), linuxcnc (#6525) and mach3. The rule
/// is the one the app applies to a script it cannot name
/// (`posting_serves.rs`): a stated `serves` decides (a mill post names
/// `mill`); else `wireEdm = true` is a wire EDM post; else the
/// `capabilities` mask decides (turning = a lathe post, milling = a mill
/// post). A script that states none of them fails here by name, so a new
/// post cannot slip out of the pin unread. A shipped post the app judges
/// by its registry name is pinned with its kind in [`KIND_BY_NAME`].
fn mill_posts() -> Vec<String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/posts");
    let mut stems: Vec<String> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .filter_map(|e| {
            let p = e.expect("posts dir entry").path();
            (p.extension().is_some_and(|x| x == "cps")).then(|| p.file_stem().expect("stem").to_string_lossy().into_owned())
        })
        .collect();
    stems.sort();
    stems.retain(|stem| is_mill_post(stem, &read(&format!("assets/posts/{stem}.cps"))));
    stems
}

/// Shipped posts whose manifest states no `serves` and whose
/// `capabilities` mask (the reference contract's milling bit) would read
/// them as mill posts: the app judges a shipped post by its registry name
/// (`PLASMA_POSTS`, `posting.rs`), not by its manifest. Pinned here by
/// name and kind, so the only way out of the mill list is a stated
/// non-mill kind in this list, never a silent skip; an entry whose post
/// states `serves` (the manifest then decides) or no longer exists fails
/// the pin, as does a post that states no kind at all.
const KIND_BY_NAME: &[(&str, Kind)] = &[("tormach-plasma", Kind::Plasma)];

/// The manifest's kind declaration (see [`mill_posts`]).
fn is_mill_post(stem: &str, cps: &str) -> bool {
    if let Some(&(_, kind)) = KIND_BY_NAME.iter().find(|(s, _)| *s == stem) {
        let stated = declared_serves(cps).unwrap_or_else(|e| panic!("{stem}: serves: {e}"));
        assert!(stated.is_none(), "{stem} states serves {stated:?}: drop it from KIND_BY_NAME");
        return kind == Kind::Mill;
    }
    if let Some(kinds) = declared_serves(cps).unwrap_or_else(|e| panic!("{stem}: serves: {e}")) {
        return kinds.contains(&Kind::Mill);
    }
    if Script::load(cps).unwrap_or_else(|e| panic!("{stem}: {e}")).voices_wire_edm() {
        return false;
    }
    match work_voice(cps).unwrap_or_else(|e| panic!("{stem}: capabilities: {e}")) {
        WorkVoice::ToolSpindle => true,
        WorkVoice::WorkSpindle => false,
        WorkVoice::Undeclared => panic!("{stem}: the manifest states no kind (serves, wireEdm or capabilities)"),
    }
}

#[test]
fn the_derived_list_holds_every_known_mill_post_and_no_other_kind() {
    let posts = mill_posts();
    // The posts of the #574 list and the ones #6552 found unchecked.
    for stem in [
        "fanuc", "haas", "tormach", "sinumerik", "heidenhain", "mazak", "doosan-dnm", "linuxcnc", "mach3", "mach4",
        "carvera", "grbl", "grblhal", "fluidnc", "tinyg", "sinumerik-810m", "heidenhain-klartext", "richauto",
    ] {
        assert!(posts.iter().any(|p| p == stem), "{stem} is a mill post, missing from {posts:?}");
    }
    // Lathe, plasma, laser, wire / sinker EDM and waterjet posts probe nothing.
    for stem in [
        "fanuc-lathe", "tormach-lathe", "tormach-plasma", "grbl-laser", "wire-iso", "sodick-wire", "sodick-ln2w",
        "agie-native", "g-edm", "sinker-iso", "waterjet-iso",
    ] {
        assert!(!posts.iter().any(|p| p == stem), "{stem} is no mill post: {posts:?}");
    }
    for (stem, _) in KIND_BY_NAME {
        let cps = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../assets/posts/{stem}.cps"));
        assert!(cps.exists(), "{stem}: KIND_BY_NAME names no shipped post");
    }
    for (stem, _) in REFUSES_PROBING {
        assert!(posts.iter().any(|p| p == stem), "{stem}: a refusing post must be a mill post");
    }
}

fn read(rel: &str) -> String {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../").join(rel);
    std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{rel}: {e}")).replace("\r\n", "\n")
}

/// A plain approach, and one feed for a cutting section: enough for a
/// preamble to open. A probe section only rapids (#6552): Mach4 refuses
/// a plain G01 in a probe section, which is not the law pinned here.
fn program(feed: bool) -> Toolpath {
    let mut b = PathBuilder::new(Point3::new(0.0, 0.0, 50.0));
    b.push(MoveKind::Rapid, Point3::new(10.0, 10.0, 50.0), None);
    b.push(MoveKind::Rapid, Point3::new(10.0, 10.0, 25.0), None);
    if feed {
        b.push(MoveKind::Feed, Point3::new(10.0, 10.0, 15.0), Some(300.0));
    }
    b.push(MoveKind::Rapid, Point3::new(10.0, 10.0, 50.0), None);
    b.finish()
}

/// The section's tool: 9, inside every post's tool range (TinyG: 1-31).
const TOOL: u32 = 9;

/// A tool-change word for [`TOOL`] in any dialect: `T9`, Fanuc's `T09`.
fn is_tool_word(w: &str) -> bool {
    w.strip_prefix('T').is_some_and(|n| n.chars().all(|c| c.is_ascii_digit()) && n.parse() == Ok(TOOL))
}

fn post(stem: &str, rpm: f64) -> String {
    post_sections(stem, rpm, 1)
}

/// `sections` copies of the section, one after the other: the second one
/// keeps the loaded tool.
fn post_sections(stem: &str, rpm: f64, sections: usize) -> String {
    run(stem, rpm, sections).program
}

/// The record stream of `sections` copies of the section.
fn probe_stream(rpm: f64, sections: usize) -> String {
    let d = Dump {
        op_name: "Probe1",
        tool_number: TOOL,
        tool_name: "PROBE-4",
        // A touch probe states its kind (posting.rs does): Tormach exempts
        // a 0-rpm section from the spindle refusal only for a probe (#1357).
        // Klartext refuses an unstated kind, so a cutter states its own.
        tool_kind: if rpm > 0.0 { "flat end mill" } else { "touch probe" },
        tool_diameter: 4.0,
        rpm,
        clearance_z: 50.0,
        retract_z: 50.0,
        ..Dump::default()
    };
    let one = dump(&program(rpm > 0.0), &d);
    cnc::serialize(&(0..sections).flat_map(|_| one.clone()).collect::<Vec<_>>())
}

/// A block's words, without comments, a Heidenhain `*` end or N-number.
fn words(line: &str) -> Vec<String> {
    if line.trim_start().starts_with('(') || line.trim_start().starts_with(';') {
        return Vec::new();
    }
    line.split_whitespace()
        .map(|w| w.trim_end_matches('*').to_string())
        .filter(|w| !(w.starts_with('N') && w.len() > 1 && w[1..].chars().all(|c| c.is_ascii_digit())))
        .collect()
}

/// A block that moves an axis: an X / Y / Z word with a number.
fn is_motion(ws: &[String]) -> bool {
    ws.iter().any(|w| {
        let mut c = w.chars();
        matches!(c.next(), Some('X' | 'Y' | 'Z'))
            && c.next().is_some_and(|d| d.is_ascii_digit() || matches!(d, '-' | '+' | '.'))
    })
}

/// (index of the tool-change block, index of the first motion block
/// after it) in the program's lines. The span starts at the tool change
/// itself, not at the length offset: a length-offset block that carries
/// an axis word (Fanuc's `G00 G43 H09 Z50.`, #6320) is the section's
/// first move and must follow the stop (#6510 review). A `G53` block
/// moves too: Tormach's straight-up lift after the tool change (#1596)
/// is an axis move, so it also follows the stop (#6525).
fn preamble_span(stem: &str, lines: &[Vec<String>]) -> (usize, usize) {
    // #6552: a one-tool post (Grbl, FluidNC) writes no tool change; its
    // section opens at the work offset block (`G17 G90 G54 ..`).
    let anchor = lines
        .iter()
        .position(|ws| ws.iter().any(|w| is_tool_word(w)))
        .or_else(|| lines.iter().position(|ws| ws.iter().any(|w| w == "G54")))
        .unwrap_or_else(|| panic!("{stem}: no tool change or work offset block"));
    let first = (anchor + 1..lines.len())
        .find(|&i| is_motion(&lines[i]))
        .unwrap_or_else(|| panic!("{stem}: no motion after the tool change"));
    (anchor, first)
}

/// The probing mill posts (the derived list less the pinned refusals).
fn probing_posts() -> Vec<String> {
    mill_posts().into_iter().filter(|s| !refuses(s)).collect()
}

/// What is wrong with one probe section's preamble, `None` when its stop
/// comes after the tool change and before the first move.
fn probe_fault(stem: &str) -> Option<String> {
    let cps = read(&format!("assets/posts/{stem}.cps"));
    let out = match engine::run(&cps, &machine_for(stem), &probe_stream(0.0, 1)) {
        Ok(o) if o.warnings.is_empty() => o.program,
        Ok(o) => return Some(format!("{stem}: warns on the probe section (pin it in REFUSES_PROBING if meant): {:?}", o.warnings)),
        Err(e) => return Some(format!("{stem}: refuses the probe section (pin it in REFUSES_PROBING if meant): {e}")),
    };
    let lines: Vec<Vec<String>> = out.lines().map(words).collect();
    let (anchor, first) = preamble_span(stem, &lines);
    let Some(at) = (anchor + 1..first).find(|&i| lines[i].iter().any(|w| w == STOP)) else {
        return Some(format!("{stem}: no {STOP} between the tool change and the first move:\n{out}"));
    };
    // Nothing starts the spindle again after the stop.
    let restart = (at + 1..first).any(|i| lines[i].iter().any(|w| matches!(w.as_str(), "M3" | "M03")));
    restart.then(|| format!("{stem}: the spindle restarts after {STOP}:\n{out}"))
}

#[test]
fn a_probe_section_stops_its_spindle_after_the_tool_change_on_every_mill_post() {
    let faults: Vec<String> = probing_posts().iter().filter_map(|stem| probe_fault(stem)).collect();
    assert!(faults.is_empty(), "{} post(s) wrong:\n{}", faults.len(), faults.join("\n"));
}

/// #6552: a post that refuses probing is pinned by name with its
/// refusal, so it cannot start posting probes without joining the stop
/// check.
#[test]
fn a_mill_post_that_refuses_probing_refuses_it_by_name() {
    for &(stem, why) in REFUSES_PROBING {
        let cps = read(&format!("assets/posts/{stem}.cps"));
        // A counted warning is a refusal: the posting gate posts nothing.
        let why_not = match engine::run(&cps, &machine_for(stem), &probe_stream(0.0, 1)) {
            Ok(o) => o.warnings.join("; "),
            Err(e) => e.to_string(),
        };
        assert!(why_not.contains(why), "{stem}: refuses a probe section with {why:?}, got {why_not:?}");
    }
}

#[test]
fn a_cutting_section_states_no_spindle_stop_before_its_first_move() {
    for stem in probing_posts() {
        let out = post(&stem, 8000.0);
        let lines: Vec<Vec<String>> = out.lines().map(words).collect();
        let (anchor, first) = preamble_span(&stem, &lines);
        let stray = (anchor + 1..first).any(|i| lines[i].iter().any(|w| w == STOP));
        assert!(!stray, "{stem}: a cutting section posts {STOP} before its first move:\n{out}");
    }
}

/// #6525: a probe section that keeps the loaded tool writes no `T9 M6`,
/// but PathPilot / LinuxCNC still restate `G43 H9` and lift Z with a
/// `G53` (or plain) `G0 Z` block. Its stop comes before that lift too.
/// #6552: on every mill post - a post that changes the tool again is
/// held to the stop after that change, as in the first section.
#[test]
fn a_same_tool_probe_section_stops_its_spindle_before_its_first_move() {
    let mut faults = Vec::new();
    for stem in probing_posts() {
        let out = post_sections(&stem, 0.0, 2);
        // The second section opens at its operation note (`Probe1`).
        let raw: Vec<&str> = out.lines().collect();
        let opens: Vec<usize> = (0..raw.len()).filter(|&i| raw[i].to_uppercase().contains("PROBE1")).collect();
        assert!(opens.len() >= 2, "{stem}: two operation notes:\n{out}");
        let lines: Vec<Vec<String>> = raw.iter().map(|l| words(l)).collect();
        // A post that changes the tool again (its lift before the change
        // allowed, #6525) is held from that change, else from the note.
        let start = opens[opens.len() - 1];
        let anchor = (start..lines.len()).find(|&i| lines[i].iter().any(|w| is_tool_word(w))).unwrap_or(start);
        let first = (anchor + 1..lines.len())
            .find(|&i| is_motion(&lines[i]))
            .unwrap_or_else(|| panic!("{stem}: no motion in the second section:\n{out}"));
        if !(anchor..first).any(|i| lines[i].iter().any(|w| w == STOP)) {
            faults.push(format!("{stem}: the second probe section moves before its {STOP}:\n{out}"));
        }
    }
    assert!(faults.is_empty(), "{} post(s) wrong:\n{}", faults.len(), faults.join("\n"));
}

/// #6552 review: a probe section that carries no `TOOL` record (a
/// hand-written or saved stream; the app always writes one) changes no
/// tool. The Sinumerik 810M keeps no loaded-tool memory - a section with
/// a `TOOL` record changes the tool again, so the same-tool case above
/// stops after that change - and its `else if (touchProbe)` branch is
/// the only stop a tool-less probe section gets. Pinned on that post
/// alone: the others close each section with an `M5` and differ in how
/// they open a tool-less one, which is not this issue's law.
#[test]
fn a_sinumerik_810m_probe_section_without_a_tool_record_states_its_stop() {
    let stem = "sinumerik-810m";
    let one = cnc::parse(&probe_stream(0.0, 1)).expect("probe stream");
    let bare: Vec<Record> = one.iter().filter(|r| !matches!(r, Record::Tool { .. })).cloned().collect();
    assert!(bare.len() < one.len(), "the probe stream carries a TOOL record");
    let stream = cnc::serialize(&one.iter().cloned().chain(bare).collect::<Vec<_>>());
    let out = engine::run(&read(&format!("assets/posts/{stem}.cps")), &machine_for(stem), &stream)
        .unwrap_or_else(|e| panic!("{stem}: must post: {e}"));
    assert!(out.warnings.is_empty(), "{stem}: warns: {:?}", out.warnings);
    let out = out.program;
    let raw: Vec<&str> = out.lines().collect();
    let opens: Vec<usize> = (0..raw.len()).filter(|&i| raw[i].to_uppercase().contains("PROBE1")).collect();
    assert!(opens.len() >= 2, "{stem}: two operation notes:\n{out}");
    let lines: Vec<Vec<String>> = raw.iter().map(|l| words(l)).collect();
    let start = opens[opens.len() - 1];
    assert!(!(start..lines.len()).any(|i| lines[i].iter().any(|w| is_tool_word(w))), "{stem}: no tool change:\n{out}");
    let first = (start + 1..lines.len())
        .find(|&i| is_motion(&lines[i]))
        .unwrap_or_else(|| panic!("{stem}: no motion in the second section:\n{out}"));
    assert!(
        (start..first).any(|i| lines[i].iter().any(|w| w == STOP)),
        "{stem}: the tool-less probe section moves before its {STOP}:\n{out}"
    );
}
