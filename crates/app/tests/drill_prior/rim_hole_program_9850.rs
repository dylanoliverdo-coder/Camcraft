//! The program harness of the #9850 review rows: one program on the 100 x 30
//! upright round or on a lying bar - an optional Face or Pocket, one pilot
//! hole, then the second cycle. The rows that read it live in
//! `rim_hole_rows_9850.rs`; the issue table and the limits of the credit are
//! `rim_hole_dive_9337.rs`.
//!
//! Provenance: our own synthetic fixture; no vendor material.

use camcraft_app::commands::{AddTool, CreateOperation, CreatePatternFolder, History, SetStock};
use camcraft_app::drilling::CycleChoice;
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Point3, quat_from_euler};
use camcraft_app::machining2d::PocketStrategy;
use camcraft_app::machining3d::Entry3D;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::{Location, PatternKind};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::Tool;
use camcraft_app::verify::Warning;
use camcraft_app::{model, posting};
use flecs_ecs::prelude::World;

use super::low_hop_beside_9001::catalog_tool;
use super::rim_hole_dive_9337::{add, drill_op, drill_tool, FLOOR, STOCK_R, STOCK_TOP};

/// What stands ahead of the drills. `Face` and `Pocket` cut the round down
/// to that Z; `Raw` leaves the stock at Z30.
pub(super) enum Ahead {
    Raw,
    Face(f64),
    Pocket(f64),
}

/// The second cycle. A tap names its catalog tool. `places` above 1 puts
/// the cycle in a linear folder along `dir` with `spacing` between places.
pub(super) struct Second {
    pub(super) dia: f64,
    pub(super) at: Point2,
    /// The mouth the cycle starts from. A faced or pocketed hole starts
    /// on that floor; a raw hole starts on the stock top.
    pub(super) entry: f64,
    pub(super) floor: f64,
    pub(super) r: f64,
    pub(super) tap: Option<&'static str>,
    pub(super) places: u32,
    /// The folder's step, used when `places` is above 1.
    pub(super) spacing: f64,
    pub(super) dir: [f64; 3],
}

pub(super) fn face_params(cut: f64) -> OpParams {
    OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        stepover: 6.0,
        clearance_z: Height::fixed(60.0),
        cut_z: Height::fixed(cut),
        top_z: Some(Height::fixed(STOCK_TOP)),
        stepdown: Some(2.0),
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    }
}

fn pocket_params(cut: f64) -> OpParams {
    OpParams::Pocket {
        floor_stock: 0.0,
        blend_radius: None,
        rest: None,
        links: camcraft_app::links::Links::PLANAR,
        stepover: 6.0,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(60.0),
        retract_z: None,
        top_z: Height::fixed(STOCK_TOP),
        bottom_z: Height::fixed(cut),
        stepdown: 5.0,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        strategy: PocketStrategy::Zigzag,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        optimal_load: 0.4,
        blend_turns: false,
        corner_relief: Default::default(),
        tilt: None,
        pass_start: Default::default(),
        picks: Default::default(),
    }
}

/// A tap with the catalog's pitch and kind, and a shank no wider than the
/// thread, so the holder law is not what the row is asking.
fn tap_tool(name: &str) -> Tool {
    let src = catalog_tool(name);
    Tool {
        flute_len: 40.0,
        shank_d: src.diameter,
        shank_len: 30.0,
        holder_d: src.diameter,
        holder_len: 20.0,
        ..src
    }
}

/// One program on the 100 x 30 upright round: an optional Face or Pocket,
/// one pilot hole, then the second cycle. The pilot's own R plane sits 2 mm
/// over the surface it enters, so the pilot itself is not the row under
/// test. `None` for the pilot is a program with no hole ahead.
pub(super) fn program(
    ahead: Ahead,
    pilot: Option<(f64, Point2, f64)>,
    second: Second,
) -> Result<World, String> {
    program_on(
        ahead,
        pilot,
        second,
        StockShape::Cylinder {
            diameter: 2.0 * STOCK_R,
            height: STOCK_TOP,
        },
        Default::default(),
    )
}

/// One program on a round bar lying on its side (#9850 review, the lying
/// rows): a `dia` x `height` cylinder laid along X, its axis at Z0 and its
/// top at Z dia/2, placed as the thread-entry fixture places one. A lying
/// bar is not an upright round: the credit and the exact proofs are the
/// upright round's, and the lying stock keeps the grid's read.
pub(super) fn lying_program(
    ahead: Ahead,
    pilot: Option<(f64, Point2, f64)>,
    second: Second,
    dia: f64,
    height: f64,
) -> Result<World, String> {
    let at = Location {
        pos: Point3::new(-0.5 * height, 0.0, 0.0),
        rot: quat_from_euler(0.0, std::f64::consts::FRAC_PI_2, 0.0),
    };
    program_on(ahead, pilot, second, StockShape::Cylinder { diameter: dia, height }, at)
}

/// One program on the stock `shape` placed at `at`: an optional Face or
/// Pocket, one pilot hole, then the second cycle.
fn program_on(
    ahead: Ahead,
    pilot: Option<(f64, Point2, f64)>,
    second: Second,
    shape: StockShape,
    at: Location,
) -> Result<World, String> {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&world, SetStock::new(&world, shape, at).expect("stock"));
    h.execute(
        &world,
        AddTool::new(&world, "Mill", catalog_tool("EM-1000-4FL")).expect("mill"),
    );
    let (surface, ahead_name) = match ahead {
        Ahead::Raw => (STOCK_TOP, None),
        Ahead::Face(z) => {
            add(&world, &mut h, "Face1", "Mill", face_params(z))
                .map_err(|e| format!("Face1: {e}"))?;
            (z, Some("Face1"))
        }
        Ahead::Pocket(z) => {
            add(&world, &mut h, "Pocket1", "Mill", pocket_params(z))
                .map_err(|e| format!("Pocket1: {e}"))?;
            (z, Some("Pocket1"))
        }
    };
    if let Some((dia, at, floor)) = pilot {
        h.execute(
            &world,
            AddTool::new(&world, "PilotBit", drill_tool(dia)).expect("pilot tool"),
        );
        add(
            &world,
            &mut h,
            "Hole1",
            "PilotBit",
            drill_op(at, dia / 2.0, surface, floor, surface + 2.0),
        )
        .map_err(|e| format!("Hole1 ({dia} mm): {e}"))?;
    }
    let (tool_name, tool) = match second.tap {
        Some(name) => ("Tap", tap_tool(name)),
        None => ("Dive", drill_tool(second.dia)),
    };
    h.execute(
        &world,
        AddTool::new(&world, tool_name, tool).expect("second tool"),
    );
    let mut params = drill_op(
        second.at,
        second.dia / 2.0,
        second.entry,
        second.floor,
        second.r,
    );
    if second.tap.is_some() {
        let OpParams::Drill {
            cycle,
            feed,
            plunge_feed,
            ..
        } = &mut params
        else {
            unreachable!("a drill")
        };
        (*cycle, *feed, *plunge_feed) = (CycleChoice::Tap, 500.0, 500.0);
    }
    let op = CreateOperation::new(&world, "Second", tool_name, SrcRef::Stock, params)
        .map_err(|e| format!("create Second: {e:?}"))?;
    h.execute(&world, op);
    if second.places > 1 {
        let kind = PatternKind::Linear {
            dir: second.dir,
            count: second.places,
            spacing: second.spacing,
        };
        h.execute(
            &world,
            CreatePatternFolder::new(&world, &kind, Default::default(), &["Second".to_owned()])
                .expect("folder"),
        );
    }
    super::generate(&world, &mut h, "Second")?;
    // #9850 review 6564841833: creating the folder re-pins the program
    // rows, and a stamp digests the order and the recorded paths of the
    // program ahead, so the ops generated before the folder read Stale at
    // the post gate ("inputs moved since generation"). The product flow
    // regenerates after a folder change (the block_of_later rows do the
    // same); a folder row regenerates its earlier ops and the cycle, in
    // program order, so the row posts as `main` posts it.
    if second.places > 1 {
        if let Some(name) = ahead_name {
            super::generate(&world, &mut h, name).map_err(|e| format!("{name} regenerated: {e}"))?;
        }
        if pilot.is_some() {
            super::generate(&world, &mut h, "Hole1").map_err(|e| format!("Hole1 regenerated: {e}"))?;
        }
        super::generate(&world, &mut h, "Second").map_err(|e| format!("Second regenerated: {e}"))?;
    }
    Ok(world)
}

pub(super) fn second_at(
    dia: f64,
    at: Point2,
    entry: f64,
    r: f64,
    tap: Option<&'static str>,
    places: u32,
) -> Second {
    Second {
        dia,
        at,
        entry,
        floor: FLOOR,
        r,
        tap,
        places,
        spacing: 10.0,
        dir: [1.0, 0.0, 0.0],
    }
}

/// `posts`: the cycle exists, no rapid-in-stock warning, the post gate
/// open. `generates`: the cycle exists (the review's tap and folder rows
/// then asked the post to regenerate an earlier op; that is not an R
/// plane refusal). `refused`: the R plane law refuses by name.
pub(super) fn expect_row(name: &str, res: Result<World, String>, kind: &str) -> Option<String> {
    match (kind, res) {
        ("posts", Ok(world)) => {
            let tp =
                model::toolpath_of(&world, &model::find_by_name(&world, "Second").expect("op"))
                    .expect("path");
            let rapid = tp
                .warnings
                .iter()
                .any(|w| matches!(w, Warning::RapidInStock { .. }));
            let gate = posting::post_setup_unwritten(&world);
            println!(
                "row {name}: posts (rapid warning: {rapid}, post gate: {})",
                if gate.is_ok() { "open" } else { "closed" }
            );
            if rapid || gate.is_err() {
                Some(format!(
                    "{name}: rapid warning: {rapid}, post gate: {}",
                    gate.err().unwrap_or_default()
                ))
            } else {
                None
            }
        }
        ("generates", Ok(_)) => {
            println!("row {name}: generates");
            None
        }
        ("refused", Err(e)) if e.contains("R plane") => {
            println!("row {name}: refused - {e}");
            None
        }
        ("posts" | "generates", Err(e)) => {
            Some(format!("{name}: refused, but the rapid is in air - {e}"))
        }
        ("refused", Ok(_)) => Some(format!("{name}: posted, but metal still stands over R")),
        ("refused", Err(e)) => Some(format!(
            "{name}: refused by another law, not the R plane's - {e}"
        )),
        _ => Some(format!("{name}: unknown expectation {kind}")),
    }
}
