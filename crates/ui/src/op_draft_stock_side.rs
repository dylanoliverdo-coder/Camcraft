//! The Source is a stock with two blocks in it, and a start is on the side of the
//! stock. The blocks move, one or both, and the stock stays; or the stock alone
//! changes.
//! Gate map: covers ui::op_draft, app::commands::turn_places.
//! Provenance: our own page law. The stock is 240 mm wide and the tool 6 mm, so a
//! start at X120 Y7 goes down at X123 Y7.

use camcraft_app::commands::turn_places::Lost;
use camcraft_app::commands::{MoveModel, SetStock};
use camcraft_app::geometry::Point3;
use camcraft_app::operation::{OpType, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;

use super::new_source::{frames, note};
use super::turn_doors::agent;
use super::two_bodies::{at, go, lay, pick, posted, two};
use crate::state::{CommandKind, State};

/// The stock round the blocks, `dx` wide and 240 mm long, at the origin.
fn block(st: &mut State, dx: f64) {
    let stock = StockShape::Box { dx, dy: 240.0, dz: 10.0 };
    st.execute_edit(SetStock::new(&st.world, stock, Location { pos: Point3::new(0.0, 0.0, -5.0), ..Default::default() }).unwrap());
    st.drain_actions();
}

fn dropped(st: &State) -> bool {
    note(st).iter().any(|n| Lost::NOTES.contains(&n.as_str()))
}

/// "Stock" is the Source of the page, `dx` wide, and the start is at `x`, Y7.
fn page(dx: f64, x: f64) -> State {
    let mut st = two(OpType::Contour);
    block(&mut st, dx);
    st.op_ui.set_src(&SrcRef::Stock);
    frames(&mut st, 1);
    pick(&mut st, &[(x, 7.0)], &[]);
    st
}

/// Both blocks make the same move, `n` frames apart. A half turn is about the origin.
fn both(st: &mut State, half: bool, n: usize) {
    let to = |y: f64| if half { lay((0.0, -y), 2) } else { lay((12.0, y), 0) };
    for (name, y) in [("Plate", 0.0), ("B", 80.0)] {
        st.execute_edit(MoveModel::new(&st.world, name, to(y)).unwrap());
        frames(st, n);
    }
}

/// The Source is the stock round two blocks, and the start is on the side of the
/// stock, 90 mm from the nearest block. Block A turns or moves, and the stock stays:
/// the start stays too.
#[test]
fn a_start_on_the_side_of_the_stock_stays_with_the_stock() {
    for door in ["half turn", "undo", "12 mm"] {
        let mut st = two(OpType::Contour);
        block(&mut st, 240.0);
        frames(&mut st, 1);
        if door == "undo" {
            go(&mut st, "Plate", lay((0.0, 0.0), 2));
        }
        st.op_ui.set_src(&SrcRef::Stock);
        frames(&mut st, 1);
        pick(&mut st, &[(120.0, 7.0)], &[]);
        match door {
            "half turn" => go(&mut st, "Plate", lay((0.0, 0.0), 2)),
            "undo" => st.run(CommandKind::Undo),
            _ => go(&mut st, "Plate", lay((12.0, 0.0), 0)),
        }
        frames(&mut st, 1);
        let nc = posted(&mut st);
        assert!(at(&nc, (123.0, 7.0)) && !note(&st).iter().any(|n| Lost::NOTES.contains(&n.as_str())), "{door}: {nc:?} {:?}", note(&st));
    }
}

/// The side of the stock is 2 mm beside block A. The start is near to both, and
/// block A turns: nothing says with which one the start goes.
#[test]
fn a_start_near_the_stock_and_a_block_is_lost() {
    let mut st = two(OpType::Contour);
    block(&mut st, 64.0);
    frames(&mut st, 1);
    st.op_ui.set_src(&SrcRef::Stock);
    frames(&mut st, 1);
    pick(&mut st, &[(32.0, 7.0)], &[]);
    go(&mut st, "Plate", lay((0.0, 0.0), 2));
    frames(&mut st, 1);
    let nc = posted(&mut st);
    assert!(nc.is_err() && note(&st).iter().any(|n| n == Lost::NOTES[1]), "{nc:?} {:?}", note(&st));
}

/// Both blocks make one move, and the stock stays: the start stays with the stock,
/// with a frame between the two moves, without one, and by Undo.
#[test]
fn both_blocks_move_and_the_start_stays_with_the_stock() {
    for (half, n, undo) in [(false, 0, false), (false, 1, false), (true, 0, false), (true, 0, true), (false, 0, true)] {
        let mut st = two(OpType::Contour);
        block(&mut st, 240.0);
        if undo {
            both(&mut st, half, 0);
        }
        st.op_ui.set_src(&SrcRef::Stock);
        frames(&mut st, 1);
        pick(&mut st, &[(120.0, 7.0)], &[]);
        if undo {
            st.pending.extend([CommandKind::Undo, CommandKind::Undo]);
        } else {
            both(&mut st, half, n);
        }
        frames(&mut st, 1);
        let nc = posted(&mut st);
        assert!(at(&nc, (123.0, 7.0)) && !dropped(&st), "half turn {half}, {n} frames, undo {undo}: {nc:?} {:?}", note(&st));
    }
}

/// Beside the stock and beside a block: when both blocks move, nothing says with
/// which one the start goes.
#[test]
fn a_start_near_the_stock_is_lost_when_both_blocks_move() {
    for n in [0, 1] {
        let mut st = page(64.0, 32.0);
        both(&mut st, true, n);
        frames(&mut st, 1);
        let nc = posted(&mut st);
        assert!(nc.is_err() && note(&st).iter().any(|s| s == Lost::NOTES[1]), "{n}: {nc:?} {:?}", note(&st));
    }
}

/// `turn_part` turns the blocks. The start is where the stock is: with the stock, when
/// it turns too, and at its place when the stock stays.
#[test]
fn a_turn_of_the_setup_leaves_the_start_on_the_stock() {
    let mut st = page(240.0, 120.0);
    agent(&mut st, "turn_part", serde_json::json!({ "setup": "Setup1", "deg": [0.0, 0.0, 180.0] }));
    frames(&mut st, 1);
    let start = st.op_ui.params.path_picks().start;
    assert!(start.len() == 1 && !dropped(&st), "{}", *st.status);
    let start = start[0].xy;
    let nc = posted(&mut st);
    assert!(start.x.abs() > 100.0 && at(&nc, (start.x + 3.0 * start.x.signum(), start.y)), "{start:?}: {nc:?}");
}

/// The stock alone gets another size, and no block moves. The start keeps its number,
/// and Generate judges it: beside the new side it is taken there, far from it it is
/// refused by name. A stored start does the same, as on main.
#[test]
fn another_stock_leaves_the_start_to_generate() {
    for (dx, down) in [(236.0, Some(121.0)), (100.0, None)] {
        for stored in [false, true] {
            let mut st = page(240.0, 120.0);
            if stored {
                st.apply_operation_params("Cut");
                frames(&mut st, 1);
            }
            block(&mut st, dx);
            frames(&mut st, 1);
            let nc = posted(&mut st);
            match down {
                Some(x) => assert!(at(&nc, (x, 7.0)), "{dx} {stored}: {nc:?} {:?}", note(&st)),
                None => assert!(nc.as_ref().is_err_and(|e| e.contains("from the nearest cutter path")), "{dx} {stored}: {nc:?}"),
            }
        }
    }
}
