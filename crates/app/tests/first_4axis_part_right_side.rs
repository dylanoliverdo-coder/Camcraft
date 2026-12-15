//! #5666: the "Your first 4-axis part" job on a microARC 4 on the RIGHT side
//! of the table (`tormach-770mx-microarc4-right.mch`, `axis` [-1, 0, 0]).
//! The right-side setup is the left-side setup of `first_4axis_part.rs`
//! turned 180 degrees about Z: the chuck at +X, the bar running to +X from
//! the free end face at X0, Y0 Z0 on the A centreline. The model, the stock
//! and each operation are turned with it. The guide section "A rotary on the
//! right side of the table" (`continuous-4-axis.md`) states what this test
//! pins: the right-side program is the left-side program with the sign of
//! each X, Y, I and J word changed, and the same Z words and A words, except
//! that the face under the bar posts `G0 A-180` in place of `G0 A180`.
//! Provenance: our own test over our own commands, machine files and post.
//!
//! Gate map (M4.4): covers app::posting (post_setup, verification_gate),
//! post::post (tormach.cps), app::operation (tilted Slot), app::machine.

use camcraft_app::commands::{
    AddTool, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, LoadMachine, SelectPost,
    SetSetupWcsFromPivot, SetStock, SetUnits,
};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::Point3;
use camcraft_app::machining3d::Entry3D;
use camcraft_app::operation::{Height, HeightReference, OpParams, SrcRef, Tilt};
use camcraft_app::schema::{Location, PostRef};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, ToolKind, catalog};
use camcraft_app::units::Unit;
use camcraft_app::{machine, posting};
use flecs_ecs::prelude::World;
use std::path::{Path, PathBuf};

const IN: f64 = 25.4;
const R: f64 = 0.375 * IN;
const STICK: f64 = 1.5 * IN;
const LEFT: &str = "Tormach 770MX + microARC 4";
const RIGHT: &str = "Tormach 770MX + microARC 4 (right side)";
const MODEL: &str = "examples/models/first-4axis-part.obj";
/// The index words of the five operations on the right side. They are the
/// left-side words, but the face under the bar posts `G0 A-180` where the
/// left side posts `G0 A180`: the same position, reached from A90 by a turn
/// the other way (the post negates the tool angle 180 for `axis` [-1, 0, 0]).
const INDEXES: [&str; 5] = ["G0 A-90", "G0 A0", "G0 A90", "G0 A-180", "G0 A0"];

fn repo(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../").join(rel)
}

fn ok<T, E: std::fmt::Debug>(r: Result<T, E>, what: &str) -> T {
    r.unwrap_or_else(|e| panic!("{what}: {e:?}"))
}

/// The tools of the walkthrough (`first_4axis_part.rs`).
fn tool(dia_in: f64, flute_in: f64, rpm: f64, feed_ipm: f64) -> Tool {
    let (_, mut t) = catalog().into_iter().next().expect("the catalog's first entry");
    assert_eq!(t.kind, ToolKind::EndMill);
    t.diameter = dia_in * IN;
    t.shank_d = t.diameter;
    t.flute_len = flute_in * IN;
    t.rpm = rpm;
    t.feed = feed_ipm * IN;
    t
}

fn index(a_deg: f64, b_deg: f64) -> Option<Tilt> {
    Some(Tilt { basis_version: 1, a_deg, b_deg, origin: [0.0; 3] })
}

#[allow(clippy::too_many_arguments)]
fn slot(a: (f64, f64), b: (f64, f64), width: f64, depth: f64, stepdown: f64, feed: f64, plunge: f64, tilt: Option<Tilt>) -> OpParams {
    let above = |offset_in: f64| Height::of(HeightReference::TopOfStock, offset_in * IN);
    OpParams::Slot {
        a: Point2::new(a.0 * IN, a.1 * IN),
        b: Point2::new(b.0 * IN, b.1 * IN),
        width: width * IN,
        stock_to_leave: 0.0,
        clearance_z: above(0.5),
        retract_z: None,
        top_z: above(0.0),
        bottom_z: above(-depth),
        stepdown: stepdown * IN,
        stepover: 3.0,
        feed: feed * IN,
        plunge_feed: plunge * IN,
        climb: true,
        entry: Entry3D::Plunge,
        helix_radius: 1.0, blend_turns: false, blend_radius: None,
        links: camcraft_app::links::Links::PLANAR,
        tilt,
        extend_start: 0.0,
        extend_end: 0.0,
        floor_radius: 0.0,
        picks: Default::default(),
    }
}

fn flat(start_x: f64, end_x: f64, height: f64, tilt: Option<Tilt>) -> OpParams {
    let depth = 0.375 - height;
    slot((start_x, 0.0), (end_x, 0.0), 0.25, depth, depth, 15.0, 4.0, tilt)
}

/// The OBJ turned 180 degrees about Z: x and y of each vertex and normal
/// change sign. A turn keeps the winding of each facet.
fn turned_obj(text: &str) -> String {
    let turn = |l: &str, tag: &str| -> Option<String> {
        let rest = l.strip_prefix(tag)?;
        let v: Vec<f64> = rest.split_whitespace().map(|w| w.parse().expect("an OBJ number")).collect();
        assert_eq!(v.len(), 3, "{l}");
        Some(format!("{tag}{} {} {}", -v[0], -v[1], v[2]))
    };
    let mut out = String::new();
    for l in text.lines() {
        out.push_str(&turn(l, "v ").or_else(|| turn(l, "vn ")).unwrap_or_else(|| l.to_string()));
        out.push('\n');
    }
    out
}

/// The walkthrough job, on the left side (`s` = 1) or turned 180 degrees
/// about Z onto the right side (`s` = -1). A face with tool axis A `a`
/// turns to tool axis A `-a`; the B180 face stays B180. Each plane's own X
/// and Y change sign with the turn.
fn build(machine_name: &str, s: f64) -> World {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&world, ok(LoadMachine::builtin(&world, machine_name), "machine"));
    h.execute(&world, ok(SetUnits::new(&world, Unit::Inches), "inch document"));
    h.execute(&world, ok(SelectPost::new(&world, PostRef::Named("Tormach PathPilot".into())), "post"));
    let obj = std::fs::read_to_string(repo(MODEL)).expect("the model file");
    let obj = if s < 0.0 { turned_obj(&obj) } else { obj };
    h.execute(&world, ok(ImportModel::from_bytes("first-4axis-part.obj", obj.as_bytes(), None), "model"));
    let stock = SetStock::new(
        &world,
        StockShape::Box { dx: STICK, dy: 2.0 * R, dz: 2.0 * R },
        Location { pos: Point3::new(-s * STICK / 2.0, 0.0, -R), ..Location::default() },
    );
    h.execute(&world, ok(stock, "stock"));
    // #5455: G54 Y0 Z0 is on the A centreline on each side, so the WCS origin is on the pivot.
    h.execute(&world, ok(CreateSetup::new(&world, None, None), "setup"));
    h.execute(&world, ok(SetSetupWcsFromPivot::new(&world, "Setup1", Some([0.0; 3])), "pivot"));
    h.execute(&world, ok(AddTool::new(&world, "EM 1/4", tool(0.25, 0.75, 6000.0, 15.0)), "T1"));
    h.execute(&world, ok(AddTool::new(&world, "EM 1/8", tool(0.125, 0.375, 8000.0, 8.0)), "T2"));
    let ops: [(&str, &str, OpParams); 5] = [
        ("Flat A-90", "EM 1/4", flat(-0.90 * s, -0.40 * s, 0.355, index(-90.0 * s, 0.0))),
        ("Flat A0", "EM 1/4", flat(-0.75 * s, -0.25 * s, 0.360, None)),
        ("Flat A90", "EM 1/4", flat(-s, -0.60 * s, 0.357, index(90.0 * s, 0.0))),
        ("Flat A180", "EM 1/4", flat(-0.50 * s, -0.20 * s, 0.354, index(0.0, 180.0))),
        ("Cross slot A0", "EM 1/8", slot((-0.5 * s, -0.16 * s), (-0.5 * s, 0.16 * s), 0.125, 0.030, 0.010, 8.0, 2.0, None)),
    ];
    for (name, t, p) in ops {
        h.execute(&world, ok(CreateOperation::new(&world, name, t, SrcRef::Stock, p), name));
        h.execute(&world, ok(GenerateOperation::new(&world, name), name));
    }
    world
}

fn post(world: &World, tag: &str) -> String {
    let out = std::env::temp_dir().join(format!("camcraft_first_4axis_right_{tag}_{}.nc", std::process::id()));
    let posted = posting::post_setup(world, &out);
    let _ = std::fs::remove_file(&out);
    posted.unwrap_or_else(|e| panic!("the {tag} job must post: {e}")).program
}

/// One program line with the sign of each X, Y, I and J word changed.
fn turned_line(l: &str) -> String {
    if l.starts_with('(') {
        return l.to_string();
    }
    let flip = |w: &str| -> String {
        let Some(letter @ ('X' | 'Y' | 'I' | 'J')) = w.chars().next() else { return w.to_string() };
        match &w[1..] {
            v if v.parse::<f64>().map_or(true, |x| x == 0.0) => w.to_string(),
            v => match v.strip_prefix('-') {
                Some(pos) => format!("{letter}{pos}"),
                None => format!("{letter}-{v}"),
            },
        }
    };
    l.split(' ').map(flip).collect::<Vec<_>>().join(" ")
}

#[test]
fn the_right_side_file_states_the_reversed_a_and_mounts() {
    let world = build(RIGHT, -1.0);
    let (_, mch) = machine::of(&world);
    let mch = mch.expect("the mounted machine");
    assert_eq!(mch.model, RIGHT);
    let check = ok(machine::check_document(&world, &mch), "the machine check");
    assert!(check.is_ok(), "{:?}", check.problems);
    let gate = posting::verification_gate(&world);
    assert!(gate.is_empty(), "the post gate is silent: {gate:?}");
    let text = posting::builtin_machine_text(RIGHT).expect("the right-side file ships");
    let left = posting::builtin_machine_text(LEFT).expect("the left-side file ships");
    assert!(text.contains(r#""axis": [-1.0, 0.0, 0.0]"#), "the right side states the reversed A");
    // Only the name, the description and the axis sign differ.
    let strip = |t: &str| {
        t.lines()
            .filter(|l| !l.contains("\"model\"") && !l.contains("\"description\""))
            .map(|l| l.replace("[-1.0, 0.0, 0.0]", "[1.0, 0.0, 0.0]"))
            .collect::<Vec<_>>()
    };
    assert_eq!(strip(text), strip(left),"the right-side file is the left-side file with A reversed");
}

#[test]
fn the_first_4axis_part_on_the_right_side_posts_the_turned_program() {
    let left = post(&build(LEFT, 1.0), "left");
    let right = post(&build(RIGHT, -1.0), "right");
    let idx: Vec<&str> = right.lines().filter(|l| l.starts_with("G0 A")).collect();
    assert_eq!(idx, INDEXES, "{right}");
    let left_idx: Vec<&str> = left.lines().filter(|l| l.starts_with("G0 A")).collect();
    assert_eq!(left_idx, ["G0 A-90", "G0 A0", "G0 A90", "G0 A180", "G0 A0"], "{left}");
    // Each cut runs to +X from X0, inside the 1.5" stick-out.
    for l in right.lines().filter(|l| l.starts_with("G1 ")) {
        for w in l.split(' ').filter(|w| w.starts_with('X')) {
            let x: f64 = w[1..].parse().expect("an X number");
            assert!((0.0..=1.5).contains(&x), "{l}");
        }
    }
    // The post drops the parentheses of the name inside its comment.
    assert!(right.starts_with("(Tormach 770MX + microARC 4 right side)\nG20 "), "an inch PathPilot program: {right}");
    let want: Vec<String> = left
        .lines()
        .skip(1)
        .map(turned_line)
        .map(|l| if l == "G0 A180" { "G0 A-180".to_string() } else { l })
        .collect();
    let have: Vec<&str> = right.lines().skip(1).collect();
    assert_eq!(have, want, "the right-side program is the left-side program turned about Z\n--- left\n{left}\n--- right\n{right}");
}
