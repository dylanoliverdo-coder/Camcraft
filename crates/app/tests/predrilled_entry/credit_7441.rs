//! #7441: a later operation counts only on what an earlier hole tool surely removed. A counterbore with a
//! pilot opens its body to the cutting face, not to the pilot's tip; a tap opens its core; a reamer opens
//! its full diameter above its lead; the head of an undercut cutter opens nothing from above.
//!
//! Gate map: covers app::rest (credit, ahead, pilots), app::stock_state (the raised path),
//! app::operation (the R plane law, predrilled_entry), app::setup_sheet (predrilled).
//! A module of the `predrilled_entry` binary: it shares that file's block, tools and pocket.
//! Provenance: our own fixtures; no vendor material consulted.

use super::*;
use camcraft_app::operation::{OpStatus, SlotUndercutOp};
use camcraft_app::tools::{Tool, ToolKind};

fn stock_tool(name: &str) -> Tool {
    catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog")
}

fn add(world: &World, h: &mut History, name: &str, t: Tool) {
    h.execute(world, AddTool::new(world, name, t).unwrap_or_else(|e| panic!("{name}: {e}")));
}

/// A drill of diameter `d` with a shank no wider: the R plane law reads the widest body over the hole.
fn slim(d: f64) -> Tool {
    Tool { diameter: d, shank_d: d, flute_len: 20.0, ..stock_tool("DR-0400") }
}

/// Create and generate; `Err` is the refusal by name. A path with a verify warning fails the test.
fn run(world: &World, h: &mut History, name: &str, tool: &str, p: OpParams) -> Result<Toolpath, String> {
    create(world, h, name, tool, p);
    h.execute(world, GenerateOperation::new(world, name).map_err(|e| e.to_string())?);
    let e = model::find_by_name(world, name).expect("op");
    match camcraft_app::operation::status_of(world, &e) {
        OpStatus::Ok => {
            let tp = model::toolpath_of(world, &e).expect("cached path");
            assert!(tp.warnings.is_empty(), "{name}: {:?}", tp.warnings);
            Ok(tp.path.clone())
        }
        other => Err(format!("{other:?}: {:?}", camcraft_app::operation::failure_of(world, &e))),
    }
}

/// A hole cycle at the pocket's centre with its R plane (Top of Part) at `r_plane`.
fn hole(radius: f64, floor: f64, r_plane: f64) -> OpParams {
    let mut p = drill(floor, radius);
    if let OpParams::Drill { top_z, cycle, .. } = &mut p {
        (*top_z, *cycle) = (Height::fixed(r_plane), CycleChoice::Auto);
    }
    p
}

/// The program as the app posts it.
fn posted(world: &World, tag: &str) -> Result<String, String> {
    let nc = std::env::temp_dir().join(format!("camcraft-credit-{tag}-{}.nc", std::process::id()));
    let out = posting::post_script(world, &nc, FANUC).map(|p| p.program);
    let _ = std::fs::remove_file(&nc);
    out
}

/// The later hole operation is refused for its R plane, and the program with it does not post.
fn refused(world: &World, h: &mut History, tool: &str, p: OpParams, tag: &str) {
    let why = run(world, h, "LOW", tool, p).err().unwrap_or_else(|| panic!("{tag}: a rapid into standing stock was accepted"));
    assert!(why.contains("cross uncut stock"), "{tag}: {why}");
    assert!(posted(world, tag).is_err(), "{tag}: posted");
    h.execute(world, DeleteOperation::new(world, "LOW").expect("delete"));
}

/// A 3 mm bore to Z5, then a counterbore 8 mm with a 3 x 8 mm pilot: face Z16, tip Z8.
fn counterbored() -> (World, History) {
    let (world, mut h) = world();
    add(&world, &mut h, "DR-0300", slim(3.0));
    let cb = Tool { diameter: 8.0, shank_d: 8.0, tip_diameter: 3.0, width: 8.0, ..stock_tool("CB-1100") };
    add(&world, &mut h, "CB", cb);
    run(&world, &mut h, "BORE", "DR-0300", hole(1.5, 5.0, TOP)).expect("bore");
    let mut p = hole(1.5, 5.0, TOP);
    if let OpParams::Drill { holes, bottom_z, .. } = &mut p {
        holes[0].stepped = true;
        *bottom_z = Some(Height::fixed(16.0));
    }
    let t = run(&world, &mut h, "CB1", "CB", p).expect("counterbore");
    assert_eq!(t.cycles[0].bottom_z, 8.0, "the tip runs one pilot length under the face");
    (world, h)
}

#[test]
fn a_drill_after_a_piloted_counterbore_gets_no_r_plane_below_its_face() {
    let (world, mut h) = counterbored();
    for r in [8.0, 12.0, 15.5] {
        refused(&world, &mut h, "DR-0600", hole(3.0, 5.0, r), &format!("cb-r{r}"));
    }
    run(&world, &mut h, "D6", "DR-0600", hole(3.0, 5.0, 16.5)).expect("the body is open to its face");
    let nc = posted(&world, "cb-ok").expect("posts");
    assert!(nc.lines().any(|l| l.starts_with("G73") && l.contains("R16.5")), "{nc}");
}

#[test]
fn a_drill_that_fits_the_bore_under_the_counterbore_keeps_its_low_r_plane() {
    let (world, mut h) = counterbored();
    add(&world, &mut h, "DR2", slim(2.0));
    run(&world, &mut h, "D2", "DR2", hole(1.0, 4.0, 8.0)).expect("the bore is open to Z5");
    // A drill of the bore's own diameter reads the grid cells on the bore's rim, so the R plane law
    // gives it the counterbore's face, as it gives a plain re-drilled hole its stock top.
    run(&world, &mut h, "D3", "DR-0300", hole(1.5, 4.0, 16.5)).expect("the body is open to its face");
}

#[test]
fn a_pocket_over_a_piloted_counterbore_keeps_its_helix_below_the_face() {
    let (world, mut h) = counterbored();
    let t = run(&world, &mut h, "P1", "EM-0400-2FL", pocket(true)).expect("pocket");
    let deep: Vec<f64> = centre_plunges(&t).into_iter().filter(|z| *z < 16.0 - 1e-9).collect();
    assert!(deep.is_empty() && helix_moves(&t) > 0, "a 4 mm tool plunged down a 3 mm bore: {deep:?} {:?}", t.notes);
    let nc = posted(&world, "cb-pocket").expect("posts");
    assert!(!nc.lines().any(|l| l.trim().starts_with("G01 X0. Y0. Z12.")), "{nc}");
}

#[test]
fn a_pocket_over_a_counterbore_with_no_pilot_still_uses_the_hole() {
    let (world, mut h) = world();
    add(&world, &mut h, "CB", Tool { diameter: 6.0, shank_d: 6.0, ..stock_tool("CB-1100") });
    run(&world, &mut h, "CB1", "CB", hole(3.0, 5.0, TOP)).expect("counterbore");
    let t = run(&world, &mut h, "P1", "EM-0400-2FL", pocket(true)).expect("pocket");
    assert_eq!(centre_plunges(&t), vec![16.0, FLOOR], "{:?}", t.notes);
    assert_eq!(helix_moves(&t), 0);
}

#[test]
fn the_sheet_names_the_bore_that_is_open_to_the_entry_under_the_counterbore() {
    let (world, mut h) = counterbored();
    add(&world, &mut h, "EM2", Tool { diameter: 2.0, ..stock_tool("EM-0400-2FL") });
    let mut p = pocket(true);
    if let OpParams::Pocket { stepover, helix_radius, .. } = &mut p {
        (*stepover, *helix_radius) = (0.8, 0.5);
    }
    let t = run(&world, &mut h, "P1", "EM2", p).expect("pocket");
    assert_eq!(centre_plunges(&t), vec![16.0, FLOOR], "{:?}", t.notes);
    let sheet = camcraft_app::setup_sheet::render(&world, None).expect("sheet");
    let entry = sheet.lines().find(|l| l.trim_start().starts_with("entry ")).unwrap_or_else(|| panic!("{sheet}"));
    assert!(entry.contains("hole D 3") && entry.contains("DR-0300"), "{entry}");
}

#[test]
fn a_plain_drill_keeps_its_full_credit() {
    let (world, mut h) = world();
    // D8, tip Z13: the point is 6 mm wide at 13 + 3 cot(59) = 14.8.
    add(&world, &mut h, "DR-0800", stock_tool("DR-0800"));
    run(&world, &mut h, "D8", "DR-0800", hole(4.0, 13.0, TOP)).expect("drill");
    refused(&world, &mut h, "DR-0600", hole(3.0, 5.0, 14.0), "plain");
    run(&world, &mut h, "D6", "DR-0600", hole(3.0, 5.0, 15.5)).expect("the hole is open above its point");
}

#[test]
fn a_drill_after_a_tap_sees_the_thread_standing() {
    let (world, mut h) = world();
    // 6 mm with a pitch of 1.75: the core is 4.1 mm across.
    add(&world, &mut h, "TAP", Tool { pitch: 1.75, ..stock_tool("TAP-M6") });
    for (name, d) in [("DR42", 4.2), ("DR3", 3.0), ("DR48", 4.8)] {
        add(&world, &mut h, name, slim(d));
    }
    run(&world, &mut h, "D42", "DR42", hole(2.1, 4.0, TOP)).expect("tap drill");
    run(&world, &mut h, "T1", "TAP", hole(2.1, 8.0, TOP)).expect("tap");
    refused(&world, &mut h, "DR48", hole(2.4, 5.0, 12.0), "tap");
    run(&world, &mut h, "D3", "DR3", hole(1.5, 4.0, 12.0)).expect("the core is open");
}

#[test]
fn a_drill_after_a_reamer_sees_the_ring_beside_its_lead_standing() {
    let (world, mut h) = world();
    // The lead from 4 to 6 mm at 30 degrees included is 3.73 mm long: full diameter from Z9.73 up.
    add(&world, &mut h, "RM", Tool { tip_diameter: 4.0, tip_angle: 30.0, ..stock_tool("RM-0600") });
    add(&world, &mut h, "DR4", slim(4.0));
    run(&world, &mut h, "D4", "DR4", hole(2.0, 4.0, TOP)).expect("drill");
    let t = run(&world, &mut h, "R1", "RM", hole(3.0, 6.0, TOP)).expect("reamer");
    assert_eq!(t.cycles[0].bottom_z, 6.0);
    add(&world, &mut h, "DR5", slim(5.0));
    refused(&world, &mut h, "DR5", hole(2.5, 5.0, 8.0), "reamer");
    run(&world, &mut h, "D5", "DR5", hole(2.5, 5.0, 10.5)).expect("the body is open above the lead");
}

fn reamed() -> (World, History) {
    let (world, mut h) = world();
    let reamer = Tool { tip_diameter: 4.0, tip_angle: 30.0, ..stock_tool("RM-0600") };
    add(&world, &mut h, "RM", reamer);
    add(&world, &mut h, "DR4", slim(4.0));
    run(&world, &mut h, "D4", "DR4", hole(2.0, 4.0, TOP)).expect("starter drill");
    let t = run(&world, &mut h, "R1", "RM", hole(3.0, 8.0, TOP)).expect("reamer");
    assert_eq!(t.cycles[0].bottom_z, 8.0, "full diameter starts at Z11.732");
    (world, h)
}

#[test]
fn a_pocket_plunges_to_z12_above_the_reamer_lead() {
    let (world, mut h) = reamed();
    let t = run(&world, &mut h, "P1", "EM-0400-2FL", only(waterline(pocket(true))))
        .expect("the full-width reamed face serves the Z12 entry");
    assert!(first_entry_is_plunge(&t, FLOOR), "{:?}", t.notes);
    assert_eq!(helix_moves(&t), 0);
    assert!(posted(&world, "reamed-entry").expect("posts").lines().any(|l| l.trim().starts_with("G01 X0. Y0. Z12.")));
}

#[test]
fn a_pocket_cannot_plunge_to_z11_5_below_the_reamed_face() {
    let (world, mut h) = reamed();
    let mut p = only(waterline(pocket(true)));
    if let OpParams::Pocket { bottom_z, .. } = &mut p {
        *bottom_z = Height::fixed(11.5);
    }
    let why = run(&world, &mut h, "P1", "EM-0400-2FL", p).expect_err("the reamed face is above Z11.5");
    assert!(why.contains("the level at Z 11.500 has no pre-drilled entry"), "{why}");
    assert!(posted(&world, "reamed-too-shallow").is_err());
}

#[test]
fn drill_and_spot_credit_keep_their_point_cones() {
    let (world, mut h) = world();
    let spot = Tool { kind: ToolKind::SpotDrill, tip_angle: 90.0, ..stock_tool("DR-0400") };
    add(&world, &mut h, "SPOT", spot);
    let mut spot_hole = hole(2.0, 8.0, TOP);
    if let OpParams::Drill { cycle, .. } = &mut spot_hole {
        *cycle = CycleChoice::spot_to(3.0).expect("spot mouth");
    }
    run(&world, &mut h, "S1", "SPOT", spot_hole).expect("spot");
    run(&world, &mut h, "D6", "DR-0600", hole(3.0, 8.0, TOP)).expect("drill");
    create(&world, &mut h, "P1", "EM-0400-2FL", pocket(true));
    let ahead = camcraft_app::rest::drills_ahead(&world, "P1", None);
    assert_eq!(ahead.len(), 2);
    assert!((ahead[0].cone.expect("spot point") - 1.0).abs() < 1e-12);
    assert!((ahead[1].cone.expect("drill point") - 59.0_f64.to_radians().tan().recip()).abs() < 1e-12);
}

/// A 5 mm neck slot along X to Z8, then a 10 mm undercut head of `kind` at Z8, over an 8 mm slab.
fn undercut(kind: ToolKind) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("block", cube(Point3::new(-30.0, -20.0, 0.0), Point3::new(30.0, 20.0, 8.0))));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 40.0, dz: TOP }, Location::default()).expect("stock"));
    add(&world, &mut h, "EM", Tool { flute_len: 14.0, ..stock_tool("EM-0400-2FL") });
    add(&world, &mut h, "DR2", slim(2.0));
    let (head, angle) = match kind {
        ToolKind::Lollipop => (5.0 + 21.0_f64.sqrt(), 0.0),
        ToolKind::Dovetail => (4.0, 60.0),
        _ => (4.0, 0.0),
    };
    add(&world, &mut h, "UC", camcraft_app::undercut::cutter(kind, 10.0, head, 4.0, 30.0, angle));
    let slot = OpParams::Slot {
        links: Links::PLANAR,
        a: Point2::new(-34.0, 0.0),
        b: Point2::new(34.0, 0.0),
        width: 5.0,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(35.0),
        retract_z: None,
        top_z: Height::fixed(TOP),
        bottom_z: Height::fixed(8.0),
        stepdown: 2.0,
        stepover: 1.0,
        feed: 400.0,
        plunge_feed: 100.0,
        climb: true,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        extend_start: 0.0,
        extend_end: 0.0,
        floor_radius: 0.0,
        picks: Default::default(),
    };
    run(&world, &mut h, "NECK", "EM", slot).expect("neck slot");
    let cut = OpParams::SlotUndercut(SlotUndercutOp {
        a: Point2::new(-30.0, 0.0),
        b: Point2::new(30.0, 0.0),
        bulge: 0.0,
        width: 10.0,
        run_in: 10.0,
        neck_slot: 5.0,
        clearance_z: Height::fixed(35.0),
        retract_z: Some(Height::fixed(25.0)),
        top_z: Height::fixed(TOP),
        bottom_z: Height::fixed(8.0),
        stepover: 2.0,
        feed: 120.0,
        plunge_feed: 60.0,
        climb: true,
        picks: Default::default(),
    });
    run(&world, &mut h, "UNDER", "UC", cut).unwrap_or_else(|e| panic!("{kind:?}: {e}"));
    (world, h)
}

/// A 2 mm drill through the lip beside the neck slot (or in the slot, `y` 0), R plane `r_plane`.
fn lip(y: f64, r_plane: f64) -> OpParams {
    let mut p = hole(1.0, 8.2, r_plane);
    if let OpParams::Drill { holes, .. } = &mut p {
        holes[0].xy = Point2::new(0.0, y);
    }
    p
}

#[test]
fn a_drill_over_an_undercut_sees_the_lip_standing() {
    for kind in [ToolKind::TSlot, ToolKind::Keyseat, ToolKind::Dovetail, ToolKind::Lollipop] {
        let (world, mut h) = undercut(kind);
        refused(&world, &mut h, "DR2", lip(3.75, 10.0), &format!("{kind:?}"));
        run(&world, &mut h, "IN", "DR2", lip(0.0, 10.0)).unwrap_or_else(|e| panic!("{kind:?}: the neck slot is open: {e}"));
    }
}
