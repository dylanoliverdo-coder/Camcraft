//! #9181: Setup2 is on another machine. A setup that cuts nothing there does not
//! stop the stock, and the generation, the program simulation and the incoming
//! stock agree on that. A live cut there stops it, also one that the simulation
//! leaves out (a torch, a waterjet, a laser).
//! Gate map: covers app::setup_stock (stop), app::stock_sim (route, carry),
//! app::rest (across, steps, ahead).
//! Provenance: our own blocks, our own numbers.

use super::*;

use camcraft_app::machine;
use camcraft_app::operation::{JetLead, JetSide, LaserOp, PlasmaComp, PlasmaOp, WaterjetOp};
use camcraft_app::stock_sim::simulate_document;

const WATERJET: &str = r#"{"general":{"model":"Waterjet test","kind":"waterjet"},"kinematics":{"default":{"parts":[{"name":"X","type":"linear","travel":{"min":-100,"max":360}},{"name":"Y","type":"linear","travel":{"min":-150,"max":150}},{"name":"Z","type":"linear","travel":{"min":-20,"max":60}},{"name":"nozzle","type":"head"}]}},"controller":{"synced_configuration":{"parts":{"X":{"coordinate":0,"max_normal_speed":1000},"Y":{"coordinate":1,"max_normal_speed":700},"Z":{"coordinate":2,"max_normal_speed":500}}}}}"#;

/// One setup for each angle of `holds`. Setup1 has a block of 40, faced to 39.5;
/// `Last` faces to 38.5 in the last setup. With `old_copy` the later setups have
/// a copy of 20 from before the block grew.
fn job(holds: &[f64], old_copy: bool) -> (World, History) {
    let (world, mut h) = start();
    if !old_copy {
        set_stock(&world, &mut h, "Setup1", square(40.0), 0.0);
    }
    for (i, z) in holds.iter().enumerate().skip(1) {
        next(&world, &mut h, &format!("Setup{i}"));
        let setup = format!("Setup{}", i + 1);
        if AlignPartToSetup::angles(&world, &setup, [0.0, 0.0, *z]).is_ok() {
            turn(&world, &mut h, &setup, *z);
        }
    }
    if old_copy {
        set_stock(&world, &mut h, "Setup1", square(40.0), 0.0);
    }
    face_from(&world, &mut h, "Setup1", "Face1", 39.5, 80.0);
    face_from(&world, &mut h, &format!("Setup{}", holds.len()), "Last", 38.5, 80.0);
    generate(&world, &mut h, "Face1").expect("Face1");
    (world, h)
}

/// A Face `Middle` in Setup2, which goes to the other machine.
fn middle(world: &World, h: &mut History, with_path: bool, live: bool) {
    face_from(world, h, "Setup2", "Middle", 39.0, 80.0);
    if with_path {
        generate(world, h, "Middle").expect("Middle");
    }
    h.execute(world, SetSetupMachine::builtin(world, "Setup2", "Tormach 770M").expect("machine"));
    if !live {
        suppress(world, h, "Middle");
    }
}

/// The three cutters that the simulation leaves out, by their tool.
const CUTTERS: [&str; 3] = ["PT-KERF-150", "WJ-KERF-080", "LZ-KERF-020"];

/// The operation `Kerf` of the cutter `tool` in Setup2, on a machine for it. No path.
fn kerf(world: &World, h: &mut History, tool: &str) {
    let (clearance_z, top_z, bottom_z) = (Height::fixed(25.0), Height::fixed(5.0), Height::fixed(0.0));
    let builtin = |name: &str| SetSetupMachine::builtin(world, "Setup2", name).expect("machine");
    let (mount, params) = match tool {
        "PT-KERF-150" => (
            builtin("Tormach 1300PL"),
            OpParams::PlasmaProfile(PlasmaOp {
                clearance_z, top_z, bottom_z,
                kerf: None, comp: PlasmaComp::Computer, reversed: false, lead_in: 4.0, lead_out: 3.0,
                small_hole_dia: 32.0, small_hole_feed: 0.65, overburn: 1.0, feed: Some(2500.0),
                pierce_height: None, cut_height: None, pierce_delay: None, tabs: None, chain_overrides: Vec::new(),
                picks: Default::default(), rules: Default::default(), leads: Default::default(), finish: Default::default(),
            }),
        ),
        "WJ-KERF-080" => (
            SetSetupMachine::new(world, "Setup2", Some(("wj.mch".into(), Some(machine::parse_mch(WATERJET).expect("waterjet"))))).expect("machine"),
            OpParams::WaterjetProfile(WaterjetOp {
                clearance_z, top_z, bottom_z,
                kerf: None, control_comp: false, reversed: false, lead: JetLead::Arc, lead_in: 3.0, lead_out: 2.0,
                open_side: JetSide::Center, tabs: None, feed: 250.0, pierce_time: 1.5, abrasive_delay: 0.5,
                use_recipe: false, linearize: None,
                picks: Default::default(), rules: Default::default(), leads: Default::default(), finish: Default::default(),
            }),
        ),
        _ => (
            builtin("Grbl laser cutter (template)"),
            OpParams::LaserProfile(LaserOp {
                clearance_z, top_z, bottom_z,
                kerf: None, control_comp: false, reversed: false, lead: JetLead::Arc, lead_in: 2.0, lead_out: 1.0,
                open_side: JetSide::Center, tabs: None, feed: 1200.0, power: 80.0, pierce_time: 0.4, linearize: None,
                picks: Default::default(), rules: Default::default(), leads: Default::default(), finish: Default::default(),
            }),
        ),
    };
    let atom = catalog().into_iter().find(|(n, _)| *n == tool).map(|(_, t)| t).expect("tool");
    h.execute(world, AddTool::new(world, tool, atom).expect("add tool"));
    h.execute(world, mount);
    h.execute(world, ActivateSetup::new(world, Some("Setup2")).expect("activate"));
    h.execute(world, CreateOperation::new(world, "Kerf", tool, SrcRef::Entity("part".into()), params).expect("Kerf"));
}

/// The stock walk refuses to take the stock from the machine of Setup2 into Setup3.
fn walk_refused(world: &World, case: &str) {
    let walk = setup_stock::carry_refusal(world, "Setup3").expect(case);
    assert!(walk.contains(CARRY_MACHINE_CHANGE_REFUSAL) && walk.contains("'Setup2'"), "{case}: {walk}");
    assert!(setup_stock::carried_origin_stock(world, Some("Setup3")).is_none(), "{case}");
}

/// The generation of `Last` is refused, and names the machine of Setup2.
fn refused(world: &World, h: &mut History, case: &str) {
    let why = generate(world, h, "Last").expect_err(case);
    let named = why.contains(rest::REST_CARRY_REFUSAL) && why.contains(CARRY_MACHINE_CHANGE_REFUSAL) && why.contains("'Setup2'");
    assert!(named, "{case}: {why}");
}

/// Setup2 cuts nothing. The hold returns to the one of Setup1, or goes on, with
/// an old copy and without one, and with an empty setup in a third hold between.
/// Each reader of the stock takes the block of Setup1, and the post is judged:
/// it has no line, or the plain note of a turn that is read again.
#[test]
fn the_simulation_passes_the_setup_that_the_generation_passes() {
    for (holds, old_copy) in [
        (&[0.0, 90.0, 0.0][..], true),
        (&[0.0, 90.0, 0.0], false),
        (&[0.0, 90.0, 180.0], true),
        (&[0.0, 90.0, 120.0, 0.0], true),
        (&[0.0, 90.0, 120.0, 0.0], false),
    ] {
        let case = format!("holds {holds:?}, old copy {old_copy}");
        let setup = format!("Setup{}", holds.len());
        let (world, mut h) = job(holds, old_copy);
        middle(&world, &mut h, false, false);
        generate(&world, &mut h, "Last").expect(&case);
        assert_eq!(setup_stock::carry_refusal(&world, &setup), None, "{case}");
        let (origin, top) = block_of_last(&world, &setup);
        assert!(origin == "Setup1" && (top - 39.5).abs() < 1e-6, "{case}: {origin}, {top}");
        let incoming = setup_stock::incoming(&world, &setup).expect(&case).max[2];
        assert!((incoming - 39.5).abs() < 1e-6, "{case}: the incoming top {incoming}");
        if let Err(why) = simulate_document(&world) {
            panic!("{case}: {why}");
        }
        let posted = posting::post_setup_unwritten(&world).expect(&case);
        let line = posted.not_judged.unwrap_or_default();
        assert!(line.is_empty() || holds.contains(&120.0) && line.starts_with("note: the stock carried from setup 'Setup1' into"), "{case}: {line}");
    }
}

/// A Face of Setup2 that is live, or has a path on record, refuses the carry.
#[test]
fn a_cut_on_the_other_machine_still_stops_the_stock() {
    for holds in [[0.0, 90.0, 0.0], [0.0, 90.0, 180.0]] {
        for (with_path, live) in [(false, true), (true, true), (true, false)] {
            let (world, mut h) = job(&holds, true);
            middle(&world, &mut h, with_path, live);
            let case = format!("holds {holds:?}, path {with_path}, live {live}");
            walk_refused(&world, &case);
            refused(&world, &mut h, &case);
        }
    }
}

/// A live torch, waterjet or laser with no path yet is a cut to come. It refuses
/// the carry out of its machine, also behind an empty setup in its hold. That
/// empty setup is on its own block, so there the rest chain refuses, not the walk.
#[test]
fn a_live_cutter_that_the_simulation_leaves_out_stops_the_stock() {
    for tool in CUTTERS {
        for holds in [&[0.0, 90.0, 0.0][..], &[0.0, 90.0, 90.0, 180.0]] {
            let (world, mut h) = job(holds, true);
            kerf(&world, &mut h, tool);
            let case = format!("{tool}, holds {holds:?}");
            if holds.len() == 3 {
                walk_refused(&world, &case);
            }
            refused(&world, &mut h, &case);
        }
    }
}

/// The same cutters, suppressed: with a path on record they refuse, without one
/// the stock passes them. The path is made before Setup2 is turned,
/// on its own block: after the turn its machine refuses the carry into it.
#[test]
fn a_suppressed_cutter_stops_the_stock_only_with_a_path() {
    for tool in CUTTERS {
        for with_path in [true, false] {
            let (world, mut h) = job(&[0.0, 0.0, 0.0], true);
            kerf(&world, &mut h, tool);
            if with_path {
                generate(&world, &mut h, "Kerf").expect(tool);
            }
            turn(&world, &mut h, "Setup2", 90.0);
            suppress(&world, &mut h, "Kerf");
            if with_path {
                walk_refused(&world, tool);
                refused(&world, &mut h, tool);
            } else {
                generate(&world, &mut h, "Last").expect(tool);
                assert!((block_of_last(&world, "Setup3").1 - 39.5).abs() < 1e-6, "{tool}");
            }
        }
    }
}

/// The same behind an empty setup in the hold of the cutter. That setup is on its
/// own block, so the stock walk ends there and only the rest chain can refuse. A
/// torch gets no credit for its cut (`rest::credit`), and its path still counts.
#[test]
fn a_suppressed_cutter_with_a_path_stops_the_chain_behind_an_empty_setup() {
    for tool in CUTTERS {
        for (old_copy, with_path) in [(true, true), (true, false), (false, true), (false, false)] {
            let case = format!("{tool}, old copy {old_copy}, path {with_path}");
            let (world, mut h) = job(&[0.0, 0.0, 90.0, 180.0], old_copy);
            kerf(&world, &mut h, tool);
            if with_path {
                generate(&world, &mut h, "Kerf").expect(&case);
            }
            turn(&world, &mut h, "Setup2", 90.0);
            suppress(&world, &mut h, "Kerf");
            assert_eq!(setup_stock::carry_refusal(&world, "Setup4"), None, "{case}: the walk ends at Setup3");
            if with_path {
                refused(&world, &mut h, &case);
                continue;
            }
            generate(&world, &mut h, "Last").expect(&case);
            let (origin, top) = block_of_last(&world, "Setup4");
            assert!(origin == "Setup1" && (top - 39.5).abs() < 1e-6, "{case}: {origin}, {top}");
        }
    }
}

/// The way tests run on the way itself, `1..last` (#9817). Setup2 holds a picked
/// new block, so the step into Setup2 is a new block; but Setup2 is the frame the
/// stock stands on, and the single step from it into Setup4 gives the same stock
/// (both carries), so the way is that one step. A way that reads the setups before
/// the frame tests Setup1 into Setup2, finds the new block there, and puts Setup3
/// on the way: the carry into Setup4 then starts at Setup3, and the note names it
/// instead of Setup2. A test with three setups does not find that wrong way.
#[test]
fn the_way_tests_run_on_the_way_itself() {
    let case = "holds [0.0, 90.0, 90.0, 120.0], picked own block in Setup2";
    let (world, mut h) = job(&[0.0, 90.0, 90.0, 120.0], false);
    set_stock(&world, &mut h, "Setup2", square(40.0), 0.0);
    h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::Own).expect("own"));
    assert_eq!(setup_stock::effective(&world, "Setup2"), Some(StockSource::Own), "{case}");
    face_from(&world, &mut h, "Setup2", "Mid", 39.0, 80.0);
    generate(&world, &mut h, "Mid").expect(case);
    generate(&world, &mut h, "Last").expect(case);
    let posted = posting::post_setup_unwritten(&world).expect(case);
    let line = posted.not_judged.unwrap_or_default();
    assert!(line.starts_with("note: the stock carried from setup 'Setup2' into"), "{case}: {line}");
}

/// A setup with an own stock that somebody picked is never passed (#9982, the
/// question for #9817): the way passes only a setup that takes its stock over and
/// cuts nothing on another machine. Setup2 goes to Tormach and its Face is
/// suppressed with no path: the stock passes it. Setup3 holds a picked own block
/// in another hold: the stock enters it as its own new block, the raw 40 of it and
/// not the faced body of Setup1, and the generation of Last is not refused across
/// the passed machine.
#[test]
fn an_own_stock_setup_is_never_passed() {
    let case = "holds [0.0, 90.0, 180.0], passed Setup2, picked own block in Setup3";
    let (world, mut h) = job(&[0.0, 90.0, 180.0], false);
    middle(&world, &mut h, false, false);
    set_stock(&world, &mut h, "Setup3", square(40.0), 0.0);
    h.execute(&world, SetSetupStockSource::new(&world, "Setup3", StockSource::Own).expect("own"));
    generate(&world, &mut h, "Last").expect(case);
    assert_eq!(setup_stock::carry_refusal(&world, "Setup3"), None, "{case}");
    let incoming = setup_stock::incoming(&world, "Setup3").expect(case).max[2];
    assert!((incoming - 40.0).abs() < 1e-6, "{case}: the incoming top {incoming}");
    if let Err(why) = simulate_document(&world) {
        panic!("{case}: {why}");
    }
}

/// On one machine a cutter with no credit for a cut is no step of the chain, live
/// or suppressed: a torch, and a waterjet or laser with no path. Setup2 has an old
/// copy of 20 in the hold of Setup1. A chain that starts there judges `Last` on the
/// 20, where 39.5 stand. A jet or laser path has a credit (#9143): not a row here.
#[test]
fn a_cutter_on_the_same_machine_does_not_start_the_chain_on_an_old_copy() {
    for tool in CUTTERS {
        for (live, with_path) in [(true, true), (true, false), (false, true), (false, false)] {
            if with_path && tool != "PT-KERF-150" {
                continue;
            }
            let case = format!("{tool}, live {live}, path {with_path}");
            let (world, mut h) = job(&[0.0, 0.0, 90.0], true);
            kerf(&world, &mut h, tool);
            if with_path {
                generate(&world, &mut h, "Kerf").expect(&case);
            }
            for setup in ["Setup1", "Setup2", "Setup3"] {
                h.execute(&world, SetSetupMachine::builtin(&world, setup, "Tormach 770M").expect("machine"));
            }
            if !live {
                suppress(&world, &mut h, "Kerf");
            }
            let (origin, block) = rest::carried_stock_block(&world, "Last", Some("Setup3")).expect(&case).expect("a carry");
            assert!(origin == "Setup1" && (block.1.z - 40.0).abs() < 1e-6, "{case}: {origin}, {}", block.1.z);
        }
    }
}
