//! The rule for the drawn shape only adds to what the sizes say (#10164): each finding of before is
//! there after it too, word for word and with its steps, and a new one is behind it.
//! Provenance: our own fixtures over plain vise practice.

use super::*;

/// The findings of `before` are the first ones now, with nothing changed. The answer has the others.
fn added(j: &Job, before: &[Finding], case: &str) -> Vec<Finding> {
    let mut now = j.found();
    assert!(now.len() >= before.len() && now[..before.len()] == *before, "{case}: {before:?} -> {now:?}");
    now.split_off(before.len())
}

/// The vise with the stock stands 4 mm too high, and it can be seated: that hold and its seat stay as
/// they are when steel of a file goes into its bed. The new hold is one of its own. The seat takes the
/// vise down by 4 mm: out of steel that is 3 mm in the bed. Of 5 mm there is 1 mm left, and that is held.
#[test]
fn the_seat_of_a_vise_is_offered_as_before() {
    for size in [CENTRED, FIXED] {
        for (deep, left) in [(3.0, None), (5.0, Some(1.0))] {
            let case = format!("{size}, {deep} in the bed");
            let mut j = super::super::job(size, &[], 100.0);
            let y = if size == FIXED { super::super::HALF } else { 0.0 };
            let up = MoveFixture::new(&j.world, &j.vise, super::super::spot(0.0, y, 4.0, 0.0)).expect("the vise goes up");
            j.h.execute(&j.world, up);
            let before = j.found();
            assert!(before.iter().any(|f| f.level == Level::Hold && f.seats()), "{case}: {before:?}");
            // The floor of the vise is at Z-11 now.
            let name = j.file("Stop", box_of([43.0, -4.0, -11.0 - deep], [53.0, 4.0, 0.0]));
            let new = added(&j, &before, &case);
            assert!(new.len() == 1 && new[0].fixture == j.vise && new[0].what == words("the fixture", &name, deep), "{case}: {new:?}");
            assert!(!new[0].seats() && new[0].hang.is_none(), "{case}: {new:?}");
            let seat = SeatFixture::new(&j.world, &j.vise).unwrap_or_else(|e| panic!("{case}: {e}"));
            j.h.execute(&j.world, seat);
            let holds: Vec<String> = j.holds().into_iter().map(|f| f.what).collect();
            assert_eq!(holds, left.map(|deep| words("the fixture", &name, deep)).into_iter().collect::<Vec<_>>(), "{case}, seated");
        }
    }
}

/// `main` holds a block by its sizes, also after an import that stands clear on the floor. That hold
/// stays, word for word, and so do the job and its refusal.
#[test]
fn a_hold_of_the_old_sizes_stays() {
    for (case, place, shape) in [
        ("the old size in the bed", at(75.5, 17.0, -5.0), box_of([-10.0, -5.0, 5.0], [10.0, 5.0, 12.0])),
        ("the old size in a jaw", at(75.5, 27.0, 0.0), box_of([-10.0, -15.0, 0.0], [10.0, -5.0, 7.0])),
    ] {
        let mut j = two_vises(CENTRED, at(SECOND, 0.0, 0.0));
        let name = j.block([20.0, 10.0, 7.0], place);
        let before = j.holds();
        assert_eq!(before.len(), 1, "{case}: {before:?}");
        j.import_over(&name, shape);
        assert_eq!(j.holds(), before, "{case}");
        let what = before[0].what.clone();
        let vise = j.vise.clone();
        j.answers(&vise, AWAY, Some(&what), case);
    }
}

/// The old size and the real shape are the two in the bed: the hold of the sizes says it, one time.
/// The old size in a jaw is another fault: that hold stays, and the bed comes behind it.
#[test]
fn a_piece_in_the_bed_is_named_one_time() {
    for (y, z, lo, new) in [(17.0, -5.0, -7.0, false), (27.0, 0.0, -5.0, true)] {
        let mut j = two_vises(CENTRED, at(SECOND, 0.0, 0.0));
        let name = j.block([20.0, 10.0, 7.0], at(75.5, y, z));
        let before = j.holds();
        // The real shape is at Y12 to Y22.
        j.import_over(&name, box_of([-10.0, 12.0 - y, lo - z], [10.0, 22.0 - y, lo - z + 7.0]));
        let holds = j.holds();
        assert_eq!(holds[..1], before[..], "Y{y}");
        assert_eq!(holds.len(), 1 + usize::from(new), "Y{y}: {holds:?}");
        assert!(!new || holds[1].what == words("the block", &name, 5.0), "Y{y}: {holds:?}");
    }
}

/// A soft jaw is read where it is drawn. The bed of a higher vise is beside it: clear of the drawn
/// one there is no hold, also where the place against the jaw would be over that bed.
#[test]
fn a_soft_jaw_is_read_as_it_is_drawn() {
    // The plus jaw of the vise at X400 has its face at Y42. The soft jaw, 20 thick, is drawn from Y27,
    // so 5 mm in that jaw. The bed of the vise at X525 is 5 mm higher.
    for (y, held) in [(25.0 - 130.0, false), (44.0 + 130.0, true)] {
        let mut j = two_vises(CENTRED, at(1000.0, 0.0, 0.0));
        let p = vise::size(CENTRED).expect(CENTRED).half_open().with_opening(84.0);
        let mut last = String::new();
        for place in [at(400.0, 0.0, 0.0), at(525.0, y, 5.0)] {
            let cmd = InsertVise::new(&j.world, &p, None, VisePlacement::At(place)).expect("a vise");
            last = cmd.name().to_owned();
            j.h.execute(&j.world, cmd);
        }
        let what = Accessory::SoftJaw { width: 170.0, height: 20.0, thickness: 20.0, spec: JawSpec::default() };
        let jaw = j.insert(&what, at(421.5, 27.0, 0.0));
        let text = words("the soft jaw", &jaw, 5.0);
        j.answers(&last, AWAY, held.then_some(text.as_str()), &format!("the higher vise at Y{y}"));
    }
}
