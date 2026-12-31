//! Pins of #9098: the Rotary Contour rings keep the holder's own
//! outline off the part, band by band, and a refusal that the shank or
//! the holder causes names the shank or the holder.
//!
//! Provenance: our own fixtures (the elliptical bar and the plate of
//! `rotary_contour_tests.rs`). No vendor material consulted.

use super::*;
use super::super::super::rotary_contour_rest::Left;

/// The bar's 6 mm ball: flutes 9 long, a 5 mm shank 40 long, in a holder
/// whose foot is 35 above the tip (the shank goes 14 mm into it): a D30
/// nose, then a D44 flange from 49. The tool record is the two cylinders
/// that enclose this outline: a D30 shank from 9, a D44 holder from 49.
fn enclosed() -> Tool {
    Tool { flute_len: 9.0, shank_d: 30.0, shank_len: 40.0, holder_d: 44.0, holder_len: 30.0, ..ball() }
}

/// The same outline as bands, its foot at `foot`.
fn outline(foot: f64) -> SteelBands {
    SteelBands::new(&[(9.0, 2.5, foot - 9.0), (foot, 15.0, 49.0 - foot), (49.0, 22.0, 30.0)]).expect("three bands fit")
}

fn rings(facets: &[Triangle], tool: &Tool, steel: Option<&SteelBands>) -> Result<Toolpath, GenError> {
    rotary_contour_rings(facets, None, &x_axis(), (tool, steel), &params(0.05), &STILL, RadialHeights::NONE)
}

fn moves(path: &Toolpath) -> String {
    format!("{:?}", path.moves)
}

#[test]
fn a_holder_clear_of_the_part_does_not_stop_the_rings_when_the_shank_goes_into_it() {
    // The before reading: the enclosing cylinders stand a D30 shank 9 mm
    // above the tip, and it stops each station.
    rings(&bar(), &enclosed(), None).expect_err("the enclosing cylinders stop each ring");
    // The outline is 24 mm and more off the bar: the same program as with
    // no holder and no wide shank at all.
    let own = rings(&bar(), &enclosed(), Some(&outline(35.0))).expect("the holder's own outline is clear");
    let bare = Tool { shank_d: 5.0, holder_d: 5.0, ..enclosed() };
    let free = rings(&bar(), &bare, None).expect("the bare ball plans");
    assert_eq!(moves(&own), moves(&free));
    assert_eq!(own.notes, free.notes);
}

#[test]
fn rings_that_the_holder_alone_stops_are_refused_by_the_holder() {
    // The foot 9.5 above the tip: the D30 nose itself is at the part.
    let err = rings(&bar(), &enclosed(), Some(&outline(9.5))).expect_err("the nose stops each ring");
    let GenError::Empty(msg) = &err else { panic!("an empty program, by name: {err:?}") };
    assert!(msg.contains("found no station the radial ball can finish on the part"), "{msg}");
    assert!(msg.contains("would bring the stated shank or holder within 0.5 mm of the part"), "{msg}");
    assert!(msg.contains("check the shank, the holder and its projection"), "{msg}");
    assert!(!msg.contains("every ring met air, a wall"), "{msg}");
}

#[test]
fn rings_that_no_holder_stops_keep_the_refusal_of_the_part() {
    let drop = RadialDrop::new(&bar(), &x_axis(), BALL).expect("a drop");
    let mut rest = Rest::new(&drop, None);
    rest.air = 12;
    rest.add(Left::Side, 4.0, 0.0);
    let part = rest.refusal();
    assert!(part.contains("every ring met air, a wall, or ground thinner than the ball"), "{part}");
    assert!(!part.contains("holder"), "{part}");
    // One stop for the body is enough: it is named first, then the others.
    rest.add(Left::Body, 7.0, 0.0);
    let body = rest.refusal();
    let at = |s: &str| body.find(s).unwrap_or_else(|| panic!("no '{s}' in: {body}"));
    assert!(at("1 ring station(s) would bring the stated shank or holder") < at("1 ring station(s) touched a face"), "{body}");
    assert!(body.contains("at axial stations 7.000 to 7.000 mm") && body.contains("12 ring station(s) met air"), "{body}");
}

#[test]
fn a_band_within_the_margin_of_a_plate_stops_the_rings_there_only() {
    // A longer bar with a plate 60 mm across square to the axis at x = 20.
    // The D30 nose, its foot 20 above the tip, stands beside the plate's
    // face: the rings within 15.5 mm of the face stop, the others are cut.
    let mut facets = ellipse(-20.0, 20.0, 8.0, 5.0);
    facets.extend(cuboid(Point3::new(20.0, -30.0, -30.0), Point3::new(22.0, 30.0, 30.0)));
    let near = rings(&facets, &enclosed(), Some(&outline(20.0))).expect("the far rings are cut");
    let note = near.notes.iter().find(|n| n.contains("the rings stop where the radial ball cannot finish")).expect("a rest note");
    assert!(note.contains("would bring the stated shank or holder within 0.5 mm of the part"), "{note}");
    // No station kept on the bar carries the nose within the margin of the
    // face (the rings on the plate's own rim stand 30 mm off the axis).
    let on_bar = near.moves.iter().filter(|m| m.to.y.hypot(m.to.z) < 12.0 && m.to.x < 20.0);
    let far = on_bar.map(|m| m.to.x).fold(f64::NEG_INFINITY, f64::max);
    assert!(far <= 20.0 - 15.5 + 1e-6, "a ring at x = {far} has the nose within 0.5 mm of the plate");
    assert!(far > 0.0, "the rings go on to the margin: {far}");
}

#[test]
fn bands_equal_to_the_two_cylinders_give_the_same_rings() {
    let tool = Tool { flute_len: 12.0, shank_d: 8.0, ..ball() };
    let two = SteelBands::new(&[(12.0, 4.0, 30.0), (42.0, 10.0, 20.0)]).expect("two bands fit");
    let stated = rings(&bar(), &tool, None).expect("the stated cylinders plan");
    let banded = rings(&bar(), &tool, Some(&two)).expect("the same bands plan");
    assert_eq!(moves(&stated), moves(&banded));
    assert_eq!(stated.notes, banded.notes);
}

#[test]
fn a_band_that_is_not_a_number_is_refused_not_dropped() {
    for bad in [(f64::NAN, 15.0, 14.0), (35.0, f64::NAN, 14.0), (35.0, 15.0, f64::INFINITY)] {
        let steel = SteelBands::new(&[(9.0, 2.5, 26.0), bad]).expect("two bands fit");
        let err = rings(&bar(), &enclosed(), Some(&steel)).expect_err("refused").to_string();
        assert!(err.contains("has a size that is not a number"), "{bad:?}: {err}");
    }
}
