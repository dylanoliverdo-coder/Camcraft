//! #5643: a 5-Axis Contour with the whole part as its source and its Z
//! band inside a vertical through window answered `ok` and cut nothing
//! inside the window - the ring ladder rode the outside of the part only.
//! The operation must machine the window's walls or refuse by name.
//!
//! Gate map (#5643): covers motion::finishing3d (the ring ladder's hole
//! loops), motion::multiaxis (contour5d), app::operation (the Contour5D
//! generate arm).
//! Lane shape (M4.4): runs in seconds (a 40 x 30 x 16 block, D6 ball).
//!
//! Provenance: our own fixture (the `solid_part` harness), a made-up
//! block; no vendor material.

use crate::common::solid_part::{plate, rect};
use crate::{add_tool, cache, contour5d_params, model_stock, status};

use camcraft_app::cl::MoveKind;
use camcraft_app::commands::{CreateOperation, GenerateOperation, History, ImportModel};
use camcraft_app::geometry::{Mesh, Triangle};
use camcraft_app::model;
use camcraft_app::operation::{self, OpParams, OpStatus, SrcRef};
use camcraft_app::world::new_world;

/// The window: X 12..28, Y 9..21, through the block's 16 mm height.
const WIN: (f64, f64, f64, f64) = (12.0, 9.0, 28.0, 21.0);

/// A 40 x 30 x 16 block with a vertical through window, and a flange
/// on top at the X 0 end that overhangs the block's Y sides (not the
/// window) - the issue's window block at a size that runs in seconds.
fn window_block() -> Mesh {
    let mut f: Vec<Triangle> = Vec::new();
    let w = rect(WIN.0, WIN.1, WIN.2, WIN.3);
    plate(&rect(0.0, 0.0, 40.0, 30.0), Some((&w[..], 0.0)), 0.0, 16.0, &mut f);
    plate(&rect(0.0, -5.0, 8.0, 35.0), None, 16.0, 20.0, &mut f);
    Mesh::from_facets(f)
}

/// Generate the op; `Err` carries the refusal text.
fn generate(params: OpParams) -> Result<camcraft_app::schema::Toolpath, String> {
    let world = new_world();
    let mut history = History::default();
    add_tool(&world, &mut history, "BN-0600");
    history.execute(&world, ImportModel::from_mesh("window_block", window_block()));
    model_stock(&world, &mut history, "window_block");
    history.execute(
        &world,
        CreateOperation::new(&world, "C5W", "BN-0600", SrcRef::Entity("window_block".into()), params)
            .expect("create"),
    );
    match GenerateOperation::new(&world, "C5W") {
        Err(e) => Err(format!("{e}")),
        Ok(cmd) => {
            history.execute(&world, cmd);
            if status(&world, "C5W") != OpStatus::Ok {
                let e = model::find_by_name(&world, "C5W").expect("op");
                let why = operation::failure_of(&world, &e).map(|f| f.message);
                return Err(format!("status {:?}: {why:?}", status(&world, "C5W")));
            }
            cache(&world, "C5W").ok_or_else(|| "no cache".to_string())
        }
    }
}

/// Cutting moves whose ball centre ends inside the window's opening,
/// between its two mouths. The centre is the tip r up the pose.
fn cuts_inside(t: &camcraft_app::schema::Toolpath) -> usize {
    let r = 3.0;
    t.path
        .moves
        .iter()
        .filter(|m| m.kind != MoveKind::Rapid)
        .filter(|m| {
            let a = m.axis.unwrap_or([0.0, 0.0, 1.0]);
            let c = [m.to.x + r * a[0], m.to.y + r * a[1], m.to.z + r * a[2]];
            c[0] > WIN.0 && c[0] < WIN.2 && c[1] > WIN.1 && c[1] < WIN.3 && c[2] > 0.0 && c[2] < 16.0
        })
        .count()
}

/// The band inside the window: the walls are cut, or the operation says
/// by name that it leaves them - never a plain `ok` with nothing inside.
#[test]
fn contour5d_band_inside_a_through_window_cuts_the_walls_or_refuses_by_name() {
    match generate(contour5d_params(14.0, 4.0)) {
        Ok(t) => {
            let inside = cuts_inside(&t);
            assert!(
                inside > 0,
                "#5643: the op answered ok with 0 of {} cutting moves inside the window",
                t.path.moves.iter().filter(|m| m.kind != MoveKind::Rapid).count()
            );
        }
        Err(why) => assert!(
            why.contains("inside wall"),
            "#5643: the refusal must name the inside wall it leaves: {why}"
        ),
    }
}

/// A band above the window's top, over a part with no hole there: the
/// flange alone. Nothing changes for the outside-only case.
#[test]
fn contour5d_band_without_a_hole_still_generates() {
    let t = generate(contour5d_params(19.5, 17.0)).expect("the flange band has no inside wall");
    assert!(t.path.moves.iter().any(|m| m.kind == MoveKind::Feed));
}
