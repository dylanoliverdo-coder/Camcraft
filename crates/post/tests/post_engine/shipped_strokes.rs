//! #5817: the shipped machine files that state a slide `stroke`. Each
//! stated stroke is the travel of its axis (`travel` is `-L..L`, the full
//! stroke each way, assets/machines/AGENTS.md; the wire EDM files write it
//! centred, `-L/2..L/2`), and the files whose description names a public
//! source for the travel state it on each linear X, Y and Z axis. The
//! files left out are listed with their reason in
//! docs/decisions/5817-machine-strokes.md.
//!
//! Provenance: our own contract over the shipped `.mch` files; the
//! lengths come from the public sources each file's description names.
//! Gate map: covers post::machine (parse_mch, stated_stroke).

use camcraft_post::machine::parse_mch;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// The shipped files that state `stroke` on each linear axis with a travel.
const STATED: &[&str] = &[
    "doosan-dnm-3axis.mch",
    "doosan-dnm.mch",
    "emco-vmc-200.mch",
    "fehlmann-picomax55.mch",
    "maxicam-s0609.mch",
    "mikron-wf3-dcm-linuxcnc.mch",
    "sodick-alc400g.mch",
    "sodick-aq600l.mch",
];

/// The wire EDM files whose travel is centred on zero (`-L/2..L/2`): the
/// upper guide's U and V offset is measured from the vertical wire, and
/// the X/Y bands follow the same form (#5817).
const CENTRED: &[&str] = &["sodick-alc400g.mch", "sodick-aq600l.mch"];

/// The files that state a stroke with no travel, and the strokes by axis:
/// the Agie post refuses a stated X/Y travel, and the AGIE technical data
/// that its description names gives the X/Y stroke lengths.
const STROKE_ONLY: &[(&str, &[(&str, f64)])] = &[("agiecut-classic-2s.mch", &[("X", 350.0), ("Y", 250.0)])];

/// The slides that `check_span` judges.
fn is_xyz(name: &str) -> bool {
    matches!(name.to_ascii_uppercase().as_str(), "X" | "Y" | "Z")
}

fn machines_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/machines")
}

fn shipped() -> Vec<(String, String)> {
    let dir = machines_dir();
    let mut out: Vec<(String, String)> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .filter_map(|entry| {
            let path = entry.ok()?.path();
            let name = path.file_name()?.to_str()?.to_owned();
            name.ends_with(".mch").then_some((name, path))
        })
        .map(|(name, path)| {
            let text = std::fs::read_to_string(&path)
                .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            (name, text)
        })
        .collect();
    out.sort();
    assert!(out.len() > STATED.len(), "no shipped machine files read from {}", dir.display());
    out
}

#[test]
fn each_stated_stroke_is_the_travel_of_its_linear_axis() {
    for (name, text) in shipped() {
        let machine = parse_mch(&text).unwrap_or_else(|e| panic!("{name}: {e}"));
        let stroke_only = STROKE_ONLY.iter().find(|(n, _)| *n == name).map(|(_, s)| *s);
        for axis in &machine.axes {
            let Some(stroke) = axis.stroke else { continue };
            assert!(!axis.rotary, "{name}: rotary axis {} states a stroke", axis.name);
            let Some((min, max)) = axis.travel else {
                let want = stroke_only
                    .and_then(|s| s.iter().find(|(a, _)| a.eq_ignore_ascii_case(&axis.name)))
                    .unwrap_or_else(|| panic!("{name}: axis {} states stroke {stroke} but no travel", axis.name));
                assert!((want.1 - stroke).abs() < 1e-9, "{name}: axis {} stroke {stroke}, the source gives {}", axis.name, want.1);
                continue;
            };
            if CENTRED.contains(&name.as_str()) {
                assert!(
                    (max - min - stroke).abs() < 1e-9 && (max + min).abs() < 1e-9,
                    "{name}: axis {} stroke {stroke} is not its centred travel {min}..{max} (-L/2..L/2)",
                    axis.name
                );
            } else {
                assert!(
                    (max - stroke).abs() < 1e-9 && (min + stroke).abs() < 1e-9,
                    "{name}: axis {} stroke {stroke} is not its travel {min}..{max} (-L..L)",
                    axis.name
                );
            }
        }
        if let Some(strokes) = stroke_only {
            for (letter, want) in strokes {
                let axis = machine.axes.iter().find(|a| a.name.eq_ignore_ascii_case(letter));
                assert_eq!(axis.and_then(|a| a.stroke), Some(*want), "{name}: axis {letter} must state its stroke");
            }
        }
    }
}

#[test]
fn the_sourced_machine_files_state_a_stroke_on_each_linear_axis() {
    let mut stating = BTreeSet::new();
    for (name, text) in shipped() {
        let machine = parse_mch(&text).unwrap_or_else(|e| panic!("{name}: {e}"));
        let listed = STATED.contains(&name.as_str());
        let linear: Vec<_> = machine
            .axes
            .iter()
            .filter(|a| !a.rotary && a.travel.is_some() && is_xyz(&a.name))
            .collect();
        if listed {
            assert!(!linear.is_empty(), "{name}: no linear axis with a travel");
            for axis in &linear {
                assert!(axis.stroke.is_some(), "{name}: axis {} states no stroke", axis.name);
            }
        }
        if machine.axes.iter().any(|a| a.stroke.is_some()) {
            stating.insert(name);
        }
    }
    let expected: BTreeSet<String> =
        STATED.iter().copied().chain(STROKE_ONLY.iter().map(|(n, _)| *n)).map(str::to_owned).collect();
    assert_eq!(
        stating, expected,
        "the files that state a stroke differ from STATED / STROKE_ONLY; update the list and \
         docs/decisions/5817-machine-strokes.md"
    );
}
