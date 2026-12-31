//! Parallels with a bar that is drawn in the bed of a vise hold the post (#10061). On the
//! machine they stand on the floor, higher than they are drawn, and the cutter goes into them.
//! Provenance: our own fixtures over plain vise practice.

use super::*;
use camcraft_app::commands::SeatFixture;

/// `PAIR`, 7 high: the drill at `NEAR` goes into it on the floor and not in the bed.
const LOW: Accessory = Accessory::Parallels { height: 7.0, thickness: 10.0, length: 20.0, spacing: 24.0 };

/// The job of #10061. On the floor the drill strikes a bar. Drawn in the bed the same pair is
/// under the drill in the model only; one that is wholly in the bed is held by its height.
#[test]
fn a_pair_in_the_bed_of_the_empty_vise_does_not_post() {
    for soft in [false, true] {
        two_vises_with(soft, &LOW, spot(75.5, 0.0, 0.0, 0.0)).0.strikes(NEAR, "on the floor");
        for (z, deep) in [(-0.5, 0.5), (-5.0, 5.0), (-10.0, 7.0)] {
            let (mut j, name) = two_vises_with(soft, &LOW, spot(75.5, 0.0, z, 0.0));
            j.does_not_post(&name, deep, BED, NEAR, &format!("soft jaws {soft}, at Z{z}"));
        }
    }
}

fn two_vises_with(soft: bool, what: &Accessory, at: Location) -> (Job, String) {
    let mut j = two_vises(soft);
    let name = j.insert(what, at);
    (j, name)
}

/// Each bar is read at its own place, over the bed of X66 to X191: one bar in it is a hold, and
/// a pair with a bar at each end of the vise is clear, as is a touch of the floor or the underside.
#[test]
fn each_bar_is_read_at_its_own_place_over_the_bed() {
    let base = sized(44.0).base_height;
    for (case, what, at, deep) in [
        ("on the floor", LOW, spot(75.5, 0.0, 0.0, 0.0), None),
        ("a touch", LOW, spot(75.5, 0.0, -0.01, 0.0), None),
        ("under the vise", LOW, spot(110.0, 0.0, -base - 7.0, 0.0), None),
        ("a bar at each end", pair(0.5, 125.6), spot(128.5, 0.0, -5.0, 90.0), None),
        ("beside the bed", LOW, spot(214.0, 0.0, -5.0, 90.0), None),
        ("one bar over the end", LOW, spot(205.0, 0.0, -5.0, 90.0), Some(5.0)),
        ("the other bar over the end", LOW, spot(205.0, 0.0, -5.0, 270.0), Some(5.0)),
        ("into the underside", LOW, spot(110.0, 0.0, -base - 4.0, 0.0), Some(3.0)),
    ] {
        let (mut j, name) = two_vises_with(false, &what, at);
        match deep {
            Some(deep) => j.does_not_post(&name, deep, BED, AWAY, case),
            None => j.posts(AWAY, case),
        }
    }
}

/// In a jaw and in the bed at one time: one hold has the two words.
#[test]
fn a_pair_in_the_jaw_and_in_the_bed_is_named_for_the_two() {
    for soft in [false, true] {
        let (mut j, name) = two_vises_with(soft, &PAIR, spot(75.5, 3.0, -5.0, 0.0));
        let holds = j.holds();
        assert!(holds.len() == 1 && holds[0].fixture == j.empty && !holds[0].seats(), "{holds:?}");
        for words in [format!("the parallels '{name}' stand 3.000 mm in {}", jaw_word(soft)), format!("the parallels '{name}' stand 5.000 mm in {BED}")] {
            assert_eq!(holds[0].what.matches(&words).count(), 1, "{words}: {holds:?}");
        }
        assert!(j.hole(NEAR).is_err());
    }
}

/// The pair that carries the stock is drawn under the floor: it is named, and the seat that
/// lifts it is still offered and ends the hold, also where it makes the pair narrower.
#[test]
fn the_seat_that_lifts_the_pair_out_of_the_bed_is_still_offered() {
    for (case, spacing, y) in [("as it fits", 24.0, 0.0), ("in a jaw too", 24.0, 3.0), ("too wide", 30.0, 0.0)] {
        let mut j = Job::bare(60.0, 10.0);
        j.empty = j.vise(&sized(44.0), Location::default());
        let name = j.insert(&Accessory::Parallels { height: 10.0, thickness: 10.0, length: 20.0, spacing }, spot(0.0, y, -5.0, 0.0));
        let holds = j.holds();
        let words = format!("the parallels '{name}' stand 5.000 mm in {BED}");
        assert!(holds.len() == 1 && holds[0].what.contains(&words) && holds[0].seats(), "{case}: {holds:?}");
        let seat = SeatFixture::new(&j.world, &j.empty).unwrap_or_else(|e| panic!("{case}: {e}"));
        j.h.execute(&j.world, seat);
        assert!(j.holds().is_empty(), "{case}, seated: {:?}", j.holds());
    }
}
