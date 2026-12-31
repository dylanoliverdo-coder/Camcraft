//! #6374 (S3): a STEP import scans its final meshes once for modeled internal
//! threads. The public plate model holds two M8x1.25 threads, cut by a
//! counterbore, so each is class B2 ("cut by another feature") in this
//! version. A file with two solids gives each find the facet offset of its
//! solid; a file that needs a budget retry gives finds for the final mesh;
//! a sheet is named "not checked", never "no threads"; the facets are the
//! kernel's own whether the scan runs or not.
//! Provenance: our own tests; the plate is `testdata/models/plate/`, the
//! second solid is the same file with its points moved.
//!
//! Gate map (#6374): covers camcraft_geometry::step (threads),
//! camcraft_geometry::thread_scan.

#![cfg(not(target_arch = "wasm32"))]

use std::path::Path;
use std::sync::LazyLock;

use camcraft_geometry::geometry::Point3;
use camcraft_geometry::step::{self, StepMesh};
use camcraft_geometry::thread_scan::{FoundThread, ScanHand, ScanState};

const BUDGET: usize = 30_000_000;
const CHORD: f64 = 0.005;

fn root(rel: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models").join(rel)
}

fn plate_text() -> String {
    std::fs::read_to_string(root("plate/interface_plate_y.step")).expect("the plate model")
}

/// The plate with a second copy of every entity, its numbers moved by
/// `OFFSET` and its points moved by `dx` in X: a file with two solids.
fn two_solids(text: &str, dx: f64) -> String {
    const OFFSET: u64 = 100_000;
    let data_at = text.find("\nDATA;\n").expect("DATA section") + "\nDATA;\n".len();
    let end_at = text.rfind("ENDSEC;").expect("end of DATA");
    let (head, data, tail) = (&text[..data_at], &text[data_at..end_at], &text[end_at..]);
    // Every `#n` outside a string moves by OFFSET.
    let mut copy = String::with_capacity(data.len() + data.len() / 8);
    let mut in_string = false;
    let mut chars = data.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\'' => {
                in_string = !in_string;
                copy.push(c);
            }
            '#' if !in_string => {
                let mut digits = String::new();
                while let Some(d) = chars.next_if(char::is_ascii_digit) {
                    digits.push(d);
                }
                let n: u64 = digits.parse().expect("an entity number");
                copy.push_str(&format!("#{}", n + OFFSET));
            }
            _ => copy.push(c),
        }
    }
    // Every point moves by dx in X: `CARTESIAN_POINT('name',(x,y,z))`.
    let mut moved = String::with_capacity(copy.len());
    let mut rest = copy.as_str();
    while let Some(at) = rest.find("CARTESIAN_POINT(") {
        let (before, after) = rest.split_at(at);
        moved.push_str(before);
        let open = after.find(",(").expect("the coordinates") + 2;
        let close = after[open..].find(')').expect("the end of the coordinates") + open;
        let mut xyz: Vec<String> = after[open..close].split(',').map(str::to_owned).collect();
        let x: f64 = xyz[0].trim().parse().expect("x");
        xyz[0] = format!("{:?}", x + dx);
        moved.push_str(&after[..open]);
        moved.push_str(&xyz.join(","));
        rest = &after[close..];
    }
    moved.push_str(rest);
    format!("{head}{data}{moved}{tail}")
}

fn parse(text: &str, budget: usize) -> StepMesh {
    step::parse_open(text.as_bytes(), budget, CHORD).expect("the file imports")
}

/// The plate with the wide budget, read once for the tests that only look at it.
static PLATE: LazyLock<StepMesh> = LazyLock::new(|| parse(&plate_text(), BUDGET));

/// The distance of `p` from the axis line, and its place along the axis.
fn about_axis(f: &FoundThread, p: Point3) -> (f64, f64) {
    let (o, u) = (f.axis_origin, f.axis_dir);
    let d = [p.x - o[0], p.y - o[1], p.z - o[2]];
    let along = d[0] * u[0] + d[1] * u[1] + d[2] * u[2];
    let r2 = d.iter().map(|c| c * c).sum::<f64>() - along * along;
    (r2.max(0.0).sqrt(), along)
}

/// Every vertex of every facet in `ranges` lies in the crest-root band of
/// the find and inside its extent: the ranges are really its thread faces.
fn assert_on_the_thread(read: &StepMesh, f: &FoundThread) {
    let (r_lo, r_hi) = (f.minor_mm / 2.0 - 0.05, f.major_mm / 2.0 + 0.05);
    let count: usize = f.thread_facets.iter().map(|r| r.len()).sum();
    assert!(count > 100, "a thread has many facets: {count}");
    for r in &f.thread_facets {
        for t in r.clone() {
            let tri = read.mesh.facets[t];
            for p in [tri.a, tri.b, tri.c] {
                let (radius, along) = about_axis(f, p);
                assert!((r_lo..=r_hi).contains(&radius), "facet {t} is {radius} from the axis, not in {r_lo}..{r_hi}");
                assert!((f.bottom - 0.05..=f.top + 0.05).contains(&along), "facet {t} is at {along}, not in {}..{}", f.bottom, f.top);
            }
        }
    }
}

#[test]
fn the_plate_gives_two_m8x1_25_finds_cut_by_a_counterbore() {
    let read = &*PLATE;
    let scan = read.threads.as_ref().expect("a STEP import is scanned");
    assert_eq!(scan.state, ScanState::Complete, "{:?}", read.notes);
    assert_eq!(scan.assumed_mm, None, "the file states its unit");
    assert_eq!(scan.finds.len(), 2, "{:?}", scan.finds);
    for (f, want_x) in scan.finds.iter().zip([6.06, 38.06]) {
        assert_eq!(f.solid, 0);
        assert!((f.axis_origin[0] - want_x).abs() < 0.01, "x {}", f.axis_origin[0]);
        assert!((f.axis_origin[1] - 131.0).abs() < 0.01, "y {}", f.axis_origin[1]);
        assert!(f.axis_dir[2].abs() > 0.999, "the axis is Z: {:?}", f.axis_dir);
        assert!((f.major_mm - 8.17).abs() < 0.02 && (f.minor_mm - 6.78).abs() < 0.02, "{} {}", f.major_mm, f.minor_mm);
        assert!((f.pitch_mm.expect("a helix") - 1.25).abs() < 0.005, "{:?}", f.pitch_mm);
        assert_eq!(f.starts, 1);
        assert_eq!(f.hand, Some(ScanHand::Right));
        assert!((f.top - f.bottom - 15.0).abs() < 0.05, "15 mm deep: {}..{}", f.bottom, f.top);
        // The counterbore end reads as a general face, so the detector does not call it a through thread.
        assert!(!f.through);
        assert!(f.ends.contains(&"general face".to_owned()) && f.ends.contains(&"open".to_owned()), "{:?}", f.ends);
        // The counterbore cuts the thread root: class B2, no bore can be built.
        assert_eq!(f.not_replaceable.as_deref(), Some("cut by another feature"), "{:?}", f.causes);
        assert!(f.causes.contains(&"not full circle".to_owned()), "{:?}", f.causes);
        assert_on_the_thread(read, f);
        assert!(!f.end_facets.is_empty());
    }
    let (a, b) = (&scan.finds[0], &scan.finds[1]);
    let overlap = a.thread_facets.iter().any(|x| b.thread_facets.iter().any(|y| x.start < y.end && y.start < x.end));
    assert!(!overlap, "two threads share no facet");
}

#[test]
fn the_facets_are_the_kernels_own_with_the_scan_or_without_it() {
    use camcraft_kernel::machining_mesh::machining_mesh;
    use camcraft_kernel::solidcore_impl::SolidcoreKernel;
    use camcraft_kernel::solidcore_step::import_step_model_assuming;
    let text = plate_text();
    let read = &*PLATE;
    let stop = camcraft_kernel::CancelToken::new();
    let import = import_step_model_assuming(&mut SolidcoreKernel::default(), text.as_bytes(), &stop, None).expect("the kernel reads it");
    assert_eq!(import.solids.len(), 1);
    let kernel = machining_mesh(&import.solids[0], read.chord_mm, &stop).expect("the kernel meshes it");
    assert_eq!(read.mesh.facets.len(), kernel.triangles.len());
    for (t, [a, b, c]) in kernel.triangles.iter().enumerate() {
        let tri = read.mesh.facets[t];
        for (p, i) in [(tri.a, a), (tri.b, b), (tri.c, c)] {
            let k = kernel.positions[*i as usize];
            assert_eq!([p.x.to_bits(), p.y.to_bits(), p.z.to_bits()], [k[0].to_bits(), k[1].to_bits(), k[2].to_bits()], "facet {t}");
        }
    }
}

#[test]
fn a_file_with_two_solids_gives_each_find_the_facet_offset_of_its_solid() {
    let text = two_solids(&plate_text(), 100.0);
    let read = parse(&text, BUDGET);
    let scan = read.threads.as_ref().expect("scanned");
    assert_eq!(scan.state, ScanState::Complete, "{:?}", read.notes);
    assert_eq!(read.mesh.solid_ranges().len(), 2, "two solids");
    let solids: Vec<usize> = scan.finds.iter().map(|f| f.solid).collect();
    assert_eq!(solids, [0, 0, 1, 1], "{:?}", scan.finds.iter().map(|f| (f.solid, f.axis_origin)).collect::<Vec<_>>());
    let first = read.mesh.solid_ranges()[0].clone();
    for f in &scan.finds {
        let moved = f.axis_origin[0] > 90.0;
        assert_eq!(moved, f.solid == 1, "the second solid is the moved one: {:?}", f.axis_origin);
        // The ranges of the second solid lie past the facets of the first.
        let all: Vec<_> = f.thread_facets.iter().chain(&f.end_facets).collect();
        assert!(all.iter().all(|r| (r.start >= first.end) == (f.solid == 1) && (r.end <= first.end) == (f.solid == 0)), "{all:?} against {first:?}");
        assert_on_the_thread(&read, f);
    }
}

#[test]
fn a_file_that_needs_a_budget_retry_gives_finds_for_the_final_mesh() {
    let text = plate_text();
    let fine = &*PLATE;
    let budget = fine.mesh.facets.len() * 2 / 3;
    let read = parse(&text, budget);
    assert!(read.chord_mm > fine.chord_mm, "the retry made the chord coarser: {} then {}", fine.chord_mm, read.chord_mm);
    assert!(read.mesh.facets.len() <= budget, "{} facets over the budget {budget}", read.mesh.facets.len());
    let scan = read.threads.as_ref().expect("scanned");
    assert_eq!(scan.state, ScanState::Complete, "{:?}", read.notes);
    assert_eq!(scan.finds.len(), 2, "the threads are found on the final mesh");
    for f in &scan.finds {
        // The ranges index the final mesh, not the discarded first one.
        assert!(f.thread_facets.iter().chain(&f.end_facets).all(|r| r.end <= read.mesh.facets.len()));
        assert_on_the_thread(&read, f);
    }
}

#[test]
fn a_sheet_is_not_checked_and_the_import_says_so_once() {
    let bytes = std::fs::read(root("sheet_gap/sheet_inner_gap.step")).expect("the sheet");
    let read = step::parse_open(&bytes, BUDGET, CHORD).expect("the sheet lands");
    let scan = read.threads.as_ref().expect("scanned");
    match &scan.state {
        ScanState::NotChecked(why) => assert!(why.contains("sheet"), "{why}"),
        ScanState::Complete => panic!("a sheet is never complete"),
    }
    assert!(scan.finds.is_empty());
    let notes: Vec<&String> = read.notes.iter().filter(|n| n.contains("modeled threads were not checked")).collect();
    assert_eq!(notes.len(), 1, "{:?}", read.notes);
}

#[test]
fn a_solid_with_no_thread_is_complete_with_no_finds() {
    let bytes = std::fs::read(root("box.step")).expect("the box");
    let read = step::parse_open(&bytes, BUDGET, CHORD).expect("the box imports");
    let scan = read.threads.as_ref().expect("scanned");
    assert_eq!(scan.state, ScanState::Complete);
    assert!(scan.finds.is_empty());
    assert!(read.notes.iter().all(|n| !n.contains("modeled threads")), "{:?}", read.notes);
}
