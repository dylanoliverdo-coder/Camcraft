//! #10200: the cut of a face that ends on the edge of a second block is taken there as at the first place. The job of review 8231845603.
//! Provenance: our own synthetic fixture.
//!
//! Gate map (#10200): covers app::rest (cuts_there), app::operation (stands_there), sim::stock_sim (sure).

use super::*;

/// Setup1 faces the block of 100 x 40 x 30 to Z10, with a copy `pitch` along Y-, and Setup2 takes that stock and drills at
/// Y-105, at X-61 and X61, past the ends of the block, with its R plane at Z12. `shown`: a folder of a slot of Setup2 shows a
/// block 90 along Y-, from Y-110 to Y-70.
fn faced(pitch: f64, shown: bool) -> Doc {
    let mut d = block(false, StockSource::FromPrevious);
    d.activate("Setup1");
    d.add("Face", "Mill", SrcRef::Stock, face_to(10.0));
    folder_of(&mut d, "Face", 2, pitch);
    d.activate("Setup2");
    if shown {
        let mut slot = slot_across(0.0, 45.0);
        if let OpParams::Slot { bottom_z, .. } = &mut slot {
            *bottom_z = Height::fixed(7.0);
        }
        d.add("Slot", "Mill", SrcRef::Stock, slot);
        folder_of(&mut d, "Slot", 2, 90.0);
    }
    let w = &d.world;
    // The holder of 20 mm is 12 over the tip, so at X61 it ends 1 mm past the edge of the block at X50.
    d.history.execute(w, AddTool::new(w, "Stub", Tool { flute_len: 8.0, shank_len: 4.0, holder_d: 20.0, ..catalog_tool("DR-0600") }).expect("tool"));
    let mut params = drill(-105.0, 12.0, 3.0);
    if let OpParams::Drill { holes, .. } = &mut params {
        (holes[0].xy.x, holes[1].xy.x) = (-61.0, 61.0);
    }
    d.history.execute(w, CreateOperation::new(w, "Op", "Stub", SrcRef::Entity("part".into()), params).expect("drill"));
    generate_ahead(&mut d);
    d
}

#[test]
fn a_hop_at_the_edge_of_a_faced_second_part_posts_and_half_a_mm_of_block_holds_it() {
    // At the pitch of 89.5 the face of the copy ends 0.5 mm short of the edge at Y-110 of the block that the slot shows.
    for (pitch, shown, stands) in [(90.0, false, false), (90.0, true, false), (89.5, false, false), (89.5, true, true)] {
        let mut d = faced(pitch, shown);
        let what = format!("faced, pitch {pitch}, a block shown {shown}");
        assert_eq!(held(&mut d, Reader::Rapid, &what), stands, "{what}");
    }
}
