//! #4590: the sheet job report's pierce law and its writers. The pierce
//! counts of the recorded plasma, waterjet and router paths are exact;
//! the writers give the same bytes for the same report, quote CSV by
//! RFC 4180, escape HTML text, and keep the JSON keys in their order.
//! A stale path is marked stale in each format, never "yes".
//! Provenance: our own tests over our own report model; the recorded
//! paths are this repo's goldens.
//! Gate map: covers cl::sheet_report, cl::sheet_report_write.

use std::collections::BTreeMap;

use camcraft_cl::cl::sheet_report::{pierce_count, NestPart, NestSummary, SheetOp, SheetReport, SheetStock};
use camcraft_cl::cl::sheet_report_write::{to_csv, to_html, to_json};
use camcraft_cl::cl::text::from_text;
use camcraft_cl::cl::{MoveKind, PathBuilder, Toolpath};
use camcraft_cl::geometry::Point3;

const PLASMA: &str = include_str!("../../app/tests/golden/plasma_plate_with_holes.cl");
const WATERJET: &str = include_str!("../../app/tests/golden/waterjet_tabbed_plate_with_holes.cl");
const ROUTER: &str = include_str!("../../app/tests/golden/contour_plate_with_hole.cl");

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

/// The move lines of a recorded path: (word, z in the file's units).
/// The START line reads as a rapid: it is where the machine stands, so
/// the first move's descent is seen as one.
fn move_lines(text: &str) -> Vec<(&str, i64)> {
    text.lines()
        .filter_map(|l| {
            let mut w = l.split_whitespace();
            let word = match w.next()? {
                "START" => "Rapid",
                word @ ("Rapid" | "Feed" | "Plunge" | "Arc") => word,
                _ => return None,
            };
            let z = w.nth(2)?.parse().ok()?;
            Some((word, z))
        })
        .collect()
}

#[test]
fn a_router_path_counts_one_entry_per_plunge_after_a_rapid_and_none_for_depth_passes() {
    let mut b = PathBuilder::new(p(0.0, 0.0, 10.0));
    // Entry 1: plunge, two depth passes without leaving the cut.
    b.push(MoveKind::Rapid, p(0.0, 0.0, 2.0), None);
    b.push(MoveKind::Plunge, p(0.0, 0.0, -1.0), Some(300.0));
    b.push(MoveKind::Feed, p(50.0, 0.0, -1.0), Some(1000.0));
    b.push(MoveKind::Plunge, p(50.0, 0.0, -2.0), Some(300.0));
    b.push(MoveKind::Feed, p(0.0, 0.0, -2.0), Some(1000.0));
    // Entry 2 after a retract.
    b.push(MoveKind::Rapid, p(0.0, 0.0, 10.0), None);
    b.push(MoveKind::Rapid, p(80.0, 0.0, 10.0), None);
    b.push(MoveKind::Plunge, p(80.0, 0.0, -1.0), Some(300.0));
    b.push(MoveKind::Feed, p(90.0, 0.0, -1.0), Some(1000.0));
    assert_eq!(pierce_count(&b.finish()), 2);
    assert_eq!(pierce_count(&Toolpath::new(Vec::new())), 0, "an empty path has no pierce");
}

#[test]
fn a_path_that_starts_with_a_cut_counts_that_start() {
    let mut b = PathBuilder::new(p(0.0, 0.0, 0.0));
    b.push(MoveKind::Feed, p(10.0, 0.0, 0.0), Some(500.0));
    b.push(MoveKind::Rapid, p(20.0, 0.0, 0.0), None);
    b.push(MoveKind::Feed, p(30.0, 0.0, 0.0), Some(500.0));
    assert_eq!(pierce_count(&b.finish()), 2, "the start, and the cut after the rapid gap");
}

#[test]
fn the_recorded_plasma_path_counts_its_torch_spans() {
    let path = from_text(PLASMA).expect("the plasma golden reads");
    let torches = PLASMA.lines().filter(|l| l.starts_with("; TORCH ON ")).count();
    assert_eq!(torches, 5, "the golden fires the torch five times");
    assert_eq!(pierce_count(&path), torches);
}

#[test]
fn the_recorded_waterjet_path_counts_each_descent_to_the_cut_plane() {
    let path = from_text(WATERJET).expect("the waterjet golden reads");
    // The waterjet's own reading (its generator tests): each rapid that
    // comes down to the cut plane and is followed by a lit move.
    let lines = move_lines(WATERJET);
    let descents = lines
        .windows(3)
        .filter(|w| w[0].0 == "Rapid" && w[1].0 == "Rapid" && w[1].1 < w[0].1 && w[2].0 != "Rapid")
        .count();
    assert!(descents >= 3, "the plate, its holes and its tab gaps: {descents}");
    assert_eq!(pierce_count(&path), descents);
}

#[test]
fn the_recorded_router_contour_counts_each_entry() {
    let path = from_text(ROUTER).expect("the contour golden reads");
    let lines = move_lines(ROUTER);
    let entries = lines.windows(2).filter(|w| w[0].0 == "Rapid" && w[1].0 != "Rapid").count();
    assert!(entries >= 1, "the contour enters the material");
    assert_eq!(pierce_count(&path), entries);
}

fn report() -> SheetReport {
    SheetReport {
        setup: "Sheet, 1".to_owned(),
        stock: Some(SheetStock { length: 1200.0, width: 600.0, thickness: 6.0, material: Some("Mild steel".to_owned()), source: "sheet job" }),
        nest: Some(NestSummary {
            sheet_count: 1,
            utilization_pct: 61.234,
            parts: vec![NestPart { name: "Bracket \"A\"".to_owned(), requested: 4, placed: 3 }],
        }),
        ops: vec![
            SheetOp { name: "Plasma1".to_owned(), kind: "Plasma Profile".to_owned(), tool: "Torch".to_owned(), generated: true, stale: false, pierces: 5, pierce_s: 0.5, cut_mm: 1234.5678, rapid_mm: 432.1, motion_s: 120.04 },
            SheetOp { name: "Cut <2>".to_owned(), kind: "Plasma Profile".to_owned(), tool: "Torch".to_owned(), ..SheetOp::default() },
        ],
    }
}

#[test]
fn the_totals_add_the_pierce_delays_to_the_motion_time() {
    let t = report().totals();
    assert_eq!(t.pierces, 5);
    assert!((t.delay_s - 2.5).abs() < 1e-12, "five pierces of 0.5 s");
    assert!((t.cycle_s - 122.54).abs() < 1e-9, "motion 120.04 s plus 2.5 s");
    assert_eq!(report().not_generated(), ["Cut <2>"]);
}

#[test]
fn the_csv_quotes_by_rfc_4180_and_gives_the_same_bytes_twice() {
    let csv = to_csv(&report());
    assert_eq!(csv, to_csv(&report()), "deterministic");
    assert!(csv.starts_with("Field,Value\r\nSetup,\"Sheet, 1\"\r\n"), "{csv}");
    assert!(csv.contains("\r\nMaterial use %,61.23\r\n"), "{csv}");
    assert!(csv.contains("\r\nPlasma1,Plasma Profile,Torch,yes,5,1234.568,432.100,120.0,2.5,122.5\r\n"), "{csv}");
    assert!(csv.contains("\r\nCut <2>,Plasma Profile,Torch,no,0,0.000,0.000,0.0,0.0,0.0\r\n"), "{csv}");
    assert!(csv.contains("\r\nTotal,,,,5,1234.568,432.100,120.0,2.5,122.5\r\n"), "{csv}");
    assert!(csv.ends_with("Part,Requested,Placed\r\n\"Bracket \"\"A\"\"\",4,3\r\n"), "{csv}");
}

#[test]
fn the_json_keeps_its_key_order_and_escapes_strings() {
    let json = to_json(&report());
    assert_eq!(json, to_json(&report()), "deterministic");
    let keys = ["\"setup\"", "\"sheet\"", "\"nest\"", "\"operations\"", "\"totals\""];
    let at: Vec<usize> = keys.iter().map(|k| json.find(k).unwrap_or(usize::MAX)).collect();
    assert!(at.windows(2).all(|w| w[0] < w[1]), "keys in order: {json}");
    assert!(json.contains("\"name\": \"Bracket \\\"A\\\"\""), "{json}");
    assert!(json.contains("\"totals\": {\"pierces\": 5, \"cut_mm\": 1234.568, \"rapid_mm\": 432.100, \"motion_s\": 120.0, \"delay_s\": 2.5, \"cycle_s\": 122.5}"), "{json}");
    let empty = to_json(&SheetReport { setup: "S".to_owned(), ..SheetReport::default() });
    assert!(empty.contains("\"sheet\": null") && empty.contains("\"nest\": null") && empty.contains("\"operations\": [],"), "{empty}");
}

#[test]
fn the_html_is_one_page_with_escaped_text_and_no_script() {
    let html = to_html(&report());
    assert_eq!(html, to_html(&report()), "deterministic");
    assert!(html.starts_with("<!doctype html>"));
    assert!(html.contains("<td>Cut &lt;2&gt;</td>"), "escaped: {html}");
    assert!(html.contains("<p>Not generated, counted as zero: Cut &lt;2&gt;.</p>"), "{html}");
    assert!(!html.contains("<script") && !html.contains("src=") && !html.contains("href="), "self-contained");
}

#[test]
fn a_stale_path_is_marked_stale_in_every_format_and_still_counted() {
    let mut r = report();
    r.ops[0].stale = true;
    assert_eq!(r.stale(), ["Plasma1"]);
    assert_eq!(r.totals().pierces, 5, "a stale path is counted, as the tool list counts it");
    let csv = to_csv(&r);
    assert!(csv.contains("\r\nPlasma1,Plasma Profile,Torch,stale,5,"), "{csv}");
    assert!(csv.contains("\r\nStale paths,Plasma1\r\n"), "{csv}");
    assert!(!to_csv(&report()).contains("Stale paths"), "no stale row when none is stale");
    let json = to_json(&r);
    assert!(json.contains("\"name\": \"Plasma1\", \"kind\": \"Plasma Profile\", \"tool\": \"Torch\", \"generated\": true, \"stale\": true,"), "{json}");
    let html = to_html(&r);
    assert!(html.contains("<td>stale</td>") && html.contains("<p>Stale, the numbers are those of the path before the last edit: Plasma1."), "{html}");
    // A row with no path is "no", whatever its stale flag says.
    r.ops[1].stale = true;
    assert_eq!(r.stale(), ["Plasma1"]);
    assert!(to_csv(&r).contains("\r\nCut <2>,Plasma Profile,Torch,no,"));
}

#[test]
fn a_nest_summary_joins_the_requested_and_placed_counts_by_name() {
    let report = camcraft_geometry::nesting::NestReport {
        sheet_count: 2,
        sheets: Vec::new(),
        total_requested: 5,
        total_placed: 4,
        requested_counts: BTreeMap::from([("A".to_owned(), 3), ("B".to_owned(), 2)]),
        placed_counts: BTreeMap::from([("A".to_owned(), 3), ("B".to_owned(), 1)]),
        overall_utilization_pct: 48.5,
        unplaced: Vec::new(),
    };
    let n = NestSummary::of(&report);
    assert_eq!(n.sheet_count, 2);
    assert_eq!(n.utilization_pct, 48.5);
    assert_eq!(
        n.parts,
        vec![NestPart { name: "A".to_owned(), requested: 3, placed: 3 }, NestPart { name: "B".to_owned(), requested: 2, placed: 1 }]
    );
}
