//! Provenance: our own #5461 fixture; an exact carried stock face bounds axial clearance.
//! Gate map: covers app::operation (contour_stock, carried_stock), app::setup_relative.

use camcraft_app::cl::{MoveKind, Toolpath};
use camcraft_app::commands::{AlignPartToSetup, MoveModel, SetStock};
use camcraft_app::geometry::{Point3, quat_from_yaw};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;

use super::contour_dive_carried::{
    assert_centre_cut_refusal, carried_dive_in, refusal, small_block,
};

/// The fourth review's case (#5461). Setup1 holds a 297.8 x 20 x 108 box
/// beside the part at Y`y`. Setup2 holds the part turned by `angle` about
/// Z and moved by -`y` in Y, so the part and the box come back near Y0.
/// The turn moves the box by `-y * sin(angle)` in X: for `angle` -9e-10
/// and `y` 1e9 (or 9e-10 and -1e9) its +X face stands at X149.800 in
/// Setup2, while the lattice turn of the carry (the turn snapped to none)
/// puts it at X148.900. The boss is placed so that Setup2 sees it at
/// X149.65..149.75 as in [`carried_dive_in`]; its dive at X149.789 is in
/// the box.
///
/// `MoveModel` of the one part also moves every box stock by the same
/// translation (`move_model.rs`, stock follow), so the box is declared at
/// X`-shift`, Y0 and follows the boss to X0, Y`y`. (The earlier form of
/// this fixture declared the box at Y`y`; the follow put it at Y`2y`, far
/// from the dive in Setup2, so its refusals proved nothing.)
fn distant_face(angle: f64, y: f64) -> Result<(Toolpath, Vec<String>), String> {
    let shift = y * angle.sin();
    let first = (
        StockShape::Box {
            dx: 297.8,
            dy: 20.0,
            dz: 108.0,
        },
        Location {
            pos: Point3::new(-shift, 0.0, 0.0),
            ..Default::default()
        },
    );
    carried_dive_in(
        first,
        small_block(),
        |_, _| {},
        |world, h| {
            let placement = Location {
                pos: Point3::new(0.0, -y, 0.0),
                rot: quat_from_yaw(angle),
            };
            h.execute(
                world,
                AlignPartToSetup::new(world, "Setup2", Some(placement))
                    .expect("near-lattice setup"),
            );
            // A pure translation (no turn, so no square re-fit of the
            // stock): Setup2 turns (X + shift, y) to (X, ~0).
            let boss = Location {
                pos: Point3::new(shift, y, 0.0),
                ..Default::default()
            };
            h.execute(
                world,
                MoveModel::new(world, "boss", boss).expect("boss in Setup2"),
            );
            let (stock, location) = small_block();
            h.execute(
                world,
                SetStock::new(world, stock, location).expect("small declared stock"),
            );
        },
    )
}

/// The exact incoming face is X149.800, but the snapped face is X148.900.
#[test]
fn near_lattice_carry_must_keep_the_exact_incoming_face_for_dive_proof() {
    let err = refusal(
        distant_face(-9e-10, 1e9),
        "the dive must remain inside the exact incoming stock cover",
    );
    assert_centre_cut_refusal(&err);
}

#[test]
fn opposite_near_lattice_rotation_also_refuses_the_incoming_face() {
    let err = refusal(
        distant_face(9e-10, -1e9),
        "the opposite near-lattice rotation must not shrink the incoming face",
    );
    assert_centre_cut_refusal(&err);
}

#[test]
fn exact_translation_keeps_a_dive_clear_of_the_incoming_face() {
    let (path, warnings) = distant_face(0.0, 1e9).unwrap_or_else(|e| {
        panic!("the exact translated face ends at X148.900; air dive refused: {e}")
    });
    let dive = first_dive(&path);
    assert!(
        (dive.x - 149.789).abs() < 0.01 && dive.y.abs() < 1.0,
        "the dive stands beside the face: {dive:?}"
    );
    assert!(warnings.is_empty(), "{warnings:?}");
}

/// Setup1 holds a 20 x 20 x 108 block centred at `centre`. Setup2 holds the
/// part turned by `rot` about the origin and declares the small block at
/// the origin. The boss is not moved: Setup2 sees it turned by `rot`, and
/// its dive with it. Where the turn is ignored, the incoming block would
/// stand over the dive; turned, it stands clear of it.
///
/// (No `MoveModel` here: a moved part also moves Setup1's stock, and with
/// the stock at X-299.4 the half turn carries it to X289.4..309.4. The box
/// that #319 judges, joining it to the declared block, then holds the dive
/// at X149.79, and the dive is refused by that existing law.)
fn turned(rot: [f64; 4], centre: Point3) -> Result<(Toolpath, Vec<String>), String> {
    let (stock, _) = small_block();
    let first = (
        stock,
        Location {
            pos: centre,
            ..Default::default()
        },
    );
    carried_dive_in(
        first,
        small_block(),
        |_, _| {},
        |world, h| {
            let placement = Location {
                rot,
                ..Default::default()
            };
            h.execute(
                world,
                AlignPartToSetup::new(world, "Setup2", Some(placement)).expect("turned setup"),
            );
            let (stock, location) = small_block();
            h.execute(
                world,
                SetStock::new(world, stock, location).expect("small declared stock"),
            );
        },
    )
}

/// The first feed move down of a generated path.
fn first_dive(path: &Toolpath) -> Point3 {
    path.moves
        .iter()
        .find(|m| m.kind != MoveKind::Rapid && m.to.z < m.from.z - 1e-9)
        .map(|m| m.to)
        .unwrap_or_else(|| panic!("no feed move down in {} moves", path.moves.len()))
}

/// Coefficients that are exactly -1, 0 or 1: the block at X-150 lands at
/// X140..160, clear of the turned dive near X-149.6.
#[test]
fn exact_half_turn_keeps_a_dive_clear_of_the_incoming_block() {
    let (path, warnings) = turned([0.0, 0.0, 1.0, 0.0], Point3::new(-150.0, 0.0, 0.0))
        .unwrap_or_else(|e| panic!("the exact half turn must keep the air dive: {e}"));
    let dive = first_dive(&path);
    assert!(dive.x < -149.5 && dive.y.abs() < 1.0, "the dive turns with the boss: {dive:?}");
    assert!(warnings.is_empty(), "{warnings:?}");
}

/// `quat_from_yaw(pi/2)` has coefficients a few 1e-16 off 0: the placed
/// block still proves the dive. The block at Y150 lands at X-160..-140,
/// clear of the turned dive near Y149.6.
#[test]
fn rounded_quarter_turn_keeps_a_dive_clear_of_the_incoming_block() {
    let rot = quat_from_yaw(std::f64::consts::FRAC_PI_2);
    let (path, warnings) = turned(rot, Point3::new(0.0, 150.0, 0.0))
        .unwrap_or_else(|e| panic!("the rounded quarter turn must keep the air dive: {e}"));
    let dive = first_dive(&path);
    assert!(dive.y > 149.5 && dive.x.abs() < 1.0, "the dive turns with the boss: {dive:?}");
    assert!(warnings.is_empty(), "{warnings:?}");
}
