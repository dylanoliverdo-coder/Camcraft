//! #9585: a hole operation whose Clearance is under the top of the stock and under its R plane. The path starts at
//! the R plane, but a post writes the Clearance before the first X/Y, so the first rapid ran inside the uncut
//! block and the program posted. The check reads the height that the post writes, for each cycle.
//!
//! Provenance: our own synthetic fixtures (a 70 x 50 x 12 block with its top at Z2, a round bar, 6 mm holes), specced
//! from the Prime Directive and the shop rule "never traverse through uncut stock"; no vendor material.
//!
//! Gate map (#9585): covers app::operation (first_traverse, first_traverse_posed, first_traverse_live), app::posting.

use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SelectPost, SetStock};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Mesh, Point3};
use camcraft_app::model;
use camcraft_app::operation::{self, Height, OpParams, SrcRef};
use camcraft_app::posting;
use camcraft_app::schema::{Location, PostRef};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, ToolKind, catalog};
use camcraft_app::verify::Warning;
use flecs_ecs::prelude::World;

#[allow(dead_code)]
#[path = "../common/solid_part.rs"]
mod solid_part;

const TOP: f64 = 2.0;
const LOW: f64 = 1.0;
const POSTS: [&str; 2] = ["LinuxCNC", "Fanuc"];

/// The tool `name` of the catalog; `BAR` is the boring bar made for a 6 mm hole.
fn tool(name: &str) -> Tool {
    let of = |n: &str| catalog().into_iter().find(|(c, _)| *c == n).expect("catalog").1;
    if name == "BAR" { Tool { kind: ToolKind::Bore, diameter: 6.0, shank_d: 4.0, ..of("BR-1000") } } else { of(name) }
}

fn job_on(stock: StockShape, at: Location) -> (World, History) {
    let world = camcraft_app::world::new_world();
    let mut history = History::default();
    history.execute(&world, SetStock::new(&world, stock, at).expect("stock"));
    (world, history)
}

/// The block from Z-10 to Z2.
fn block() -> (World, History) {
    let at = Location { pos: Point3::new(0.0, 0.0, -10.0), ..Location::default() };
    job_on(StockShape::Box { dx: 70.0, dy: 50.0, dz: 12.0 }, at)
}

/// Create the operation `name` with its tool, and generate it.
fn add(world: &World, history: &mut History, name: &str, with: &str, src: SrcRef, params: OpParams) {
    if model::find_by_name(world, with).is_none() {
        history.execute(world, AddTool::new(world, with, tool(with)).expect("tool"));
    }
    history.execute(world, CreateOperation::new(world, name, with, src, params).unwrap_or_else(|e| panic!("{name}: {e:?}")));
    history.execute(world, GenerateOperation::new(world, name).unwrap_or_else(|e| panic!("{name} {with}: {e}")));
}

/// Two holes of the radius `r` from `entry` down to `floor`.
fn holes(r: f64, entry: f64, floor: f64) -> Vec<Hole> {
    [-15.0, 15.0].map(|x| Hole { xy: Point2::new(x, 0.0), radius: r, entry_z: entry, floor_z: floor, through: false, stepped: false }).to_vec()
}

fn cycle_of(cycle: CycleChoice, clearance: f64, r_plane: f64, holes: Vec<Hole>) -> OpParams {
    OpParams::Drill {
        clearance_z: Height::fixed(clearance),
        retract_z: None,
        top_z: Height::fixed(r_plane),
        bottom_z: None,
        cycle,
        peck: if cycle == CycleChoice::ChipBreakTap { 2.0 } else { 0.0 },
        dwell: 0.0,
        feed: 300.0,
        plunge_feed: 90.0,
        holes,
        cross: vec![],
        break_through: None,
        break_through_from: Default::default(),
        deep_peck: None,
        picks: Default::default(),
    }
}

fn drill(clearance: f64, r_plane: f64) -> OpParams {
    cycle_of(CycleChoice::Auto, clearance, r_plane, holes(3.0, TOP, -4.0))
}

/// The block with one generated drill in it.
fn drilled(clearance: f64, r_plane: f64) -> (World, History) {
    let (world, mut history) = block();
    add(&world, &mut history, "Hole1", "DR-0600", SrcRef::Stock, drill(clearance, r_plane));
    (world, history)
}

fn select(world: &World, history: &mut History, post: &str) {
    let post = if post == "Fanuc" { PostRef::Builtin } else { PostRef::Named(post.to_owned()) };
    if posting::post_of(world) != post {
        history.execute(world, SelectPost::new(world, post).expect("the post"));
    }
}

/// The first-rapid findings of `Hole1`: the height and the top that they name.
fn low(world: &World) -> Vec<(f64, f64)> {
    let of = |ws: Vec<Warning>| -> Vec<(f64, f64)> {
        ws.into_iter()
            .filter_map(|w| match w {
                Warning::FirstTraverseLow { at: 0, height_mm, top_mm, fixture: false, .. } => Some((height_mm, top_mm)),
                _ => None,
            })
            .collect()
    };
    let e = model::find_by_name(world, "Hole1").expect("the operation");
    let live = of(operation::first_traverse_entity_warnings(world, &e));
    assert_eq!(live, of(super::cache(world, "Hole1").warnings), "generate and the live read give one verdict");
    live
}

/// `Hole1` is held at the check and at each post, by a text that names `clearance` and `top`.
fn held(world: &World, history: &mut History, what: &str, clearance: f64, top: f64) {
    let found = low(world);
    assert!(matches!(found[..], [(h, t)] if (h - clearance).abs() < 1e-9 && (t - top).abs() < 1e-6), "{what}: {found:?}");
    for post in POSTS {
        select(world, history, post);
        let err = match posting::post_setup_unwritten(world) {
            Ok(p) => panic!("{what}, {post} posts:\n{}", p.program),
            Err(e) => e,
        };
        for text in [format!("clearance height Z{clearance:.3}, under the stock top at Z{top:.3}"), format!("raise the clearance height above Z{top:.3}")] {
            assert!(err.contains("Hole1") && err.contains(&text), "{what}, {post}: {err}");
        }
    }
}

#[test]
fn a_low_clearance_under_the_r_plane_holds_the_post_and_names_the_clearance() {
    for r_plane in [TOP, TOP + 1.0] {
        for clearance in [LOW, -3.0] {
            let (world, mut history) = drilled(clearance, r_plane);
            held(&world, &mut history, &format!("Clearance {clearance}, R {r_plane}"), clearance, TOP);
        }
    }
}

/// A 60 x 40 x 10 part with its top at Z0 and the two 6 mm holes in it.
fn part(world: &World, history: &mut History) -> SrcRef {
    use solid_part::{cap, circle, rect, walls};
    let mut f = Vec::new();
    walls(&rect(-30.0, -20.0, 30.0, 20.0), -10.0, 0.0, true, &mut f);
    for (x0, x1, x) in [(-30.0, 0.0, -15.0), (0.0, 30.0, 15.0)] {
        let (cell, hole) = (rect(x0, -20.0, x1, 20.0), circle((x, 0.0), 3.0, 64));
        cap(&cell, None, -10.0, false, &mut f);
        cap(&cell, Some(&hole), 0.0, true, &mut f);
        walls(&hole, -4.0, 0.0, false, &mut f);
        cap(&hole, None, -4.0, true, &mut f);
    }
    history.execute(world, ImportModel::from_mesh("part", Mesh::from_facets(f)));
    SrcRef::Entity("part".into())
}

/// Generate the operation ahead again (it reads the operation after it), then `Hole1`.
fn regenerate(world: &World, history: &mut History) {
    for name in ["Ahead", "Hole1"] {
        history.execute(world, GenerateOperation::new(world, name).unwrap_or_else(|e| panic!("{name}: {e}")));
    }
}

/// The other rows of the issue: a part in the block, a low Retract, an operation
/// ahead that leaves stock, and a round bar that lies along X.
#[test]
fn each_other_job_of_the_issue_is_held() {
    for retract in [None, Some(Height::fixed(0.5))] {
        let (world, mut history) = block();
        let src = part(&world, &mut history);
        let mut params = cycle_of(CycleChoice::Auto, LOW, TOP, holes(3.0, 0.0, -4.0));
        if let OpParams::Drill { retract_z, .. } = &mut params {
            *retract_z = retract;
        }
        add(&world, &mut history, "Hole1", "DR-0600", src, params);
        held(&world, &mut history, "a part", LOW, TOP);
    }

    let (world, mut history) = block();
    add(&world, &mut history, "Ahead", "DR-0500", SrcRef::Stock, cycle_of(CycleChoice::Auto, 25.0, TOP, holes(2.5, TOP, -4.0)));
    add(&world, &mut history, "Hole1", "DR-0600", SrcRef::Stock, drill(LOW, TOP));
    regenerate(&world, &mut history);
    held(&world, &mut history, "after a drill", LOW, TOP);

    let (world, mut history) = block();
    let src = part(&world, &mut history);
    add(&world, &mut history, "Ahead", "EM-0600-4FL", src.clone(), super::face(0.0));
    add(&world, &mut history, "Hole1", "DR-0600", src, cycle_of(CycleChoice::Auto, LOW, TOP, holes(3.0, 0.0, -4.0)));
    held(&world, &mut history, "after a face", LOW, TOP);

    let s = std::f64::consts::FRAC_1_SQRT_2;
    let lying = Location { pos: Point3::new(-50.0, 0.0, 0.0), rot: [0.0, s, 0.0, s] };
    let (world, mut history) = job_on(StockShape::Cylinder { diameter: 80.0, height: 100.0 }, lying);
    let bar = |clearance| cycle_of(CycleChoice::Auto, clearance, 41.0, holes(3.0, 40.0, 34.0));
    add(&world, &mut history, "Hole1", "DR-0600", SrcRef::Stock, bar(35.0));
    let found = low(&world);
    let [(h, top)] = found[..] else { panic!("a lying bar: {found:?}") };
    assert!(h == 35.0 && (top - 40.0).abs() < 0.1, "{found:?}");
    for post in POSTS {
        select(&world, &mut history, post);
        let err = posting::post_setup_unwritten(&world).expect_err("a lying bar is held");
        assert!(err.contains("clearance height Z35.000, under the stock top at Z"), "{post}: {err}");
    }
}

/// The word at creation says that the post is held, and it is. A document that
/// was saved with no finding in its cache is held too: the post reads it again.
#[test]
fn the_word_at_creation_and_the_live_read_agree_with_the_post() {
    let (world, mut history) = drilled(LOW, TOP + 1.0);
    let word = |clearance| operation::clearance_in_stock_advice(&world, None, &SrcRef::Stock, &drill(clearance, TOP + 1.0), Some("Hole1"));
    assert!(word(LOW).is_some_and(|w| w.contains("Clearance Z 1.000 mm is inside the stock") && w.contains("the post is held")));
    assert_eq!(word(TOP), None);
    held(&world, &mut history, "the word", LOW, TOP);

    let op = model::operation_of(&world, &model::find_by_name(&world, "Hole1").expect("op")).expect("operation");
    let live = operation::first_traverse_effective_warnings(&world, "Hole1", &op, &super::cache(&world, "Hole1").path, &[]);
    assert_eq!(live, [Warning::FirstTraverseLow { at: 0, height_mm: LOW, top_mm: TOP, fixture: false, tilted: false, lathe: false }]);
}

/// Each cycle: its tool, the radius of its holes, and the drill that opens them.
const CYCLES: [(CycleChoice, &str, f64, Option<&str>); 13] = [
    (CycleChoice::Auto, "DR-0600", 3.0, None),
    (CycleChoice::Drill, "DR-0600", 3.0, None),
    (CycleChoice::Spot, "DR-0600", 3.0, None),
    (CycleChoice::SpotTo { mouth_um: 3000 }, "DR-0600", 3.0, None),
    (CycleChoice::Peck, "DR-0600", 3.0, None),
    (CycleChoice::Deep, "DR-0600", 3.0, None),
    (CycleChoice::Tap, "TAP-M6", 2.5, Some("DR-0500")),
    (CycleChoice::FloatingTap, "TAP-M6", 2.5, Some("DR-0500")),
    (CycleChoice::ChipBreakTap, "TAP-M6", 2.5, Some("DR-0500")),
    (CycleChoice::Bore, "BAR", 3.0, Some("DR-0550")),
    (CycleChoice::BackBore, "BAR", 3.0, Some("DR-0550")),
    (CycleChoice::Ream, "RM-0600", 3.0, Some("DR-0550")),
    (CycleChoice::FineBore { shift_x_um: 200, shift_y_um: 0 }, "BAR", 3.0, Some("DR-0550")),
];

#[test]
fn each_cycle_is_held_at_a_low_clearance_and_free_over_the_stock() {
    for (cycle, with, r, ahead) in CYCLES {
        for clearance in [LOW, 25.0] {
            let (world, mut history) = block();
            if let Some(d) = ahead {
                add(&world, &mut history, "Ahead", d, SrcRef::Stock, cycle_of(CycleChoice::Drill, 25.0, TOP + 1.0, holes(r, TOP, -8.0)));
            }
            add(&world, &mut history, "Hole1", with, SrcRef::Stock, cycle_of(cycle, clearance, TOP + 1.0, holes(r, TOP, -4.0)));
            if ahead.is_some() {
                regenerate(&world, &mut history);
            }
            if clearance == LOW {
                held(&world, &mut history, &format!("{cycle:?}"), LOW, TOP);
            } else {
                assert_eq!(low(&world), [], "{cycle:?}");
            }
        }
    }
}

/// The kinds that mill a hole start their path at the Clearance itself: they
/// were held before #9585, and they still are.
#[test]
fn the_milled_hole_kinds_were_held_and_stay_held() {
    let bore = |clearance| OpParams::Bore {
        clearance_z: Height::fixed(clearance),
        retract_z: None,
        top_z: Height::fixed(0.0),
        bottom_z: None,
        stock_to_leave: 0.0,
        stepdown: 1.0,
        feed: 300.0,
        plunge_feed: 90.0,
        climb: true,
        tolerance: 0.01,
        holes: holes(6.0, 0.0, -4.0),
        links: camcraft_app::links::Links::PLANAR,
        break_through: None,
        strategy: Default::default(),
        pass_start: Default::default(),
        entry: camcraft_app::machining3d::Entry3D::Plunge,
        picks: Default::default(),
    };
    let circular = |clearance| OpParams::Circular {
        center: Point2::new(0.0, 0.0),
        radius: 8.0,
        vault: false,
        pass_start: Default::default(),
        stepover: 2.0,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(clearance),
        retract_z: None,
        top_z: Height::fixed(0.0),
        bottom_z: Height::fixed(-4.0),
        stepdown: 2.0,
        feed: 300.0,
        plunge_feed: 90.0,
        climb: true,
        entry: camcraft_app::machining3d::Entry3D::Plunge,
        helix_radius: 1.0,
        links: camcraft_app::links::Links::PLANAR,
        tilt: None,
        picks: Default::default(),
    };
    let thread = |clearance| OpParams::Thread {
        clearance_z: Height::fixed(clearance),
        retract_z: None,
        top_z: Height::fixed(0.0),
        bottom_z: None,
        infeed: 0.25,
        feed: 300.0,
        plunge_feed: 150.0,
        climb: true,
        holes: holes(3.4, 0.0, -4.0),
        pitch: None,
        hand: camcraft_app::cl::ThreadHand::Right,
        external: false,
        passes: Default::default(),
        break_through: None,
        insert: None,
        picks: Default::default(),
    };
    for clearance in [LOW, 25.0] {
        for (what, with, params) in [("Bore", "EM-0600-4FL", bore(clearance)), ("Circular", "EM-0600-4FL", circular(clearance)), ("Thread", "TM-0600-P125", thread(clearance))] {
            let (world, mut history) = block();
            if what == "Thread" {
                add(&world, &mut history, "Ahead", "DR-0680", SrcRef::Stock, cycle_of(CycleChoice::Drill, 25.0, TOP + 1.0, holes(3.4, TOP, -8.0)));
            }
            add(&world, &mut history, "Hole1", with, SrcRef::Stock, params);
            if what == "Thread" {
                regenerate(&world, &mut history);
            }
            if clearance == LOW {
                held(&world, &mut history, what, LOW, TOP);
            } else {
                assert_eq!(low(&world), [], "{what}");
            }
        }
    }
}

/// The blocks between the coolant on and the coolant off, and before them the
/// block with the length offset: all the moves of the program but its ends.
fn moves(program: &str) -> String {
    let lines: Vec<&str> = program.lines().collect();
    let at = |w: &str| lines.iter().position(|l| *l == w).unwrap_or_else(|| panic!("{w}:\n{program}"));
    let offset = lines.iter().find(|l| l.contains("G43")).expect("a length offset");
    format!("{offset} | {}", lines[at("M8") + 1..at("M9")].join(" | "))
}

/// The programs of `main` before #9585, block for block: a Clearance on the top
/// of the stock, between the top and the R plane, and over the two.
#[test]
fn a_clearance_on_or_over_the_stock_keeps_its_verdict_and_its_program() {
    let rows = [
        (TOP, TOP, "LinuxCNC", "G43 H1 | G0 Z2 | G0 X-15 Y0 | G99 | G81 X-15 Y0 Z-4 R2 F90 | G80 | G0 X15 Y0 Z2 | G99 | G81 X15 Y0 Z-4 R2 F90 | G80"),
        (TOP, TOP, "Fanuc", "G00 G43 H01 Z2. | G99 | G81 X-15. Y0. Z-4. R2. F90. | G80 | G00 X15. Y0. Z2. | G99 | G81 X15. Y0. Z-4. R2. F90. | G80"),
        (2.5, 3.0, "LinuxCNC", "G43 H1 | G0 Z2.5 | G0 X-15 Y0 | G99 | G81 X-15 Y0 Z-4 R3 F90 | G80 | G0 X15 Y0 Z3 | G99 | G81 X15 Y0 Z-4 R3 F90 | G80"),
        (2.5, 3.0, "Fanuc", "G00 G43 H01 Z2.5 | G00 Z3. | G99 | G81 X-15. Y0. Z-4. R3. F90. | G80 | G00 X15. Y0. Z3. | G99 | G81 X15. Y0. Z-4. R3. F90. | G80"),
        (25.0, TOP, "LinuxCNC", "G43 H1 | G0 Z25 | G0 X-15 Y0 | G0 X-15 Y0 Z2 | G99 | G81 X-15 Y0 Z-4 R2 F90 | G80 | G0 X-15 Y0 Z25 | G0 X15 Y0 Z25 | G0 X15 Y0 Z2 | G99 | G81 X15 Y0 Z-4 R2 F90 | G80 | G0 X15 Y0 Z25"),
        (25.0, TOP, "Fanuc", "G00 G43 H01 Z25. | G00 X-15. Y0. | G00 X-15. Y0. Z2. | G99 | G81 X-15. Y0. Z-4. R2. F90. | G80 | G00 X-15. Y0. Z25. | G00 X15. Y0. Z25. | G00 X15. Y0. Z2. | G99 | G81 X15. Y0. Z-4. R2. F90. | G80 | G00 X15. Y0. Z25."),
    ];
    for (clearance, r_plane, post, want) in rows {
        let (world, mut history) = drilled(clearance, r_plane);
        assert_eq!(low(&world), [], "Clearance {clearance}, R {r_plane}");
        select(&world, &mut history, post);
        let p = posting::post_setup_unwritten(&world).unwrap_or_else(|e| panic!("{post}, Clearance {clearance}, R {r_plane}: {e}"));
        assert_eq!(moves(&p.program), want, "{post}, Clearance {clearance}, R {r_plane}");
    }
}
