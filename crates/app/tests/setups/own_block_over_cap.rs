//! #9266: a pattern folder with more copies than the cap is not simulated, so the
//! program sim refuses. The block that the folder cuts is larger than the one of the
//! setup before it. It was not read, and a rapid into it posted.
//! Gate map: covers app::operation::standing_way and app::rest::standing.
//! Provenance: our own blocks, our own numbers (the rows of the review of PR #9368).

use super::own_block_copy_off::copied;
use super::own_block_path::{OWN, post};
use super::own_block_probed::{FULL, held_at, hold, job, low, top_face};
use flecs_ecs::prelude::World;

/// Setup1 has the small block and no cut. Setup2 has the large block, `plain` and
/// a Face to Z58 with `count` copies. Setup3 has the small block and the low rapid.
fn larger_block(probed: bool, plain: bool, count: u32, first_on: bool) -> World {
    let mut cuts = if plain { top_face("Plain", 59.0) } else { Vec::new() };
    cuts.extend(top_face("Face1", 58.0));
    let world = job(vec![hold(OWN, probed, Vec::new()), hold(FULL, false, cuts), hold(OWN, false, low())]);
    copied(&world, "Face1", [1.0, 0.0, 0.0], (count, 0.01), first_on);
    world
}

#[track_caller]
fn is_held(world: &World, top: &str) {
    held_at(world, top);
    let why = post(world).expect_err("the larger block stands in the way");
    assert!(why.contains("Face2") && why.contains(top), "{why}");
}

/// The folder over the cap leaves its material: the block stands uncut.
#[test]
fn a_folder_over_the_cap_does_not_hide_a_larger_block() {
    for probed in [false, true] {
        for first_on in [false, true] {
            is_held(&larger_block(probed, false, 258, first_on), "Z60");
        }
    }
}

/// A plain cut in the same setup is no start of a simulation that is refused.
#[test]
fn a_plain_cut_before_the_folder_does_not_hide_it_either() {
    for first_on in [false, true] {
        is_held(&larger_block(false, true, 258, first_on), "Z59");
    }
}

/// The control: under the cap the folder is simulated, and the stock stands to its cut.
#[test]
fn under_the_cap_the_cut_of_the_folder_counts() {
    for plain in [false, true] {
        is_held(&larger_block(false, plain, 2, true), "Z58");
    }
}
