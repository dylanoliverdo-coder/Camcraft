//! #6414: the shapes Side Auto meets on a picked 2D Chamfer, each held
//! to the ring rule - every picked ring reads its own disc, the outer
//! ring of a piece must take the piece's side and each hole the other
//! side, else the pick is refused by name. The 2D Chamfer page carries
//! no reason note for its side (#6176).
//!
//! Provenance: our own fixtures (common::solid_part). No vendor
//! material consulted.

use super::*;

/// The Auto side the page reads for `items`.
fn side_of(world: &World, items: &[GeoSel]) -> Option<bool> {
    camcraft_app::operation::contour_auto_side(world, None, &SrcRef::Selection(items.to_vec()), &chamfer(0.5, true))
}

/// A 60 x 60 x [0, 10] plate with a 40 x 40 pocket down to Z 5; the
/// pocket floor holds four Ø18 through bores, one in each quadrant
/// cell. The four bore rims (about 226 mm) outweigh the floor rim (160 mm).
fn floor_with_bores() -> Vec<Triangle> {
    let (outer, pocket) = (rect(-30.0, -30.0, 30.0, 30.0), rect(-20.0, -20.0, 20.0, 20.0));
    let mut f = Vec::new();
    walls(&outer, 0.0, 10.0, true, &mut f);
    cap(&outer, Some(&pocket), 10.0, true, &mut f);
    cap(&outer, Some(&pocket), 0.0, false, &mut f);
    walls(&pocket, 5.0, 10.0, false, &mut f);
    for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let cell = rect(10.0 * x - 10.0, 10.0 * y - 10.0, 10.0 * x + 10.0, 10.0 * y + 10.0);
        plate_cell(&cell, Some((&circle((10.0 * x, 10.0 * y), 9.0, 32), 0.0)), 0.0, 5.0, &mut f);
    }
    f
}

/// The chains at Z 5 whose points all pass `keep`, less the seams on
/// X 0 and Y 0 where the floor cells meet.
fn floor_rings(world: &World, keep: impl Fn(&[f64; 3]) -> bool) -> Vec<GeoSel> {
    let e = model::find_by_name(world, "part").expect("part");
    let f = model::features_of(world, &e).expect("features");
    let mut items = Vec::new();
    for c in feature::chains(&f) {
        let pts = feature::chain_points(&f, &c);
        let seam = pts.iter().all(|p| p[0].abs() < 1e-9) || pts.iter().all(|p| p[1].abs() < 1e-9);
        if !pts.is_empty() && !seam && pts.iter().all(|p| (p[2] - 5.0).abs() < 1e-9 && keep(p)) {
            items.extend(pick(FeatureSel::Chain(c.id)));
        }
    }
    assert!(!items.is_empty(), "the rings' chains are found");
    items
}

/// Strict 7 of the #6414 review: the floor rim's piece holds the bores
/// as holes, and its own reading mixed the bands of all five rings, so
/// it read Outside and each bore (Inside) passed as "the other side".
/// The floor rim's own disc reads Inside: the pick is refused now.
#[test]
fn auto_refuses_a_floor_rim_outweighed_by_its_bores() {
    let rim = |p: &[f64; 3]| (p[0].abs().max(p[1].abs()) - 20.0).abs() < 1e-6;
    let bore = |p: &[f64; 3]| (p[0].abs() - 10.0).hypot(p[1].abs() - 10.0) < 9.5;
    let (world, mut h) = chamfer_world(floor_with_bores(), false);
    let items = floor_rings(&world, |p| rim(p) || bore(p));
    assert_eq!(side_of(&world, &items), None, "the note names no side for the floor rim with its bores");
    let e = refused(&world, &mut h, items);
    assert!(e.contains("pick them in separate operations") || e.contains("Side Auto cannot tell"), "{e}");
    let (world, _h) = chamfer_world(floor_with_bores(), false);
    assert_eq!(side_of(&world, &floor_rings(&world, rim)), Some(true), "the floor rim alone");
    assert_eq!(side_of(&world, &floor_rings(&world, bore)), Some(true), "the bores alone");
}

/// A pocket rim alone reads Inside, and with its island too: the island
/// is a hole of the pocket's piece and its disc reads Outside, the
/// other side. Both cut without a gouge.
#[test]
fn auto_takes_inside_for_a_pocket_rim_with_or_without_its_island() {
    let pocket = |p: &[f64; 3]| ((p[0] + 20.0).abs() - 10.0).max(p[1].abs() - 12.0).abs() < 1e-6;
    let island = |p: &[f64; 3]| (p[0] + 20.0).abs().max(p[1].abs()) < 5.5;
    for (tag, both) in [("pocket rim alone", false), ("pocket rim and island", true)] {
        let (world, mut h) = chamfer_world(island_and_bore(), false);
        let (items, _) = ring(&world, |p| pocket(p) || (both && island(p)));
        assert_eq!(side_of(&world, &items), Some(true), "{tag}");
        let (_, w) = run(&world, &mut h, items, chamfer(0.5, true)).unwrap_or_else(|e| panic!("{tag}: {e}"));
        assert_eq!(gouges(&w), 0, "{tag}: {w:?}");
    }
}

/// The outline, the pocket rim, the island in it and the bore, all
/// picked: the outline's piece reads Outside, its own disc too, and the
/// pocket and bore discs read Inside (the other side); the island is a
/// piece of its own and reads Outside. One side, no gouge.
#[test]
fn auto_takes_outside_for_a_boss_in_a_pocket_in_the_outline() {
    let outline = |p: &[f64; 3]| p[0].abs() > 39.5 || p[1].abs() > 19.5;
    let pocket = |p: &[f64; 3]| ((p[0] + 20.0).abs() - 10.0).max(p[1].abs() - 12.0).abs() < 1e-6;
    let island = |p: &[f64; 3]| (p[0] + 20.0).abs().max(p[1].abs()) < 5.5;
    let bore = |p: &[f64; 3]| (p[0] - 20.0).hypot(p[1]) < 9.5;
    let (world, mut h) = chamfer_world(island_and_bore(), false);
    let items = rings_no_seam(&world, |p| outline(p) || pocket(p) || island(p) || bore(p));
    assert_eq!(side_of(&world, &items), Some(false), "all four rings");
    let (_, w) = run(&world, &mut h, items, chamfer(0.5, true)).unwrap_or_else(|e| panic!("all four rings: {e}"));
    assert_eq!(gouges(&w), 0, "all four rings: {w:?}");
}

/// A boss on a base: its top rim reads Outside and the band stays
/// `WIDTH` wide on the boss wall.
#[test]
fn auto_chamfers_a_boss_from_outside() {
    let (world, mut h) = chamfer_world(bossed_base(), false);
    let (items, _) = ring(&world, |p| p[0].abs().max(p[1].abs()) < 10.5);
    assert_eq!(side_of(&world, &items), Some(false), "boss");
    let (t, w) = run(&world, &mut h, items, chamfer(0.5, true)).unwrap_or_else(|e| panic!("boss: {e}"));
    assert_eq!(gouges(&w), 0, "boss: {w:?}");
    band("boss", &t, &rect(-10.0, -10.0, 10.0, 10.0), false, 0.5, false);
}

/// Strict 8 of the #6414 review (#6176): the selection note "machining
/// inside the ring - the selection bounds air" is a reason line; the
/// 2D Chamfer page shows its side as a state word only, so a bore pick
/// adds no such note there. The Contour keeps its note.
#[test]
fn the_chamfer_page_gets_no_bounds_air_note_on_a_bore() {
    let (world, _h) = chamfer_world(bored_plate(0.0), false);
    let (items, _) = ring(&world, |p| p[0].hypot(p[1]) < 10.5);
    let notes = camcraft_app::operation::selection_notes(&world, None, &items, &chamfer(0.5, true));
    assert!(notes.iter().all(|n| !n.contains("bounds air")), "{notes:?}");
    let notes = camcraft_app::operation::selection_notes(&world, None, &items, &auto());
    assert!(notes.iter().any(|n| n.contains("bounds air")), "the Contour keeps its note: {notes:?}");
}
