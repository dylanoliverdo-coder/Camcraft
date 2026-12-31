//! #6320: the Fanuc mill post turns the tool length offset on in a block
//! that carries its Z word - `G00 G43 H<n> Z<clearance>` - and never as a
//! bare `G43 H<n>`. G43 adds the H value to the end point of its own
//! block; with no axis word there, a control with parameter 5006 bit 6
//! (TOS) = 0 moves Z by the offset itself, a move the program never
//! states (B-64604EN-2, 6.1 and 6.2). With the Z word in the block both
//! settings go straight to the compensated clearance height. A stream
//! that states no plane is refused at its tool change, by name.
//! Provenance: our own tests over our own post and stream format.
//!
//! Gate map (M4.4): covers assets/posts/fanuc.cps.

use camcraft_post::post::engine;
use serde_json::Value;
use std::path::{Path, PathBuf};

fn repo(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../").join(rel)
}

fn read(rel: &str) -> String {
    std::fs::read_to_string(repo(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

fn post(stream: &str) -> engine::PostOutput {
    engine::run(&read("assets/posts/fanuc.cps"), &Value::Null, stream).unwrap_or_else(|e| panic!("fanuc: {e}"))
}

/// A G43 block (not G43.4, which is the TCPM arm) with no Z word.
fn bare_g43(line: &str) -> bool {
    let w: Vec<&str> = line.split_whitespace().collect();
    w.contains(&"G43") && !w.iter().any(|w| w.starts_with('Z'))
}

/// Two tools, each section's first move a rapid down to 2 mm at X20 Y10.
fn two_tools(planes: &str) -> String {
    format!(
        "PARAM SpindleSpeed 6000
{planes}TOOL 1 6MM END MILL
SECTION
Rapid 20000 10000 2000
Feed 20000 10000 -1000 F500000
ENDSECTION
PARAM SpindleSpeed 6000
{planes}TOOL 2 3MM END MILL
SECTION
Rapid 20000 10000 2000
Feed 20000 10000 -1000 F500000
ENDSECTION
"
    )
}

/// The block after each `T.. M6`, and the first two motion blocks after it.
fn after_changes(program: &str) -> Vec<(String, Vec<String>)> {
    let ls: Vec<&str> = program.lines().collect();
    ls.iter()
        .enumerate()
        .filter(|(_, l)| l.split_whitespace().any(|w| w == "M6"))
        .map(|(i, _)| {
            let next = ls.get(i + 1).map_or(String::new(), |l| l.to_string());
            let motions = ls[i + 2..]
                .iter()
                .filter(|l| l.split_whitespace().any(|w| matches!(w, "G00" | "G01" | "G02" | "G03")))
                .take(2)
                .map(|l| l.to_string())
                .collect();
            (next, motions)
        })
        .collect()
}

#[test]
fn the_length_offset_comes_on_with_the_clearance_z_in_one_rapid_block() {
    let out = post(&two_tools("PARAM ClearancePlane 25.4\nPARAM RetractPlane 12.7\n"));
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let changes = after_changes(&out.program);
    assert_eq!(changes.len(), 2, "{}", out.program);
    for (i, (g43, motions)) in changes.iter().enumerate() {
        assert_eq!(g43, &format!("G00 G43 H{:02} Z25.4", i + 1), "{}", out.program);
        // The height is stated once: the next motion is the X/Y traverse.
        assert_eq!(motions, &["G00 X20. Y10.", "G00 X20. Y10. Z2."], "{}", out.program);
    }
}

#[test]
fn the_retract_plane_serves_the_g43_block_when_no_clearance_is_stated() {
    let out = post(&two_tools("PARAM RetractPlane 12.7\n"));
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    for (i, (g43, motions)) in after_changes(&out.program).iter().enumerate() {
        assert_eq!(g43, &format!("G00 G43 H{:02} Z12.7", i + 1), "{}", out.program);
        assert_eq!(motions.first().map(String::as_str), Some("G00 X20. Y10."), "{}", out.program);
    }
}

#[test]
fn a_first_rapid_above_the_clearance_still_rises_to_its_own_height() {
    let s = "PARAM SpindleSpeed 6000
PARAM ClearancePlane 25.4
TOOL 2 6MM END MILL
SECTION
Rapid 0 0 50800
Feed 10000 0 -1000 F500000
ENDSECTION
";
    let out = post(s);
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let (g43, motions) = &after_changes(&out.program)[0];
    assert_eq!(g43, "G00 G43 H02 Z25.4", "{}", out.program);
    assert_eq!(motions, &["G00 Z50.8", "G00 X0. Y0. Z50.8"], "{}", out.program);
}

/// No plane: no height to put in the block. The tool change is refused
/// by name, so no program carries a bare `G43 H` - also for a section
/// that writes no X/Y traverse (whose #1633 refusal would not fire).
#[test]
fn with_no_stated_plane_the_tool_change_is_refused_by_name() {
    let out = post(&two_tools(""));
    assert!(out.warnings.iter().any(|w| w.contains("first X/Y traverse")), "{:?}", out.warnings);
    let empty = post("PARAM SpindleSpeed 6000\nTOOL 1 6MM END MILL\nSECTION\nENDSECTION\n");
    for out in [&out, &empty] {
        assert!(
            out.warnings.iter().any(|w| w.contains("no clearance height stated") && w.contains("G43 H01")),
            "{:?}\n{}",
            out.warnings,
            out.program
        );
        assert!(!out.program.lines().any(bare_g43), "{}", out.program);
    }
}

/// A block that moves Z outside the first traverse (here a probe retreat,
/// a hand-written stream) leaves the G43 height: the X/Y traverse after
/// it is made at the stated clearance again, never at the retreat's Z.
#[test]
fn a_probe_retreat_first_spends_the_g43_height() {
    let s = "PARAM ClearancePlane 25.4
PARAM RetractPlane 12.7
TOOL 1 PROBE
SECTION
RETREAT 0 0 -20000 EXPECT 0 0 5400 F 300000
Rapid 20000 10000 2000
ENDSECTION
";
    let out = post(s);
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let ls: Vec<&str> = out.program.lines().collect();
    let first_xy = ls.iter().position(|l| *l == "G00 X20. Y10.").unwrap_or_else(|| panic!("{}", out.program));
    assert_eq!(ls[first_xy - 1], "G00 Z25.4", "{}", out.program);
}

/// The committed programs of the Fanuc mill post: no G43 block without its
/// Z word. The post's goldens, the app's Fanuc goldens, the MGI tester kit,
/// the shipped first part and the catalog cases on the Fanuc machines.
fn fanuc_programs() -> Vec<PathBuf> {
    let mut files = Vec::new();
    let mut add_dir = |rel: &str, keep: &dyn Fn(&str) -> bool| {
        let dir = repo(rel);
        for e in std::fs::read_dir(&dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())) {
            let p = e.unwrap_or_else(|e| panic!("{e}")).path();
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("").to_string();
            if name.ends_with(".nc") && keep(&name) {
                files.push(p);
            }
        }
    };
    let all = |_: &str| true;
    let fanuc_named = |n: &str| n.starts_with("fanuc");
    add_dir("crates/post/tests/recorded/golden/fanuc", &all);
    // The top level holds the Fanuc goldens and one synth_<post> file per post.
    add_dir("crates/app/tests/golden/nc", &|n: &str| !n.starts_with("synth_") || n == "synth_fanuc.nc");
    add_dir("crates/app/tests/golden/nc/fanuc", &all);
    add_dir("crates/app/tests/golden/nc/inch/fanuc", &all);
    for d in ["inverted", "pattern_folder", "program_entry"] {
        add_dir(&format!("crates/app/tests/golden/nc/{d}"), &fanuc_named);
    }
    add_dir("docs/tester-kits/fanuc-mgi-blank", &all);
    for kind in ["bore", "explain", "ream"] {
        files.push(repo(&format!("crates/post/tests/golden/{kind}/fanuc.nc")));
    }
    files.push(repo("examples/first-part.nc"));
    for family in std::fs::read_dir(repo("examples/catalog")).unwrap_or_else(|e| panic!("catalog: {e}")) {
        let family = family.unwrap_or_else(|e| panic!("{e}")).path();
        if !family.is_dir() {
            continue;
        }
        for case in std::fs::read_dir(&family).unwrap_or_else(|e| panic!("{}: {e}", family.display())) {
            let case = case.unwrap_or_else(|e| panic!("{e}")).path();
            let toml = std::fs::read_to_string(case.join("case.toml")).unwrap_or_default();
            if toml.contains("machine = \"3-axis mill\"") || toml.contains("machine = \"Tilt-head 5-axis\"") {
                let name = case.file_name().and_then(|n| n.to_str()).unwrap_or("").to_string();
                let nc = case.join(format!("{name}.nc"));
                if nc.is_file() {
                    files.push(nc);
                }
            }
        }
    }
    files
}

#[test]
fn no_fanuc_mill_program_has_a_g43_block_without_a_z_word() {
    let files = fanuc_programs();
    assert!(files.len() > 50, "the Fanuc programs are found: {}", files.len());
    let mut seen = 0;
    for f in &files {
        let text = std::fs::read_to_string(f).unwrap_or_else(|e| panic!("{}: {e}", f.display()));
        for (n, line) in text.lines().enumerate() {
            if line.split_whitespace().any(|w| w == "G43") {
                seen += 1;
            }
            assert!(!bare_g43(line), "{}:{}: `{line}` has no Z word", f.display(), n + 1);
        }
    }
    assert!(seen > 80, "the programs hold G43 blocks: {seen}");
}

/// A section that moves nothing leaves its G43 height unused. The next
/// section's retract (`G91 G28 Z0`) moves Z, which spends it, so the first
/// traverse states the clearance. (A hand-written stream: its second
/// section has no tool record, which the generator never writes.)
#[test]
fn a_section_after_an_empty_one_states_its_height_again() {
    let s = "PARAM SpindleSpeed 6000
PARAM ClearancePlane 25.4
TOOL 1 6MM END MILL
SECTION
ENDSECTION
PARAM SpindleSpeed 6000
PARAM ClearancePlane 25.4
SECTION
Rapid 20000 10000 2000
Feed 20000 10000 -1000 F500000
ENDSECTION
";
    let out = post(s);
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let ls: Vec<&str> = out.program.lines().collect();
    let first_xy = ls.iter().position(|l| l.starts_with("G00 X")).unwrap_or_else(|| panic!("{}", out.program));
    assert_eq!(ls[first_xy - 1], "G00 Z25.4", "{}", out.program);
}
