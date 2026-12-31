//! #9402: a pitch typed in inches is a rounding step under the width of the block. The check read one block and not two, so the second
//! one was air: a drill went at rapid 18 mm under its top, and the program posted.
//! Provenance: our own synthetic fixtures, specced from the job of the issue.

use super::*;

/// 1.574803 in, 1.5748 in, and half a thousandth of an inch under the 40 mm of the block.
const TWO_BLOCKS: [f64; 5] = [40.0, 40.0 - 1e-7, 1.574_803 * 25.4, 1.5748 * 25.4, 40.0 - 0.0127];
const ONE_PLATE: [f64; 2] = [39.98, 39.9];

/// The job of the issue: a drill in no folder with holes at Y-28 and a hop at Z12, and a slot 12 mm wide with 2 copies along Y-.
fn issue(setup: &'static str, later: bool, apart: f64) -> Between {
    Between { y: 0.0, wide: 12.0, beside: -28.0, apart, count: 2, alone: true, later, ..Between::on(setup, &[1, 2], &[]) }
}

fn is_held(why: &str) -> bool {
    why.contains("shank/holder") && why.contains("uncut stock") || why.contains("travels through stock") || why.contains("would cross uncut stock")
}

#[test]
fn a_hop_into_a_block_at_a_rounded_pitch_is_held() {
    for setup in ["Setup1", "Setup2"] {
        for later in [false, true] {
            for apart in TWO_BLOCKS {
                let why = issue(setup, later, apart).run().1.expect_err("18 mm under the top of the second block");
                assert!(is_held(&why), "{setup}, later {later}, {apart}: {why}");
            }
            for apart in ONE_PLATE {
                issue(setup, later, apart).run().1.unwrap_or_else(|e| panic!("{setup}, later {later}, {apart}: {e}"));
            }
        }
    }
}

/// The block of the own copy 2 of the drill: copy 1 hops past the edge of the first block, into it.
#[test]
fn a_hop_into_the_block_of_an_own_copy_at_a_rounded_pitch_is_held() {
    let job = |setup, apart| Between { alone: false, slot: &[1], drill: &[1, 2], ..issue(setup, false, apart) };
    for setup in ["Setup1", "Setup2"] {
        for apart in TWO_BLOCKS {
            let why = job(setup, apart).run().1.expect_err("18 mm under the top of the second block");
            assert!(is_held(&why), "{setup}, {apart}: {why}");
        }
    }
}

/// Copy 2 of the drill is inside the edge of the first block and on the second one, which is two pitches away. The rounding of the two
/// adds up: 0.787 in is 20 mm with three decimals, and two of them are 0.0204 mm short of the block.
#[test]
fn a_copy_on_two_blocks_at_half_a_rounded_pitch_reads_the_second_one() {
    let job = |setup, apart| Between { apart, ..Between::on(setup, &[1, 3], &[1, 2]) }.run().1;
    for setup in ["Setup1", "Setup2"] {
        for apart in TWO_BLOCKS.map(|a| 0.5 * a).into_iter().chain([0.7874 * 25.4, 0.787 * 25.4]) {
            let why = job(setup, apart).expect_err("the second block");
            assert!(is_held(&why), "{setup}, {apart}: {why}");
        }
        for apart in [19.98, 19.95] {
            job(setup, apart).unwrap_or_else(|e| panic!("{setup}, one plate, {apart}: {e}"));
        }
    }
}

/// The digest of the program ahead goes with the stock that the copies read. A later folder with a short pitch makes the longer shift
/// longer, so the digest moves where that shift decides, and nowhere else.
#[test]
fn the_digest_of_the_program_ahead_has_the_shortest_pitch() {
    for (apart, moves) in [(1.5748 * 25.4, true), (39.0, false)] {
        let mut d = Between { apart, ..Between::on("Setup1", &[1, 2], &[1, 2]) }.run().0;
        let mut small = super::super::super::super::declared_over_9073::channel();
        if let OpParams::Slot { a, b, .. } = &mut small {
            (*a, *b) = (Point2::new(-45.0, 0.0), Point2::new(-20.0, 0.0));
        }
        let w = &d.world;
        d.history.execute(w, CreateOperation::new(w, "Small", "Mill", SrcRef::Stock, small).expect("slot"));
        let digest = |d: &Doc| camcraft_app::rest::prior_digest(&d.world, "Drill1", Some("Setup1")).expect("the slot is ahead");
        let before = digest(&d);
        let w = &d.world;
        let kind = PatternKind::Linear { dir: [1.0, 0.0, 0.0], count: 3, spacing: 5.0 };
        d.history.execute(w, CreatePatternFolder::new(w, &kind, Default::default(), &["Small".to_owned()]).expect("folder"));
        assert_eq!(digest(&d) != before, moves, "{apart}");
    }
}

/// Two blocks that touch, seen along a tool that is tilted by 45 degrees: the box round what they share is thick there. "Disc" is in no
/// folder. Its R plane is clear over the first block, and the block of copy 2 of the slot stands 17 mm over that plane.
#[test]
fn a_block_that_touches_the_first_one_is_seen_along_a_tilted_tool() {
    for (a_deg, y, over) in [(45.0, -15.0, 40.0), (90.0, 15.0, 25.0)] {
        for (pitch, on, held) in [(40.002, false, false), (40.002, true, true), (40.0, true, true), (1.5748 * 25.4, true, true), (39.9873, true, true), (39.0, true, false)] {
            let mut d = block_of_others::slot_in(&PatternKind::Linear { dir: [0.0, -1.0, 0.0], count: 2, spacing: pitch });
            if !on {
                switch_of(&mut d, "Slot", 2, false);
            }
            d.generate("Slot");
            let mut disc = disc_at(0.0, y);
            if let OpParams::Circular { tilt, clearance_z, retract_z, top_z, bottom_z, .. } = &mut disc {
                *tilt = Some(Tilt { basis_version: 1, a_deg, b_deg: 0.0, origin: [0.0; 3] });
                (*clearance_z, *retract_z) = (Height::fixed(90.0), Some(Height::fixed(over)));
                (*top_z, *bottom_z) = (Height::fixed(over - 1.0), Height::fixed(over - 4.0));
            }
            d.add("Disc", "Short", SrcRef::Stock, disc);
            assert_eq!(block_of_others::is_hit(&d, "Disc"), held, "{a_deg} degrees, {pitch}, copy 2 on: {on}");
        }
    }
}
