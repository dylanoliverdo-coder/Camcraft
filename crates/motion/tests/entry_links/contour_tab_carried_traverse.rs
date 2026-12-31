//! #8648: carried-stock traverse safety after dropped tabbed-level leads and
//! tabbed window-to-window hops across level links, `Arc` transitions, and the
//! "Do not touch" (`contour_avoid`) emitter.
//!
//! Gate map (#8648): covers camcraft_motion::machining2d (contour, contour_avoid, tab_lift).
//! Provenance: clean-room multi-level contour traverse tests extending #8648; no vendor material consulted.

use camcraft_motion::approach::Approach;
use camcraft_motion::cl::MoveKind;
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::links::{Link, Links};
use camcraft_motion::machining2d::{ContourParams, Lead, Side, contour, contour_avoid};
use camcraft_motion::path_picks::PathPicks;
use camcraft_motion::tools::ToolGeom;
use camcraft_motion::verify::{AvoidItem, AvoidSpec, Cutter, Mode, VerifyContext, Warning, verify};

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Loop {
    Loop::new(vec![
        Point2::new(x0, y0),
        Point2::new(x1, y0),
        Point2::new(x1, y1),
        Point2::new(x0, y1),
    ])
    .unwrap()
}

fn stadium_region() -> Region {
    let h = 15.647862890739875_f64;
    let w = 4.337422534822493_f64;
    let r_slot = w * 0.5;
    let half_l = (h - w) * 0.5;
    let n = 32usize;
    let mut pts = Vec::with_capacity(2 * (n + 1));
    for i in 0..=n {
        let a = -std::f64::consts::FRAC_PI_2 + std::f64::consts::PI * (i as f64 / n as f64);
        pts.push(Point2::new(half_l + r_slot * a.cos(), r_slot * a.sin()));
    }
    for i in 0..=n {
        let a = std::f64::consts::FRAC_PI_2 + std::f64::consts::PI * (i as f64 / n as f64);
        pts.push(Point2::new(-half_l + r_slot * a.cos(), r_slot * a.sin()));
    }
    Region::new(vec![Loop::new(pts).unwrap()]).unwrap()
}

fn stadium_params(level: Link, pass: Link, transition: Option<Entry3D>) -> ContourParams {
    let mat_top = 8.985895792563028_f64;
    let retract = 3.1799746193459626_f64;
    ContourParams {
        tool_diameter: 6.0,
        stock_to_leave: 0.3,
        clearance_z: 18.216483309914285,
        retract_z: retract,
        top_z: 2.0265307935023875,
        bottom_z: -2.762832848378175,
        stepdown: 3.5477649539354483,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: false,
        side: Side::Outside,
        lead: Lead::Linear { length: 1.4691890338832125 },
        tolerance: 0.01,
        tab_count: 2,
        tab_width: 5.404291288496619,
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
                material_top: Some(mat_top),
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

fn assert_no_rapid_in_carried_stock(t: &camcraft_motion::cl::Toolpath, reg: &Region, p: &ContourParams, mat_top: f64, label: &str) {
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
    let first_tabbed_idx = t
        .moves
        .iter()
        .position(|m| m.kind != MoveKind::Rapid && m.to.z < tab_top - 1e-6)
        .expect("path must reach tabbed levels");
    let low_xy_after_tab: Vec<_> = t
        .moves
        .iter()
        .enumerate()
        .skip(first_tabbed_idx)
        .filter(|(_, m)| {
            m.kind == MoveKind::Rapid
                && (m.to.x - m.from.x).hypot(m.to.y - m.from.y) > 1e-6
                && m.from.z.min(m.to.z) < mat_top - 1e-6
        })
        .collect();
    assert!(low_xy_after_tab.is_empty(), "{label}: XY rapid below mat_top {mat_top} after tabbed cut: {low_xy_after_tab:?}");
}

#[test]
fn clearance_auto_and_keep_down_links_never_drop_to_retract_after_dropped_lead() {
    let reg = Region::new(vec![rect(0.0, 0.0, 60.0, 60.0)]).unwrap();
    for mat_top in [None, Some(39.0)] {
        for level in [Link::Clearance, Link::Auto, Link::KeepDown] {
            let p = ContourParams {
                tool_diameter: 6.0,
                stock_to_leave: 0.0,
                clearance_z: 46.5,
                retract_z: 41.5,
                top_z: 36.5,
                bottom_z: 21.5,
                stepdown: 4.0,
                feed: 500.0,
                plunge_feed: 100.0,
                climb: true,
                side: Side::Outside,
                lead: Lead::Linear { length: 5.0 },
                tolerance: 0.01,
                tab_count: 3,
                tab_width: 4.0,
                tab_height: 6.0,
                entry: Entry3D::Plunge,
                helix_radius: 1.0,
                blend_turns: false,
                blend_radius: None,
                links: Links {
                    level,
                    pass: Link::Retract,
                    transition: None,
                    approach: Approach {
                        material_top: mat_top,
                        plunge_height: 1.0,
                        tool_flute: 25.0,
                        ..Approach::DEFAULT
                    },
                    ..Links::PLANAR
                },
                picks: PathPicks::default(),
                stock_footprint: None,
                stock_solid: None,
            };
            let t = contour(&reg, &p).expect("square contour with tabs");
            let low_xy: Vec<_> = t
                .moves
                .iter()
                .enumerate()
                .filter(|(_, m)| {
                    m.kind == MoveKind::Rapid
                        && (m.to.x - m.from.x).hypot(m.to.y - m.from.y) > 1e-6
                        && m.from.z.min(m.to.z) < p.clearance_z - 1e-6
                })
                .collect();
            assert!(
                low_xy.is_empty(),
                "{level:?} mat_top={mat_top:?}: XY rapid dropped below clearance {}: {low_xy:?}",
                p.clearance_z
            );
        }
    }
}

#[test]
fn contour_avoid_lifts_after_dropped_lead_and_between_tab_windows() {
    let reg = stadium_region();
    let p = stadium_params(Link::Retract, Link::KeepDown, None);
    let mat_top = p.links.approach.material_top.unwrap();
    let tri = Triangle::new(
        Point3::new(200.0, 200.0, 0.0),
        Point3::new(210.0, 200.0, 0.0),
        Point3::new(200.0, 210.0, 10.0),
    );
    let cutter = Cutter::flat(&tool_geom());
    let spec = AvoidSpec {
        items: vec![AvoidItem { label: "far block".into(), tris: vec![tri], edges: vec![] }],
        cutter,
        clearance: 1.0,
    };
    let t = contour_avoid(&reg, &p, &spec).expect("contour_avoid stadium slot with tabs");
    assert_no_rapid_in_carried_stock(&t, &reg, &p, mat_top, "contour_avoid far block");
}

#[test]
fn arc_transition_after_dropped_tabbed_lead_clears_carried_stock() {
    let reg = Region::new(vec![rect(0.0, 0.0, 30.0, 30.0), rect(50.0, 0.0, 80.0, 30.0)]).unwrap();
    let p = stadium_params(Link::KeepDown, Link::Retract, Some(Entry3D::Arc));
    let mat_top = p.links.approach.material_top.unwrap();
    let t = contour(&reg, &p).expect("two squares with Arc transition and tabs");
    assert_no_rapid_in_carried_stock(&t, &reg, &p, mat_top, "two squares KeepDown + Arc transition");
}

#[test]
fn contour_avoid_drop_hi_checks_lifted_carried_band() {
    let reg = Region::new(vec![rect(0.0, 0.0, 30.0, 30.0)]).unwrap();
    let p = stadium_params(Link::Retract, Link::KeepDown, None);
    let tool = tool_geom();
    let holder_top = tool.flute_len + tool.shank_len + tool.holder_len; // 75.0 mm above the tip
    let mat_top = p.links.approach.material_top.unwrap();
    let safe_carried = (mat_top + p.links.approach.plunge_height).min(p.clearance_z);
    // Clamp at Z 82.0..83.0, 10 mm outside window k=1's entry (27.765, 33.300) (outside the
    // 3 mm flute/shank, inside the 14 mm holder). At tip z <= retract_z (3.180) the holder top
    // (plus 1.02 mm clearance+pad) stops at 79.20 and misses it; at safe_carried (9.986) it
    // reaches 84.986.
    let (z_lo_box, z_hi_box) = (82.0, 83.0);
    assert!(p.retract_z + holder_top + 1.1 < z_lo_box && safe_carried + holder_top > z_lo_box,
        "clamp Z {z_lo_box}..{z_hi_box} must lie strictly between retract holder top {} and lifted holder top {}",
        p.retract_z + holder_top, safe_carried + holder_top);
    let tri = Triangle::new(
        Point3::new(27.5, 43.0, z_lo_box),
        Point3::new(28.0, 43.0, z_lo_box + 0.5),
        Point3::new(27.7, 43.6, z_hi_box),
    );
    let spec = AvoidSpec {
        items: vec![AvoidItem { label: "overhead clamp".into(), tris: vec![tri], edges: vec![] }],
        cutter: Cutter::flat(&tool),
        clearance: 1.0,
    };
    let t = contour_avoid(&reg, &p, &spec).expect("contour_avoid with overhead clamp in lifted carried band");
    let hits = spec.hits(&t, 0.01).expect("avoid hits");
    let holder_hits: Vec<_> = t
        .moves
        .iter()
        .enumerate()
        .filter(|(_, m)| {
            let z_hi = m.from.z.max(m.to.z);
            let near_xy = (m.to.x - 27.765).hypot(m.to.y - 43.3) < tool.holder_radius
                || (m.from.x - 27.765).hypot(m.from.y - 43.3) < tool.holder_radius;
            z_hi + holder_top >= z_lo_box && near_xy
        })
        .collect();
    assert!(hits.is_empty() && holder_hits.is_empty(), "holder crossed clamp at Z {z_lo_box}..{z_hi_box}: hits={hits:?} moves={holder_hits:?}");
}

#[test]
fn plain_contour_tab_ride_fallback_lifts_window_hop_over_carried_stock() {
    // M3 pin: Lead::None drops no lead (link_hop_z == retract_z), and tab_height == cut depth
    // keeps tab_top out of ring_levels() (whole == false), forcing tab_ride into the
    // tab_window_dive fallback where ride_hop must lift the hop over carried stock.
    let reg = stadium_region();
    let mut p = stadium_params(Link::Retract, Link::Retract, None);
    p.lead = Lead::None;
    p.top_z = 3.15;
    p.retract_z = 3.18;
    p.tab_height = p.top_z - p.bottom_z;
    let mat_top = p.links.approach.material_top.unwrap();
    let t = contour(&reg, &p).expect("plain stadium contour with Lead::None and tab_ride fallback");
    assert_no_rapid_in_carried_stock(&t, &reg, &p, mat_top, "plain contour tab_ride fallback");
}

#[test]
fn contour_avoid_two_squares_lifts_hop_after_dropped_open_piece_lead() {
    let reg = Region::new(vec![rect(0.0, 0.0, 30.0, 30.0), rect(50.0, 0.0, 80.0, 30.0)]).unwrap();
    let mut p = stadium_params(Link::Retract, Link::Retract, None);
    p.lead = Lead::Linear { length: 5.0 };
    p.tab_count = 2;
    p.tab_width = 4.0;
    let mat_top = p.links.approach.material_top.unwrap();
    let safe_carried = (mat_top + p.links.approach.plunge_height).min(p.clearance_z);
    let tri = Triangle::new(
        Point3::new(87.0, 10.0, 0.0),
        Point3::new(87.0, 20.0, 0.0),
        Point3::new(94.0, 15.0, 15.0),
    );
    let spec = AvoidSpec {
        items: vec![AvoidItem { label: "right block".into(), tris: vec![tri], edges: vec![] }],
        cutter: Cutter::flat(&tool_geom()),
        clearance: 1.0,
    };
    let t = contour_avoid(&reg, &p, &spec).expect("contour_avoid two squares with right block and tabs");
    assert!(t.notes.iter().any(|n| n.contains("trimmed blocked contour")), "item must trim right square: {:?}", t.notes);
    assert_no_rapid_in_carried_stock(&t, &reg, &p, mat_top, "two squares avoid right block");
    // Pin that the XY rapid between trimmed open pieces stays at or above safe_carried.
    let low_retract_xy: Vec<_> = t
        .moves
        .iter()
        .enumerate()
        .filter(|(_, m)| {
            m.kind == MoveKind::Rapid
                && (m.to.x - m.from.x).hypot(m.to.y - m.from.y) > 1e-6
                && m.from.z.min(m.to.z) < safe_carried - 1e-6
        })
        .collect();
    assert!(
        low_retract_xy.is_empty(),
        "two squares avoid right block: XY rapid dropped below safe_carried {safe_carried}: {low_retract_xy:?}"
    );
}

/// A tabbed level that has no lead-out to drop leaves the wall with no way
/// opened too. The next traverse clears the stock in the two emitters.
#[test]
fn a_tabbed_level_with_no_lead_out_clears_carried_stock() {
    let reg = Region::new(vec![rect(0.0, 0.0, 30.0, 30.0), rect(50.0, 0.0, 80.0, 30.0)]).unwrap();
    let tri = Triangle::new(Point3::new(200.0, 200.0, 0.0), Point3::new(210.0, 200.0, 0.0), Point3::new(200.0, 210.0, 10.0));
    let far = AvoidSpec { items: vec![AvoidItem { label: "far block".into(), tris: vec![tri], edges: vec![] }], cutter: Cutter::flat(&tool_geom()), clearance: 1.0 };
    for level in [Link::Retract, Link::Clearance, Link::Auto, Link::KeepDown] {
        for transition in [None, Some(Entry3D::Arc)] {
            let mut p = stadium_params(level, Link::Retract, transition);
            p.links.approach.lead_out = Some(Lead::None);
            let mat_top = p.links.approach.material_top.unwrap();
            for (word, t) in [("plain", contour(&reg, &p).unwrap()), ("far item", contour_avoid(&reg, &p, &far).unwrap())] {
                assert_no_rapid_in_carried_stock(&t, &reg, &p, mat_top, &format!("{word} {level:?} {transition:?}, no lead-out"));
            }
        }
    }
}
