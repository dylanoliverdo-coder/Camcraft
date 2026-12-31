//! #6555 (S2) with #7205: picked 2D Contour rings read the stock at the
//! start over the band or the sweep of their plan. The band proof includes
//! each lead, including any sweep into stock outside the band.
//! Provenance: original synthetic block (the fixture of
//! `stock_at_start_levels`).
//! Gate map: covers app::operation (generate, top_stock::level_stock),
//! motion::machining2d (arc_leads, levels).

use super::*;
use camcraft_app::links::Link;
use camcraft_app::operation::AIR_PASS_NOTE;

#[path = "stock_at_start_link.rs"]
mod link;

fn ring_after_band(part: Mesh, lead: Lead) -> ClPath {
    linked_ring_after_band(part, lead, Link::Clearance)
}

fn linked_ring_after_band(part: Mesh, lead: Lead, level: Link) -> ClPath {
    after_band(part, 4.0, ring_params(0.0, lead, level))
}

fn ring_params(leave: f64, shape: Lead, level: Link) -> OpParams {
    let mut p = rings();
    if let OpParams::Contour { stock_to_leave, lead, side, links, .. } = &mut p {
        (*stock_to_leave, *lead, *side, links.level) = (leave, shape, Side::Outside, level);
    }
    p
}

fn round_boss() -> Mesh {
    camcraft_app::geometry::cylinder(60.0, 36.0, 96)
}

/// A Face cuts the part's top to Z36.5. Two Outside rings then clear
/// a band of one tool diameter plus `leave` beside the wall.
fn after_band(part: Mesh, leave: f64, params: OpParams) -> ClPath {
    let world = new_world();
    let mut history = History::default();
    history.execute(&world, ImportModel::from_mesh("part", part));
    let wide = StockShape::Box { dx: 100.0, dy: 100.0, dz: 47.0 };
    history.execute(&world, SetStock::new(&world, wide, Location::default()).expect("stock"));
    history.execute(&world, AddTool::new(&world, TOOL, catalog_tool(TOOL)).expect("tool"));
    let source = pocket_source(&world);
    let face = OpParams::Face {
        floor_stock: 0.0, holes: Default::default(), blend_turns: false, blend_radius: None, tilt: None,
        stepover: 4.0, clearance_z: Height::fixed(60.0), cut_z: Height::fixed(36.5), top_z: None, stepdown: None,
        feed: 1200.0, plunge_feed: 300.0, climb: true, picks: Default::default(),
    };
    run(&world, &mut history, "FacePart", SrcRef::Entity("part".into()), face);
    run(&world, &mut history, "Ring", source.clone(), ring_params(0.0, Lead::None, Link::Clearance));
    run(&world, &mut history, "Ring2", source.clone(), ring_params(leave, Lead::None, Link::Clearance));
    run(&world, &mut history, "Lead", source, params)
}

/// How far the tool's edge goes past the wall, 30 mm from the centre (R3 tool).
fn reach_past_wall(path: &ClPath) -> f64 {
    path.moves.iter().map(|m| m.to.x.abs().max(m.to.y.abs())).fold(0.0, f64::max) + 3.0 - 30.0
}

/// A 14 mm linear lead runs along the tangent, so at the corner it goes
/// past the cleared band, where the stock stands at Z47. The level at Top
/// stays. The same ring with no lead stays in the cleared band, and its
/// level at Top goes: only the lead keeps it.
#[test]
fn a_lead_past_the_cleared_band_keeps_the_top_level() {
    let path = ring_after_band(block(), Lead::Linear { length: 14.0 });
    assert!(reach_past_wall(&path) > 12.0, "the lead leaves the cleared band: {}", reach_past_wall(&path));
    assert_eq!(levels(&path), vec![36.5, 36.0], "the stock under the lead still stands at Z47");
    let plain = ring_after_band(block(), Lead::None);
    assert!(reach_past_wall(&plain) < 7.0, "no lead stays in the band: {}", reach_past_wall(&plain));
    assert_eq!(levels(&plain), vec![36.0], "the ring alone runs over cleared stock");
}

/// The band proves the round ring is clear even though its box includes
/// a corner with stock at Z47.
#[test]
fn a_box_corner_past_a_cleared_round_band_does_not_keep_an_air_level_at_top() {
    let path = ring_after_band(round_boss(), Lead::None);
    assert!(reach_past_wall(&path) < 7.0, "the ring stays in the cleared band: {}", reach_past_wall(&path));
    assert_eq!(levels(&path), vec![36.0], "stock at the box corner is outside the cleared sweep");
}

#[test]
fn cleared_round_leads_start_on_the_first_cut_and_stock_under_them_keeps_top() {
    let mut default = operation::seed_params(camcraft_app::operation::OpType::Contour.ordinal());
    let OpParams::Contour { clearance_z, retract_z, top_z, bottom_z, stepdown, lead, entry, .. } = &mut default else {
        panic!("Contour seed");
    };
    (*clearance_z, *retract_z) = (Height::fixed(60.0), Height::fixed(52.0));
    (*top_z, *bottom_z, *stepdown) = (Height::fixed(36.5), Height::fixed(36.0), 6.0);
    assert_eq!((*lead, *entry), (Lead::Linear { length: 8.0 }, Entry3D::Plunge));
    for (name, params, xy_arc) in [
        ("default", default, false),
        ("linear", ring_params(0.0, Lead::Linear { length: 11.0 }, Link::Auto), false),
        ("arc", ring_params(0.0, Lead::Arc { radius: 2.0 }, Link::Auto), true),
    ] {
        for (leave, z, expected) in [(4.0, 36.0, vec![36.0]), (0.75, 36.5, vec![36.5, 36.0])] {
            let path = after_band(round_boss(), leave, params.clone());
            assert_eq!(levels(&path), expected, "{name}, band leave {leave}: {:?}", path.notes);
            let k = path.moves.iter().position(|m| m.kind == MoveKind::Feed
                && (m.from.x - m.to.x).hypot(m.from.y - m.to.y) > 1e-6).expect("a first XY feed");
            let first = &path.moves[k];
            let down = path.moves[..k].last().expect("a plunge before the lead");
            assert!(down.from.z > z && down.to == first.from && down.from.x == down.to.x && down.from.y == down.to.y,
                "{name}: the plunge lands on the lead before the first XY feed: {down:?}");
            assert_eq!((first.from.z, first.to.z), (z, z), "{name}: {first:?}");
            assert_eq!(first.arc.map(|a| a.plane), xy_arc.then_some(camcraft_app::cl::ArcPlane::Xy), "{name}: {first:?}");
            let (start, end) = (first.from.x.hypot(first.from.y), first.to.x.hypot(first.to.y));
            assert!((end - 33.0).abs() < 0.05 && start > end + 0.3, "{name}: the first cut runs in from the lead: {first:?}");
        }
    }
}

fn air_pass_notes(path: &ClPath) -> usize {
    path.notes.iter().filter(|n| n.starts_with(AIR_PASS_NOTE)).count()
}

/// #7370: a ramp entry takes the read over the plan, not the band proof.
/// The sweep of the ring and of its 5 mm lead stays in the cleared band, so
/// the stock at the corner of the plan's box (R50.9, Z47) keeps no level at
/// Top. With each level link the first cut is on Z36 and has its lead-in.
#[test]
fn a_ramp_ring_in_the_cleared_band_has_no_air_level_at_top() {
    for level in [Link::Auto, Link::KeepDown, Link::Clearance] {
        let mut params = ring_params(0.0, Lead::Linear { length: 5.0 }, level);
        if let OpParams::Contour { entry, links, .. } = &mut params {
            *entry = Entry3D::Ramp;
            links.transition = Some(Entry3D::Plunge);
        }
        let path = after_band(round_boss(), 4.0, params);
        let head: Vec<_> = path.moves.iter().take(14).map(|m| (m.kind, m.from, m.to)).collect();
        assert_eq!((levels(&path), air_pass_notes(&path)), (vec![36.0], 0), "{level:?}: {:?} {head:?}", path.notes);
        assert!(reach_past_wall(&path) < 7.0, "{level:?}: the sweep stays in the band: {}", reach_past_wall(&path));
        // The ramp runs on the lead; the first flat cut on Z36 starts at the
        // lead's start, off the wall, not at the wall.
        let first = path.moves.iter().find(|m| m.kind == MoveKind::Feed && m.from.z == 36.0 && m.to.z == 36.0
            && (m.from.x - m.to.x).hypot(m.from.y - m.to.y) > 1e-6).expect("a first cut on Z36");
        assert!(first.from.x.hypot(first.from.y) > 33.1, "{level:?}: the first cut starts on the lead: {head:?}");
    }
    let plain = linked_ring_after_band(round_boss(), Lead::None, Link::Auto);
    assert_eq!((levels(&plain), air_pass_notes(&plain)), (vec![36.0], 0), "{:?}", plain.notes);
}

/// The whole box of the block's ring with a lead of 2 mm is cleared, so it
/// has no pass at Top. A pass at Top that cuts the stock under a lead of
/// 14 mm is no air pass.
#[test]
fn a_pass_that_is_absent_or_cuts_stock_has_no_air_pass_note() {
    let short = linked_ring_after_band(block(), Lead::Linear { length: 2.0 }, Link::Auto);
    assert_eq!((levels(&short), air_pass_notes(&short)), (vec![36.0], 0), "{:?}", short.notes);
    let long = linked_ring_after_band(block(), Lead::Linear { length: 14.0 }, Link::Auto);
    assert_eq!((levels(&long), air_pass_notes(&long)), (vec![36.5, 36.0], 0), "{:?}", long.notes);
}

#[test]
fn prior_levels_follow_stock_placed_at_an_offset_origin() {
    let part = cube(Point3::new(90.0, -110.0, 8.0), Point3::new(150.0, -50.0, 36.0));
    let location = Location { pos: Point3::new(120.0, -80.0, 8.0), ..Location::default() };
    for (face, expected) in [(None, vec![36.5, 36.0]), (Some(36.5), vec![36.0])] {
        let (world, mut history) = super::super::prepared_at(part.clone(), face, location);
        let source = pocket_source(&world);
        let path = run(&world, &mut history, "Offset", source, offset());
        assert_eq!(levels(&path), expected, "face at {face:?}: {:?}", path.notes);
        assert!(no_note(&path.notes), "{:?}", path.notes);
    }
}
