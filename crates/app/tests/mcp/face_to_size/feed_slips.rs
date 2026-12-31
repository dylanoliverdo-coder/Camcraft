//! #9636: a slip in the row of a tool that is put right again: F1500 in the place of F150,
//! and two changes of a row that does not run. By an edit, and by an import that updates or
//! replaces the tool. Posted with Fanuc.
//!
//! Provenance: our own fixture; no vendor material consulted.
//!
//! Gate map: in the `mcp` suite, under face_to_size (crates/app/tests/mcp.rs);
//! covers app::open_feeds, app::commands (ChangeTool, ImportTools).

use serde_json::{json, Value};

use super::feed_doors::{file, import, stainless};
use super::chain::{face, in_mild_steel, posted, rows, to};
use super::{Client, CUTTER};

const DOORS: [&str; 3] = ["edit", "update", "replace"];

/// The tool gets the numbers of `patch` through `door`.
fn change(c: &mut Client, door: &str, patch: Value) {
    if door == "edit" {
        c.ok("edit_tool", patch);
    } else {
        import(c, "slip", patch, door);
    }
}

/// The feed of the one operation.
fn feed(c: &mut Client) -> f64 {
    let ops = c.ops();
    let kind = ops[0]["params"].as_object().and_then(|p| p.values().next()).expect("the parameters");
    kind["feed"].as_f64().expect("a feed")
}

/// The cutting and plunge feeds of the program, the lower one first, after its speed.
fn words(c: &mut Client) -> (String, Vec<f64>) {
    let words = posted(c, "slip-post");
    c.ok("undo", json!({})); // the paths
    let mut feeds: Vec<f64> = words.iter().filter_map(|w| w.strip_prefix('F')?.trim_end_matches('.').parse().ok()).collect();
    feeds.sort_by(f64::total_cmp);
    (words[0].clone(), feeds)
}

#[test]
fn a_row_that_goes_above_1200_and_back_gives_its_feed_again() {
    let depth = json!({ "bottom_z": { "reference": "top_of_stock", "offset": -3.0 }, "top_z": { "reference": "top_of_stock", "offset": 0.0 } });
    let cut = json!({ "cut_z": { "reference": "top_of_stock", "offset": -1.0 } });
    for door in DOORS {
        // The other operations store the feed of the row, as before, and run at most a quarter of it
        // to plunge.
        for (kind, params, slip, plunge) in [("", json!({}), 1200.0, 37.0), ("Face", cut.clone(), 150.0, 37.0), ("2D Contour", depth.clone(), 150.0, 37.0), ("2D Pocket", depth.clone(), 150.0, 37.0)] {
            let mut right_words = vec![plunge, 150.0];
            right_words.sort_by(f64::total_cmp);
            let mut c = in_mild_steel();
            if kind.is_empty() {
                face(&mut c, json!({}));
            } else {
                c.ok("add_operation", json!({ "kind": kind, "tool": CUTTER, "source": "stock", "name": "OP", "params": params }));
            }
            assert_eq!(feed(&mut c), 150.0, "{door} {kind}");
            let made = file(&mut c, "slip-made");
            change(&mut c, door, rows(CUTTER, 1500.0));
            assert_eq!(feed(&mut c), slip, "{door} {kind}: the slip");
            let slipped = file(&mut c, "slip-slipped");
            change(&mut c, door, rows(CUTTER, 150.0));
            let right = file(&mut c, "slip-right");
            assert_eq!(words(&mut c), ("S2000".to_owned(), right_words.clone()), "{door} {kind}");
            c.ok("undo", json!({}));
            assert_eq!(file(&mut c, "slip-undo"), slipped, "{door} {kind}: undo");
            c.ok("undo", json!({}));
            assert_eq!(file(&mut c, "slip-undo"), made, "{door} {kind}: undo of both");
            c.ok("redo", json!({}));
            c.ok("redo", json!({}));
            assert_eq!(file(&mut c, "slip-redo"), right, "{door} {kind}: redo");
            assert_eq!(words(&mut c), ("S2000".to_owned(), right_words.clone()), "{door} {kind}: after redo");
        }
    }
}

#[test]
fn two_changes_of_a_row_that_does_not_run_and_a_lower_row_give_their_feeds() {
    for door in DOORS {
        let mut c = in_mild_steel();
        change(&mut c, door, stainless(80.0));
        to(&mut c, "stainless_304");
        face(&mut c, json!({}));
        assert_eq!(words(&mut c), ("S1500".to_owned(), vec![20.0, 80.0]), "{door}");
        to(&mut c, "brass");
        change(&mut c, door, stainless(100.0));
        change(&mut c, door, stainless(50.0));
        to(&mut c, "stainless_304");
        assert_eq!(words(&mut c), ("S1500".to_owned(), vec![12.0, 50.0]), "{door}");

        let mut c = in_mild_steel();
        face(&mut c, json!({}));
        change(&mut c, door, rows(CUTTER, 60.0));
        assert_eq!(words(&mut c), ("S2000".to_owned(), vec![15.0, 60.0]), "{door}: the lower row");
        to(&mut c, "stainless_304");
        assert_eq!(words(&mut c), ("S1500".to_owned(), vec![20.0, 80.0]), "{door}: and stainless");
    }
}

/// The row for mild steel goes to 1400 and then to 149. What runs, and is posted, is 150, then 1200
/// (the stored number is the limit) and then 149. The undo of the two edits gives 150 again.
#[test]
fn a_row_of_1400_runs_at_the_stored_number_and_149_as_it_is() {
    for door in DOORS {
        let mut c = in_mild_steel();
        face(&mut c, json!({}));
        let runs = |c: &mut Client, want: f64, plunge: f64| {
            assert_eq!((feed(c), words(c)), (want, ("S2000".to_owned(), vec![plunge, want])), "{door}");
        };
        runs(&mut c, 150.0, 37.0);
        for (row, want, plunge) in [(1400.0, 1200.0, 300.0), (149.0, 149.0, 37.0)] {
            change(&mut c, door, rows(CUTTER, row));
            runs(&mut c, want, plunge);
        }
        c.ok("undo", json!({}));
        runs(&mut c, 1200.0, 300.0);
        c.ok("undo", json!({}));
        runs(&mut c, 150.0, 37.0);
    }
}
