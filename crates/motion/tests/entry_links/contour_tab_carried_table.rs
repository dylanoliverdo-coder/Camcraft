//! #8648: open-piece tabbed lead propagation in `contour_avoid`, plus side /
//! link / lead matrix tests covering `Side::Inside`, islands, and a
//! `dropped_in`-only transition.
//!
//! Gate map (#8648): covers camcraft_motion::machining2d (contour, contour_avoid, tab_lift).
//! Provenance: clean-room multi-level contour traverse tests extending #8648; no vendor material consulted.

use camcraft_motion::approach::Approach;
use camcraft_motion::cl::MoveKind;
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::links::{Link, Links};
use camcraft_motion::machining2d::{ContourParams, Lead, Side, TAB_LEAD_IN, contour, contour_avoid};
use camcraft_motion::path_picks::PathPicks;
use camcraft_motion::tools::ToolGeom;
use camcraft_motion::verify::{AvoidItem, AvoidSpec, Cutter, Mode, VerifyContext, Warning, verify};

fn rect_ccw(x0: f64, y0: f64, x1: f64, y1: f64) -> Loop {
    Loop::new(vec![
        Point2::new(x0, y0),
        Point2::new(x1, y0),
        Point2::new(x1, y1),
        Point2::new(x0, y1),
    ])
    .unwrap()
}

fn rect_cw(x0: f64, y0: f64, x1: f64, y1: f64) -> Loop {
    Loop::new(vec![
        Point2::new(x0, y0),
        Point2::new(x0, y1),
        Point2::new(x1, y1),
        Point2::new(x1, y0),
    ])
    .unwrap()
}

fn box_tris(x0: f64, y0: f64, z0: f64, x1: f64, y1: f64, z1: f64) -> Vec<Triangle> {
    let p = [
        Point3::new(x0, y0, z0),
        Point3::new(x1, y0, z0),
        Point3::new(x1, y1, z0),
        Point3::new(x0, y1, z0),
        Point3::new(x0, y0, z1),
        Point3::new(x1, y0, z1),
        Point3::new(x1, y1, z1),
        Point3::new(x0, y1, z1),
    ];
    let faces = [
        [0, 2, 1], [0, 3, 2],
        [4, 5, 6], [4, 6, 7],
        [0, 1, 5], [0, 5, 4],
        [2, 3, 7], [2, 7, 6],
        [1, 2, 6], [1, 6, 5],
        [3, 0, 4], [3, 4, 7],
    ];
    faces.into_iter().map(|[a, b, c]| Triangle::new(p[a], p[b], p[c])).collect()
}

fn tool_geom() -> ToolGeom {
    ToolGeom {
        radius: 3.0,
        nose_radius: 0.0,
        flute_len: 25.0,
        shank_radius: 3.0,
        shank_len: 30.0,
        holder_radius: 14.0,
        holder_len: 20.0,
    }
}

fn base_params(side: Side, level: Link, pass: Link, lead: Lead, transition: Option<Entry3D>, tabs: u32) -> ContourParams {
    ContourParams {
        tool_diameter: 6.0,
        stock_to_leave: 0.0,
        clearance_z: 18.216483309914285,
        retract_z: 3.1799746193459626,
        top_z: 2.0265307935023875,
        bottom_z: -2.762832848378175,
        stepdown: 3.5477649539354483,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        side,
        lead,
        tolerance: 0.01,
        tab_count: tabs,
        tab_width: 4.0,
        tab_height: 1.8644787887712728,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: Links {
            level,
            pass,
            transition,
            ramp_angle: 60.0,
            approach: Approach {
                material_top: Some(8.985895792563028),
                plunge_height: 1.0,
                ramp_max_len: 11.234666590862211,
                overlap: 0.0,
                center_cutting: true,
                tool_flute: 25.0,
                ..Approach::DEFAULT
            },
            ..Links::PLANAR
        },
        picks: PathPicks::default(),
        stock_footprint: None,
        stock_solid: None,
    }
}

fn assert_clean_carried(t: &camcraft_motion::cl::Toolpath, reg: &Region, p: &ContourParams, label: &str) {
    let mat_top = p.links.approach.material_top.unwrap();
    let tool = tool_geom();
    let cx = VerifyContext {
        region: reg,
        stock: None,
        model: None,
        tool: &tool,
        cutter: None,
        mode: Mode::Boundary,
        stock_top_z: mat_top,
        clearance_z: p.clearance_z,
        stock_to_leave: p.stock_to_leave,
        gouge_tol: 0.01,
        z_tol: 1e-6,
        finish_tol: None,
        fixtures: &[],
        spindle: None,
        ..Default::default()
    };
    let warns = verify(t, &cx);
    let rapids: Vec<_> = warns.iter().filter(|w| matches!(w, Warning::RapidInStock { .. })).collect();
    assert!(rapids.is_empty(), "{label}: rapid into carried stock: {rapids:?}");
    let tab_top = p.bottom_z + p.tab_height;
    let tab_low_hop = tab_top + 1.0;
    let first_tabbed_idx = t
        .moves
        .iter()
        .position(|m| m.kind != MoveKind::Rapid && m.to.z < tab_top - 1e-6)
        .expect("path must reach tabbed levels");
    let low_xy: Vec<_> = t
        .moves
        .iter()
        .enumerate()
        .skip(first_tabbed_idx)
        .filter(|(_, m)| {
            let z_lo = m.from.z.min(m.to.z);
            let proved_low_hop = (m.from.z - tab_low_hop).abs() < 1e-6 && (m.to.z - tab_low_hop).abs() < 1e-6;
            m.kind == MoveKind::Rapid
                && (m.to.x - m.from.x).hypot(m.to.y - m.from.y) > 1e-6
                && z_lo < mat_top - 1e-6
                && !proved_low_hop
        })
        .collect();
    assert!(low_xy.is_empty(), "{label}: XY rapid below mat_top {mat_top} after tabbed cut: {low_xy:?}");
}

#[test]
fn open_piece_on_tabbed_level_lifts_next_traverse_over_carried_stock() {
    let reg = Region::new(vec![rect_ccw(0.0, 0.0, 30.0, 30.0), rect_ccw(50.0, 0.0, 80.0, 30.0)]).unwrap();
    let spec = AvoidSpec {
        items: vec![AvoidItem { label: "edge clamp".into(), tris: box_tris(78.0, 13.0, -6.0, 82.0, 17.0, 15.0), edges: vec![] }],
        cutter: Cutter::flat(&tool_geom()),
        clearance: 1.0,
    };
    let lead = Lead::Linear { length: 1.4691890338832125 };

    // An open piece on a tabbed level: KeepDown + Retract + Arc transition + 3 tabs.
    let p_tabs = base_params(Side::Outside, Link::KeepDown, Link::Retract, lead, Some(Entry3D::Arc), 3);
    let t_tabs = contour_avoid(&reg, &p_tabs, &spec).expect("tabbed contour_avoid two squares");
    assert_clean_carried(&t_tabs, &reg, &p_tabs, "open-piece repro (3 tabs)");

    // Baseline without tabs stays clean as well.
    let p_no_tabs = base_params(Side::Outside, Link::KeepDown, Link::Retract, lead, Some(Entry3D::Arc), 0);
    let t_no_tabs = contour_avoid(&reg, &p_no_tabs, &spec).expect("untabbed contour_avoid two squares");
    let tool = tool_geom();
    let cx = VerifyContext {
        region: &reg,
        tool: &tool,
        mode: Mode::Boundary,
        stock_top_z: p_no_tabs.links.approach.material_top.unwrap(),
        clearance_z: p_no_tabs.clearance_z,
        ..Default::default()
    };
    let rapids: Vec<_> = verify(&t_no_tabs, &cx).into_iter().filter(|w| matches!(w, Warning::RapidInStock { .. })).collect();
    assert!(rapids.is_empty(), "untabbed baseline must have 0 RapidInStock: {rapids:?}");

    // Sweep all level links and pass links on the same clipped tabbed shape.
    for level in [Link::Retract, Link::Clearance, Link::KeepDown, Link::Auto] {
        for pass in [Link::Retract, Link::KeepDown] {
            let p = base_params(Side::Outside, level, pass, lead, Some(Entry3D::Arc), 3);
            let t = contour_avoid(&reg, &p, &spec).expect("open-piece sweep");
            assert_clean_carried(&t, &reg, &p, &format!("open-piece {level:?}/{pass:?}"));
        }
    }
}

#[test]
fn table_sides_links_and_leads_clear_carried_stock() {
    let outer = Region::new(vec![rect_ccw(0.0, 0.0, 60.0, 60.0)]).unwrap();
    let island = Region::new(vec![rect_ccw(0.0, 0.0, 80.0, 80.0), rect_cw(30.0, 30.0, 50.0, 50.0)]).unwrap();
    let two_sq = Region::new(vec![rect_ccw(0.0, 0.0, 30.0, 30.0), rect_ccw(50.0, 0.0, 80.0, 30.0)]).unwrap();
    struct Case<'a>(&'a str, &'a Region, Side, Link, Link, Lead, Option<Entry3D>);
    let cases: &[Case<'_>] = &[
        Case("outside linear retract/retract", &outer, Side::Outside, Link::Retract, Link::Retract, Lead::Linear { length: 1.5 }, None),
        Case("outside tangential keep/retract arc", &two_sq, Side::Outside, Link::KeepDown, Link::Retract, Lead::Tangential { radius: 1.5 }, Some(Entry3D::Arc)),
        Case("outside none retract/keep", &outer, Side::Outside, Link::Retract, Link::KeepDown, Lead::None, None),
        Case("inside linear retract/retract", &outer, Side::Inside, Link::Retract, Link::Retract, Lead::Linear { length: 1.5 }, None),
        Case("inside linear keep/retract", &outer, Side::Inside, Link::KeepDown, Link::Retract, Lead::Linear { length: 1.5 }, None),
        Case("inside linear clearance/keep", &outer, Side::Inside, Link::Clearance, Link::KeepDown, Lead::Linear { length: 1.5 }, None),
        Case("inside tangential auto/retract", &outer, Side::Inside, Link::Auto, Link::Retract, Lead::Tangential { radius: 1.5 }, None),
        Case("island outside linear retract/retract", &island, Side::Outside, Link::Retract, Link::Retract, Lead::Linear { length: 1.5 }, None),
        Case("island outside linear keep/keep", &island, Side::Outside, Link::KeepDown, Link::KeepDown, Lead::Linear { length: 1.5 }, None),
        Case("island inside linear retract/retract", &island, Side::Inside, Link::Retract, Link::Retract, Lead::Linear { length: 1.5 }, None),
    ];
    for Case(label, reg, side, level, pass, lead, tr) in cases {
        let p = base_params(*side, *level, *pass, *lead, *tr, 3);
        let t = contour(reg, &p).unwrap_or_else(|e| panic!("{label}: {e}"));
        assert_clean_carried(&t, reg, &p, label);
    }

    // Isolate a dropped_in-only transition (TAB_LEAD_IN emitted right after a whole level,
    // before any TAB_LEAD_OUT could have set prev_dropped_out) on two squares sharing levels.
    // FeedStart::AboveMaterial(3.0) puts carried_safe_z (11.986) above #8810's carried_hop (9.986),
    // so this also pins carried_link_hop's `dropped_in` branch against M2-in.
    let mut p_in = base_params(Side::Outside, Link::Retract, Link::Retract, Lead::Linear { length: 1.5 }, None, 3);
    p_in.links.approach.feed_start = camcraft_motion::links::FeedStart::AboveMaterial(3.0);
    let t_in = contour(&two_sq, &p_in).expect("two squares dropped_in-only");
    assert!(
        t_in.notes.iter().any(|n| n.as_str() == TAB_LEAD_IN),
        "expected TAB_LEAD_IN note isolating dropped_in, got: {:?}",
        t_in.notes
    );
    assert_clean_carried(&t_in, &two_sq, &p_in, "dropped_in-only two squares");
    let expected_z = p_in.links.approach.material_top.unwrap() + 3.0;
    let tab_top = p_in.bottom_z + p_in.tab_height;
    let first_tabbed = t_in.moves.iter().position(|m| m.kind != MoveKind::Rapid && m.to.z < tab_top - 1e-6).unwrap();
    let entry_rapid_z = t_in.moves[..first_tabbed]
        .iter()
        .rev()
        .find(|m| m.kind == MoveKind::Rapid && (m.to.x - m.from.x).hypot(m.to.y - m.from.y) > 1e-6)
        .expect("entry XY rapid before first tabbed cut")
        .to
        .z;
    assert!(entry_rapid_z >= expected_z - 1e-6, "dropped_in-only rapid must reach {expected_z}, got {entry_rapid_z}");
}
