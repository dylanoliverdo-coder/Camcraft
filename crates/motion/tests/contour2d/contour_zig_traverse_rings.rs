//! #8647 pins, continued from `contour_zig_traverse_carried` (its height
//! grid and cases): on an island bore, a ring after another one at its
//! level crosses the core over the carried top plus the plunge height
//! (never over clearance), and a tabbed level after a zig-zag rises over
//! the core, also two levels below it. After that rise the arm starts from
//! the crossing plane: no rapid drops across the core.
//!
//! Gate map (#8647): covers camcraft_motion::machining2d
//! (contour_step, start_plane, contour_params, contour_bore_helix).
//! Provenance: our own height-grid reading of the path; the inputs are
//! cases of a seeded probe of the issue's class; no vendor material.

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::links::Link;
use camcraft_motion::machining2d::{ContourParams, Lead, contour};

use super::contour_zig_traverse_carried::{Case, RAPID_SLACK, island, per_move, read, traverses_to};

/// The probe's focused case 2102: an island bore, D3, Ramp entry, Ramp
/// transition at 8 deg, a Clearance level link and a Retract pass link
/// 7.54 mm under the carried top. Each level cuts the outer ring, then
/// the island's: the zig-zag (not a chord) takes the levels, so the core
/// between the rings stands at the carried top, and the ring-to-ring
/// traverse crossed it at the retract plane before #8840, 7.54 mm deep.
fn ring_to_ring_case(plunge_height: f64, retract: f64) -> (ContourParams, Region) {
    let c = Case {
        tool: 3.0,
        top: 10.233658985223265,
        step: 1.6817901884123372,
        depth: 10.233658985223265 - 7.31146611467251,
        material: 18.229713319636794,
        retract,
        clearance: 25.87205900017871,
        entry: Entry3D::Ramp,
        ramp_angle: 8.0,
        ramp_max_len: 0.0,
        plunge_height,
        overlap: 0.0,
        lead: Lead::None,
        tabs: false,
        stock_to_leave: 0.0,
        helix_radius: 2.466873670339488,
        pass: Link::Retract,
    };
    let mut p = c.params();
    p.links.level = Link::Clearance;
    p.climb = false;
    (p, island(20.940790812883648, 6.36690140446492, 0.6995531625773035, -0.7598630933486139))
}

/// The island ring's lead-in start in [`ring_to_ring_case`].
const ISLAND_START: (f64, f64) = (0.634, -8.625);

fn island_traverses(tp: &Toolpath, clearance: f64) -> Vec<(usize, f64)> {
    let near = |m: &camcraft_motion::cl::Move| (m.to.x - ISLAND_START.0).hypot(m.to.y - ISLAND_START.1) < 5e-3;
    let at = tp.moves.iter().find(|m| m.kind == MoveKind::Rapid && near(m)).map(|m| Point2::new(m.to.x, m.to.y)).expect("a rapid to the island's lead-in");
    traverses_to(tp, at, clearance)
}

/// No rapid of the whole path meets carried stock ([`per_move`]'s depths).
fn no_rapid_meets_stock(tp: &Toolpath, deep: &[f64]) {
    for (i, m) in tp.moves.iter().enumerate().filter(|(_, m)| m.kind == MoveKind::Rapid) {
        assert!(deep[i] <= RAPID_SLACK, "move {i} meets {:.3} mm of carried stock: {m:?}", deep[i]);
    }
}

#[test]
fn a_ring_after_another_crosses_over_the_carried_core() {
    let (p, region) = ring_to_ring_case(0.5, 10.69295115577115);
    let tp = contour(&region, &p).expect("the contour posts");
    let material = p.links.approach.material_top.expect("carried");
    let deep = per_move(&tp, p.tool_diameter / 2.0, 35.0, material);
    let crossings = island_traverses(&tp, p.clearance_z);
    assert!(crossings.len() >= 2, "each level crosses to the island ring: {crossings:?}");
    for &(i, z) in &crossings {
        // The plane is the carried top plus the plunge height, exactly
        // (under clearance here): not the bare top, not the retract plane.
        assert!((z - (material + 0.5)).abs() < 1e-9, "move {i} crosses at Z {z:.4}, not the carried top plus the plunge height");
        assert!(deep[i] <= RAPID_SLACK, "move {i} meets {:.3} mm of carried stock", deep[i]);
    }
    no_rapid_meets_stock(&tp, &deep);
}

/// The same island bore with a plunge height that puts the crossing over
/// clearance: it crosses at the clearance plane, never above it.
#[test]
fn a_ring_after_another_crosses_no_higher_than_clearance() {
    let (p, region) = ring_to_ring_case(10.0, 10.69295115577115);
    let tp = contour(&region, &p).expect("the contour posts");
    let material = p.links.approach.material_top.expect("carried");
    assert!(material + 10.0 > p.clearance_z, "the case's top plus the plunge height stands over clearance");
    let at = tp.moves.iter().find(|m| m.kind == MoveKind::Rapid && (m.to.x - ISLAND_START.0).hypot(m.to.y - ISLAND_START.1) < 5e-3).expect("a rapid to the island's lead-in");
    let crossings: Vec<_> = tp.moves.iter().filter(|m| m.kind == MoveKind::Rapid && (m.to.x - at.to.x).hypot(m.to.y - at.to.y) < 1e-3 && (m.from.x - at.to.x).hypot(m.from.y - at.to.y) > 1e-3).collect();
    assert!(crossings.len() >= 2, "each level crosses to the island ring");
    for m in crossings {
        assert!((m.from.z - p.clearance_z).abs() < 1e-9 && (m.to.z - p.clearance_z).abs() < 1e-9, "crosses at clearance, not {:?}", m);
    }
}

/// The same island bore with its retract plane 0.1 mm under the carried
/// top: the crossing plane (the top plus 0.5 mm) stands only 0.6 mm over
/// it, and the traverse still rises there.
#[test]
fn a_ring_after_another_rises_even_just_under_the_plane() {
    let (p, region) = ring_to_ring_case(0.5, 18.129713319636794);
    let tp = contour(&region, &p).expect("the contour posts");
    let material = p.links.approach.material_top.expect("carried");
    let deep = per_move(&tp, p.tool_diameter / 2.0, 35.0, material);
    let crossings = island_traverses(&tp, p.clearance_z);
    assert!(!crossings.is_empty(), "the levels cross to the island ring");
    for (i, z) in crossings {
        assert!((z - (material + 0.5)).abs() < 1e-9, "move {i} crosses at Z {z:.4}");
        assert!(deep[i] <= RAPID_SLACK, "move {i} meets {:.3} mm of carried stock", deep[i]);
    }
}

/// The probe's case 5164: an island bore, D3, Ramp entry under a Helix
/// transition, 3 tabs, Retract links 4.59 mm under the carried top. The
/// first level enters the island ring by the Ramp entry (a ring after
/// another one takes the entry), and its zig-zag leaves the core
/// standing; the tabbed levels below dive at the island's lead-in. Both
/// traverses cross over the core (4.59 mm deep at the retract plane before
/// #8840), and so does the level link's traverse to the outer ring's helix.
#[test]
fn a_ramp_entry_under_a_helix_transition_crosses_over_the_carried_core() {
    let c = Case {
        tool: 3.0,
        top: 9.560706255178724,
        step: 3.9369402338769057,
        depth: 9.560706255178724 + 3.2182236982497656,
        material: 14.732535170495868,
        retract: 10.138118697188654,
        clearance: 24.41167890916025,
        entry: Entry3D::Ramp,
        ramp_angle: 30.0,
        ramp_max_len: 0.0,
        plunge_height: 1.0,
        overlap: 0.0,
        lead: Lead::Linear { length: 2.398267219553124 },
        tabs: true,
        stock_to_leave: 1.0,
        helix_radius: 1.9546720118492646,
        pass: Link::Retract,
    };
    let mut p = c.params();
    p.links.transition = Some(Entry3D::Helix);
    p.links.approach.ramp_to_depth = true;
    p.climb = false;
    p.tab_count = 3;
    p.tab_width = 5.06824070840033;
    p.tab_height = 1.056687515836809;
    let region = island(18.992826593816318, 5.200718277805352, -0.49059884369830353, -1.8383239598684264);
    let tp = contour(&region, &p).expect("the contour posts");
    let deep = per_move(&tp, c.tool / 2.0, 35.0, c.material);
    let mut seen = 0;
    for to in [Point2::new(-2.998, -9.503), Point2::new(-0.935, -16.493)] {
        let snap = tp.moves.iter().find(|m| (m.to.x - to.x).hypot(m.to.y - to.y) < 5e-3).map(|m| Point2::new(m.to.x, m.to.y)).expect("the island's lead-in or tabbed dive");
        for (i, z) in traverses_to(&tp, snap, c.clearance) {
            assert!((z - (c.material + 1.0)).abs() < 1e-9, "move {i} crosses at Z {z:.4}, not over the core");
            assert!(deep[i] <= RAPID_SLACK, "move {i} meets {:.3} mm of carried stock", deep[i]);
            seen += 1;
        }
    }
    assert!(seen >= 3, "the first level's ring-to-ring traverse and the tabbed levels' are read ({seen})");
    no_rapid_meets_stock(&tp, &deep);
}

/// The probe's focused case 597: an island bore, D2, Ramp entry, Ramp
/// transition at 60 deg, 3 tabs, no plunge height, Retract links 0.494 mm
/// under the carried top. The levels above zig-zag, so the core still
/// stands at the carried top when the tabbed level comes. Its traverse to
/// the dive at the lead-in's start rises over the core by less than
/// 0.5 mm, and still rises: no margin lets a shallow rise go.
#[test]
fn a_tabbed_level_rises_even_just_under_the_plane() {
    let c = Case {
        tool: 2.0,
        top: 15.519994251756781,
        step: 3.3197767227943977,
        depth: 15.519994251756781 - 6.740162427673404,
        material: 17.5227996057391,
        retract: 17.028948975795146,
        clearance: 25.423230659167622,
        entry: Entry3D::Ramp,
        ramp_angle: 60.0,
        ramp_max_len: 0.0,
        plunge_height: 0.0,
        overlap: 0.5,
        lead: Lead::Linear { length: 2.899150438316819 },
        tabs: true,
        stock_to_leave: 0.0,
        helix_radius: 1.5811617524890766,
        pass: Link::Retract,
    };
    let mut p = c.params();
    p.tab_count = 3;
    p.tab_width = 5.027216452894439;
    p.tab_height = 0.48259777679327864;
    let region = island(15.94698826021642, 4.434842768878502, -0.3429057620806186, 1.1639096622027116);
    let tp = contour(&region, &p).expect("the contour posts");
    let tabbed = "entry: no arm stands where a tab is material";
    assert!(tp.notes.iter().any(|n| n.starts_with(tabbed)), "the case has tabbed levels: {:?}", tp.notes);
    assert!(c.material - c.retract < 0.5, "the retract plane stands less than 0.5 mm under the carried top");
    let deep = per_move(&tp, c.tool / 2.0, 30.0, c.material);
    // The tabbed level's dive at the island ring's lead-in.
    let to = Point2::new(-14.947, -1.430);
    let snap = tp.moves.iter().find(|m| (m.to.x - to.x).hypot(m.to.y - to.y) < 5e-3).map(|m| Point2::new(m.to.x, m.to.y)).expect("the tabbed level's dive");
    let crossings = traverses_to(&tp, snap, c.clearance);
    assert!(!crossings.is_empty(), "the tabbed level crosses to its dive");
    for (i, z) in crossings {
        assert!((z - c.material).abs() < 1e-9, "move {i} crosses at Z {z:.4}, not over the core at {:.4}", c.material);
    }
    no_rapid_meets_stock(&tp, &deep);
}

/// A square bore of half side `h` with a square island at `(-h/2, 0)` and
/// a round one at `(h/2, 0)`, each of half size `r` (the probe's
/// `island2`: the islands clockwise, the round one of 72 points).
fn islands(h: f64, r: f64) -> Region {
    let outer = [(-h, -h), (h, -h), (h, h), (-h, h)].map(|(x, y)| Point2::new(x, y)).to_vec();
    let off = h * 0.5;
    let sq = [(-off - r, -r), (-off + r, -r), (-off + r, r), (-off - r, r)].map(|(x, y)| Point2::new(x, y)).into_iter().rev().collect();
    let round = (0..72)
        .rev()
        .map(|k| {
            let t = f64::from(k) / 72.0 * std::f64::consts::TAU;
            Point2::new(off + r * t.cos(), r * t.sin())
        })
        .collect();
    Region::new(vec![Loop::new(outer).expect("outer"), Loop::new(sq).expect("square island"), Loop::new(round).expect("round island")]).expect("region")
}

/// The probe's islands case 1555: two islands, D3, Ramp entry ramped to
/// depth, no transition, 4 tabs, Retract level link and Clearance pass
/// link, the carried top 7.43 mm over the retract plane. On the second
/// level the outer ring zig-zags and leaves the core standing. The two
/// island rings after it come down from the clearance plane. The tabbed
/// levels come last, and their traverse still rises over the core.
#[test]
fn a_tabbed_level_rises_over_the_core_of_a_zig_zag_two_levels_up() {
    let c = Case {
        tool: 3.0,
        top: 19.72010792458498,
        step: 3.310203995290337,
        depth: 19.72010792458498 - 14.508953356945899,
        material: 28.128075612284903,
        retract: 20.697201122521804,
        clearance: 33.69668890426353,
        entry: Entry3D::Ramp,
        ramp_angle: 1.0,
        ramp_max_len: 0.0,
        plunge_height: 0.0,
        overlap: 0.0,
        lead: Lead::None,
        tabs: true,
        stock_to_leave: 0.0,
        helix_radius: 1.6010312868229144,
        pass: Link::Clearance,
    };
    let mut p = c.params();
    p.links.transition = None;
    p.links.approach.ramp_to_depth = true;
    p.tab_count = 4;
    p.tab_width = 4.563162272962364;
    p.tab_height = 1.7273100066713223;
    let tp = contour(&islands(15.248728551456352, 2.4613724370343752), &p).expect("the contour posts");
    let tabbed = "entry: no arm stands where a tab is material";
    assert!(tp.notes.iter().any(|n| n.starts_with(tabbed)), "the case has tabbed levels: {:?}", tp.notes);
    let (_, rapid, at) = read(&tp, c.tool / 2.0, 30.0, c.material);
    assert!(rapid <= RAPID_SLACK, "a rapid meets {rapid:.3} mm of carried stock at move {at}: {:?}", tp.moves.get(at));
}

/// An island bore, D6, Retract links: after a ring-to-ring traverse rose
/// over the core, an arm that starts from the lead-in's start at the link's
/// lower plane would come down across the core in one diagonal rapid
/// (7.21 mm). The arm traverses on at the plane that the tool crossed at.
/// No rapid of the whole path meets the carried stock.
fn helix_ring_case(entry: Entry3D, transition: Entry3D) -> (ContourParams, Region) {
    let c = Case {
        tool: 6.0,
        top: 10.0,
        step: 2.014036768630872,
        depth: 4.848228298933331,
        material: 17.867983653919467,
        retract: 10.659887015601742,
        clearance: 17.867983653919467 + 5.0,
        entry,
        ramp_angle: 23.03584852939015,
        ramp_max_len: 0.0,
        plunge_height: 1.0,
        overlap: 0.0,
        lead: Lead::None,
        tabs: false,
        stock_to_leave: 0.0,
        helix_radius: 2.4661962608366146,
        pass: Link::Retract,
    };
    let mut p = c.params();
    p.links.transition = Some(transition);
    (p, island(15.813800485662231, 3.1236956221278795, -1.8238963859868034, 1.0565601105871743))
}

#[test]
fn an_arm_off_the_lead_in_never_drops_across_the_carried_core() {
    for (entry, transition) in [(Entry3D::Helix, Entry3D::Ramp), (Entry3D::Helix, Entry3D::Helix), (Entry3D::Arc, Entry3D::Arc)] {
        let (p, region) = helix_ring_case(entry, transition);
        let tp = contour(&region, &p).expect("the contour posts");
        let material = p.links.approach.material_top.expect("carried");
        let deep = per_move(&tp, p.tool_diameter / 2.0, 24.0, material);
        no_rapid_meets_stock(&tp, &deep);
    }
}
