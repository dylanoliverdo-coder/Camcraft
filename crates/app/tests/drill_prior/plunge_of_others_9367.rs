//! #9367: a feed straight down into a block that only a copy of another folder shows, with a tool that does not cut at its centre. The
//! blocks of the own copies were read, and those of the other folders were not, so the program posted.
//! Provenance: our own synthetic fixtures, specced from the job of the issue.

use super::*;

/// A slot along X, 20 wide at Y0, with its round end at X11.5: clear of the coupon, which ends at X10 (#9434), and under the whole plunge.
fn beside_the_coupon() -> OpParams {
    let mut p = super::super::super::declared_over_9073::channel();
    if let OpParams::Slot { a, b, width: w, .. } = &mut p {
        (*a, *b, *w) = (Point2::new(21.5, 0.0), Point2::new(45.0, 0.0), 20.0);
    }
    p
}

/// "Slot" of [`beside_the_coupon`], with 3 copies 20.001 apart along Y-. Copy 3 stands on a block from Y-60 to Y-20 and cuts it
/// from Y-50 to Y-30. After it the contour goes down at Y`down` at its first place, in no folder or with `copies` of its own.
fn beside(setup: &str, slot_off: &[u32], down: f64, copies: Option<(u32, &[u32])>) -> Doc {
    let mut d = coupon(setup, [0.0, down - DOWN[1]], false);
    d.add("Slot", "Mill", SrcRef::Stock, beside_the_coupon());
    put_in_folder(&mut d, &["Slot"], (BACK, 3, 20.001), PatternOrder::ByTool, slot_off);
    d.add("Op", "Flat", on_coupon(), contour());
    if let Some((count, off)) = copies {
        put_in_folder(&mut d, &["Op"], (BACK, count, 20.001), PatternOrder::ByTool, off);
        after_a_later_folder(&mut d);
    }
    d
}

/// The place of copy 1 is in the slot of copy 3 of the other folder, and the place of copy 2 is in the block beside that slot.
const IN_THE_SLOT: f64 = -34.0;
const IN_THE_BLOCK: f64 = -54.001;

#[test]
fn a_plunge_into_a_block_that_only_another_folder_shows_holds_the_post() {
    for setup in ["Setup1", "Setup2"] {
        let own = held(&beside(setup, &[2], IN_THE_SLOT, Some((2, &[])))).expect("copy 2 is in the second block");
        assert!(own.contains("at the first place; copy 2 of the pattern folder: a tool"), "{setup}: {own}");
        let control = held(&beside(setup, &[2], IN_THE_SLOT, Some((3, &[])))).expect("the own copy 3 shows the block too");
        assert!(control.contains("copy 2 of the pattern folder"), "{setup}: {control}");
        let alone = held(&beside(setup, &[2], IN_THE_BLOCK, None)).expect("in no folder, in the second block");
        assert!(alone.contains("; a copy of another pattern folder shows a block here: a tool"), "{setup}: {alone}");
        assert!(!alone.contains("first place") && !alone.contains("copy 1"), "{setup}: {alone}");

        assert_eq!(held(&beside(setup, &[2], IN_THE_SLOT, Some((2, &[2])))), None, "{setup}: only copy 1, in the slot");
        assert_eq!(held(&beside(setup, &[2], IN_THE_SLOT, None)), None, "{setup}: in no folder, in the slot");
        assert_eq!(held(&beside(setup, &[2, 3], IN_THE_SLOT, Some((2, &[])))), None, "{setup}: nothing shows a second block");
        assert_eq!(held(&beside(setup, &[2, 3], IN_THE_BLOCK, None)), None, "{setup}: in no folder, nothing shows a second block");
    }
}

/// The block that stands from the start of the program, and only an operation after the contour shows it: later in the same setup
/// (#9299), or in a later setup that carries the stock on (#9356). Nothing has cut there yet, so the place of the slot is solid too.
#[test]
fn a_plunge_into_a_block_that_only_a_later_folder_shows_holds_the_post() {
    for later in ["Setup1", "Setup2"] {
        for down in [IN_THE_SLOT, IN_THE_BLOCK] {
            for (off, stands) in [(&[2][..], true), (&[2, 3][..], false)] {
                let mut d = coupon("Setup1", [0.0, down - DOWN[1]], false);
                d.add("Op", "Flat", on_coupon(), contour());
                d.activate(later);
                d.add("Slot", "Mill", SrcRef::Stock, beside_the_coupon());
                put_in_folder(&mut d, &["Slot"], (BACK, 3, 20.001), PatternOrder::ByTool, off);
                d.activate("Setup1");
                d.generate("Op");
                let said = held(&d);
                assert_eq!(said.is_some(), stands, "the folder in {later}, Y{down}, off {off:?}: {said:?}");
                if let Some(said) = said {
                    assert!(said.contains("a copy of another pattern folder shows a block here: a tool"), "{later}, Y{down}: {said}");
                }
            }
        }
    }
}

/// The path was made with no second block. A copy of the other folder that is switched on shows one.
#[test]
fn a_copy_of_another_folder_that_is_switched_on_makes_the_plunge_stale() {
    for (what, down, copies) in [("copies 1 and 2", IN_THE_SLOT, Some((2, &[][..]))), ("in no folder", IN_THE_BLOCK, None)] {
        let mut d = beside("Setup1", &[2, 3], down, copies);
        assert!(d.fresh("Op") && held(&d).is_none(), "{what}");
        let w = &d.world;
        let key = folder_of_member(w, "Slot").expect("a folder").0;
        d.history.execute(w, SetPatternInstanceEnabled::new(w, &key, 3, true).expect("copy"));
        assert!(!d.fresh("Op"), "{what}: a block more stands there");
        assert!(posting::post_setup_unwritten(&d.world).is_err(), "{what}: the old path");
        d.generate("Slot");
        d.generate("Op");
        assert!(held(&d).is_some(), "{what}: the new path");
    }
}

/// The tool is tilted, so the copies of the slot stand higher along it than the first block. The Face goes down over the first block,
/// clear of it: that is in the box of the first place. 1400 copies are too many to be read, and that box says nothing about them.
#[test]
fn a_plunge_under_too_many_blocks_that_stand_higher_is_held() {
    let lean = Tilt { basis_version: 1, a_deg: 90.0, b_deg: 0.0, origin: [0.0; 3] };
    for (count1, stands) in [(1, false), (700, true)] {
        let mut d = Doc::new(30.0, None);
        d.activate("Setup1");
        let mut p = super::super::super::declared_over_9073::channel();
        if let OpParams::Slot { a, b, width: w, .. } = &mut p {
            (*a, *b, *w) = (Point2::new(-45.0, 0.0), Point2::new(45.0, 0.0), 20.0);
        }
        d.add("Slot", "Mill", SrcRef::Stock, p);
        let w = &d.world;
        let grid = PatternKind::Grid { dir1: BACK, count1, spacing1: 20.001, dir2: [1.0, 0.0, 0.0], count2: 2, spacing2: 200.0 };
        d.history.execute(w, CreatePatternFolder::new(w, &grid, PatternOrder::ByTool, &["Slot".to_owned()]).expect("folder"));
        d.generate("Slot");
        let w = &d.world;
        let mill = Tool { center_cutting: false, flute_len: 20.0, shank_d: 6.0, holder_d: 20.0, ..catalog_tool("EM-0600-4FL") };
        d.history.execute(w, AddTool::new(w, "Flat", mill).expect("tool"));
        // The first block ends at 20 along the tool, and the coupon reaches from 21 to 27.
        let part = cube(Point3::new(-10.0, -27.0, 12.0), Point3::new(10.0, -21.0, 18.0));
        d.history.execute(w, ImportModel::from_mesh("coupon", part));
        let mut p = seed_params(OpType::Face.ordinal());
        if let OpParams::Face { cut_z, clearance_z, tilt, .. } = &mut p {
            (*cut_z, *clearance_z, *tilt) = (Height::fixed(27.0), Height::fixed(80.0), Some(lean));
        }
        d.add("Op", "Flat", on_coupon(), p);
        let path = model::toolpath_of(&d.world, &model::find_by_name(&d.world, "Op").expect("op")).expect("path");
        let plunges = path.warnings.iter().filter(|w| matches!(w, Warning::CenterCutPlunge { .. })).count();
        assert_eq!(plunges > 0, stands, "{count1} rows: {:?}", path.warnings);
        assert_eq!(path.warnings.is_empty(), !stands, "{count1} rows: {:?}", path.warnings);
    }
}
