//! The way round that a B table takes to a pose under an A head (#9841), through MCP: the
//! job of #9778 turns the table from B0 to B180 between its passes. The posted turn takes the
//! bar over the line of the table, and the other way takes it under the line.
//! Provenance: our own bar and clamps; the shipped tilt-head file with its B put under the part.
//!
//! Gate map: covers app::fixture_table_head, app::fixture_struck, app::fixture_struck_text,
//! app::operation (tilted_retract).

use super::super::tmp_dir;
use super::fixture_fixed::{table_head_job_on, write_box};
use serde_json::json;

/// The work zero stands 60 mm in +X from the line of the table.
const FROM_PIVOT: [f64; 3] = [60.0, 0.0, 0.0];
/// The table turns in one rapid at X30 Y-16, the tool level along -Y: the tip runs on a 90 mm
/// circle about the line at X-60. At B-90 it stands under the line, and its holder in this
/// clamp. Each other pose of the job, posted or in the frame of the part, is clear of it.
const LOW: ([f64; 3], [f64; 3]) = ([-65.0, -90.0, -95.0], [-55.0, -75.0, -85.0]);

/// What the B table states, and if the post is held. A stated `rollover` decides. Without
/// one, a travel of 0 to 359.999 is the display of an axis that wraps, and one of 0 to 200
/// has no room for the other way.
const ROWS: [(Option<bool>, [f64; 2], bool); 8] = [
    (None, [-360.0, 360.0], true),
    (Some(true), [-360.0, 360.0], true),
    (Some(false), [-360.0, 360.0], false),
    (None, [0.0, 359.999], true),
    (Some(true), [0.0, 359.999], true),
    (Some(false), [0.0, 359.999], false),
    (None, [0.0, 200.0], false),
    (Some(true), [0.0, 200.0], true),
];

/// The job ends at B180 with the head at 81 degrees, the tip at X-150 on the machine and the tool
/// along +Y. This bar is over the tool there, past the reach of each move of the job. Only the
/// way up that the post writes (#9847) goes to it.
const OVER: ([f64; 3], [f64; 3]) = ([-155.0, 60.0, 400.0], [-145.0, 80.0, 420.0]);

/// The other way round of the table (#9841) and the way up of the tilted head (#9847) are two
/// laws. Each one speaks alone, and in one job the two of them do.
#[test]
fn the_other_way_round_and_the_way_up_are_each_judged() {
    for (rollover, bar_over) in [(None, true), (None, false), (Some(false), true), (Some(false), false)] {
        let row = format!("rollover {rollover:?}, bar over the tool {bar_over}");
        let dir = tmp_dir(&format!("fixture_table_way_up_{}_{bar_over}", rollover.is_none()));
        let mut c = table_head_job_on(&dir, None, LOW, FROM_PIVOT, (rollover, [-360.0, 360.0]));
        if bar_over {
            let stl = dir.join("over.stl");
            write_box(&stl, OVER.0, OVER.1);
            c.ok("import_model", json!({ "path": stl.display().to_string() }));
            c.ok("add_fixture", json!({ "model": "over" }));
            c.ok("set_fixture_fixed", json!({ "name": "over", "fixed": true }));
            c.ok("generate", json!({ "name": "R1" }));
        }
        let other_way = rollover.is_none();
        let struck = c.ok("get_fixture_findings", json!({}));
        assert_eq!(struck["findings"] != json!([]), other_way, "{row}: the moves of the path: {struck}");
        let verify = c.ok("verify", json!({}));
        let rows = verify["findings"].as_array().expect("findings");
        let up: Vec<_> = rows.iter().filter(|f| f["kind"] == json!("tilted_retract")).collect();
        assert_eq!(up.len(), usize::from(bar_over), "{row}: {up:?}");
        for f in up {
            let text = f["message"].as_str().unwrap_or_default();
            assert!(f["blocks_post"] == json!(true) && text.contains("at 81.") && text.contains("strikes a fixture"), "{row}: {f}");
        }
        let nc = dir.join("out.nc");
        let (err, why) = c.call("post", json!({ "output": nc.display().to_string(), "post": "Fanuc" }));
        assert_eq!((err, nc.exists()), (other_way || bar_over, !(other_way || bar_over)), "{row}: {why}");
        let why = why.to_string();
        // The post names the first law that holds it; `verify` above has the two.
        assert_eq!(why.contains("on the other way round of table B"), other_way, "{row}: {why}");
        assert_eq!(why.contains("goes straight up"), bar_over && !other_way, "{row}: {why}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn a_clamp_on_the_other_way_of_the_table_is_struck_unless_rollover_is_false() {
    for (row, (rollover, travel, held)) in ROWS.into_iter().enumerate() {
        let dir = tmp_dir(&format!("fixture_table_way_{row}"));
        let mut c = table_head_job_on(&dir, None, LOW, FROM_PIVOT, (rollover, travel));
        let findings = c.ok("get_fixture_findings", json!({}));
        assert_eq!(findings["judged"], json!(true), "{findings}");
        assert_eq!(findings["findings"] != json!([]), held, "{rollover:?} {travel:?}: {findings}");
        let nc = dir.join("out.nc");
        let (err, why) = c.call("post", json!({ "output": nc.display().to_string(), "post": "Fanuc" }));
        assert_eq!(err, held, "{rollover:?} {travel:?}: {why}");
        assert_eq!(nc.exists(), !held, "a refused post writes nothing");
        if held {
            let why = why.to_string();
            assert!(why.contains("strikes a fixture (clamp"), "{why}");
            assert!(why.contains("on the other way round of table B") && why.contains("rollover false"), "{why}");
        } else {
            assert!(std::fs::read_to_string(&nc).expect("nc").contains("B180"), "the job turns the table");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
