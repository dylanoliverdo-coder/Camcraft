//! #9497: an operation whose feed nobody gave, on a tool (or a row in force) that states under F10. It does not
//! post until the user types the feed and the plunge feed: the start value is far over the feed of the tool, and a post can round
//! so low a feed to zero or over a limit. From the typed feeds on, the checks are those of each operation.
//!
//! Provenance: our own fixture; no vendor material consulted.
//!
//! Gate map: in the `mcp` suite, under face_to_size (crates/app/tests/mcp.rs);
//! covers app::open_feeds (held), app::chip_pair, app::operation::recipe (warning).

use camcraft_app::chip_pair;
use camcraft_app::commands::{ApplyCuttingData, ChangeTool, EditOperationParams, GenerateOperation, History, LoadMachine, SelectPost, SetStockMaterial, SetUnits};
use camcraft_app::machine::{self, AxisLimits, Machine};
use camcraft_app::open_feeds::{OpenFeeds, pair};
use camcraft_app::operation::{KindInfo, recipe, seed_params};
use camcraft_app::posting::{self, BUILTINS};
use camcraft_app::schema::PostRef;
use camcraft_app::tool_cutting_rows::CuttingRow;
use camcraft_app::tools::{Tool, WorkMaterial};
use camcraft_app::units::Unit;
use camcraft_app::world::new_world;
use camcraft_app::{cutting_rows, open_feeds, project};
use serde_json::{Value, json};

use super::Client;
use super::new_operations::{Doc, STEEL, index, tool};

const OF_THE_TOOL: &str = "Op: the tool T states F5, under F10, so CamCraft does not choose the feed by itself - type the feed and the plunge feed of the operation";
const OF_THE_ROW: &str = "Op: the Mild steel row of the tool T states F5, under F10, so CamCraft does not choose the feed by itself - type the feed and the plunge feed of the operation";
const WHY: &str = "so CamCraft does not choose the feed by itself";

/// A pocket whose feeds nobody gave, on a tool of `feed`, on a machine with `limit` on each axis, for `post`.
fn job(feed: f64, unit: Unit, limit: f64, post: &str, edit: &Value) -> Doc {
    let mut d = Doc::new(tool(4000.0, feed, &[]), None);
    let axis = |name: &str| AxisLimits { name: name.into(), feed: Some(limit), ..Default::default() };
    let machine = Machine { model: "M".into(), kind: Some("mill".into()), safe_retract_z: Some(0.0), axes: ["X", "Y", "Z"].map(axis).to_vec(), ..Default::default() };
    let machine = if post == "Heidenhain Klartext" { Machine { axes: machine.axes, ..of_klartext() } } else { machine };
    d.h.execute(&d.w, LoadMachine::new(&d.w, "m.mch".into(), Some(machine)).expect("machine"));
    // Fanuc is the post of a new document.
    if post != "Fanuc" {
        d.h.execute(&d.w, SelectPost::new(&d.w, PostRef::Named(post.into())).expect("post"));
    }
    if unit == Unit::Inches {
        d.h.execute(&d.w, SetUnits::new(&d.w, unit).expect("inches"));
    }
    d.add(index("2D Pocket")).expect("pocket");
    let z = |v: f64| json!({ "reference": "top_of_stock", "offset": v });
    change(&mut d, &json!({ "top_z": z(0.0), "bottom_z": z(-2.0) }));
    change(&mut d, edit);
    d
}

/// The machine of the one control that this post writes for.
fn of_klartext() -> Machine {
    let (w, mut h) = (new_world(), History::default());
    h.execute(&w, LoadMachine::builtin(&w, "Fehlmann Picomax 55 (iTNC 530)").expect("machine"));
    machine::of(&w).1.expect("a machine")
}

fn change(d: &mut Doc, edit: &Value) {
    if edit.as_object().is_some_and(|o| !o.is_empty()) {
        d.h.execute(&d.w, EditOperationParams::with_params_patch(&d.w, "Op", edit).expect("edit"));
    }
}

fn program(d: &mut Doc) -> Result<String, String> {
    d.h.execute(&d.w, GenerateOperation::new(&d.w, "Op").expect("path"));
    posting::post_setup_unwritten(&d.w).map(|p| p.program).map_err(|e| e.to_string())
}

/// A Face runs the feed of its tool (#9636); each other kind that can have the marks waits under F10. What it
/// runs until then is what it ran before.
#[test]
fn each_kind_but_a_face_waits_for_a_feed_under_ten() {
    let mut held = Vec::new();
    for (i, info) in KindInfo::ALL.iter().enumerate().filter(|(i, _)| open_feeds::takes(&seed_params(*i))) {
        for (feed, waits) in [(0.5, true), (5.0, true), (9.99, true), (10.0, false), (400.0, false), (0.0, false)] {
            let mut d = Doc::new(tool(4000.0, feed, &[]), None);
            if d.add(i).is_none() {
                continue;
            }
            let (said, waits) = (chip_pair::problems(&d.w), waits && info.label != "Face");
            assert_eq!(said.len(), usize::from(waits), "{} F{feed}: {said:?}", info.label);
            if waits {
                assert!(said[0].starts_with(&format!("Op: the tool T states F{feed}, under F10, {WHY}")), "{said:?}");
                assert_eq!((pair(&d.op().1.params), chip_pair::warnings(&d.w).len()), (Some((1200.0, 300.0)), 0), "{}: no second word", info.label);
                // Each kind takes the two by name, and is free then.
                change(&mut d, &json!({ "feed": 5.0, "plunge_feed": 5.0 }));
                assert_eq!((pair(&d.op().1.params), chip_pair::problems(&d.w).len()), (Some((5.0, 5.0)), 0), "{}", info.label);
                held.push(info.label);
            }
        }
    }
    held.dedup();
    assert!(held.len() >= 14, "{held:?}");
}

/// The row in force speaks for the tool, also where the tool itself is fast; a fast row frees a slow tool. It is
/// the same before and after the operation is made, and in inches.
#[test]
fn the_row_in_force_is_asked() {
    let slow_row = tool(4000.0, 600.0, &[(4000.0, 5.0)]);
    for before in [true, false] {
        let mut d = Doc::new(if before { slow_row.clone() } else { tool(4000.0, 600.0, &[]) }, STEEL);
        d.add(index("2D Pocket")).expect("pocket");
        d.h.execute(&d.w, ChangeTool::new(&d.w, "T", slow_row.clone()).expect("the row"));
        assert_eq!(chip_pair::problems(&d.w), [OF_THE_ROW], "the row first: {before}");
        assert_eq!(pair(&d.op().1.params), Some((if before { 5.0 } else { 1200.0 }, 300.0)), "the row first: {before}");
        // Another material: the tool speaks again.
        d.h.execute(&d.w, SetStockMaterial::new(&d.w, Some(WorkMaterial::Brass)).expect("brass"));
        assert_eq!(chip_pair::problems(&d.w), Vec::<String>::new());
    }
    let mut d = Doc::new(tool(4000.0, 5.0, &[(2000.0, 500.0)]), STEEL);
    d.add(index("2D Pocket")).expect("pocket");
    assert_eq!(chip_pair::problems(&d.w), Vec::<String>::new());
    for (feed, words) in [(5.0, "states F0.20, under F0.39, so"), (9.99, "states less than F0.39, so")] {
        let d = job(feed, Unit::Inches, 500.0, "Fanuc", &json!({}));
        assert!(chip_pair::problems(&d.w)[0].contains(words), "{:?}", chip_pair::problems(&d.w));
    }
}

/// One feed that is still open holds the post, and the line names that one. Two given feeds are judged as each
/// other operation. A suppressed operation is in no program.
#[test]
fn the_line_names_the_feed_that_is_still_open() {
    let line = |what: &str| OF_THE_TOOL.replace("the feed and the plunge feed", what);
    for (first, then, left, runs) in [
        (json!({ "feed": 5.0 }), json!({ "plunge_feed": 2.0 }), "the plunge feed", (5.0, 300.0)),
        (json!({ "plunge_feed": 2.0 }), json!({ "feed": 5.0 }), "the feed", (1200.0, 2.0)),
    ] {
        let mut d = job(5.0, Unit::Millimeters, 20_000.0, "Fanuc", &json!({}));
        assert!(program(&mut d).expect_err("both are open").contains(OF_THE_TOOL));
        change(&mut d, &first);
        assert_eq!((pair(&d.op().1.params), chip_pair::problems(&d.w)), (Some(runs), vec![line(left)]));
        assert!(program(&mut d).expect_err("one is open").contains(&line(left)));
        change(&mut d, &then);
        assert_eq!((d.op().2, chip_pair::warning_texts(&d.w, None).len()), (OpenFeeds::default(), 0));
        let text = program(&mut d).expect("it posts");
        assert!(text.contains("F5.") && text.contains("F2.") && !text.contains("F1200") && !text.contains("F300"), "{text}");
    }
    let mut d = job(5.0, Unit::Millimeters, 20_000.0, "Fanuc", &json!({}));
    d.h.execute(&d.w, EditOperationParams::with_suppressed(&d.w, "Op", true).expect("suppress"));
    assert_eq!(chip_pair::problems(&d.w), Vec::<String>::new());
}

/// Each built-in post for a mill, in mm and in inches, refuses the job with the same line, and writes it when
/// the feeds are typed.
#[test]
fn each_mill_post_waits_with_the_same_line() {
    let mut mills = 0;
    for (name, _) in BUILTINS {
        for unit in [Unit::Millimeters, Unit::Inches] {
            let states = if unit == Unit::Inches { "F0.20, under F0.39" } else { "F5, under F10" };
            let line = format!("Op: the tool T states {states}, {WHY} - type the feed and the plunge feed of the operation");
            let mut d = job(5.0, unit, 500.0, name, &json!({}));
            let why = program(&mut d).expect_err(name);
            change(&mut d, &json!({ "feed": 400.0, "plunge_feed": 100.0 }));
            match program(&mut d) {
                Ok(_) => {
                    assert!(why.contains(&line), "{name}, {unit:?}: {why}");
                    mills += 1;
                }
                // Not a post for a mill, or not one for inches.
                Err(why) => assert!(["lathe post turns the work", "does not serve M, a milling machine", "writes mm programs only", "Agie Wire EDM jobs"].iter().any(|w| why.contains(w)), "{name}, {unit:?}: {why}"),
            }
        }
    }
    // 19 posts for a mill, and 14 of them write inches too.
    assert!(mills >= 33, "{mills}");
}

/// Programs that a rounding post wrote wrong when the feed of the tool ran by itself: F5 mm/min over a limit of
/// 5 in inches, an entry of F0, F4.8 as F5, and posts that round down or to tens. Each waits now. With the start
/// values typed it is refused by the check that spoke before, and with feeds under the limit it posts.
#[test]
fn no_program_comes_from_a_slow_feed_that_nobody_gave() {
    let old = "return pt(inch ? trimNum((v / 25.4).toFixed(2)) : trimNum(Number(v).toFixed(3)));";
    let own = |new: &str| {
        let text = posting::builtin_post_text("Fanuc").expect("Fanuc");
        assert!(text.contains(old));
        text.replace(old, new)
    };
    let (tens, down) = (own("return pt(String(Math.round(v / 10) * 10));"), own("return pt(String(Math.floor(v)));"));
    let entry = |share: f64| json!({ "links": { "approach": { "max_engagement": share } } });
    for (what, feed, unit, limit, post, script, edit) in [
        ("inches over a limit", 5.0, Unit::Inches, 5.0, "Fanuc", None, json!({})),
        ("an entry of zero", 5.0, Unit::Inches, 500.0, "Fanuc", None, entry(0.01)),
        ("whole mm/min", 4.8, Unit::Millimeters, 500.0, "Heidenhain", None, json!({})),
        ("to tens", 5.0, Unit::Millimeters, 5.0, "Fanuc", Some(&tens), json!({})),
        ("down", 5.0, Unit::Millimeters, 500.0, "Fanuc", Some(&down), entry(0.15)),
    ] {
        let mut d = job(feed, unit, limit, post, &edit);
        let said = |d: &mut Doc| {
            d.h.execute(&d.w, GenerateOperation::new(&d.w, "Op").expect("path"));
            let to = std::env::temp_dir().join("slow-tool-not-written.nc");
            script.map_or_else(|| posting::post_setup_unwritten(&d.w), |s| posting::post_script(&d.w, &to, s)).map(|p| p.program).map_err(|e| e.to_string())
        };
        let why = said(&mut d).expect_err(what);
        assert!(why.contains(WHY), "{what}: {why}");
        change(&mut d, &json!({ "feed": 1200.0, "plunge_feed": 300.0 }));
        let why = said(&mut d).expect_err(what);
        assert!(why.contains("tops out at") && !why.contains(WHY), "{what}: {why}");
        change(&mut d, &json!({ "feed": f64::min(limit, 400.0), "plunge_feed": f64::min(limit, 100.0) }));
        if limit > 5.0 {
            assert!(said(&mut d).is_ok(), "{what}: a feed under the limit posts");
        }
    }
    // The power of the spindle is asked for the feed that is typed.
    let mut d = job(4.8, Unit::Millimeters, 20_000.0, "Heidenhain", &json!({}));
    d.h.execute(&d.w, SetStockMaterial::new(&d.w, STEEL).expect("steel"));
    let weak = Machine { spindle_power: Some(0.0648), ..machine::of(&d.w).1.expect("machine") };
    d.h.execute(&d.w, LoadMachine::new(&d.w, "p.mch".into(), Some(weak)).expect("machine"));
    assert!(program(&mut d).expect_err("it waits").contains(WHY));
    change(&mut d, &json!({ "feed": 5.0, "plunge_feed": 1.0 }));
    assert!(program(&mut d).expect_err("F5").contains("spindle power estimated"));
    change(&mut d, &json!({ "feed": 4.0 }));
    assert!(program(&mut d).is_ok(), "F4 is under the power");
}

/// Three jobs that a machine cannot run at the start values, two over the feed of an axis and one over the power
/// of the spindle, stay refused: the slow feed of the tool frees no post.
#[test]
fn a_slow_tool_frees_no_post_that_the_start_value_is_refused_for() {
    let axis = |name: &str| AxisLimits { name: name.into(), feed: Some(500.0), ..Default::default() };
    let slow = || Machine { model: "M".into(), kind: Some("mill".into()), spindle_max: Some(2500.0), axes: ["X", "Y", "Z"].map(axis).to_vec(), ..Default::default() };
    let weak = || Machine { model: "P".into(), kind: Some("mill".into()), spindle_max: Some(20_000.0), spindle_power: Some(0.05), ..Default::default() };
    let brass = Some(WorkMaterial::Brass);
    for (kind, flutes, feed, rows, material, machine, words) in [
        ("2D Offset", 4, 5.0, vec![], None, slow(), "Y tops out at 500"),
        ("2D Offset", 2, 5.0, vec![], None, slow(), "Y tops out at 500"),
        ("2D Pocket", 4, 800.0, vec![CuttingRow::plain(brass, 1000.0, 4.0)], brass, weak(), "spindle power estimated"),
    ] {
        let mut d = Doc::new(tool(4000.0, 800.0, &[]), material);
        d.h.execute(&d.w, LoadMachine::new(&d.w, "m.mch".into(), Some(machine)).expect("machine"));
        d.add(index(kind)).expect(kind);
        d.h.execute(&d.w, ChangeTool::new(&d.w, "T", Tool { feed, flutes: Some(flutes), cutting: rows, ..d.tool() }).expect("tool"));
        let depth = |v: f64| json!({ "reference": "top_of_stock", "offset": v });
        change(&mut d, &json!({ "top_z": depth(0.0), "bottom_z": depth(-1.0) }));
        let why = program(&mut d).expect_err("it waits");
        assert!(why.contains(WHY) && why.contains(words), "{kind}, {flutes} flutes: {why}");
        change(&mut d, &json!({ "feed": 1200.0, "plunge_feed": 300.0 }));
        let why = program(&mut d).expect_err("the start values");
        assert!(!why.contains(WHY) && why.contains(words), "{kind}, {flutes} flutes: {why}");
    }
}

/// The page warns with the same words, and "Save in the tool" is a way out where the suggestion is over the limit.
#[test]
fn the_page_says_it_and_the_suggestion_helps() {
    let made = || {
        let mut d = job(5.0, Unit::Millimeters, 20_000.0, "Fanuc", &json!({}));
        d.h.execute(&d.w, SetStockMaterial::new(&d.w, STEEL).expect("steel"));
        d
    };
    let mut d = made();
    let warning = |d: &Doc| recipe::warning(&d.w, "Op", &d.op().1, d.op().2, &d.tool());
    let s = camcraft_app::cutting::suggest(&d.w, "Op").expect("a suggestion");
    let said = warning(&d).expect("a warning");
    assert_eq!(said.head, OF_THE_TOOL.replace("Op: the", "The"));
    assert_eq!((said.rest, said.remedy), (format!("Suggested: S{:.0} F{:.0}.", s.rpm, s.feed), recipe::Remedy::UseSuggestion));
    assert_eq!(recipe::line(&d.w, &d.op().1, d.op().2, &d.tool()), "Mild steel \u{b7} nobody gave the feed");
    d.h.execute(&d.w, ApplyCuttingData::own(&d.w, "Op").expect("use"));
    // The suggestion has no plunge feed, so that one is still for the user.
    let left = warning(&d).expect("the plunge feed");
    assert_eq!(left.remedy, recipe::Remedy::TypeFeed);
    assert_eq!(left.text(), format!("{}. It plunges at F300 now.", OF_THE_TOOL.replace("Op: the", "The").replace("the feed and the plunge", "the plunge")));
    change(&mut d, &json!({ "plunge_feed": 5.0 }));
    assert!(warning(&d).is_none() && program(&mut d).is_ok());
    // The row that "Save in the tool" writes, and a row that is under the limit too.
    for (feed, posts) in [(s.feed, true), (5.0, false)] {
        let mut d = made();
        let row = cutting_rows::with_row(&d.tool(), WorkMaterial::MildSteel, s.rpm, feed);
        d.h.execute(&d.w, ChangeTool::new(&d.w, "T", row).expect("the row"));
        assert_eq!(program(&mut d).is_ok(), posts, "a row of F{feed}");
    }
    // Without a material there is no suggestion, and the tool is the other way out.
    let d = job(5.0, Unit::Millimeters, 20_000.0, "Fanuc", &json!({}));
    assert_eq!(warning(&d).expect("a warning").remedy, recipe::Remedy::OpenTool);
}

/// An agent gets the same line from `verify` and `post`, and `edit_operation` with the two feeds frees the post.
#[test]
fn an_agent_gets_the_line_and_the_way_out() {
    let dir = super::tmp_dir("slow-tool");
    let mut c = Client::new();
    c.ok("set_stock", json!({ "box": { "dx": 80.0, "dy": 60.0, "dz": 20.0 } }));
    c.ok("add_tool", json!({ "catalog": super::CUTTER, "name": "T" }));
    c.ok("edit_tool", json!({ "name": "T", "patch": { "feed": 5.0 } }));
    let z = |v: f64| json!({ "reference": "top_of_stock", "offset": v });
    c.ok("add_operation", json!({ "kind": "2D Pocket", "tool": "T", "source": "stock", "name": "Op", "params": { "top_z": z(0.0), "bottom_z": z(-2.0) } }));
    c.ok("generate", json!({ "name": "Op" }));
    let out = json!({ "output": dir.join("slow.nc").display().to_string(), "post": "Fanuc" });
    assert!(c.ok("verify", json!({})).to_string().contains(OF_THE_TOOL));
    assert!(c.refused("post", out.clone()).contains(OF_THE_TOOL));
    assert!(!dir.join("slow.nc").exists());
    c.ok("edit_operation", json!({ "name": "Op", "params": { "feed": 5.0, "plunge_feed": 2.0 } }));
    c.ok("generate", json!({ "name": "Op" }));
    c.ok("post", out);
    assert!(std::fs::read_to_string(dir.join("slow.nc")).expect("the file").contains("F5."));
}

/// A project keeps the hold. One without the mark, as each released version wrote it, has given feeds.
#[test]
fn a_saved_project_waits_too() {
    let dir = super::tmp_dir("slow-tool-project");
    let d = job(5.0, Unit::Millimeters, 20_000.0, "Fanuc", &json!({}));
    let text = project::save_text(&d.w).expect("save");
    let old = text.replace("\"open_feeds\"", "\"a_key_that_nobody_reads\"");
    assert_ne!(old, text);
    for (name, text, want) in [("new", text, vec![OF_THE_TOOL.to_owned()]), ("old", old, Vec::new())] {
        let (path, w) = (dir.join(format!("{name}.camproj")), new_world());
        std::fs::write(&path, text).expect("write");
        project::load(&w, &path).expect("load");
        assert_eq!(chip_pair::problems(&w), want, "{name}");
    }
}
