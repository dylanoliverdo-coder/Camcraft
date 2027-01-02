//! The delta rows of review 6567953595 (#9850), the read of each place:
//! `P3` posts once each place's read answers its own material; `P4`, and
//! the face of review 6583979693, refuse once a disabled Copy 1's cut
//! clears no enabled place. The rows of Place 1's own proofs are in
//! `rim_hole_place_one_9850.rs`. The harness of the programs is
//! `rim_hole_program_9850.rs`.
//!
//! Provenance: the review's own probes; our own synthetic fixture; no
//! vendor material.
//!
//! Gate map (#9850): covers app::operation (drill_reach, drill_top,
//! drill_prior), app::rest (copies, pilots, highest).
//! Lane shape: all tests here run in seconds.

use camcraft_app::commands::{
    AddTool, CreateOperation, CreatePatternFolder, History, ImportModel, SetPatternInstanceEnabled,
    SetStock,
};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{cube, Point3};
use camcraft_app::links::Links;
use camcraft_app::machining3d::Entry3D;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::pattern_folder::folder_of_member;
use camcraft_app::schema::PatternKind;
use camcraft_app::stock::StockShape;
use flecs_ecs::prelude::World;

use super::low_hop_beside_9001::catalog_tool;
use super::rim_hole_dive_9337::{add, drill_op, drill_tool, FLOOR, R_PLANE, STOCK_R, STOCK_TOP};
use super::rim_hole_program_9850::{expect_row, face_params, program, Ahead, Second};

/// The partial circular pocket of the review's `P3b` and `P4` rows: a
/// disk of `radius` at `centre`, cut from the stock top down to `floor`.
fn circular(centre: Point2, radius: f64, floor: f64) -> OpParams {
    OpParams::Circular {
        center: centre, radius, vault: false, pass_start: Default::default(),
        stepover: 4.0, stock_to_leave: 0.0, clearance_z: Height::fixed(60.0),
        retract_z: None, top_z: Height::fixed(STOCK_TOP), bottom_z: Height::fixed(floor),
        stepdown: 5.0, feed: 1200.0, plunge_feed: 300.0, climb: true,
        entry: Entry3D::Plunge, helix_radius: 1.0, links: Links::PLANAR,
        tilt: None, picks: Default::default(),
    }
}

/// One delta row on the 100 x 30 upright round: the optional low part
/// ear under Place 1, the optional pilot hole (the drill that arms the
/// R plane law), the optional pocket `Circ1` (`centre`, `radius`,
/// `floor`, in the folder or not), then the 6 mm `Second` at
/// `second_at` in a 2-place linear folder along `dir` with `spacing`
/// between places. `disable_copy1` turns Copy 1 off. The result is the
/// world after `Second`'s generation, or the text of the refusal.
#[allow(clippy::too_many_arguments)]
pub(super) fn delta_row(
    ear: bool,
    pilot: Option<(f64, Point2, f64)>,
    circ: Option<(Point2, f64, f64, bool)>,
    second_at: Point2,
    entry: f64,
    r: f64,
    dir: [f64; 3],
    spacing: f64,
    disable_copy1: bool,
) -> Result<World, String> {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(
        &world,
        SetStock::new(
            &world,
            StockShape::Cylinder {
                diameter: 2.0 * STOCK_R,
                height: STOCK_TOP,
            },
            Default::default(),
        )
        .expect("stock"),
    );
    if ear {
        // The review's low ear: Z0 to Z10 under Place 1, outside the round.
        h.execute(
            &world,
            ImportModel::from_mesh("part", cube(Point3::new(55.0, -5.0, 0.0), Point3::new(65.0, 5.0, 10.0))),
        );
    }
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
            drill_op(at, dia / 2.0, STOCK_TOP, floor, STOCK_TOP + 2.0),
        )
        .map_err(|e| format!("Hole1: {e}"))?;
    }
    if let Some((centre, radius, floor, _)) = circ {
        h.execute(
            &world,
            AddTool::new(&world, "Mill", catalog_tool("EM-1000-4FL")).expect("mill"),
        );
        add(&world, &mut h, "Circ1", "Mill", circular(centre, radius, floor))
            .map_err(|e| format!("Circ1: {e}"))?;
    }
    h.execute(
        &world,
        AddTool::new(&world, "Dive", drill_tool(6.0)).expect("second tool"),
    );
    let op = CreateOperation::new(
        &world,
        "Second",
        "Dive",
        SrcRef::Stock,
        drill_op(second_at, 3.0, entry, FLOOR, r),
    )
    .map_err(|e| format!("create Second: {e:?}"))?;
    h.execute(&world, op);
    // An in-folder pocket is copied with the cycle; an outside pocket stays a base operation.
    let members: Vec<String> = match circ {
        Some((_, _, _, true)) => vec!["Circ1".to_owned(), "Second".to_owned()],
        _ => vec!["Second".to_owned()],
    };
    create_folder(&world, &mut h, &members, dir, spacing)?;
    if disable_copy1 {
        // Copy 1 stays a phantom of the merged grid: the law reads the enabled copies alone.
        let key = folder_of_member(&world, "Second").map(|(k, _)| k).expect("the folder holds Second");
        h.execute(&world, SetPatternInstanceEnabled::new(&world, &key, 1, false).expect("disable copy 1"));
    }
    super::generate(&world, &mut h, "Second")?;
    // The folder re-pins the program rows (the harness's staleness law):
    // regenerate the earlier operations and the cycle, in program order,
    // so a posting row posts as `main` posts it.
    if pilot.is_some() {
        super::generate(&world, &mut h, "Hole1").map_err(|e| format!("Hole1 regenerated: {e}"))?;
    }
    if circ.is_some() {
        super::generate(&world, &mut h, "Circ1").map_err(|e| format!("Circ1 regenerated: {e}"))?;
    }
    super::generate(&world, &mut h, "Second").map_err(|e| format!("Second regenerated: {e}"))?;
    Ok(world)
}

fn create_folder(
    world: &World,
    h: &mut History,
    members: &[String],
    dir: [f64; 3],
    spacing: f64,
) -> Result<(), String> {
    let kind = PatternKind::Linear {
        dir,
        count: 2,
        spacing,
    };
    h.execute(
        world,
        CreatePatternFolder::new(world, &kind, Default::default(), members).expect("folder"),
    );
    Ok(())
}

/// The row must refuse at `place` by the R plane law (uncut metal, or a hole that does not carry).
pub(super) fn expect_place(name: &str, res: Result<World, String>, place: u32) {
    let want = format!("place {place}");
    match res {
        Err(e) if e.contains("R plane") => {
            assert!(e.contains(&want), "{name}: the refusal must name {want}: {e}");
            println!("{name}: refused at {want}");
        }
        Err(e) => panic!("{name}: refused by another law, not the R plane's - {e}"),
        Ok(_) => panic!("{name}: posted, but metal still stands over the place"),
    }
}

/// P3a of the review: the fully faced round, `Hole1` at the centre and
/// the wide folder (spacing 80) - Place 2 at (-20, 0) sits on the faced
/// Z20, under the R plane 21. The double shift read (0, 0)-side air at
/// Z30 and refused; each place's own read answers Z20 and the row posts.
/// The control without the pilot posts as `main` posts it.
#[test]
fn a_faced_round_with_a_wide_folder_posts_with_the_hole_ahead() {
    let o = Point2::new(0.0, 0.0);
    let second = || Second {
        dia: 6.0,
        at: Point2::new(60.0, 0.0),
        entry: 20.0,
        floor: FLOOR,
        r: 21.0,
        tap: None,
        places: 2,
        spacing: 80.0,
        dir: [-1.0, 0.0, 0.0],
    };
    let wrong: Vec<String> = [
        ("P3a", program(Ahead::Face(20.0), Some((6.0, o, 0.0)), second()), "posts"),
        ("P3a control", program(Ahead::Face(20.0), None, second()), "posts"),
    ]
    .into_iter()
    .filter_map(|(name, res, kind)| expect_row(name, res, kind))
    .collect();
    assert!(wrong.is_empty(), "the probe's jobs:\n{}", wrong.join("\n"));
}

/// P3b of the review: the partial pocket at (30, 0) (Z30 to Z20) under
/// Place 2. The double shift read (0, 0) outside the pocket at Z30 and
/// refused; Place 2's own read answers the pocket floor Z20, under the
/// R plane 21, and the row posts.
#[test]
fn a_partial_pocket_under_a_place_posts_with_the_hole_ahead() {
    let res = delta_row(
        false,
        Some((6.0, Point2::new(0.0, 0.0), 0.0)),
        Some((Point2::new(30.0, 0.0), 12.0, 20.0, false)),
        Point2::new(60.0, 0.0),
        20.0,
        21.0,
        [-1.0, 0.0, 0.0],
        30.0,
        false,
    );
    if let Some(e) = expect_row("P3b", res, "posts") {
        panic!("P3b: {e}");
    }
}

/// P4a of the review: `Circ1` in the folder, Copy 1 disabled. The
/// phantom cut at (30, 0) lowered the merged read to Z10 under Place 2,
/// which stands on uncut Z30; the merged grid answers the folder's
/// question, not a place's. Place 2 must refuse.
#[test]
fn a_disabled_copy_pocket_clears_no_enabled_place() {
    let at = Point2::new(60.0, 0.0);
    let res = delta_row(
        false,
        Some((6.0, at, 0.0)),
        Some((Point2::new(30.0, 0.0), 12.0, 10.0, true)),
        at,
        30.0,
        R_PLANE,
        [-1.0, 0.0, 0.0],
        30.0,
        true,
    );
    expect_place("P4a", res, 2);
}

/// P4b of the review: the same phantom at the rim - Place 2 at
/// (52.95, 0) on the rim sliver of uncut Z30, the phantom cut at (60, 0)
/// covering it in the merged read. Place 2 must refuse.
#[test]
fn a_disabled_copy_pocket_clears_no_rim_place() {
    let at = Point2::new(82.95, 0.0);
    let res = delta_row(
        false,
        Some((6.0, at, 0.0)),
        Some((Point2::new(60.0, 0.0), 12.0, 10.0, true)),
        at,
        30.0,
        R_PLANE,
        [-1.0, 0.0, 0.0],
        30.0,
        true,
    );
    expect_place("P4b", res, 2);
}

/// Review 6583979693: `Face1` to Z10 and the drill `Second` (base at
/// (160, 0), entry Z10, R Z12) in a 2-place folder that steps -160 in X.
/// The pilot at (40, 0) arms the law. With Copy 1 off, the enabled face
/// cuts air at X -160 and Place 2 drills at (0, 0) on uncut Z30, so the
/// whole-stock proof must not read the face of Copy 1. With Copy 1 on,
/// the face is in the program and the same job generates.
fn faced_base(disable_copy1: bool) -> Result<(), String> {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    let shape = StockShape::Cylinder { diameter: 2.0 * STOCK_R, height: STOCK_TOP };
    h.execute(&world, SetStock::new(&world, shape, Default::default()).expect("stock"));
    h.execute(&world, AddTool::new(&world, "PilotBit", drill_tool(6.0)).expect("pilot tool"));
    let pilot = drill_op(Point2::new(40.0, 0.0), 3.0, STOCK_TOP, 0.0, STOCK_TOP + 2.0);
    add(&world, &mut h, "Hole1", "PilotBit", pilot).expect("Hole1");
    h.execute(&world, AddTool::new(&world, "Mill", catalog_tool("EM-1000-4FL")).expect("mill"));
    add(&world, &mut h, "Face1", "Mill", face_params(10.0)).expect("Face1");
    h.execute(&world, AddTool::new(&world, "Dive", drill_tool(6.0)).expect("second tool"));
    let second = drill_op(Point2::new(160.0, 0.0), 3.0, 10.0, FLOOR, 12.0);
    let op = CreateOperation::new(&world, "Second", "Dive", SrcRef::Stock, second).expect("create Second");
    h.execute(&world, op);
    let members = ["Face1".to_owned(), "Second".to_owned()];
    create_folder(&world, &mut h, &members, [-1.0, 0.0, 0.0], 160.0)?;
    if disable_copy1 {
        let key = folder_of_member(&world, "Second").map(|(k, _)| k).expect("the folder holds Second");
        h.execute(&world, SetPatternInstanceEnabled::new(&world, &key, 1, false).expect("disable copy 1"));
    }
    super::generate(&world, &mut h, "Second")
}

#[test]
fn a_disabled_copy_face_proves_no_whole_stock() {
    match faced_base(true) {
        Err(e) => assert!(e.contains("R plane") && e.contains("place 2"), "the wrong refusal: {e}"),
        Ok(()) => panic!("generated: Place 2 stands on uncut Z30, and the face of Copy 1 is not in the program"),
    }
    faced_base(false).expect("with Copy 1 on the face is in the program");
}
