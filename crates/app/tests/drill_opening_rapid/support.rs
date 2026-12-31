//! The shared fixtures of the #9651 suite: the post lists, the world
//! builders, the matrix runner and the issue's own chain as the posts read
//! it. The tests live in the parent file, the G-code word readers in
//! `words.rs`, the Klartext row's own fixtures in `klartext.rs`, and the
//! warning-refusal and expected-writer policy in `writers.rs`.
//!
//! Provenance: our own tests over our own posts and stream format.

use flecs_ecs::prelude::World;

use camcraft_app::cl::DeepPeck;
use camcraft_app::cl::Toolpath;
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, LoadMachine, SelectPost, SetStock};
use camcraft_app::drilling::{drill, BreakThroughFrom, CycleChoice, CycleParams, Hole, THROUGH_CLEAR};
use camcraft_app::geo2d::Point2;
use camcraft_app::machine::{Coolant, Machine};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::post::{cnc, dump, engine, Dump};
use camcraft_app::posting;
use camcraft_app::schema::{PostOptions, PostRef};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{catalog, Tool};
use camcraft_app::world::new_world;
use std::path::{Path, PathBuf};

/// Every mill post that answers to a drilling operation, and every lathe
/// post. A post that refuses the job with a reason satisfies the law too.
pub(crate) const MILL_POSTS: &[&str] = &[
    "centroid-mill",
    "fanuc",
    "haas",
    "sinumerik",
    "sinumerik-810m",
    "mazak",
    "doosan-dnm",
    "grblhal",
    "tormach",
    "heidenhain",
    "heidenhain-klartext",
    "linuxcnc",
    "mach3",
    "mach4",
    "grbl",
    "tinyg",
    "carvera",
    "richauto",
    "agie-native",
    "fluidnc",
];

pub(crate) const LATHE_POSTS: &[&str] = &[
    "fanuc-lathe",
    "haas-lathe",
    "centroid-lathe",
    "doosan-puma-lathe",
    "sinumerik-lathe",
    "tormach-lathe",
];

/// The posts the issue names (#9651 rework decision): with the deep-hole
/// group set and the clearance at the R plane, each of these must WRITE the
/// job and open it with a rapid over the hole. The list is the point of the
/// row: a post that starts refusing the group chain can no longer turn the
/// test green by refusing it.
pub(crate) const MUST_WRITE: &[&str] = &[
    "centroid-mill",
    "fanuc-lathe",
    "haas-lathe",
    "centroid-lathe",
    "doosan-puma-lathe",
    "sinumerik-lathe",
];

/// The R plane is the part's top: `generate.rs` maps `top_z` to the
/// cycle's `r_z`, and `retract_z` to the hop plane between holes. The bug
/// case is a clearance at or below that top.
pub(crate) const STOCK_TOP: f64 = 50.0;
pub(crate) const FLOOR: f64 = 20.0;

pub(crate) fn repo(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../").join(rel)
}

pub(crate) fn read(rel: &str) -> String {
    std::fs::read_to_string(repo(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

pub(crate) fn drill_tool() -> Tool {
    let mut t = catalog()
        .into_iter()
        .find(|(n, _)| *n == "DR-0400")
        .map(|(_, t)| t)
        .expect("catalog drill DR-0400");
    t.diameter = 5.0;
    t.shank_d = 5.0;
    t.rpm = 1800.0;
    t.feed = 180.0;
    // #84's reach law holds a drill to its usable flute: the 30 mm deep
    // hole needs a flute that reaches it (a long-flute drill, as the deep
    // hole of #9651 is drilled), else generate refuses by name before any
    // post runs.
    t.flute_len = 40.0;
    t
}

/// The deep-hole group of the issue's job: a 0.5 mm decrement per peck off
/// the 4 mm peck down to a 1 mm least peck, chip break at 2 mm with its
/// retract at 1 mm, advance stop 0.5 mm, no deepened start. Every value
/// passes the group's own law (`crates/cl/src/cl/deep_peck.rs`) at peck 4.0.
pub(crate) fn group() -> DeepPeck {
    DeepPeck {
        decrement: 0.5,
        min_peck: 1.0,
        chip_break_depth: 2.0,
        chip_break_retract: 1.0,
        advance_stop: 0.5,
        start_depth: 0.0,
        preposition_feed: None,
    }
}

pub(crate) fn deep_hole_op(clearance_z: f64) -> OpParams {
    deep_hole_op_at(clearance_z, STOCK_TOP, None)
}

/// The deep-hole op at the stated clearance, R plane (`top_z`) and group.
pub(crate) fn deep_hole_op_at(clearance_z: f64, top_z: f64, deep_peck: Option<DeepPeck>) -> OpParams {
    OpParams::Drill {
        break_through: None,
        break_through_from: Default::default(),
        clearance_z: Height::fixed(clearance_z),
        retract_z: None,
        top_z: Height::fixed(top_z),
        bottom_z: None,
        cycle: CycleChoice::Deep,
        peck: 4.0,
        dwell: 0.0,
        feed: 180.0,
        plunge_feed: 100.0,
        holes: vec![Hole {
            xy: Point2::new(20.0, 20.0),
            radius: 2.5,
            entry_z: STOCK_TOP,
            floor_z: FLOOR,
            through: false,
            stepped: false,
        }],
        cross: Vec::new(),
        picks: Default::default(),
        deep_peck,
    }
}

/// A mill world with one deep hole (30 mm, six diameters) at the stated
/// clearance. The R plane is the part's top (STOCK_TOP).
pub(crate) fn mill_world(clearance_z: f64) -> World {
    mill_world_cycle(clearance_z, CycleChoice::Deep)
}

/// A mill world with the deep hole at the stated clearance and cycle choice
/// (#10162 point 3: the matrix comparison runs a plain drill and a tap beside
/// the deep choice with no group).
pub(crate) fn mill_world_cycle(clearance_z: f64, cycle: CycleChoice) -> World {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, LoadMachine::builtin(&world, "EMCO VMC-200").expect("VMC-200 mounts"));
    let stock =
        SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 40.0, dz: STOCK_TOP }, Default::default());
    h.execute(&world, stock.expect("stock"));
    h.execute(&world, AddTool::new(&world, "5MM DRILL", drill_tool()).expect("T1"));
    let mut op = deep_hole_op(clearance_z);
    if let OpParams::Drill { cycle: c, .. } = &mut op {
        *c = cycle;
    }
    h.execute(&world, CreateOperation::new(&world, "Deep Hole", "5MM DRILL", SrcRef::Stock, op).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "Deep Hole").expect("generate"));
    world
}

/// #10162 point 2: the issue's case through the app's own posting path -
/// the EMCO VMC-200 (the safe-retract machine), the deep hole at the stated
/// clearance, and the TinyG post selected.
pub(crate) fn tinyg_world(clearance_z: f64) -> World {
    let world = mill_world_cycle(clearance_z, CycleChoice::Deep);
    let mut h = History::default();
    h.execute(&world, SelectPost::new(&world, PostRef::Named("TinyG".into())).expect("TinyG serves the mill"));
    world
}

pub(crate) fn lathe() -> Machine {
    Machine {
        model: "TestBench lathe".into(),
        vendor: "Camcraft Testbench".into(),
        kind: Some("lathe".into()),
        spindle_min: Some(25.0),
        spindle_max: Some(12000.0),
        coolants: vec![Coolant { name: "Flood".into(), m_code: "M8".into() }],
        ..Default::default()
    }
}

/// A lathe world with the same deep hole on the axis (the axial hole of a
/// lathe Drill).
pub(crate) fn lathe_world(clearance_z: f64) -> World {
    let world = new_world();
    let mut h = History::default();
    h.execute(
        &world,
        LoadMachine::new(&world, "bench.mch".into(), Some(lathe())).expect("lathe mounts"),
    );
    let stock = SetStock::new(
        &world,
        StockShape::Cylinder { diameter: 20.0, height: STOCK_TOP },
        Default::default(),
    );
    h.execute(&world, stock.expect("stock"));
    h.execute(&world, AddTool::new(&world, "5MM DRILL", drill_tool()).expect("T1"));
    let mut op = deep_hole_op(clearance_z);
    if let OpParams::Drill { holes, .. } = &mut op {
        holes[0].xy = Point2::new(0.0, 0.0);
    }
    h.execute(&world, CreateOperation::new(&world, "Deep Hole", "5MM DRILL", SrcRef::Stock, op).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "Deep Hole").expect("generate"));
    world
}

/// One row per post: the stem, then the engine result mapped to
/// (program, warnings) or the engine error.
pub(crate) type Row = (String, Result<(String, Vec<String>), String>);

/// Run every post over the world's generated records.
pub(crate) fn matrix(world: &World, posts: &[&str]) -> Vec<Row> {
    let records = posting::stream_records(world).expect("the generated records");
    let stream = cnc::serialize(&records);
    let machine = posting::machine_value(world);
    let options = posting::options_value(PostOptions::default());
    posts
        .iter()
        .map(|stem| {
            let cps = read(&format!("assets/posts/{stem}.cps"));
            let row = match engine::run_with(&cps, &machine, &stream, &options) {
                Ok(out) => Ok((out.program, out.warnings)),
                Err(e) => Err(format!("{e}")),
            };
            ((*stem).to_string(), row)
        })
        .collect()
}

/// #9651: the job of the issue as the motion generator makes it - one deep
/// hole on the spindle axis (0, 0), the deep-hole group set, the clearance
/// AT the R plane (the part's top). Built by `drilling::drill` itself, not
/// by the app's command door: the app refuses the group on a lathe machine
/// by name, and the posts the issue names include four lathes, so the chain
/// goes straight to the dump. The hole stands where `generate.rs` would put
/// an axial hole of a lathe job, and `BreakThroughFrom::Tip` is the shape
/// that resolution states for it.
pub(crate) fn issue_chain() -> Toolpath {
    let tool = drill_tool();
    let hole = Hole {
        xy: Point2::new(0.0, 0.0),
        radius: 2.5,
        entry_z: STOCK_TOP,
        floor_z: FLOOR,
        through: false,
        stepped: false,
    };
    let params = CycleParams {
        material_top: &[],
        through_clear: THROUGH_CLEAR,
        break_through_from: BreakThroughFrom::Tip,
        clearance_z: STOCK_TOP,
        r_z: STOCK_TOP,
        hop_z: None,
        bottom_z: Some(FLOOR),
        cycle: CycleChoice::Deep,
        peck: 4.0,
        dwell: 0.0,
        feed: 180.0,
        plunge_feed: 100.0,
        tool: &tool,
        holes: &[hole],
        deep: Some(group()),
    };
    drill(&params).expect("the generator makes the chain of the issue's job")
}

/// The issue's chain as the posts read it: the dump of the chain with the
/// tool and stock of the job, serialized to the stream format.
pub(crate) fn issue_stream() -> String {
    cnc::serialize(&dump(&issue_chain(), &issue_dump(STOCK_TOP, "5MM DRILL", "drill", 5.0, 1800.0)))
}

/// The dump of one motion-layer chain: the tool the stream carries and the
/// stated clearance, the shape every row of the suite dumps with.
pub(crate) fn issue_dump<'a>(
    clearance_z: f64,
    tool_name: &'a str,
    tool_kind: &'a str,
    tool_diameter: f64,
    rpm: f64,
) -> Dump<'a> {
    Dump {
        op_name: "Deep Hole",
        tool_number: 1,
        tool_name,
        tool_kind,
        tool_diameter,
        rpm,
        clearance_z,
        retract_z: STOCK_TOP,
        top_z: STOCK_TOP,
        stock: [-30.0, 30.0, -20.0, 20.0],
        stock_top_z: STOCK_TOP,
        stock_bottom_z: Some(0.0),
        ..Dump::default()
    }
}

/// The machine value each named post reads - the same files the #4095 chain
/// audit gives them: the raw machine JSON for the lathes and the mill post,
/// and for Sinumerik the lathe file parsed and mirrored, whose script walks
/// the checker's machine grammar.
pub(crate) fn machine_for(stem: &str) -> serde_json::Value {
    if stem == "sinumerik-lathe" {
        let parsed = camcraft_post::machine::parse_mch(&read("assets/machines/lathe.mch")).expect("the lathe file");
        return camcraft_post::post::machine::mirror(&parsed);
    }
    let file = if LATHE_POSTS.contains(&stem) { "lathe.mch" } else { "3axis-vmc.mch" };
    serde_json::from_str(&read(&format!("assets/machines/{file}"))).expect("machine json")
}

/// Run one named post over the issue's stream, with the machine options the
/// #4095 audit gives Doosan and Sinumerik.
pub(crate) fn run_issue_post(stem: &str, stream: &str) -> Result<(String, Vec<String>), String> {
    let cps = read(&format!("assets/posts/{stem}.cps"));
    let machine = machine_for(stem);
    let res = if stem == "doosan-puma-lathe" {
        let opts = serde_json::json!({
            "gcodeSystem": "A",
            "machineUnits": "mm",
            "dpiMode": "0",
            "leastInputIncrement": "0.001mm",
            "tWordDigits": "4",
            "spindlePWord": "none",
            "extendedOffsets": "48",
            "rigidTapOption": "enabled",
            "g76Format": "two-block"
        });
        engine::run_with(&cps, &machine, stream, &opts)
    } else if stem == "sinumerik-lathe" {
        let opts = serde_json::json!({
            "variant": "808d",
            "toolChangeMode": "direct",
            "toolChangeFixedPoint": "fp1"
        });
        engine::run_with(&cps, &machine, stream, &opts)
    } else {
        engine::run(&cps, &machine, stream)
    };
    res.map(|out| (out.program, out.warnings)).map_err(|e| format!("{e}"))
}

/// #9651 decision row: the same job a user can post end to end - the group
/// set, the R plane 2 mm over the part's top and the clearance 1 mm over
/// it. Below R, so the chain opens with the approach rapid; above the stock
/// top, so #9585's gate holds nothing.
pub(crate) fn postable_world() -> World {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, LoadMachine::builtin(&world, "EMCO VMC-200").expect("VMC-200 mounts"));
    let stock =
        SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 40.0, dz: STOCK_TOP }, Default::default());
    h.execute(&world, stock.expect("stock"));
    h.execute(&world, AddTool::new(&world, "5MM DRILL", drill_tool()).expect("T1"));
    h.execute(&world, SelectPost::new(&world, PostRef::Named("Haas".into())).expect("Haas serves the mill"));
    h.execute(
        &world,
        CreateOperation::new(
            &world,
            "Deep Hole",
            "5MM DRILL",
            SrcRef::Stock,
            deep_hole_op_at(STOCK_TOP + 1.0, STOCK_TOP + 2.0, Some(group())),
        )
        .expect("create"),
    );
    h.execute(&world, GenerateOperation::new(&world, "Deep Hole").expect("generate"));
    world
}
