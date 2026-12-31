//! #8496 pins (the #8469 rule on a tabbed level): a tabbed level takes no
//! arm and crosses from the end of the level above (the leg) to its
//! lead-in at its link's plane. Under the #8469 rule no level above cut a
//! chord across the core, so carried stock standing over the retract plane
//! stands over that line too. Read on the height grid of
//! `contour_transition_core`. Provenance: the #8496 review's probe case;
//! no vendor material consulted.

use camcraft_motion::cl::MoveKind;
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::Region;
use camcraft_motion::links::Link;
use camcraft_motion::machining2d::{ContourParams, Lead, contour};

use super::contour_transition_core::{grid_read, params, poly};

/// The carried top and the plunge height of [`tabbed_circle`], and the
/// rise's plane over them.
const MT: f64 = 32.669;
const PH: f64 = 0.5;
const RISE: f64 = MT + PH;

fn ring(r: f64) -> Vec<(f64, f64)> {
    (0..72).map(|k| (f64::from(k) * std::f64::consts::TAU / 72.0).sin_cos()).map(|(s, c)| (r * c, r * s)).collect()
}

/// The #8496 review's case 5759: a 72-sided circle of radius 24.788, D6,
/// Plunge entry, Ramp transition at 30 degrees, Retract, one tab, carried
/// stock to 32.669 over a retract plane at 28.15, plunge height 0.5.
fn tabbed_circle() -> (Region, ContourParams) {
    let mut p = params(Entry3D::Plunge, 30.0, 0.5, Link::Retract);
    (p.top_z, p.bottom_z, p.stepdown, p.retract_z, p.clearance_z) = (24.677, 15.048, 5.866, 28.150, 35.026);
    (p.climb, p.lead, p.helix_radius) = (false, Lead::Tangential { radius: 2.498 }, 1.898);
    (p.tab_count, p.tab_width, p.tab_height) = (1, 4.0, 1.5);
    let a = &mut p.links.approach;
    (a.material_top, a.plunge_height, a.ramp_max_len, a.ramp_to_depth) = (Some(MT), PH, 5.0, true);
    (poly(&ring(24.788)), p)
}

#[test]
fn a_tabbed_levels_traverse_never_rapids_into_carried_stock_over_the_retract_plane() {
    // #8496 review (B3): on main the level above fed its straight Ramp
    // chord along the tabbed level's crossing, so the retract plane
    // crossed air; under #8469 the core stands at the carried top and the
    // crossing ran 4.52 mm into it. It rises at the leg to the bore arm's
    // traverse plane first: the carried top plus the plunge height.
    let (region, p) = tabbed_circle();
    let tp = contour(&region, &p).expect("circle path");
    let (_, rapid) = grid_read(&tp, 3.0, MT);
    assert!(rapid <= 0.02, "a rapid reaches {rapid:.3} mm into the carried stock");
    assert!(tp.moves.iter().any(|m| (m.to.z - p.bottom_z).abs() < 1e-6), "the path never reaches the tabbed bottom level");
    // Every level traverse over the carried top keeps the plunge height
    // over it (the margin of `hop`), never a pass at the top itself.
    for m in tp.moves.iter().filter(|m| m.kind == MoveKind::Rapid && m.from.z == m.to.z && (m.to.x - m.from.x).hypot(m.to.y - m.from.y) > 1e-6) {
        assert!(!(MT - 1e-6..RISE - 1e-6).contains(&m.to.z), "a traverse runs at z {:.3}, within the {PH} mm plunge height over the carried top {MT}", m.to.z);
    }
    // The rise is capped at clearance, as the arm's `hop` is.
    let mut high = p;
    high.links.approach.plunge_height = 3.0;
    let tp = contour(&region, &high).expect("circle path, plunge height 3");
    let top = tp.moves.iter().map(|m| m.to.z).fold(f64::NEG_INFINITY, f64::max);
    assert!(top <= high.clearance_z + 1e-6, "a move rises to {top:.3}, over the clearance plane {}", high.clearance_z);
}

#[test]
fn each_entry_and_transition_clears_the_carried_stock_on_the_tabbed_level() {
    // The rise is that of `ContourParams::carried_hop` (#8810): it does not
    // depend on the entry or on the transition.
    let (region, base) = tabbed_circle();
    let mut ramp = base.clone();
    ramp.entry = Entry3D::Ramp;
    let mut helix = base.clone();
    helix.links.transition = Some(Entry3D::Helix);
    let mut zig = base.clone();
    zig.links.approach.ramp_angle = 3.0;
    for (name, p) in [("Ramp entry", ramp), ("Helix transition", helix), ("zig-zag entry ramp", zig)] {
        let tp = contour(&region, &p).unwrap_or_else(|e| panic!("{name}: {e}"));
        let (_, rapid) = grid_read(&tp, 3.0, MT);
        assert!(rapid <= 0.02, "{name}: a rapid reaches {rapid:.3} mm into the carried stock");
    }
}
