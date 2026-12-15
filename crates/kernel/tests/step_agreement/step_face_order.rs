//! #2903 item 3: the outward result of a STEP read does not hang on the
//! order of the faces in the file. The same box, with the same faces wound
//! against their neighbours, meshes to the same outward box and names the
//! same faces in every member order of its shell; the same cracked sheet
//! names the same face pairs, the same pair first, in every member order.
//! Provenance: our own test design; edits `box.step` and
//! `sheet_gap/sheet_inner_gap.step` in memory.
//!
//! Gate map (#2903): covers camcraft_kernel::step_face_winding,
//! camcraft_kernel::machining_mesh_open, camcraft_kernel::machining_mesh.

use std::collections::BTreeSet;
use std::path::PathBuf;

use camcraft_kernel::machining_mesh::machining_mesh;
use camcraft_kernel::machining_mesh_open::sheet_mesh;
use camcraft_kernel::solidcore_impl::SolidcoreKernel;
use camcraft_kernel::solidcore_step::{import_step, import_step_model};
use solidcore::kernel::CancelToken;

const TOL: f64 = 0.005;

fn fixture(file: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models").join(file);
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{file}: {e}"))
}

const SHELL: &str = "#17 = CLOSED_SHELL('', (#18, #25, #32, #39, #46, #53));";

/// The member orders of box.step's shell: as written (#18 first), reversed
/// (#53 first), rotated left by one (#25 first), and #39 first.
const ORDERS: [[u64; 6]; 4] = [
    [18, 25, 32, 39, 46, 53],
    [53, 46, 39, 32, 25, 18],
    [25, 32, 39, 46, 53, 18],
    [39, 18, 25, 32, 46, 53],
];

/// box.step with the faces `turned` wound against the rest (their
/// FACE_SURFACE sense and FACE_BOUND orientation turned over) and its
/// shell members written in `order`.
fn boxed(turned: &[u64], order: [u64; 6]) -> String {
    let text = fixture("box.step");
    assert!(text.contains(SHELL), "fixture layout changed");
    let members: Vec<String> = order.iter().map(|id| format!("#{id}")).collect();
    let mut text = text.replace(SHELL, &format!("#17 = CLOSED_SHELL('', ({}));", members.join(", ")));
    for &face in turned {
        let bound = face + 1;
        let (f_old, b_old) = (format!("#{face} = FACE_SURFACE('', (#{bound}), "), format!("#{bound} = FACE_BOUND('', "));
        let lines: Vec<String> = text
            .lines()
            .map(|l| {
                if l.starts_with(&f_old) || l.starts_with(&b_old) {
                    assert!(l.ends_with(".T.);"), "fixture layout changed: {l}");
                    l.replace(".T.);", ".F.);")
                } else {
                    l.to_owned()
                }
            })
            .collect();
        text = lines.join("\n");
    }
    text
}

/// The entity ids that the one winding note of a read names.
fn wound_faces(text: &str) -> BTreeSet<u64> {
    let read = import_step(&mut SolidcoreKernel::default(), text.as_bytes(), &CancelToken::new())
        .unwrap_or_else(|e| panic!("the box reads: {e}"));
    let wound: Vec<&String> = read.notes.iter().filter(|n| n.contains("wound")).collect();
    assert_eq!(wound.len(), 1, "one winding note: {:?}", read.notes);
    wound[0]
        .split("face #")
        .skip(1)
        .map(|s| {
            let digits: String = s.chars().take_while(char::is_ascii_digit).collect();
            digits.parse::<u64>().unwrap_or_else(|e| panic!("{e}: {}", wound[0]))
        })
        .collect()
}

#[test]
fn the_winding_note_names_the_same_faces_in_every_order() {
    // Three of six faces turned: one connected group split 3 against 3, a
    // tie. The side named must not depend on which face the shell lists
    // first.
    for order in ORDERS {
        let named = wound_faces(&boxed(&[25, 32, 39], order));
        assert_eq!(named, BTreeSet::from([25, 32, 39]), "order {order:?}");
    }
}

#[test]
fn an_outward_mesh_is_the_same_in_every_face_order() {
    let stop = CancelToken::new();
    let volume_of = |text: &str| {
        let mut read = import_step(&mut SolidcoreKernel::default(), text.as_bytes(), &stop)
            .unwrap_or_else(|e| panic!("the box reads: {e}"));
        assert_eq!(read.solids.len(), 1);
        let m = machining_mesh(&read.solids.remove(0), TOL, &stop).unwrap_or_else(|e| panic!("the box meshes: {e}"));
        assert_eq!(m.report.open_sides, 0, "closed");
        m.report.volume
    };
    let good = volume_of(&fixture("box.step"));
    assert!(good > 0.0);
    for turned in [&[][..], &[32][..], &[25, 32, 39][..]] {
        for order in ORDERS {
            let v = volume_of(&boxed(turned, order));
            assert!((v - good).abs() <= good * 1e-9, "turned {turned:?}, order {order:?}: volume {v}, want {good}");
        }
    }
    for order in ORDERS {
        assert_eq!(wound_faces(&boxed(&[32], order)), BTreeSet::from([32]), "order {order:?}");
    }
}

/// sheet_inner_gap.step with a third square: squares A (#69, x 0..10),
/// B (#109, x 10.05..20.05) and C (#209, x 20.10..30.10), cracks A|B and
/// B|C 0.05 mm wide. C is B's entities #70..#109 renumbered by +100 and
/// moved 10.05 mm along x. The open shell lists the squares in `order`.
fn three_squares(order: [u64; 3]) -> String {
    let text = fixture("sheet_gap/sheet_inner_gap.step");
    let shell = "#17 = OPEN_SHELL('', (#69, #109));";
    assert!(text.contains(shell), "fixture layout changed");
    let mut c = Vec::new();
    for l in text.lines() {
        let Some(id) = l.strip_prefix('#').and_then(|r| r.split(' ').next()).and_then(|s| s.parse::<u64>().ok()) else {
            continue;
        };
        if !(70..=109).contains(&id) {
            continue;
        }
        let mut out = String::new();
        let mut rest = l;
        while let Some(at) = rest.find('#') {
            out.push_str(&rest[..=at]);
            rest = &rest[at + 1..];
            let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
            let n: u64 = digits.parse().unwrap_or_else(|e| panic!("{e}: {l}"));
            out.push_str(&(n + 100).to_string());
            rest = &rest[digits.len()..];
        }
        out.push_str(rest);
        c.push(out.replace("(20.05,", "(30.10,").replace("(10.05,", "(20.10,"));
    }
    assert_eq!(c.len(), 40, "square B is #70..#109");
    let members: Vec<String> = order.iter().map(|id| format!("#{id}")).collect();
    let text = text.replace(shell, &format!("#17 = OPEN_SHELL('', ({}));", members.join(", ")));
    let (head, tail) = text.rsplit_once("ENDSEC;").unwrap_or_else(|| panic!("DATA ends"));
    format!("{head}{}\nENDSEC;{tail}", c.join("\n"))
}

/// The squares ('A', 'B', 'C') of the face pairs that the gap note of the
/// sheet names, in the note's order. Each `face k` is placed by the mean x
/// of its triangles' corners, so no record order is assumed.
fn named_pairs(text: &str) -> Vec<[char; 2]> {
    let stop = CancelToken::new();
    let model = import_step_model(&mut SolidcoreKernel::default(), text.as_bytes(), &stop)
        .unwrap_or_else(|e| panic!("the sheet reads: {e}"));
    assert_eq!(model.sheets.len(), 1, "one sheet");
    let m = sheet_mesh(&model.sheets[0].record, TOL, &stop).unwrap_or_else(|e| panic!("the sheet meshes: {e}"));
    assert_eq!(m.report.faces, 3);
    let square = |k: u32| -> char {
        let xs: Vec<f64> = m
            .triangles
            .iter()
            .zip(&m.tri_face)
            .filter(|(_, f)| **f == k)
            .flat_map(|(t, _)| t.iter().map(|&i| m.positions[i as usize][0]))
            .collect();
        assert!(!xs.is_empty(), "face {k} has triangles");
        let mean = xs.iter().sum::<f64>() / xs.len() as f64;
        match mean {
            x if x < 10.0 => 'A',
            x if x < 20.05 => 'B',
            _ => 'C',
        }
    };
    let gap: Vec<&String> = m.report.notes.iter().filter(|n| n.contains("open sides inside the sheet")).collect();
    assert_eq!(gap.len(), 1, "one gap note: {:?}", m.report.notes);
    let mut pairs = Vec::new();
    for part in gap[0].split("face ").skip(1).collect::<Vec<_>>().chunks(2) {
        let [p, q] = part else { panic!("a pair names two faces: {gap:?}") };
        let k = |s: &str| -> u32 {
            let digits: String = s.chars().take_while(char::is_ascii_digit).collect();
            digits.parse::<u32>().unwrap_or_else(|e| panic!("{e}: {gap:?}")) - 1
        };
        let mut pair = [square(k(p)), square(k(q))];
        pair.sort_unstable();
        pairs.push(pair);
    }
    pairs
}

#[test]
fn the_first_gap_named_is_the_same_in_every_order() {
    for order in [[69, 109, 209], [209, 109, 69], [109, 209, 69]] {
        let pairs = named_pairs(&three_squares(order));
        assert_eq!(pairs.len(), 2, "two cracks, order {order:?}: {pairs:?}");
        assert_eq!(pairs[0], ['A', 'B'], "the first crack named, order {order:?}: {pairs:?}");
        assert_eq!(pairs[1], ['B', 'C'], "order {order:?}: {pairs:?}");
    }
}
