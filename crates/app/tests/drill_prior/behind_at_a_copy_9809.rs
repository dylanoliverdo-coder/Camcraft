//! #9809: the block that stands behind an own stock, at a copy that is on no part that the setups before left. Setup1 has a block 40 wide and
//! 30 high, and Setup2 declares only what is left of it. The second block has the 30 mm, and the hop goes along it at Z12.
//! Provenance: our own synthetic fixtures, specced from the jobs of a review.
//!
//! Gate map (#9809): covers app::operation (rapid_copies, rapid_clip), app::rest (behind_clip, one_part).

use super::*;

fn stock(dy: f64, dz: f64) -> StockShape {
    StockShape::Box { dx: 100.0, dy, dz }
}

/// "Drill1" with its hop along Y-35, and copy 2 of it or of a later slot `beside` it along Y-.
fn hop_with_a_copy(d: &mut Doc, own_copy: bool, beside: f64) {
    let _ = hop(d, [(-61.0, -35.0), (61.0, -35.0)]);
    let member = if own_copy { "Drill1" } else { "Slot" };
    if !own_copy {
        let mut slot = slot_across(0.0, 45.0);
        if let OpParams::Slot { top_z, bottom_z, .. } = &mut slot {
            (*top_z, *bottom_z) = (Height::fixed(10.0), Height::fixed(7.0));
        }
        d.add("Slot", "Mill", SrcRef::Stock, slot);
    }
    folder_of(d, member, 2, beside);
    d.generate("Drill1");
    if !own_copy {
        d.generate("Slot");
    }
}

/// At 45 beside, the second block was read with its 30 mm. At 30 the uncut block was the proof that none stands there, and the program posted.
#[test]
fn the_block_behind_a_low_own_stock_stands_at_a_copy() {
    for (narrow, face, declared, beside, held) in [
        (true, true, (40.0, 10.0), 30.0, true),
        (true, true, (20.0, 10.0), 30.0, true),
        (true, false, (40.0, 8.0), 30.0, true),
        (true, false, (40.0, 14.0), 30.0, true),
        (true, true, (40.0, 10.0), 45.0, true),
        (false, true, (40.0, 10.0), 45.0, true),
        // The part that is left is on both places, also where a narrower declared stock is not.
        (true, true, (40.0, 10.0), 15.0, false),
        (true, true, (10.0, 10.0), 15.0, false),
        (false, true, (40.0, 10.0), 30.0, false),
        (false, true, (20.0, 10.0), 30.0, false),
    ] {
        for own_copy in [true, false] {
            let mut d = block(narrow, StockSource::Own);
            if face {
                d.activate("Setup1");
                d.add("Face", "Mill", SrcRef::Stock, face_to(10.0));
                d.activate("Setup2");
            }
            d.declare(stock(declared.0, declared.1));
            hop_with_a_copy(&mut d, own_copy, beside);
            let (warnings, posted) = answer(&d, "Drill1", &format!("behind-{narrow}-{face}-{declared:?}-{beside}-{own_copy}"));
            let what = format!("narrow {narrow}, faced {face}, declared {declared:?}, {beside} beside, its own copy {own_copy}: {warnings:?}, {posted:?}");
            assert_eq!((!warnings.is_empty(), posted.is_err()), (held, held), "{what}");
            if held && narrow {
                assert!(d.fresh("Drill1"), "{what}");
                d.activate("Setup1");
                d.declare(stock(40.0, 40.0));
                assert!(!d.fresh("Drill1"), "{what}: the block behind is higher now");
            }
        }
    }
}

/// Setup2 cuts its low own stock narrow, and Setup3 carries that on. The block of Setup1 stands at copy 2 there too, and its height is in the
/// stamp. Setup1 has a cut over the bottom, or a probe only: then the cuts behind the stock of Setup2 are none, and no other term has it.
#[test]
fn the_block_behind_a_carried_low_stock_stands_at_a_copy() {
    for (narrow, probe) in [(true, false), (true, true), (false, false), (false, true)] {
        let mut d = block(false, StockSource::Own);
        d.activate("Setup1");
        if probe {
            let w = &d.world;
            d.history.execute(w, AddTool::new(w, "Probe", catalog_tool("PRB-0400")).expect("probe tool"));
            let mut touch = crate::declared_over_9073::probe();
            if let OpParams::Probe { target, .. } = &mut touch {
                *target = [0.0, 0.0, 6.0];
            }
            d.add("Touch", "Probe", SrcRef::Entity("part".into()), touch);
        } else {
            d.add("Top", "Mill", SrcRef::Stock, slot_across(0.0, 45.0));
        }
        d.activate("Setup2");
        d.declare(stock(40.0, 10.0));
        if narrow {
            trims(&mut d, Cut::Narrow, "Mill");
        } else {
            d.add("Trim", "Mill", SrcRef::Stock, slot_across(0.0, 45.0));
        }
        let w = &d.world;
        d.history.execute(w, CreateSetup::new(w, Some("Setup3"), None).expect("Setup3"));
        stock_from(&mut d, "Setup3", StockSource::FromPrevious);
        d.activate("Setup3");
        hop_with_a_copy(&mut d, true, 30.0);
        let (warnings, posted) = answer(&d, "Drill1", &format!("behind-carried-{narrow}-{probe}"));
        let what = format!("narrow {narrow}, only a probe in Setup1 {probe}: {warnings:?}, {posted:?}");
        assert_eq!((!warnings.is_empty(), posted.is_err()), (narrow, narrow), "{what}");
        if narrow {
            assert!(d.fresh("Drill1"), "{what}");
            d.activate("Setup1");
            d.declare(stock(40.0, 40.0));
            assert!(!d.fresh("Drill1"), "{what}: the block behind is higher now");
        }
    }
}
