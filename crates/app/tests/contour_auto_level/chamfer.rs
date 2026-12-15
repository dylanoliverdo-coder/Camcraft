//! #6382: 2D Chamfer Side Auto on a PICKED ring reads the same level law
//! as the Contour (#1933). Before the fix Auto meant Outside on every
//! picked ring: on a bore with a 0.5 mm tip offset the cone axis stood
//! 0.5 mm in the metal, the band came out 1.5 mm wide and the post
//! refused a gouge; with no tip offset the pass ran conventional. Each
//! pin reads the band's width in section at the virtual tip Z and the
//! travel sense (climb keeps the metal on the right).
//!
//! Provenance: our own fixtures (common::solid_part); the chamfer cone
//! geometry and the climb rule of published machining practice. No
//! vendor material consulted.

use super::*;
use camcraft_app::operation::{GeoSel, OpParams};

#[path = "chamfer/shapes.rs"]
mod shapes;

const CM: &str = "CM-0600-90";
const WIDTH: f64 = 0.5;
const TOP: f64 = 10.0;

fn chamfer(offset: f64, climb: bool) -> OpParams {
    OpParams::Chamfer2D {
        width: WIDTH,
        angle_deg: 45.0,
        minimum_cone_radius: offset,
        clearance_z: Height::fixed(30.0),
        retract_z: None,
        top_z: Height::fixed(TOP),
        feed: 800.0,
        plunge_feed: 200.0,
        climb,
        side: Side::Auto,
        tolerance: 0.01,
        tilt: None,
        picks: Default::default(),
    }
}

/// The part, mirrored in X when `mirror` (the picked ring then runs the
/// other way round), with the chamfer mill added.
fn chamfer_world(mut facets: Vec<Triangle>, mirror: bool) -> (World, History) {
    if mirror {
        for t in &mut facets {
            let m = |p: camcraft_app::geometry::Point3| camcraft_app::geometry::Point3::new(-p.x, p.y, p.z);
            *t = Triangle::new(m(t.a), m(t.c), m(t.b));
        }
    }
    let (world, mut h) = world_with(facets);
    let t = catalog().into_iter().find(|(n, _)| *n == CM).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, CM, t).expect("tool"));
    (world, h)
}

/// The edge chains at Z `TOP` whose points all pass `keep` (a bore rim
/// is one closed chain; a square outline may come as four runs the
/// walk stitches into a ring), and the summed signed area of their
/// stored point order - the picked ring's own sense.
fn ring(world: &World, keep: impl Fn(&[f64; 3]) -> bool) -> (Vec<GeoSel>, f64) {
    ring_at(world, TOP, keep)
}

/// [`ring`] at Z `z`.
fn ring_at(world: &World, z: f64, keep: impl Fn(&[f64; 3]) -> bool) -> (Vec<GeoSel>, f64) {
    let e = model::find_by_name(world, "part").expect("part");
    let f = model::features_of(world, &e).expect("features");
    let (mut items, mut area) = (Vec::new(), 0.0);
    for c in feature::chains(&f) {
        let pts = feature::chain_points(&f, &c);
        if pts.is_empty() || !pts.iter().all(|p| (p[2] - z).abs() < 1e-9 && keep(p)) {
            continue;
        }
        let n = if c.closed { pts.len() } else { pts.len() - 1 };
        area += (0..n).map(|k| {
            let (a, b) = (pts[k], pts[(k + 1) % pts.len()]);
            a[0] * b[1] - b[0] * a[1]
        }).sum::<f64>();
        items.extend(pick(FeatureSel::Chain(c.id)));
    }
    assert!(!items.is_empty(), "the ring's chains are found");
    (items, area)
}

fn run(world: &World, h: &mut History, items: Vec<GeoSel>, params: OpParams) -> Result<(Toolpath, Vec<Warning>), String> {
    h.execute(world, CreateOperation::new(world, "CH", CM, SrcRef::Selection(items), params).expect("create"));
    let g = GenerateOperation::new(world, "CH").map_err(|e| e.to_string())?;
    h.execute(world, g);
    let e = model::find_by_name(world, "CH").expect("op");
    let tp = model::toolpath_of(world, &e).ok_or("no cached path")?;
    if camcraft_app::operation::status_of(world, &e) != OpStatus::Ok {
        return Err(format!("status {:?}: {:?}", camcraft_app::operation::status_of(world, &e), tp.warnings));
    }
    Ok((tp.path.clone(), tp.warnings.clone()))
}

/// Every feed at the virtual tip Z cuts a `WIDTH` band in section on
/// `wall`, from the air side `air_inside`; the travel runs counter-
/// clockwise when `ccw`. Returns the widest band seen.
fn band(tag: &str, t: &Toolpath, wall: &[P2], air_inside: bool, offset: f64, ccw: bool) -> f64 {
    let tip = TOP - (offset + WIDTH);
    let f: Vec<_> = t.moves.iter().filter(|m| m.kind == MoveKind::Feed).map(|m| m.to).collect();
    assert!(!f.is_empty(), "{tag}: the chamfer cuts");
    let mut widest = 0.0_f64;
    for p in &f {
        assert!((p.z - tip).abs() < EPS, "{tag}: the virtual tip stands at Z {tip}: {p:?}");
        let (d, inside) = to_wall(wall, p.x, p.y);
        // The cone axis stands `d` off the wall: on the air side the band
        // is the cone's top radius less `d`, in the metal it is more.
        let air = if inside == air_inside { d } else { -d };
        let w = offset + WIDTH - air;
        widest = widest.max(w);
        assert!((w - WIDTH).abs() < EPS, "{tag}: the band in section is {w} mm, not {WIDTH}: {p:?}");
    }
    let sense: f64 = (0..f.len().saturating_sub(1)).map(|k| f[k].x * f[k + 1].y - f[k + 1].x * f[k].y).sum();
    assert_eq!(sense > 0.0, ccw, "{tag}: travel sense (sum {sense})");
    widest
}

#[test]
fn auto_chamfers_a_bore_from_inside_with_and_without_a_tip_offset() {
    let wall = circle((0.0, 0.0), 10.0, 32);
    for mirror in [false, true] {
        for offset in [0.0, 0.5] {
            for climb in [true, false] {
                let tag = format!("bore, tip offset {offset}, climb {climb}, mirrored {mirror}");
                let (world, mut h) = chamfer_world(bored_plate(0.0), mirror);
                let (items, _) = ring(&world, |p| p[0].hypot(p[1]) < 10.5);
                let (t, w) = run(&world, &mut h, items, chamfer(offset, climb)).unwrap_or_else(|e| panic!("{tag}: {e}"));
                assert_eq!(gouges(&w), 0, "{tag}: {w:?}");
                // Climb keeps the metal right of travel: counter-clockwise in a bore.
                band(&tag, &t, &wall, true, offset, climb);
            }
        }
    }
    // A model chain is stored in one canonical sense, so the mirrored
    // mesh plus the reversed travel (climb off) stand for a reversed pick.
}

#[test]
fn auto_chamfers_an_outside_edge_from_outside() {
    let wall = rect(-20.0, -20.0, 20.0, 20.0);
    for mirror in [false, true] {
        for offset in [0.0, 0.5] {
            for climb in [true, false] {
                let tag = format!("outer edge, tip offset {offset}, climb {climb}, mirrored {mirror}");
                let (world, mut h) = chamfer_world(block(), mirror);
                let (items, _) = ring(&world, |p| p[0].abs().max(p[1].abs()) > 19.5);
                let (t, w) = run(&world, &mut h, items, chamfer(offset, climb)).unwrap_or_else(|e| panic!("{tag}: {e}"));
                assert_eq!(gouges(&w), 0, "{tag}: {w:?}");
                // Climb runs clockwise round an outside edge.
                band(&tag, &t, &wall, false, offset, !climb);
            }
        }
    }
    // A model chain is stored in one canonical sense, so the mirrored
    // mesh plus the reversed travel (climb off) stand for a reversed pick.
}

/// The truncated tip: a 1 mm tip offset keeps the cone's lowest 1 mm of
/// radius out of the cut; the virtual tip then stands 1.5 mm under the
/// top and the band in section stays 0.5 mm on a bore.
#[test]
fn auto_chamfers_a_bore_with_a_truncated_tip_band() {
    let wall = circle((0.0, 0.0), 10.0, 32);
    let (world, mut h) = chamfer_world(bored_plate(0.0), false);
    let (items, _) = ring(&world, |p| p[0].hypot(p[1]) < 10.5);
    let (t, w) = run(&world, &mut h, items, chamfer(1.0, true)).expect("Auto resolves Inside");
    assert_eq!(gouges(&w), 0, "{w:?}");
    let widest = band("bore, tip offset 1", &t, &wall, true, 1.0, true);
    assert!(widest < WIDTH + EPS, "{widest}");
}

/// The side note of the properties page reads `contour_auto_side`: a
/// picked bore reads Inside, a picked outside edge Outside.
#[test]
fn the_side_note_reads_inside_on_a_bore_and_outside_on_a_block() {
    let (world, _h) = chamfer_world(bored_plate(0.0), false);
    let (items, _) = ring(&world, |p| p[0].hypot(p[1]) < 10.5);
    let side = camcraft_app::operation::contour_auto_side(&world, None, &SrcRef::Selection(items), &chamfer(0.0, true));
    assert_eq!(side, Some(true), "bore");
    let (world, _h) = chamfer_world(block(), false);
    let (items, _) = ring(&world, |p| p[0].abs().max(p[1].abs()) > 19.5);
    let side = camcraft_app::operation::contour_auto_side(&world, None, &SrcRef::Selection(items), &chamfer(0.0, true));
    assert_eq!(side, Some(false), "outside edge");
}

/// The refusal of a picked ring Auto cannot read: the generation fails
/// with the law's own sentence and no path is cut.
fn refused(world: &World, h: &mut History, items: Vec<GeoSel>) -> String {
    let e = run(world, h, items, chamfer(0.5, true)).map(|_| ()).expect_err("Auto must refuse, never guess a side");
    let op = model::find_by_name(world, "CH").expect("op");
    assert_ne!(camcraft_app::operation::status_of(world, &op), OpStatus::Ok, "{e}");
    e
}

/// A 60 x 60 x [0, 5] plate with a 20 x 20 through hole, and a 20.4 x
/// 20.4 column on it over the hole up to Z 10: at the hole rim the metal
/// stands outside the ring below Z 5 and inside it above.
#[test]
fn auto_refuses_a_ring_the_level_law_cannot_read() {
    let mut f = Vec::new();
    plate(&rect(-30.0, -30.0, 30.0, 30.0), Some((&rect(-10.0, -10.0, 10.0, 10.0), 0.0)), 0.0, 5.0, &mut f);
    let c = rect(-10.2, -10.2, 10.2, 10.2);
    walls(&c, 5.0, 10.0, true, &mut f);
    cap(&c, None, 5.0, false, &mut f);
    cap(&c, None, 10.0, true, &mut f);
    let (world, mut h) = chamfer_world(f, false);
    let (items, _) = ring_at(&world, 5.0, |p| p[0].abs().max(p[1].abs()) < 10.1);
    let e = refused(&world, &mut h, items);
    assert!(e.contains("Side Auto cannot tell"), "{e}");
}

/// An 80 x 40 x [0, 10] plate: on the left a pocket to Z 5 with a 10 x
/// 10 island up to the top, on the right a Ø18 through bore.
fn island_and_bore() -> Vec<Triangle> {
    let (left, right) = (rect(-40.0, -20.0, 0.0, 20.0), rect(0.0, -20.0, 40.0, 20.0));
    let (pocket, island) = (rect(-30.0, -12.0, -10.0, 12.0), rect(-25.0, -5.0, -15.0, 5.0));
    let mut f = Vec::new();
    walls(&rect(-40.0, -20.0, 40.0, 20.0), 0.0, 10.0, true, &mut f);
    plate_cell(&right, Some((&circle((20.0, 0.0), 9.0, 32), 0.0)), 0.0, 10.0, &mut f);
    cap(&left, Some(&pocket), 10.0, true, &mut f);
    walls(&pocket, 5.0, 10.0, false, &mut f);
    cap(&pocket, Some(&island), 5.0, true, &mut f);
    walls(&island, 5.0, 10.0, true, &mut f);
    cap(&island, None, 10.0, true, &mut f);
    cap(&left, None, 0.0, false, &mut f);
    f
}

/// #6382: an island rim and a larger bore rim at one Z need different
/// sides. One answer for both rings read the bore's side and cut the
/// island from inside its own metal; each ring now reads on its own,
/// and the pair is refused by name. Each ring alone still resolves.
#[test]
fn auto_never_cuts_an_island_from_inside_beside_a_bore() {
    let island = |p: &[f64; 3]| (p[0] + 20.0).abs().max(p[1].abs()) < 5.5;
    let bore = |p: &[f64; 3]| (p[0] - 20.0).hypot(p[1]) < 9.5;
    let (world, mut h) = chamfer_world(island_and_bore(), false);
    let (items, _) = ring(&world, |p| island(p) || bore(p));
    let side = camcraft_app::operation::contour_auto_side(&world, None, &SrcRef::Selection(items.clone()), &chamfer(0.5, true));
    assert_eq!(side, None, "the note names no side for a mixed pick");
    let e = refused(&world, &mut h, items);
    assert!(e.contains("the picked edges need different sides; pick them in separate operations"), "{e}");
    for (tag, inside, keep) in [("island", false, &island as &dyn Fn(&[f64; 3]) -> bool), ("bore", true, &bore)] {
        let (world, mut h) = chamfer_world(island_and_bore(), false);
        let (items, _) = ring(&world, keep);
        let side = camcraft_app::operation::contour_auto_side(&world, None, &SrcRef::Selection(items.clone()), &chamfer(0.5, true));
        assert_eq!(side, Some(inside), "{tag} alone");
        let (_, w) = run(&world, &mut h, items, chamfer(0.5, true)).unwrap_or_else(|e| panic!("{tag} alone: {e}"));
        assert_eq!(gouges(&w), 0, "{tag} alone: {w:?}");
    }
}

/// The chains at Z `TOP` whose points all pass `keep`, less the seam
/// at X 0 where the fixture's two top cells meet (a run with both ends
/// on the outline but no wall under it).
fn rings_no_seam(world: &World, keep: impl Fn(&[f64; 3]) -> bool) -> Vec<GeoSel> {
    let e = model::find_by_name(world, "part").expect("part");
    let f = model::features_of(world, &e).expect("features");
    let mut items = Vec::new();
    for c in feature::chains(&f) {
        let pts = feature::chain_points(&f, &c);
        let seam = pts.iter().all(|p| p[0].abs() < 1e-9);
        if !pts.is_empty() && !seam && pts.iter().all(|p| (p[2] - TOP).abs() < 1e-9 && keep(p)) {
            items.extend(pick(FeatureSel::Chain(c.id)));
        }
    }
    assert!(!items.is_empty(), "the rings' chains are found");
    items
}

/// #6414: a ring is a hole of its piece by nesting, not by material.
/// The outline, the island rim and the bore rim, picked WITHOUT the
/// pocket rim, make one piece (outline less island less bore) that reads
/// Outside, and that side would offset the island into its own metal.
/// Each hole's own disc now reads the law too: the island's disc reads
/// Outside like its piece, and the pick is refused by name.
#[test]
fn auto_refuses_an_island_held_as_a_hole_of_the_outline() {
    let outline = |p: &[f64; 3]| p[0].abs() > 39.5 || p[1].abs() > 19.5;
    let island = |p: &[f64; 3]| (p[0] + 20.0).abs().max(p[1].abs()) < 5.5;
    let bore = |p: &[f64; 3]| (p[0] - 20.0).hypot(p[1]) < 9.5;
    let (world, mut h) = chamfer_world(island_and_bore(), false);
    let items = rings_no_seam(&world, |p| outline(p) || island(p) || bore(p));
    let side = camcraft_app::operation::contour_auto_side(&world, None, &SrcRef::Selection(items.clone()), &chamfer(0.0, true));
    assert_eq!(side, None, "the note names no side for a mixed pick");
    let e = refused(&world, &mut h, items);
    assert!(e.contains("the picked edges need different sides; pick them in separate operations"), "{e}");
    // The outline with its bore alone stays one Outside piece: the
    // bore's disc reads Inside, the other side, so nothing is refused.
    let (world, mut h) = chamfer_world(island_and_bore(), false);
    let items = rings_no_seam(&world, |p| outline(p) || bore(p));
    let side = camcraft_app::operation::contour_auto_side(&world, None, &SrcRef::Selection(items.clone()), &chamfer(0.5, true));
    assert_eq!(side, Some(false), "outline with its bore");
    let (_, w) = run(&world, &mut h, items, chamfer(0.5, true)).unwrap_or_else(|e| panic!("outline with its bore: {e}"));
    assert_eq!(gouges(&w), 0, "outline with its bore: {w:?}");
}
