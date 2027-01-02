//! #9489 review, the adversarial probes rebuilt as pins. Each probe of the
//! counted review is a shape that the seat judge read wrong at the reviewed
//! head (932e4ac17d): silent where the grip was small, or small where the grip
//! was solid. The pin asserts the reading the repair gives; at the reviewed head
//! the pin is red on the wrong reading, and that failure is the record of the
//! probe. The fixture of each pin is the review's prose; where the review states
//! no dimension the number is ours and is marked in the comment.
//! Provenance: our own fixtures; the probes are those of the review of #9489.

use super::super::own_moved::moved;
use super::super::own_stock::{VISE, hold, own, stock};
use super::grip_material::{mesh_from, mesh_stock, placed_block, polar_prism};
use super::star_bar::star_bar;
use super::*;
use camcraft_app::commands::ConfirmHang;

#[test]
fn a_collet_reads_the_film_inside_its_acceptance_band() {
    // #9489 review, B2: a 2.0 mm bar standing 0.5 mm into a 2.018 mm collet.
    // The radial gap (0.009 mm) is within the film, so the fit is accepted with
    // no hold. The one midpoint ray of the jaw lands at 1.004 mm, outside the
    // 1.000 mm bar radius, every ray misses air, and the grip reads as nothing:
    // silent. The ray now probes inside the acceptance band and says the
    // 0.500 mm film. The collet seat is the harness convention of the collet
    // pin in small_grip (z 109.5 for an 80 mm bar); the review states none.
    let mut j = own(false);
    stock(&mut j, StockShape::Cylinder { diameter: 2.0, height: 80.0 }, 0.0);
    let Some(Accessory::ColletChuck(c)) = Accessory::default_of("collet_chuck") else { panic!("collet") };
    let a = Accessory::ColletChuck(c.gripping(2.018));
    let cmd = InsertAccessory::new(&j.0, &a, None, AccessoryPlacement::At(at(0.0, 0.0, 109.5))).expect("collet");
    let name = cmd.name().to_owned();
    j.1.execute(&j.0, cmd);
    let said = of(&j.0, Level::Unchecked);
    assert!(said.len() == 1 && said[0].fixture == name && said[0].what.contains("only 0.500 mm") && said[0].what.contains("in its jaws"), "{:?}", seat_check::findings(&j.0));
    assert!(of(&j.0, Level::Hold).is_empty(), "a warning, not a hold: {:?}", seat_check::findings(&j.0));
}

#[test]
fn a_vise_grip_is_said_after_the_word_confirms_the_hang() {
    // #9489 review, B3: the 64 mm block moved 94.0 mm in X, so 0.5 mm of it
    // stands between the jaws of the 125 mm vise, and +2.0 mm in Z, so it hangs
    // over the vise floor. Before the word the post is held with a hang; the
    // word confirms the hang and the post stays held, but the jaws still touch
    // the stock, so the small grip says its length. This is the mirror of the
    // chuck parity in seat_check_other: at the reviewed head the vise judge went
    // silent once the word confirmed the hang.
    let mut j = own(false);
    hold(&mut j, false);
    moved(&mut j, 94.0, 0.0, 2.0);
    let held = of(&j.0, Level::Hold);
    assert!(held.len() == 1 && held[0].fixture == VISE && held[0].hang.is_some(), "{:?}", seat_check::findings(&j.0));
    let word = ConfirmHang::new(&j.0, VISE).expect("the jaws hold it");
    j.1.execute(&j.0, word);
    assert!(of(&j.0, Level::Hold).is_empty(), "the word holds the post: {:?}", seat_check::findings(&j.0));
    let said = of(&j.0, Level::Unchecked);
    assert!(said.len() == 1 && said[0].fixture == VISE && said[0].what.contains("only 0.500 mm") && said[0].what.contains("between its jaws"), "{:?}", seat_check::findings(&j.0));
}

#[test]
fn a_rib_says_the_same_small_grip_at_zero_and_ninety_degrees() {
    // #9489 review, B5b: a 15.0 x 0.5 mm rib centred on a 20 x 20 block. The
    // across read is 0.5 mm and the along read 15.0 mm. The asymmetric branch
    // of the foot check compared the along read against the stock extent
    // instead of the foot extent, so the rib at 0 degrees said 0.500 mm while
    // the same rib at 90 degrees on the same square block stayed silent. Both
    // orientations now say 0.500 mm. The rib height above the block is ours;
    // the review states none.
    let p = Point3::new;
    let rib_0 = [(p(-7.5, -0.25, 0.0), p(7.5, 0.25, 5.0))];
    let rib_90 = [(p(-0.25, -7.5, 0.0), p(0.25, 7.5, 5.0))];
    for (boxes, case) in [(&rib_0[..], "0 deg"), (&rib_90[..], "90 deg")] {
        let mut j = own(false);
        let name = placed_block(&mut j, at(0.0, 0.0, -20.0));
        mesh_stock(&mut j, "rib", boxes);
        let said = of(&j.0, Level::Unchecked);
        assert!(said.len() == 1 && said[0].fixture == name && said[0].what.contains("only 0.500 mm") && said[0].what.contains("on it"), "{case}: {:?}", seat_check::findings(&j.0));
        assert!(of(&j.0, Level::Hold).is_empty(), "{case}: {:?}", seat_check::findings(&j.0));
    }
}

#[test]
fn a_shelf_floating_inside_the_band_is_not_a_contact() {
    // #9489 review, B5c: a stock with 0.5 mm of contact at z = 0 (a thin wall
    // over the edge of the block) and an overhanging shelf whose bottom floats
    // 0.06 mm (3 films) above the block. The contact band reaches 0.10 mm above
    // the top, and the foot check only asked whether a span overlapped the
    // band, so the floating shelf counted as a contact and the 0.5 mm grip
    // stayed silent. The control shelf at 0.15 mm (outside the band) already
    // warned. The check now requires the bottom contact, so the 0.06 mm shelf
    // is not a contact and the grip is said. The stock X/Y and the shelf size
    // are ours; the review states none. The shelf bridges 0.25 mm into the
    // wall, so the stock is one piece: two loose pieces are refused before the
    // seat is judged at all.
    let p = Point3::new;
    for (shelf_z, case) in [(0.06, "0.06 floating"), (0.15, "0.15 control")] {
        let mut j = own(false);
        let name = placed_block(&mut j, at(0.0, 0.0, -20.0));
        mesh_stock(&mut j, "shelf", &[
            (p(9.5, -10.0, 0.0), p(10.0, 10.0, 5.0)),
            (p(-8.0, -10.0, shelf_z), p(9.75, 10.0, shelf_z + 5.0)),
        ]);
        let said = of(&j.0, Level::Unchecked);
        assert!(said.len() == 1 && said[0].fixture == name && said[0].what.contains("only 0.500 mm") && said[0].what.contains("on it"), "{case}: {:?}", seat_check::findings(&j.0));
        assert!(of(&j.0, Level::Hold).is_empty(), "{case}: {:?}", seat_check::findings(&j.0));
    }
}

#[test]
fn a_cruciform_in_the_jaws_says_the_grip_of_its_tabs() {
    // #9489 review, B4: a 50 mm central body at y -20..20, 6.86 mm clear of
    // both jaws, and 0.5 mm tabs touching both jaw faces at y = +/-26.86. The
    // judge scanned the whole opening, so the body masked the two face
    // contacts and the findings were empty. The judge now reads each jaw face
    // as a thin strip and takes the minimum of the two jaws, so the tabs say
    // 0.500 mm. The tab is 0.5 mm in the scanned direction (X), which is the
    // measure of the grip; its Y depth bridges the body to the face. The body
    // is 50 mm in X like the review's 50 mm body, and the mesh is 8 mm tall
    // inside the jaws' 40 mm reach. The tab Z extent is ours; the review
    // states none.
    let p = Point3::new;
    let mut j = own(false);
    hold(&mut j, false);
    mesh_stock(&mut j, "cruciform", &[
        (p(-25.0, -20.0, 0.0), p(25.0, 20.0, 8.0)),
        (p(-0.25, 20.0, 0.0), p(0.25, 26.86, 8.0)),
        (p(-0.25, -26.86, 0.0), p(0.25, -20.0, 8.0)),
    ]);
    let said = of(&j.0, Level::Unchecked);
    assert!(said.len() == 1 && said[0].fixture == VISE && said[0].what.contains("only 0.500 mm") && said[0].what.contains("between its jaws"), "{:?}", seat_check::findings(&j.0));
    assert!(of(&j.0, Level::Hold).is_empty(), "a warning, not a hold: {:?}", seat_check::findings(&j.0));
}

#[test]
fn a_t_shape_in_the_jaws_says_the_grip_of_its_front_jaw() {
    // #9489 review, B4: 50 mm along the back jaw at y = +26.86, only 0.5 mm
    // touching the front jaw at y = -26.86. The judge scanned the whole
    // opening, so the back bar masked the front contact and the findings were
    // empty. The judge now reads each jaw face as a thin strip and takes the
    // minimum of the two jaws: the back jaw says 50 mm, the front jaw says
    // 0.5 mm, and the finding says 0.500 mm. The bar is 50 mm in X like the
    // review's 50 mm, the stem is 0.5 mm in the scanned direction (X) and
    // bridges the bar to the front face, and the mesh is 8 mm tall inside the
    // jaws' 40 mm reach. The stem width and the Z extents are ours; the review
    // states none.
    let p = Point3::new;
    let mut j = own(false);
    hold(&mut j, false);
    mesh_stock(&mut j, "t_shape", &[
        (p(-25.0, 20.0, 0.0), p(25.0, 26.86, 8.0)),
        (p(-0.25, -26.86, 0.0), p(0.25, 20.0, 8.0)),
    ]);
    let said = of(&j.0, Level::Unchecked);
    assert!(said.len() == 1 && said[0].fixture == VISE && said[0].what.contains("only 0.500 mm") && said[0].what.contains("between its jaws"), "{:?}", seat_check::findings(&j.0));
    assert!(of(&j.0, Level::Hold).is_empty(), "a warning, not a hold: {:?}", seat_check::findings(&j.0));
}

#[test]
fn a_star_bar_in_the_chuck_says_the_film_its_true_jaws_hold() {
    // #9489 review, B1 (probe P1a): the chuck probes each jaw at the angles
    // (sin, -cos) - 30, 150 and 270 degrees for three jaws - while the true
    // jaws stand at 0, 120 and 240. The review's bar: the full r 10 band of
    // 0.5 mm at z 0..0.5, and r 10 lobes of +/-20 degrees at 30/150/270 above
    // it, relieved to r 5 at the real jaws. The probe rays read the lobes and
    // the bar looks fully held: silent at the reviewed head. The true jaws hold
    // only the 0.5 mm band. The repair probes at the true radial vectors and
    // says the film. The bar stands inside the chuck's box in z: the scan of
    // the stock reads the shape inside the box, and a bar that stands past the
    // box keeps the box's depth as a hold, so the lobes stop 0.5 mm under the
    // 30 mm jaw depth (29.5 tall; the review states no height, this is ours).
    // Each lobe carries a vertex pair at +/-4 degrees about its centre, so a
    // probe ray at the centre angle stands strictly inside one facet; the
    // review states no mesh resolution, this is ours. The bar is one closed
    // mesh (the star_bar helper): two disjoint prisms leave the seam without
    // shared corners, the stock loses its exact body, and the scan holds the
    // depth of the box. The disc is a 128-gon turned half a step, so no ray
    // angle stands on a fan edge, and its flats stand within the film of the
    // 20 mm grip: the 64-gon's flats stood 0.024 mm off it, and the stock-fit
    // check held the bar before the jaws ever read it.
    let mut j = own(false);
    let star = [
        (0.0, 5.0), (10.0, 5.0), (10.0, 10.0), (26.0, 10.0), (34.0, 10.0), (50.0, 10.0), (50.0, 5.0),
        (130.0, 5.0), (130.0, 10.0), (146.0, 10.0), (154.0, 10.0), (170.0, 10.0), (170.0, 5.0),
        (250.0, 5.0), (250.0, 10.0), (266.0, 10.0), (274.0, 10.0), (290.0, 10.0), (290.0, 5.0),
    ];
    mesh_from(&mut j, "star_bar", star_bar(10.0, &star, 0.5, 29.5));
    let Some(Accessory::ThreeJawChuck(c)) = Accessory::default_of("three_jaw_chuck") else { panic!("chuck") };
    let a = Accessory::ThreeJawChuck(c.gripping(20.0));
    let cmd = InsertAccessory::new(&j.0, &a, None, AccessoryPlacement::At(at(0.0, 0.0, 0.0))).expect("chuck");
    let name = cmd.name().to_owned();
    j.1.execute(&j.0, cmd);
    let said = of(&j.0, Level::Unchecked);
    assert!(said.len() == 1 && said[0].fixture == name && said[0].what.contains("only 0.500 mm") && said[0].what.contains("in its jaws"), "{:?}", seat_check::findings(&j.0));
    assert!(of(&j.0, Level::Hold).is_empty(), "a warning, not a hold: {:?}", seat_check::findings(&j.0));
}

#[test]
fn a_star_bar_in_the_chuck_is_silent_when_the_lobes_stand_at_the_jaws() {
    // #9489 review, B1 (probe P1b): the same bar with the lobes at the true
    // jaws 0, 120 and 240 - a solid 30 mm grip - and the relieved zones at the
    // probe angles 30, 150 and 270. The probe rays read the relief and the
    // 0.5 mm band, and the review's false positive said `only 0.500 mm` at the
    // reviewed head. The repair probes at the true radial vectors, reads the
    // solid lobes, and says nothing. The bar is one closed mesh, as in the
    // pin above; the disc is the 128-gon of that pin, so the stock-fit check
    // accepts the bar and the jaws read it. The bar stands inside the chuck's
    // box in z, as in the pin above: a bar that stands past the box keeps the
    // box's depth as a hold.
    let mut j = own(false);
    let star = [
        (340.0, 5.0), (340.0, 10.0), (356.0, 10.0), (4.0, 10.0), (20.0, 10.0), (20.0, 5.0),
        (100.0, 5.0), (100.0, 10.0), (116.0, 10.0), (124.0, 10.0), (140.0, 10.0), (140.0, 5.0),
        (220.0, 5.0), (220.0, 10.0), (236.0, 10.0), (244.0, 10.0), (260.0, 10.0), (260.0, 5.0),
    ];
    mesh_from(&mut j, "star_bar", star_bar(10.0, &star, 0.5, 29.5));
    let Some(Accessory::ThreeJawChuck(c)) = Accessory::default_of("three_jaw_chuck") else { panic!("chuck") };
    let a = Accessory::ThreeJawChuck(c.gripping(20.0));
    let cmd = InsertAccessory::new(&j.0, &a, None, AccessoryPlacement::At(at(0.0, 0.0, 0.0))).expect("chuck");
    j.1.execute(&j.0, cmd);
    assert!(of(&j.0, Level::Unchecked).is_empty(), "the lobes stand at the jaws: {:?}", seat_check::findings(&j.0));
    assert!(of(&j.0, Level::Hold).is_empty(), "a solid grip holds: {:?}", seat_check::findings(&j.0));
}

#[test]
fn a_faceted_bar_within_the_flats_says_the_film_its_jaws_hold() {
    // #9489 review, B2 (the class rule's faceted bar): a 24-sided bar whose
    // flat stands 1.491 mm from the axis - inside the acceptance band and
    // within flats_of (0.015) of the 1.5 mm bore. The old midpoint ray at
    // 1.4925 passes outside the flat: every ray misses air, and the 0.5 mm the
    // bar stands in the jaws is silent at the reviewed head. The repair probes
    // at 1.47, inside the flat, and says the film. The bar is a 3 mm stock in
    // a 3 mm grip: the class rule (a flat between r - flats_of and
    // r - 0.5 * flats_of, with the bar fitting within the film of the grip)
    // reaches the jaws only below 4 mm of grip, where 0.5 * flats_of is under
    // half the film; at 20 mm the stock-fit check holds the bar before the
    // jaws read it. The chuck's 20 mm jaws cannot close on a 3 mm grip at all:
    // three jaws of 20 mm width would meet each other, so this pin narrows the
    // jaws to 3 mm (ours; the review states none). The bar is 70 mm tall and
    // stands inside the chuck's box in z: the scan of the stock reads the
    // shape inside the box, and a bar that stands past the box keeps the
    // box's depth as a hold. The side count (24), the half-step turn and the
    // apothem (1.491) are ours; the review states none.
    let mut j = own(false);
    let apothem: f64 = 1.491;
    let radius = apothem / (7.5_f64).to_radians().cos();
    let ring: Vec<(f64, f64)> = (0..24).map(|k| (7.5 + 15.0 * f64::from(k), radius)).collect();
    mesh_from(&mut j, "faceted", polar_prism(&ring, 10.0, 80.0));
    let Some(Accessory::ThreeJawChuck(mut c)) = Accessory::default_of("three_jaw_chuck") else { panic!("chuck") };
    c.jaw_width = 3.0;
    let a = Accessory::ThreeJawChuck(c.gripping(3.0));
    let cmd = InsertAccessory::new(&j.0, &a, None, AccessoryPlacement::At(at(0.0, 0.0, 79.5))).expect("chuck");
    let name = cmd.name().to_owned();
    j.1.execute(&j.0, cmd);
    let said = of(&j.0, Level::Unchecked);
    assert!(said.len() == 1 && said[0].fixture == name && said[0].what.contains("only 0.500 mm") && said[0].what.contains("in its jaws"), "{:?}", seat_check::findings(&j.0));
    assert!(of(&j.0, Level::Hold).is_empty(), "a warning, not a hold: {:?}", seat_check::findings(&j.0));
}

#[test]
fn a_stem_between_two_lattice_samples_says_its_length() {
    // #9489 pre-read of comment 8214851773: the T-shaped stock of the pin above with
    // its stem at x 0.02..0.22. A lattice of 0.25 mm held no place of the stem, and the
    // judge took the 50 mm of the back jaw: no finding. The stem is read from its own
    // edges. Its width and its offset are the pre-read's.
    let p = Point3::new;
    let mut j = own(false);
    hold(&mut j, false);
    mesh_stock(&mut j, "t_shape_offset", &[
        (p(-25.0, 20.0, 0.0), p(25.0, 26.86, 8.0)),
        (p(0.02, -26.86, 0.0), p(0.22, 20.0, 8.0)),
    ]);
    let said = of(&j.0, Level::Unchecked);
    assert!(said.len() == 1 && said[0].fixture == VISE && said[0].what.contains("only 0.200 mm") && said[0].what.contains("between its jaws"), "{:?}", seat_check::findings(&j.0));
    assert!(of(&j.0, Level::Hold).is_empty(), "a warning, not a hold: {:?}", seat_check::findings(&j.0));
}

#[test]
fn a_leg_under_a_cap_says_its_length_wherever_it_stands() {
    // #9489 pre-read of comment 8214851773: one leg of 0.20 mm under a cap that has
    // 50 mm at the back jaw. At x 10.02..10.22 it was between two places of the lattice
    // and had no finding; at x 9.90..10.10 it said 0.200 mm. The numbers are the
    // pre-read's.
    let p = Point3::new;
    for (lo, hi) in [(10.02, 10.22), (9.90, 10.10)] {
        let mut j = own(false);
        hold(&mut j, false);
        mesh_stock(&mut j, "leg_under_cap", &[
            (p(-25.0, 20.0, 0.0), p(25.0, 26.86, 8.0)),
            (p(lo, -26.86, 0.0), p(hi, 20.0, 8.0)),
        ]);
        let case = format!("{lo}..{hi}");
        let said = of(&j.0, Level::Unchecked);
        assert!(said.len() == 1 && said[0].fixture == VISE && said[0].what.contains("only 0.200 mm") && said[0].what.contains("between its jaws"), "{case}: {:?}", seat_check::findings(&j.0));
        assert!(of(&j.0, Level::Hold).is_empty(), "{case}: {:?}", seat_check::findings(&j.0));
    }
}

#[test]
fn a_comb_says_the_sum_of_its_ribs_at_every_phase() {
    // #9489 pre-read of comment 8214851773: the comb of the pin in grip_material, moved
    // along the jaws. Moved by 0.125 mm no rib stood on the lattice, and there was no
    // word. The shifts are the pre-read's.
    let p = Point3::new;
    for shift in [0.0, 0.0625, 0.125, 0.1875] {
        let mut j = own(false);
        let mut boxes: Vec<(Point3, Point3)> = (0..6)
            .map(|k| {
                let x = -12.5 + shift + 0.25 * f64::from(k);
                (p(x - 0.075, -26.86, 0.0), p(x + 0.075, 26.86, 80.0))
            })
            .collect();
        boxes.push((p(-13.0 + shift, -26.86, 75.0), p(-11.0 + shift, 26.86, 80.0)));
        mesh_stock(&mut j, "ribs", &boxes);
        hold(&mut j, false);
        let case = format!("shift {shift}");
        let said = of(&j.0, Level::Unchecked);
        assert!(said.len() == 1 && said[0].fixture == VISE && said[0].what.contains("only 0.900 mm") && said[0].what.contains("between its jaws"), "{case}: {:?}", seat_check::findings(&j.0));
        assert!(of(&j.0, Level::Hold).is_empty(), "{case}: {:?}", seat_check::findings(&j.0));
    }
}

#[test]
fn a_round_bar_in_the_vise_says_no_grip_for_its_chord() {
    // #9489 pre-read of comment 8214851773: an upright round bar between the jaws. The
    // width that a film of it has is a number of the film: a bar of 6 mm said 0.914 mm.
    // It touches in a line, and the vise says nothing. The numbers are the pre-read's.
    for diameter in [6.0, 8.0, 20.0, 50.0] {
        let mut j = own(false);
        stock(&mut j, StockShape::Cylinder { diameter, height: 29.0 }, 0.0);
        hold(&mut j, false);
        let case = format!("{diameter} mm");
        assert!(of(&j.0, Level::Unchecked).is_empty(), "{case}: {:?}", seat_check::findings(&j.0));
        assert!(of(&j.0, Level::Hold).is_empty(), "{case}: {:?}", seat_check::findings(&j.0));
    }
}

#[test]
fn a_contact_narrower_than_any_lattice_step_says_its_own_length() {
    // #9489 pre-read of comment 8214851773: the front jaw touches a rib 0.025 mm
    // wide. A lattice stepped over it, and the 0.5 mm of the back jaw spoke in its
    // place. The rib has real edges, so its length is read, and it is the front
    // jaw's. The rib, the web and the bar are ours.
    let p = Point3::new;
    let mut j = own(false);
    hold(&mut j, false);
    mesh_stock(&mut j, "narrow_contact", &[
        (p(0.034375, -26.86, 0.0), p(0.059375, -25.0, 8.0)),
        // The web: clear of both jaw faces, joins the rib to the back bar.
        (p(0.0, -26.0, 0.0), p(0.5, 26.0, 8.0)),
        (p(-0.25, 25.0, 0.0), p(0.25, 26.86, 8.0)),
    ]);
    let said = of(&j.0, Level::Unchecked);
    assert!(said.len() == 1 && said[0].fixture == VISE && said[0].what.contains("only 0.025 mm"), "{:?}", seat_check::findings(&j.0));
    assert!(of(&j.0, Level::Hold).is_empty(), "a warning, not a hold: {:?}", seat_check::findings(&j.0));
}
