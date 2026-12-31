//! A wire thread insert (STI) declared on a Thread operation, end to end:
//! the model draws the hole at the insert's NOMINAL size, the operation
//! declares the STI minor and cuts the STI thread out to its major
//! circle. With the declaration the generator's verdict, the post gate
//! and the program simulation pass; without it - or with a nominal that
//! is not the model's wall - the same cut convicts.
//!
//! Provenance: our own synthetic fixture - an M3 x 0.5 insert (nominal
//! Ø3.0), its STI minor Ø3.1296 and depth 0.5413 x pitch (ISO 724, as the
//! generator cites it), a Ø3.15 tap drill inside the STI band. No part of
//! any real job.
//!
//! Gate map: covers app::operation (thread_op door, thread_rims,
//! tap_pair), sim::verify::thread_bore, sim::stock_sim::insert_bore,
//! app::stock_sim, app::posting.
//! Lane shape: runs in seconds.

mod thread_support;

use camcraft_app::cl::ThreadHand;
use camcraft_app::commands::{AlignPartToSetup, CreateOperation, CreateSetup, GenerateOperation, History, SetStock};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::operation::{OpParams, SrcRef, ThreadInsert};
use camcraft_app::posting;
use camcraft_app::schema::Location;
use camcraft_app::setup_align::AlignPreset;
use camcraft_app::stock::StockShape;
use camcraft_app::stock_sim::simulate_document;
use camcraft_app::tools::Tool;

use thread_support::*;

/// The insert's nominal radius, as CAD draws the hole.
const NOMINAL: f64 = 1.5;
/// The STI minor radius the operation declares: (3.0 + 0.2165 x 0.5) / 2.
const STI_MINOR: f64 = 1.5648;
const MILL: &str = "TM-0240-P050";
const M3: ThreadInsert = ThreadInsert { nominal_diameter: 3.0, pitch: 0.5 };

fn mill() -> Tool {
    Tool { material_group: "steel".into(), ..camcraft_app::thread_mill::thread_mill(2.4, 0.5, 0.0, 15.0) }
}

/// The STI thread at the origin (or at `x`), declaring `insert`.
fn sti(x: f64, insert: Option<ThreadInsert>) -> OpParams {
    let mut p = thread(STI_MINOR, None, ThreadHand::Right, true);
    if let OpParams::Thread { holes, insert: i, infeed, .. } = &mut p {
        holes[0].xy = Point2::new(x, 0.0);
        *i = insert;
        *infeed = 0.1;
    }
    p
}

/// A disc whose hole is drawn at `model_radius`, tap-drilled Ø3.15 ahead
/// (inside the STI band), then threaded by `params`.
fn run(model_radius: f64, params: OpParams) -> (flecs_ecs::prelude::World, Vec<String>) {
    let (world, mut history) = bare_world(model_radius, &[(MILL, mill())]);
    drill_ahead(&world, &mut history, 3.15, DRILL_FLOOR);
    make(&world, &mut history, MILL, params);
    let blocks = blocking(&world);
    (world, blocks)
}

#[test]
fn a_declared_insert_bore_cuts_clean_to_the_sti_major() {
    let (world, blocks) = run(NOMINAL, sti(0.0, Some(M3)));
    assert_eq!(blocks, Vec::<String>::new());
    assert_clean(&world);
}

/// #9142: the bore that the simulation credits ends where the default path
/// ends: one pitch past the exit up to 4 starts, a quarter of the lead after.
#[test]
fn the_credited_bore_of_a_through_hole_ends_at_the_default_run() {
    for (starts, run) in [(1, 0.5), (4, 0.5), (5, 0.625), (8, 1.0)] {
        let mut p = sti(0.0, Some(M3));
        let mut exit = f64::NAN;
        if let OpParams::Thread { holes, passes, break_through, .. } = &mut p {
            holes[0].through = true;
            exit = holes[0].floor_z;
            passes.starts = starts;
            *break_through = None;
        }
        let bores = camcraft_app::operation::thread_op::insert_bores(&mill(), &p);
        assert_eq!(bores.len(), 1, "{starts} starts");
        assert!((bores[0].floor - (exit - run)).abs() < 1e-9, "{starts} starts: {} for the exit {exit}", bores[0].floor);
    }
}

#[test]
fn the_same_cut_without_the_declaration_convicts() {
    let (world, blocks) = run(NOMINAL, sti(0.0, None));
    assert!(blocks.iter().any(|w| w.contains("gouge") || w.contains("past the finish")), "{blocks:?}");
    let sim = simulate_document(&world).expect("the program simulates");
    assert!(sim.dev.gouge_cells > 0, "the program sim sees the cut past the drawn wall");
}

#[test]
fn a_nominal_that_is_not_the_models_wall_convicts() {
    // The model's hole is drawn at r 1.3: neither the insert's nominal
    // circle nor the STI minor's band holds it.
    let (_, blocks) = run(1.3, sti(0.0, Some(M3)));
    assert!(!blocks.is_empty(), "the thread cuts past a wall the insert does not name");
    // Declared off the drawn wall's centre by more than the band: the
    // nominal circle about the declared axis is not the model's wall.
    let (_, blocks) = run(NOMINAL, sti(0.15, Some(M3)));
    assert!(!blocks.is_empty(), "an off-centre declaration grants nothing");
}

#[test]
fn an_insert_at_another_pitch_is_refused_by_name() {
    let (world, _) = bare_world(NOMINAL, &[(MILL, mill())]);
    let bad = sti(0.0, Some(ThreadInsert { nominal_diameter: 3.0, pitch: 0.45 }));
    let err = match CreateOperation::new(&world, "Thread1", MILL, SrcRef::Entity("disc".into()), bad) {
        Ok(_) => panic!("the door was meant to refuse"),
        Err(e) => e.to_string(),
    };
    assert!(err.contains("insert's pitch"), "{err}");
}

/// A disc from `z_bot` to `z_top` with a through hole drawn at `radius`, walls in 96 flats.
fn disc_slab(radius: f64, z_bot: f64, z_top: f64) -> Vec<Triangle> {
    let n = 96;
    let at = |r: f64, k: usize, z: f64| {
        let a = std::f64::consts::TAU * (k % n) as f64 / n as f64;
        Point3::new(r * a.cos(), r * a.sin(), z)
    };
    let quad = |a: Point3, b: Point3, c: Point3, d: Point3, f: &mut Vec<Triangle>| {
        f.push(Triangle::new(a, b, c));
        f.push(Triangle::new(a, c, d));
    };
    let mut f = Vec::new();
    for k in 0..n {
        let (o, i) = (18.0, radius);
        quad(at(o, k, z_bot), at(o, k + 1, z_bot), at(o, k + 1, z_top), at(o, k, z_top), &mut f);
        quad(at(o, k, z_top), at(o, k + 1, z_top), at(i, k + 1, z_top), at(i, k, z_top), &mut f);
        quad(at(i, k + 1, z_bot), at(i, k, z_bot), at(i, k, z_top), at(i, k + 1, z_top), &mut f);
        quad(at(o, k + 1, z_bot), at(o, k, z_bot), at(i, k, z_bot), at(i, k + 1, z_bot), &mut f);
    }
    f
}

/// A disc with a through hole drawn at `radius`, walls in 96 flats.
fn disc_through(radius: f64) -> Mesh {
    Mesh::from_facets(disc_slab(radius, BOTTOM, TOP))
}

/// Two-ear clevis/fork: upper ear z 12..20 with drawn `upper_r` through hole,
/// 7 mm air gap (z 5..12), and lower ear z 0..5 with drawn `lower_r` through hole.
fn fork_mesh(upper_r: f64, lower_r: f64) -> Mesh {
    let mut f = disc_slab(upper_r, 12.0, TOP);
    f.extend(disc_slab(lower_r, BOTTOM, 5.0));
    Mesh::from_facets(f)
}

/// Add Setup2 holding the part flipped (`FlipX`) with a waste-corner drill
/// so the program spans both setups.
fn add_flipped_setup2(world: &flecs_ecs::prelude::World, h: &mut History, stock_z_bot: f64) {
    h.execute(world, CreateSetup::new(world, None, Some("Setup1")).expect("Setup2"));
    h.execute(world, AlignPartToSetup::preset(world, "Setup2", AlignPreset::FlipX).expect("flip"));
    let at = Location { pos: Point3::new(0.0, 0.0, stock_z_bot), ..Location::default() };
    h.execute(world, SetStock::new(world, StockShape::Box { dx: 40.0, dy: 40.0, dz: TOP - stock_z_bot }, at).expect("stock"));
    let mut waste = drill(1.0, TOP - 2.0);
    if let OpParams::Drill { holes, top_z, .. } = &mut waste {
        holes[0].xy = Point2::new(19.0, 19.0);
        holes[0].entry_z = TOP + 4.0;
        *top_z = camcraft_app::operation::Height::fixed(TOP + 4.0);
    }
    h.execute(world, CreateOperation::new(world, "Waste2", DRILL, SrcRef::Stock, waste).expect("waste op"));
    h.execute(world, GenerateOperation::new(world, "Waste2").expect("generate waste"));
}

/// Through STI hole cut in Setup1 (tap drill and thread both break through),
/// then Setup2 holding the part flipped (`FlipX`) with a waste-corner drill
/// so the program spans both setups.
fn flipped_through(insert: Option<ThreadInsert>) -> (flecs_ecs::prelude::World, History) {
    let long = Tool { material_group: "steel".into(), ..camcraft_app::thread_mill::thread_mill(2.4, 0.5, 0.0, 25.0) };
    let (world, mut h) = bare_world_of(disc_through(NOMINAL), &[(MILL, long)]);
    h.execute(&world, CreateSetup::new(&world, None, None).expect("materialize Setup1"));
    let deep_drill = Tool { flute_len: 30.0, ..tap_drill(3.15) };
    h.execute(&world, camcraft_app::commands::AddTool::new(&world, DRILL, deep_drill).expect("drill"));
    let mut through = drill(3.15 * 0.5, BOTTOM);
    if let OpParams::Drill { holes, break_through, .. } = &mut through {
        holes[0].through = true;
        *break_through = Some(1.0);
    }
    h.execute(&world, CreateOperation::new(&world, "Drill1", DRILL, SrcRef::Entity("disc".into()), through).expect("drill op"));
    h.execute(&world, GenerateOperation::new(&world, "Drill1").expect("generate drill"));
    let mut p = sti(0.0, insert);
    if let OpParams::Thread { holes, break_through, .. } = &mut p {
        holes[0].floor_z = BOTTOM;
        holes[0].through = true;
        *break_through = Some(0.5);
    }
    make(&world, &mut h, MILL, p);
    add_flipped_setup2(&world, &mut h, BOTTOM);
    (world, h)
}

#[test]
fn a_through_insert_bore_is_held_by_its_declaration_once_the_part_is_turned_over() {
    // #9908: Setup2 reads the part flipped; Setup1's through STI bore opens
    // in both faces and is credited past the tap drill's break-through.
    let (world, _h) = flipped_through(Some(M3));
    assert_eq!(blocking(&world), Vec::<String>::new(), "the thread's own verdict");
    let sim = simulate_document(&world).expect("the program simulates");
    assert_eq!(sim.dev.gouge_cells, 0, "worst {} at {:?}", sim.dev.max_gouge, sim.dev.max_gouge_at);
    let gate = posting::verification_gate(&world);
    assert!(!gate.iter().any(|w| w.contains("gouge")), "{gate:?}");
    // Without the declaration, the same through cut convicts after the flip.
    let (world, _h) = flipped_through(None);
    let sim = simulate_document(&world).expect("the program simulates");
    assert!(sim.dev.gouge_cells > 0, "the turned-over verdict sees the cut past the drawn wall");
}

#[test]
fn a_through_insert_bore_with_stock_below_the_part_needs_the_tap_drills_reach() {
    // Stock extends 3 mm below the part bottom (z = -3..20), so the tap drill's
    // break-through (full radius to z = -1.0, tip to z = -1.95) cuts deeper into
    // waste stock than the thread's own exit run-out (z = -0.5). Including an
    // unthreaded waste hole in Drill1 prevents #6125 from shrinking the drill
    // below NOMINAL, so this test fails without `reach_through_bores`.
    let long = Tool { material_group: "steel".into(), ..camcraft_app::thread_mill::thread_mill(2.4, 0.5, 0.0, 25.0) };
    let (world, mut h) = bare_world_of(disc_through(NOMINAL), &[(MILL, long)]);
    let deep_stock = Location { pos: Point3::new(0.0, 0.0, -3.0), ..Location::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 40.0, dz: TOP + 3.0 }, deep_stock).expect("deep stock"));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("materialize Setup1"));
    let deep_drill = Tool { flute_len: 30.0, ..tap_drill(3.15) };
    h.execute(&world, camcraft_app::commands::AddTool::new(&world, DRILL, deep_drill).expect("drill"));
    let mut through = drill(3.15 * 0.5, BOTTOM);
    if let OpParams::Drill { holes, break_through, .. } = &mut through {
        holes[0].through = true;
        let mut waste = holes[0];
        waste.xy = Point2::new(19.0, 19.0);
        holes.push(waste);
        *break_through = Some(1.0);
    }
    h.execute(&world, CreateOperation::new(&world, "Drill1", DRILL, SrcRef::Stock, through).expect("drill op"));
    h.execute(&world, GenerateOperation::new(&world, "Drill1").expect("generate drill"));
    let mut p = sti(0.0, Some(M3));
    if let OpParams::Thread { holes, break_through, .. } = &mut p {
        holes[0].floor_z = BOTTOM;
        holes[0].through = true;
        *break_through = Some(0.5);
    }
    make(&world, &mut h, MILL, p);

    let sim1 = simulate_document(&world).expect("single setup with stock below part simulates");
    assert_eq!(sim1.dev.gouge_cells, 0, "single-setup worst {} at {:?}", sim1.dev.max_gouge, sim1.dev.max_gouge_at);

    add_flipped_setup2(&world, &mut h, BOTTOM);
    let sim2 = simulate_document(&world).expect("flipped setup with stock below part simulates");
    assert_eq!(sim2.dev.gouge_cells, 0, "flipped worst {} at {:?}", sim2.dev.max_gouge, sim2.dev.max_gouge_at);
}

#[test]
fn a_fork_with_a_lower_ear_keeps_the_threads_floor_in_one_setup_and_after_a_flip() {
    // Upper ear z 12..20 (drawn 3.0 mm, through STI M3, exit at z=12, run-out to z=11.5),
    // air gap z 5..12, lower ear z 0..5 (drawn 3.2 mm). A 3.15 tap drill and a 1.0 mm
    // pilot drill through both ears must NOT extend the upper ear's insert credit down
    // through the lower ear; an oversized D3.6 cutter (r=1.8 inside [1.5, 1.8354])
    // through the lower ear must convict in both single-setup and flipped programs.
    let long = Tool { material_group: "steel".into(), ..camcraft_app::thread_mill::thread_mill(2.4, 0.5, 0.0, 25.0) };
    let (world, mut h) = bare_world_of(fork_mesh(NOMINAL, 1.6), &[(MILL, long)]);
    h.execute(&world, CreateSetup::new(&world, None, None).expect("materialize Setup1"));
    let deep_drill = Tool { flute_len: 30.0, ..tap_drill(3.15) };
    h.execute(&world, camcraft_app::commands::AddTool::new(&world, DRILL, deep_drill).expect("drill"));
    let small_drill = Tool { flute_len: 30.0, ..tap_drill(1.0) };
    h.execute(&world, camcraft_app::commands::AddTool::new(&world, "SMALL-DRILL", small_drill).expect("small drill"));
    let wide_drill = Tool { flute_len: 30.0, ..tap_drill(3.6) };
    h.execute(&world, camcraft_app::commands::AddTool::new(&world, "WIDE-DRILL", wide_drill).expect("wide drill"));

    let mut through = drill(3.15 * 0.5, BOTTOM);
    if let OpParams::Drill { holes, break_through, .. } = &mut through {
        holes[0].through = true;
        *break_through = Some(1.0);
    }
    h.execute(&world, CreateOperation::new(&world, "Drill1", DRILL, SrcRef::Stock, through).expect("drill op"));
    h.execute(&world, GenerateOperation::new(&world, "Drill1").expect("generate drill"));

    let mut p = sti(0.0, Some(M3));
    if let OpParams::Thread { holes, break_through, .. } = &mut p {
        holes[0].floor_z = 12.0;
        holes[0].through = true;
        *break_through = Some(0.5);
    }
    make(&world, &mut h, MILL, p);

    let mut overcut = drill(1.8, BOTTOM);
    if let OpParams::Drill { holes, .. } = &mut overcut {
        holes[0].through = true;
    }
    h.execute(&world, CreateOperation::new(&world, "Overcut", "WIDE-DRILL", SrcRef::Stock, overcut).expect("overcut op"));
    h.execute(&world, GenerateOperation::new(&world, "Overcut").expect("generate overcut"));

    let mut late_small = drill(0.5, BOTTOM);
    if let OpParams::Drill { holes, break_through, .. } = &mut late_small {
        holes[0].through = true;
        *break_through = Some(1.0);
    }
    h.execute(&world, CreateOperation::new(&world, "LateSmall", "SMALL-DRILL", SrcRef::Stock, late_small).expect("small op"));
    h.execute(&world, GenerateOperation::new(&world, "LateSmall").expect("generate small op"));

    let sim1 = simulate_document(&world).expect("fork single setup simulates");
    assert!(sim1.dev.gouge_cells > 0, "lower ear overcut must convict in single setup");

    add_flipped_setup2(&world, &mut h, BOTTOM);
    let sim2 = simulate_document(&world).expect("fork flipped simulates");
    assert!(sim2.dev.gouge_cells > 0, "lower ear overcut must convict after flip");
}

#[test]
fn a_blind_insert_bore_credits_its_entry_face_after_a_flip_and_not_its_opposite_face() {
    // Blind STI hole in Setup1 (top 20 -> floor 8, drill to 4), flipped in Setup2.
    let (world, mut h) = bare_world(NOMINAL, &[(MILL, mill())]);
    h.execute(&world, CreateSetup::new(&world, None, None).expect("materialize Setup1"));
    drill_ahead(&world, &mut h, 3.15, DRILL_FLOOR);
    make(&world, &mut h, MILL, sti(0.0, Some(M3)));
    add_flipped_setup2(&world, &mut h, BOTTOM);
    let sim = simulate_document(&world).expect("flipped blind bore simulates");
    assert_eq!(sim.dev.gouge_cells, 0, "blind bore entry face credited on underside: {:?}", sim.dev.max_gouge_at);

    // Cutting from Setup2's opposite (solid) face into the [1.5, 1.8354] ring must convict
    // the exact same number of cells as the identical Setup2 cut with no Setup1 insert.
    h.execute(&world, camcraft_app::commands::AddTool::new(&world, "BACK-DRILL", tap_drill(3.5)).expect("back drill"));
    let back_cut = drill(1.75, TOP - 5.0);
    h.execute(&world, CreateOperation::new(&world, "BackGouge", "BACK-DRILL", SrcRef::Stock, back_cut.clone()).expect("back op"));
    h.execute(&world, GenerateOperation::new(&world, "BackGouge").expect("generate back op"));
    let with_insert = simulate_document(&world).expect("program with back gouge simulates");

    let (bare, mut bh) = bare_world(NOMINAL, &[(MILL, mill())]);
    bh.execute(&bare, CreateSetup::new(&bare, None, None).expect("Setup1"));
    bh.execute(&bare, camcraft_app::commands::AddTool::new(&bare, DRILL, tap_drill(3.15)).expect("drill"));
    bh.execute(&bare, camcraft_app::commands::AddTool::new(&bare, "BACK-DRILL", tap_drill(3.5)).expect("back drill"));
    let mut dummy = drill(1.0, TOP - 5.0);
    if let OpParams::Drill { holes, .. } = &mut dummy {
        holes[0].xy = Point2::new(19.0, 19.0);
    }
    bh.execute(&bare, CreateOperation::new(&bare, "Waste1", DRILL, SrcRef::Stock, dummy).expect("waste1"));
    bh.execute(&bare, GenerateOperation::new(&bare, "Waste1").expect("gen waste1"));
    add_flipped_setup2(&bare, &mut bh, BOTTOM);
    bh.execute(&bare, CreateOperation::new(&bare, "BackGouge", "BACK-DRILL", SrcRef::Stock, back_cut).expect("back op"));
    bh.execute(&bare, GenerateOperation::new(&bare, "BackGouge").expect("gen back op"));
    let without_insert = simulate_document(&bare).expect("control without insert simulates");

    assert!(without_insert.dev.gouge_cells > 0);
    assert!(
        with_insert.dev.gouge_cells >= without_insert.dev.gouge_cells,
        "blind bore must not credit opposite-face ring columns: with={}, without={}",
        with_insert.dev.gouge_cells,
        without_insert.dev.gouge_cells
    );
}
