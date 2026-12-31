//! #9631: the feeds that a turning operation takes from its insert are never
//! higher than the fixed ones that it had before, and no program writes one
//! as zero. The numbers of the first tests are jobs in which another rule fed
//! faster than before. The last test makes random inserts, speeds,
//! changes, units and posts, and compares each F word with the one of the same
//! operation under the fixed start values.
//!
//! Gate map (M4.4): covers app::turn_feed (Run::start, follow, stated, finding).
//! Lane shape (M4.4): all tests here run in seconds.

use flecs_ecs::prelude::World;
use serde_json::json;

use super::feed_per_turn::*;
use camcraft_app::commands::{AddTool, EditOperationLinks, EditOperationParams, GenerateOperation, History, SetPostOptions, SetSetupWorkholdingRpm, SetStockMaterial, SetUnits, SetWorkMaterial};
use camcraft_app::cutting_turn;
use camcraft_app::model;
use camcraft_app::operation::OpParams;
use camcraft_app::schema::{PostOptions, ThreadingOutput};
use camcraft_app::tool_cutting_rows::CuttingRow;
use camcraft_app::tools::{Tool, TurningData, WorkMaterial};
use camcraft_app::units::Unit;

const LATHES: [(&str, &str); 6] = [
    ("tormach", TORMACH),
    ("fanuc", FANUC),
    ("haas", include_str!("../../../../assets/posts/haas-lathe.cps")),
    ("doosan", include_str!("../../../../assets/posts/doosan-puma-lathe.cps")),
    ("sinumerik", include_str!("../../../../assets/posts/sinumerik-lathe.cps")),
    ("centroid", include_str!("../../../../assets/posts/centroid-lathe.cps")),
];

fn insert(world: &World) -> Tool {
    model::find_by_name(world, "INS").and_then(|e| model::tool_of(world, &e)).expect("INS")
}

fn swap(world: &World, h: &mut History, to: &str) {
    h.execute(world, EditOperationLinks::new(world, "NEW", Some(to), None).expect("swap"));
}

fn generate(world: &World, h: &mut History) {
    h.execute(world, GenerateOperation::new(world, "NEW").expect("generate"));
}

/// The Haas and Doosan posts refuse feed per minute (G98) with G96 (#9661).
fn refuses_per_minute(world: &World, cps: &str) -> bool {
    let said = run(world, cps, &machine(12000.0), Some("G98")).warnings;
    said.iter().any(|w| w.contains("G96 constant surface speed cannot be used with G98 feed per minute"))
}

#[test]
fn a_fast_insert_does_not_start_above_the_old_feed_also_in_a_capped_chuck() {
    // S6000 at 0.30 is 1800 mm/min, above the 1200 of before.
    let fast = |turning| {
        facing(&json!({}), move |t| {
            stated(6000.0, 0.30)(t);
            t.turning = turning;
        })
    };
    let (world, mut h, _) = fast(Some(TurningData { vc: 200.0, feed_per_rev: 0.30, max_rpm: None }));
    h.execute(&world, SetSetupWorkholdingRpm::new(&world, "Turning", Some(4000.0)).expect("a chuck of 4000"));
    assert_eq!(feeds(&world), (1200.0, 300.0));
    // With a fixed speed the same feeds go out in mm/min.
    let (fixed, _h, _) = fast(None);
    assert_eq!(feeds(&fixed), (1200.0, 300.0));
    for (what, cps) in &LATHES[2..4] {
        assert_eq!(f_words(&section(&world, cps, &machine(12000.0))), [0.05, 0.2], "{what}, G96");
        assert!(refuses_per_minute(&world, cps), "{what}, G96 with G98");
        assert!(!refuses_per_minute(&fixed, cps), "{what}, G97 with G98");
        assert_eq!(f_words(&section_with(&fixed, cps, &machine(12000.0), Some("G98"))), [300.0, 1200.0], "{what}, G97");
    }
}

#[test]
fn an_insert_there_and_back_does_not_raise_a_typed_feed() {
    let (world, mut h, _) = facing(&json!({}), stated(2000.0, 0.15));
    let mut slow = insert(&world);
    stated(1000.0, 0.05)(&mut slow);
    h.execute(&world, AddTool::new(&world, "SLOW", slow).expect("second insert"));
    set_feeds(&world, &mut h, 50.0, 25.0);
    for to in ["SLOW", "INS"] {
        swap(&world, &mut h, to);
        assert_eq!(feeds(&world), (50.0, 25.0), "{to}");
    }
}

/// 4 and 2 mm/min are also the start values of the slow insert between.
#[test]
fn a_typed_feed_that_is_a_start_value_of_another_insert_does_not_go_up() {
    let (world, mut h, _) = facing(&json!({}), stated(2000.0, 0.15));
    let with = |rpm: f64, feed: f64| Tool { rpm, feed, turning: None, ..insert(&world) };
    h.execute(&world, AddTool::new(&world, "SLOW", with(200.0, 4.0)).expect("slow"));
    h.execute(&world, AddTool::new(&world, "FAST", with(6000.0, 600.0)).expect("fast"));
    set_feeds(&world, &mut h, 4.0, 2.0);
    for to in ["SLOW", "FAST"] {
        swap(&world, &mut h, to);
        assert_eq!(feeds(&world), (4.0, 2.0), "{to}");
    }
}

/// 0.15 in mild steel, no row for brass, 0.08 in stainless.
#[test]
fn a_feed_that_nobody_gave_follows_over_a_material_without_a_row() {
    let stainless = CuttingRow::plain(Some(WorkMaterial::Stainless304), 1500.0, 120.0);
    let rows = vec![CuttingRow::plain(None, 2000.0, 400.0), steel(2000.0, 300.0), stainless];
    for (more, want) in [(json!({}), [0.04, 0.08]), (json!({ "feed": 210.0 }), [0.04, 0.14])] {
        let (world, mut h, op) = example("cone-thread", "facing");
        h.execute(&world, SetStockMaterial::new(&world, Some(WorkMaterial::MildSteel)).expect("steel"));
        let tool = with_insert(&world, &mut h, &op, |t| (t.rpm, t.feed, t.turning, t.cutting) = (2000.0, 400.0, None, rows.clone()));
        new_like(&world, &mut h, &op, &tool, &more);
        for to in [WorkMaterial::Brass, WorkMaterial::Stainless304] {
            h.execute(&world, SetStockMaterial::new(&world, Some(to)).expect("another bar"));
        }
        generate(&world, &mut h);
        for (what, cps) in LATHES {
            let f = f_words(&section(&world, cps, &machine(12000.0)));
            assert_eq!(f, want, "{what}, {more}");
        }
    }
}

#[test]
fn another_material_does_not_raise_a_typed_plunge_feed() {
    let (world, mut h, _) = facing(&json!({}), |t| {
        stated(6000.0, 0.15)(t);
        t.turning = Some(TurningData { vc: 150.0, feed_per_rev: 0.15, max_rpm: None });
    });
    h.execute(&world, SetStockMaterial::new(&world, Some(WorkMaterial::MildSteel)).expect("steel"));
    set_feeds(&world, &mut h, 900.0, 300.0);
    h.execute(&world, SetWorkMaterial::new(&world, Some(WorkMaterial::Brass)).expect("brass"));
    assert_eq!(feeds(&world), (900.0, 300.0));
}

/// 0.003 mm for one turn is a feed like each other one: F0.003 and F0.0015 in mm. In inch
/// the plunge feed is under the step of three posts, and they refuse it by name.
#[test]
fn a_very_small_stated_feed_counts_and_no_program_has_f0() {
    for unit in [Unit::Millimeters, Unit::Inches] {
        let (world, mut h, op) = example("cone-thread", "facing");
        if unit == Unit::Inches {
            h.execute(&world, SetUnits::new(&world, unit).expect("inch"));
        }
        let tool = with_insert(&world, &mut h, &op, |t| (t.rpm, t.feed, t.turning) = (2000.0, 6.0, None));
        new_like(&world, &mut h, &op, &tool, &json!({}));
        assert_eq!(feeds(&world), (6.0, 3.0));
        assert_eq!(notes(&world), Vec::<String>::new());
        for (what, cps) in LATHES {
            let out = run(&world, cps, &machine(12000.0), None);
            let f = f_words(&section(&world, cps, &machine(12000.0)));
            assert!(!f.contains(&0.0), "{what}, {unit:?}: {f:?}");
            let refused = out.warnings.iter().any(|w| w.contains("(F0)") || w.contains("outside control F range"));
            match (unit, what) {
                (Unit::Millimeters, "sinumerik") => assert!(!refused && f == [0.002, 0.003], "{f:?} {:?}", out.warnings),
                (Unit::Millimeters, _) => assert!(!refused && f == [0.0015, 0.003], "{what}: {f:?} {:?}", out.warnings),
                (Unit::Inches, "tormach") => assert!(!refused && f == [0.00006, 0.00012], "{f:?}"),
                (Unit::Inches, _) => assert!(refused || f.iter().all(|v| *v > 0.0), "{what}: {f:?}"),
            }
        }
        // The operation above such an insert gets its note.
        set_feeds(&world, &mut h, 900.0, 3.0);
        assert!(notes(&world)[0].contains("per turn at 2000 rpm, above the"), "{:?}", notes(&world));
    }
}

/// Less than half a thousandth of a mm/min is no feed in the stream of a program.
#[test]
fn a_stated_feed_that_the_stream_does_not_hold_leaves_the_start_values() {
    for (feed, want) in [(0.0004, (1200.0, 300.0)), (0.0012, (0.0012, 0.0006))] {
        let (world, _h, _) = facing(&json!({}), |t| (t.rpm, t.feed, t.turning) = (2000.0, feed, None));
        assert_eq!(feeds(&world), want);
        assert_eq!(notes(&world).len(), usize::from(want.0 > 1.0), "{:?}", notes(&world));
    }
}

#[test]
fn no_note_speaks_of_a_number_that_the_program_does_not_have() {
    // The G76 cycle has no plunge feed; the passes of G32 have it.
    let (world, mut h, op) = example("cone-thread", "threading");
    let tool = with_insert(&world, &mut h, &op, stated(800.0, 0.15));
    new_like(&world, &mut h, &op, &tool, &json!({ "plunge_feed": 240.0 }));
    assert_eq!(notes(&world).len(), 1, "0.30 above 0.15");
    h.execute(&world, SetPostOptions::new(&world, PostOptions { threading: ThreadingOutput::G76Cycle, ..Default::default() }).expect("G76"));
    assert_eq!(notes(&world), Vec::<String>::new());
    // Another kind keeps its note under that option.
    let (world, mut h, _) = facing(&json!({ "feed": 900.0 }), stated(2000.0, 0.15));
    h.execute(&world, SetPostOptions::new(&world, PostOptions { threading: ThreadingOutput::G76Cycle, ..Default::default() }).expect("G76"));
    assert_eq!(notes(&world).len(), 1);
    // 0.1501 and 0.1500 mm are the same F0.00591 in inch.
    let (world, mut h, _) = facing(&json!({}), stated(2000.0, 0.15));
    set_feeds(&world, &mut h, 300.2, 150.0);
    assert_eq!(notes(&world).len(), 1);
    h.execute(&world, SetUnits::new(&world, Unit::Inches).expect("inch"));
    assert_eq!(notes(&world), Vec::<String>::new());
}

#[test]
fn a_blade_a_gauge_and_a_thread_are_judged_by_the_feed_that_they_post() {
    for (case, kind) in KINDS {
        let (world, mut h, op) = example(case, kind);
        let tool = with_insert(&world, &mut h, &op, stated(1000.0, 0.15));
        new_like(&world, &mut h, &op, &tool, &json!({ "feed": 900.0 }));
        let plunges = ["groove_rough", "groove_finish", "part", "form_turning", "threading"].contains(&kind);
        assert_eq!(notes(&world).len(), usize::from(!plunges), "{kind}: {:?}", notes(&world));
        let mut p = op_named(&world, "NEW").params;
        set_plunge(&mut p, 300.0);
        h.execute(&world, EditOperationParams::new(&world, "NEW", p).expect("plunge"));
        assert_eq!(notes(&world).len(), 1, "{kind}: {:?}", notes(&world));
        if plunges {
            // A cutting feed that no program has can be as low as it likes.
            let mut p = op_named(&world, "NEW").params;
            set_plunge(&mut p, 75.0);
            match &mut p {
                OpParams::Threading { feed, .. } => *feed = 0.5,
                other => *cutting_turn::turn_feeds_mut(other).expect("feeds").0 = 0.5,
            }
            h.execute(&world, EditOperationParams::new(&world, "NEW", p).expect("a low feed"));
            assert_eq!(notes(&world), Vec::<String>::new(), "{kind}");
        }
    }
}

fn set_plunge(p: &mut OpParams, to: f64) {
    match p {
        OpParams::Threading { plunge_feed, .. } => *plunge_feed = to,
        other => {
            if let Some((_, d)) = cutting_turn::turn_feeds_mut(other) {
                *d = to;
            }
        }
    }
}

/// A small generator of numbers, the same in each run.
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) as f64 / f64::from(1_u32 << 31)
    }

    fn of(&mut self, n: usize) -> usize {
        (self.next() * n as f64) as usize
    }

    /// Even over the powers of ten.
    fn between(&mut self, low: f64, high: f64) -> f64 {
        low * (high / low).powf(self.next())
    }

    fn insert(&mut self, base: &Tool) -> Tool {
        let rpm = self.between(80.0, 12000.0).round();
        let row = self.between(80.0, 12000.0).round();
        let turning = (self.of(3) > 0).then(|| TurningData { vc: 150.0, feed_per_rev: self.between(0.001, 0.8), max_rpm: None });
        let rows = vec![CuttingRow::plain(None, rpm, self.between(0.01, 3000.0)), steel(row, self.between(0.01, 3000.0))];
        Tool { rpm, feed: rows[0].feed, turning, cutting: if self.of(2) == 0 { rows } else { Vec::new() }, ..base.clone() }
    }
}

/// Does the program of NEW command a fixed speed (G97)?
fn fixed_speed(world: &World) -> bool {
    let op = op_named(world, "NEW");
    let tool = model::find_by_name(world, &op.tool).and_then(|e| model::tool_of(world, &e)).expect("its tool");
    camcraft_app::posting::is_g97(&op, &tool)
}

#[test]
fn no_chain_of_changes_feeds_faster_than_the_fixed_start_values_or_writes_zero() {
    let (mut dice, mut g98) = (Dice(9631), [0, 0]);
    for chain in 0..24 {
        let (world, mut h, op) = example("cone-thread", "facing");
        let inch = dice.of(2) == 0;
        if inch {
            h.execute(&world, SetUnits::new(&world, Unit::Inches).expect("inch"));
        }
        let mut tools = Vec::new();
        let base = with_insert(&world, &mut h, &op, |t| *t = dice.insert(t));
        for name in ["B", "C"] {
            tools.push(dice.insert(&base));
            h.execute(&world, AddTool::new(&world, name, tools[tools.len() - 1].clone()).expect("insert"));
        }
        let own = (dice.of(3) == 0).then(|| dice.between(80.0, 12000.0).round());
        new_like(&world, &mut h, &op, &base, &own.map_or_else(|| json!({}), |s| json!({ "spindle_rpm": s })));
        // What the operation would have without this rule: the start values, and what is typed.
        let mut old = (1200.0, 300.0);
        let cap = dice.between(300.0, 12000.0).round();
        h.execute(&world, SetSetupWorkholdingRpm::new(&world, "Turning", Some(cap)).expect("a chuck"));
        let mut said = format!("chain {chain}, inch {inch}, own {own:?}, {:?}", (base.rpm, base.feed, base.turning, &base.cutting));
        for step in 0..4 {
            if step > 0 {
                match dice.of(4) {
                    0 | 1 => {
                        let to = ["INS", "B", "C"][dice.of(3)];
                        swap(&world, &mut h, to);
                        said += &format!("; {to}");
                    }
                    2 => {
                        let to = [None, Some(WorkMaterial::MildSteel)][dice.of(2)];
                        if let Ok(cmd) = SetWorkMaterial::new(&world, to) {
                            h.execute(&world, cmd);
                        }
                        said += &format!("; {to:?}");
                    }
                    _ => {
                        // At least 1 mm/min for one turn in ten: no typed zero.
                        let typed = dice.between(60.0, 2000.0).round();
                        let (_, plunge) = feeds(&world);
                        set_feeds(&world, &mut h, typed, plunge);
                        old.0 = typed;
                        said += &format!("; typed {typed}");
                    }
                }
            }
            let now = feeds(&world);
            assert!(now.0 <= old.0 && now.1 <= old.1, "{said}: {now:?} above {old:?}");
            generate(&world, &mut h);
            let (name, cps) = LATHES[dice.of(6)];
            let per_minute = matches!(name, "haas" | "doosan") && dice.of(2) == 0;
            let css = !fixed_speed(&world);
            if per_minute {
                assert_eq!(refuses_per_minute(&world, cps), css, "{said}, {name}: G98");
                g98[usize::from(css)] += 1;
            }
            let mode = (per_minute && !css).then_some("G98");
            let posted = |world: &World| f_words(&section_with(world, cps, &machine(12000.0), mode));
            let ours = posted(&world);
            set_feeds(&world, &mut h, old.0, old.1);
            generate(&world, &mut h);
            let before = posted(&world);
            assert!(h.undo(&world) && h.undo(&world), "back to {now:?}");
            assert_eq!(feeds(&world), now);
            let most = |f: &[f64]| f.iter().copied().fold(0.0, f64::max);
            // A post refuses a feed that it can only write as F0, and then has no F here.
            assert!(!ours.contains(&0.0), "{said}, {name}: F {ours:?}");
            let said_so = || run(&world, cps, &machine(12000.0), mode).warnings.iter().any(|w| w.contains("(F0)") || w.contains("outside control F range"));
            assert!(!ours.is_empty() || said_so(), "{said}, {name}: no F and no word");
            assert!(most(&ours) <= most(&before), "{said}, {name}: F {ours:?} above {before:?}");
            if step == 0 && mode.is_none() {
                let material = None;
                let states = camcraft_app::turn_feed::stated(&base, material);
                // Half of the last digit that a post writes: 0.001 mm, or 0.0001 in.
                let (scale, digit) = if inch { (25.4, 0.5e-4) } else { (1.0, 0.5e-3) };
                if let Some(states) = states {
                    assert!(scale * (most(&ours) - digit) <= states + 1e-6, "{said}, {name}: F {ours:?} above {states}");
                }
            }
        }
    }
    assert!(g98.iter().all(|n| *n > 0), "G98 with a fixed speed and with G96: {g98:?}");
}
