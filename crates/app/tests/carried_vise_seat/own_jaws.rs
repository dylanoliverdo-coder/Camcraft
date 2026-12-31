//! #8378: a setup's own stock that left the jaws of a chuck or the blocks of a mod vise,
//! and a chuck that cannot be closed on it. The jaws are measured where they stand, so
//! a gap holds the post also when no step can seat the fixture again.
//! Provenance: our own fixtures; the numbers are those of the review of PR #8459.

use super::own_moved::{import, moved, put, said, top_face};
use super::own_stock::{Job, held_by, hold, holds, own, stock};
use super::*;

use camcraft_app::accessory::chuck::Grip;
use camcraft_app::commands::{ConfirmHang, SetStockSourceOnly};

fn bar(j: &mut Job, d: f64, long: f64, to: Location) {
    let shape = StockShape::Cylinder { diameter: d, height: long };
    j.1.execute(&j.0, SetStock::new(&j.0, shape, to).expect("bar"));
}

/// The generic chuck `kind` closed on `d`, with its seat at Z 0.
fn chuck(j: &mut Job, kind: &str, d: f64, grip: Grip) {
    let mut a = Accessory::default_of(kind).expect("chuck");
    let mut z = 0.0;
    match &mut a {
        Accessory::ThreeJawChuck(c) | Accessory::FourJawChuck(c) => (*c, c.grip) = (c.gripping(d), grip),
        Accessory::ColletChuck(c) => (*c, z) = (c.gripping(d), c.nose_length),
        _ => panic!("{kind}"),
    }
    put(j, &a, at(0.0, 0.0, z));
}

/// The held post, and "Seat on the stock" that says no, with `why`.
fn no_way_back(j: &Job, words: &str, why: &str) {
    held_by(j, words);
    let name = seat_check::findings(&j.0).into_iter().find(|f| f.level == Level::Hold).expect("a hold").fixture;
    let said = SeatFixture::new(&j.0, &name).err().expect("refused").to_string();
    assert!(said.contains(why), "{said}");
}

/// A round body with this profile (radius, Z), from the axis up to the axis.
fn turned(profile: &[(f64, f64)]) -> Mesh {
    let p = |i: usize, (r, z): (f64, f64)| {
        let (s, c) = (std::f64::consts::TAU * (i % 72) as f64 / 72.0).sin_cos();
        Point3::new(r * c, r * s, z)
    };
    let mut t = Vec::new();
    for i in 0..72 {
        for w in profile.windows(2) {
            let (a, b, c, d) = (p(i, w[0]), p(i + 1, w[0]), p(i + 1, w[1]), p(i, w[1]));
            if w[0].0 > 0.0 {
                t.push(Triangle::new(a, b, c));
            }
            if w[1].0 > 0.0 {
                t.push(Triangle::new(a, c, d));
            }
        }
    }
    Mesh::from_facets(t)
}

#[test]
fn a_bar_under_the_jaws_of_a_chuck_holds_the_post() {
    for (kind, d, to) in [("three_jaw_chuck", 40.0, -10.0), ("four_jaw_chuck", 40.0, -10.0), ("collet_chuck", 20.0, -10.0)] {
        let mut j = own(false);
        bar(&mut j, d, 35.0, at(0.0, 0.0, to - 35.0));
        chuck(&mut j, kind, d, Grip::Outside);
        op(&j.0, &mut j.1, "Top", SrcRef::Stock, face(to - 1.0));
        no_way_back(&j, "no stock stands in its jaws", "stands in the chuck");
    }
}

#[test]
fn a_bar_is_measured_in_the_jaws_and_not_in_the_bore() {
    // 20 mm in the 40 mm bore, and `nose` in jaws that are closed on 20 mm.
    for (nose, words) in [(10.0, Some("a jaw stands 5.000 mm off the stock")), (20.0, None)] {
        let mut j = own(false);
        let r = 0.5 * nose;
        let mesh = turned(&[(0.0, -45.0), (10.0, -45.0), (10.0, 0.0), (r, 0.0), (r, 40.0), (0.0, 40.0)]);
        j.1.execute(&j.0, ImportModel::from_mesh("billet", mesh));
        stock(&mut j, StockShape::FromModel { source: "billet".into() }, 0.0);
        j.1.execute(&j.0, SetStockSourceOnly::new(&j.0, true).expect("raw stock"));
        chuck(&mut j, "three_jaw_chuck", 20.0, Grip::Outside);
        op(&j.0, &mut j.1, "Top", SrcRef::Stock, face(39.0));
        match words {
            Some(words) => held_by(&j, words),
            None => assert!(holds(&j.0).is_empty(), "{:?}", holds(&j.0)),
        }
    }
}

#[test]
fn a_shoulder_that_cannot_go_into_the_bore_stands_on_its_seat() {
    // A 20 mm tail in the 40 mm bore. A shoulder of 60 mm stops at the face; one of 40 mm goes in.
    for (d, up, held) in [(60.0, 0.0, false), (60.0, -2.0, true), (60.0, 2.0, true), (60.0, 9.0, true), (40.0, 9.0, false)] {
        let mut j = own(false);
        let r = 0.5 * d;
        let mesh = turned(&[(0.0, up - 45.0), (10.0, up - 45.0), (10.0, up), (r, up), (r, up + 40.0), (0.0, up + 40.0)]);
        j.1.execute(&j.0, ImportModel::from_mesh("billet", mesh));
        stock(&mut j, StockShape::FromModel { source: "billet".into() }, 0.0);
        j.1.execute(&j.0, SetStockSourceOnly::new(&j.0, true).expect("raw stock"));
        chuck(&mut j, "three_jaw_chuck", d, Grip::Outside);
        op(&j.0, &mut j.1, "Top", SrcRef::Stock, face(up + 39.0));
        if held {
            let words = if up > 0.0 { "over" } else { "under" };
            held_by(&j, &format!("{:.3} mm {words} its seat", up.abs()));
            let name = seat_check::findings(&j.0).into_iter().find(|f| f.level == Level::Hold).expect("a hold").fixture;
            j.1.execute(&j.0, SeatFixture::new(&j.0, &name).expect("seats"));
            assert!((pose(&j.0, &name).z - up).abs() < 0.01, "{:?}", pose(&j.0, &name));
        }
        assert!(holds(&j.0).is_empty(), "{d} {up}: {:?}", holds(&j.0));
    }
}

/// #8459 review: the confirmed word stands for the measured shoulder. The stock mesh
/// moves the shoulder and keeps its lowest point, so the word asks again.
#[test]
fn a_confirmed_hang_asks_again_when_the_shoulder_moves() {
    let mut j = own(false);
    // A 20 mm tail in the 40 mm bore, its lowest point at -45. A 60 mm shoulder at
    // `shoulder`, and the top of the head at `top`.
    let billet = |shoulder: f64, top: f64| {
        turned(&[(0.0, -45.0), (10.0, -45.0), (10.0, shoulder), (30.0, shoulder), (30.0, top), (0.0, top)])
    };
    let fit = |j: &mut Job, mesh: Mesh, source: &str| {
        j.1.execute(&j.0, ImportModel::from_mesh(source, mesh));
        stock(j, StockShape::FromModel { source: source.to_owned() }, 0.0);
        j.1.execute(&j.0, SetStockSourceOnly::new(&j.0, true).expect("raw stock"));
    };
    fit(&mut j, billet(2.0, 42.0), "billet");
    chuck(&mut j, "three_jaw_chuck", 60.0, Grip::Outside);
    op(&j.0, &mut j.1, "Top", SrcRef::Stock, face(41.0));
    // The shoulder stands 2 mm over its seat: the hold offers the word, and it confirms.
    let first = holds(&j.0);
    assert!(first.len() == 1 && first[0].contains("2.000 mm over its seat"), "{first:?}");
    let name = seat_check::findings(&j.0).into_iter().find(|f| f.level == Level::Hold).expect("a hold").fixture;
    j.1.execute(&j.0, ConfirmHang::new(&j.0, &name).expect("the jaws hold it"));
    assert!(holds(&j.0).is_empty(), "{:?}", holds(&j.0));
    // The stock mesh moves: the tail still starts at -45, and the shoulder is 15 mm
    // over the seat. The confirmed word does not stand for it.
    fit(&mut j, billet(15.0, 55.0), "billet2");
    j.1.execute(&j.0, GenerateOperation::new(&j.0, "Top").expect("again"));
    held_by(&j, "15.000 mm over its seat");
}

#[test]
fn jaws_that_cannot_be_closed_on_the_stock_are_measured_as_they_stand() {
    let flat = StockShape::Box { dx: 40.0, dy: 20.0, dz: 40.0 };
    let round = |diameter: f64| StockShape::Cylinder { diameter, height: 40.0 };
    for (kind, grip, shape, x, words) in [
        ("three_jaw_chuck", 60.0, round(10.0), 0.0, "a jaw stands 25.00"),
        ("three_jaw_chuck", 60.0, round(10.0), 200.0, "a jaw does not reach the stock"),
        ("three_jaw_chuck", 60.0, flat, 0.0, "off the stock"),
        ("collet_chuck", 20.0, round(60.0), 0.0, "a jaw stands 20.000 mm in the stock"),
        ("collet_chuck", 20.0, round(60.0), 200.0, "a jaw does not reach the stock"),
    ] {
        let mut j = own(false);
        chuck(&mut j, kind, grip, Grip::Outside);
        j.1.execute(&j.0, SetStock::new(&j.0, shape, at(x, 0.0, 0.0)).expect("stock"));
        op(&j.0, &mut j.1, "Top", SrcRef::Stock, face(39.0));
        no_way_back(&j, words, "cannot be seated again");
    }
}

#[test]
fn an_inside_grip_is_a_warning_only_while_the_work_stands_round_it() {
    for (d, x, z, held) in [(150.0, 0.0, 0.0, false), (150.0, 200.0, 0.0, true), (30.0, 0.0, -60.0, true)] {
        let mut j = own(false);
        bar(&mut j, d, 40.0, at(x, 0.0, z));
        chuck(&mut j, "three_jaw_chuck", 100.0, Grip::Inside);
        op(&j.0, &mut j.1, "Top", SrcRef::Stock, face(z + 39.0));
        let all = holds(&j.0);
        assert_eq!(all.iter().any(|t| t.contains("no stock stands in its jaws")), held, "{x} {z}: {:?}", seat_check::findings(&j.0));
    }
}

/// The block on a plate between a pair of mod vise blocks.
fn on_a_pair() -> (Job, String) {
    let mut j = own(true);
    let row = modvise::preset("1 in grid 3/8-16").expect("preset");
    let (fixed, adj) = (row.fixed(), row.adjustable());
    let params = plate::preset("12 x 12 in").expect("preset").params();
    let corner = at(-3.5 * 25.4, -26.86 - fixed.face_offset - 2.5 * 25.4, 0.0);
    let cmd = InsertPlate::new(&j.0, &params, None, PlatePlacement::At(corner)).expect("plate");
    let name = cmd.name().to_owned();
    j.1.execute(&j.0, cmd);
    let cmd = PlaceModVisePair::new(&j.0, &name, &fixed, &adj, "C3", 0.0).expect("fits");
    j.1.execute(&j.0, cmd);
    (j, name)
}

#[test]
fn a_stock_beside_both_mod_vise_blocks_holds_the_post() {
    let (mut j, _) = on_a_pair();
    top_face(&mut j);
    assert!(holds(&j.0).is_empty(), "as fitted: {:?}", holds(&j.0));
    moved(&mut j, 120.0, 0.0, 0.0);
    j.1.execute(&j.0, GenerateOperation::new(&j.0, "Top").expect("again"));
    no_way_back(&j, "no mod vise block on it stands in front of the stock", "place the pair again");
}

#[test]
fn a_spare_pair_of_mod_vise_blocks_is_not_held() {
    // An imported clamp on the stock can hold it: a warning.
    let (mut j, _) = on_a_pair();
    moved(&mut j, 120.0, 0.0, 0.0);
    import(&mut j, "My clamp", Point3::new(152.0, -10.0, 0.0), Point3::new(170.0, 10.0, 20.0));
    top_face(&mut j);
    let all = said(&j.0);
    assert!(holds(&j.0).is_empty() && all.len() == 1 && all[0].contains("'My clamp' can hold the stock"), "{all:?} {:?}", holds(&j.0));

    // A vise that has the stock: the blocks beside it are spare.
    let (mut j, plate) = on_a_pair();
    moved(&mut j, 120.0, 0.0, 0.0);
    hold(&mut j, false);
    top_face(&mut j);
    assert!(!holds(&j.0).iter().any(|t| t.contains(&plate)), "{:?}", holds(&j.0));
}

#[test]
fn a_fixture_that_was_not_judged_is_not_called_seated() {
    let mut j = own(true);
    import(&mut j, "My vise", Point3::new(-50.0, -50.0, -30.0), Point3::new(50.0, 50.0, 0.0));
    let why = SeatFixture::new(&j.0, "My vise").err().expect("refused").to_string();
    assert!(why.contains("does not know the seat"), "{why}");
}

#[test]
fn a_bar_wider_than_the_bore_is_measured_at_its_end() {
    for (kind, z) in [("three_jaw_chuck", -0.03), ("three_jaw_chuck", -5.0), ("four_jaw_chuck", -5.0)] {
        let mut j = own(false);
        bar(&mut j, 60.0, 40.0, at(0.0, 0.0, z));
        chuck(&mut j, kind, 60.0, Grip::Outside);
        op(&j.0, &mut j.1, "Top", SrcRef::Stock, face(z + 39.0));
        held_by(&j, &format!("reaches {:.3} mm under its seat", -z));
    }
}

/// With no declared setup there is no name to say, so the text has no empty quotes.
#[test]
fn an_empty_chuck_names_no_setup_when_none_is_declared() {
    let mut j = own(false);
    chuck(&mut j, "three_jaw_chuck", 20.0, Grip::Outside);
    bar(&mut j, 20.0, 40.0, at(0.0, 0.0, -60.0));
    let all = seat_check::findings(&j.0);
    let texts: Vec<String> = all.iter().map(|f| format!("{} {}", f.text(), f.refusal.clone().unwrap_or_default())).collect();
    assert!(texts.iter().any(|t| t.contains("stands in the chuck")) && !texts.iter().any(|t| t.contains("''")), "{texts:?}");
}

#[test]
fn a_spare_chuck_is_quiet_beside_what_has_the_stock() {
    let three = Accessory::default_of("three_jaw_chuck").expect("chuck");
    // The chuck before the vise in the list, and after it.
    for first in [true, false] {
        let mut j = own(true);
        if first {
            put(&mut j, &three, at(400.0, 0.0, 0.0));
        }
        hold(&mut j, false);
        if !first {
            put(&mut j, &three, at(400.0, 0.0, 0.0));
        }
        top_face(&mut j);
        assert!(holds(&j.0).is_empty() && said(&j.0).is_empty(), "{:?}", seat_check::findings(&j.0));
        // The stock leaves the vise too: then the two do not excuse each other.
        moved(&mut j, 0.0, 300.0, 0.0);
        assert!(!holds(&j.0).is_empty(), "{:?}", seat_check::findings(&j.0));
    }
    // An imported fixture at the stock can have it: a warning. Far from it, a hold.
    for (x, held) in [(32.0, false), (150.0, true)] {
        let mut j = own(false);
        put(&mut j, &three, at(400.0, 0.0, 0.0));
        import(&mut j, "My vise", Point3::new(x, -20.0, 0.0), Point3::new(x + 40.0, 20.0, 20.0));
        assert_eq!(holds(&j.0).is_empty(), !held, "{:?}", seat_check::findings(&j.0));
        assert_eq!(said(&j.0).iter().any(|t| t.contains("'My vise' can hold the stock")), !held, "{:?}", said(&j.0));
    }
}
