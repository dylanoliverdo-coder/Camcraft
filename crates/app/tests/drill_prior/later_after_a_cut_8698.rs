//! #8698: a block that only a later folder shows, in a setup that takes a stock that an earlier setup cut. The uncut shape of the block is
//! no proof then: the part is narrower, and a copy that stands within one block width of the first place can still be on a block of
//! its own.
//! Provenance: our own synthetic fixtures (the job of #9299 after the trim of #9212).

use super::*;

/// The part is two bars of 8 mm along X, Y-20 to Y-12 and Y12 to Y20. Setup1 cuts Y-12 to Y12 of the block away through the whole
/// height. What is left stands as wide as the block, and is not one part with a copy of itself that is 20 mm away.
pub(super) fn trim(d: &mut Doc) {
    use camcraft_app::commands::{DeleteEntity, ImportModel};
    let bar = |y0: f64, y1: f64| camcraft_app::geometry::cube(Point3::new(-50.0, y0, 0.0), Point3::new(50.0, y1, 6.0));
    let w = &d.world;
    d.history.execute(w, DeleteEntity::new(w, "part").expect("delete"));
    let facets = [bar(-20.0, -12.0), bar(12.0, 20.0)].into_iter().flat_map(|m| m.facets.to_vec()).collect::<Vec<_>>();
    d.history.execute(w, ImportModel::from_mesh("part", camcraft_app::geometry::Mesh::from_facets(facets)));
    d.activate("Setup1");
    let mut slot = super::super::super::super::declared_over_9073::channel();
    if let OpParams::Slot { a, b, width, bottom_z, .. } = &mut slot {
        (*a, *b, *width, *bottom_z) = (Point2::new(-60.0, 0.0), Point2::new(60.0, 0.0), 24.0, Height::fixed(0.0));
    }
    d.add("Trim", "Mill", SrcRef::Stock, slot);
}

/// The slot is after the drill. Its copy 2 is 20 mm from the first place, along Y-, within the width of the block (40 mm). The drill has
/// one hole at Y-40, where the part of Setup1 has none: the bar of copy 2 stands at Y-40 to Y-32. Nothing was cut before: the copy is one
/// block with the first place, and the hop posts. After the trim the two parts do not meet, so copy 2 stands on a block of its own, and
/// the hop into it is held. With no copy 2 there is no such block.
#[test]
fn a_later_folder_within_one_block_width_shows_a_block_after_a_cut_of_an_earlier_setup() {
    let at = |trim: bool, slot: &'static [u32]| Between { trim, later: true, count: 2, beside: -30.0, ..Between::on("Setup2", slot, &[1]) }.run().1;
    at(false, &[1, 2]).expect("nothing was cut: one block");
    at(true, &[1]).expect("no copy 2 of the slot: no block at the hole");
    let why = at(true, &[1, 2]).expect_err("the two parts do not meet: two blocks");
    assert!(why.contains("rapid move") && why.contains("travels through stock"), "{why}");
}
