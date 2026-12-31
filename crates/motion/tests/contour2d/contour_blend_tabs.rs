//! #9043: 2D Contour with tabs under carried stock, Keep down by an arc.
//! The tab top is a level of its own, so a level link can be thinner than a
//! stepdown. The arc stays where the raw stock is at most one stepdown over
//! its chord, and gives way, by name, where the chord meets a strip that no
//! level cut.
//!
//! Provenance: the two cases of the review of PR #9064 and plain plane
//! geometry (the swept disc of a straight feed); no vendor material consulted.
//!
//! Gate map: covers camcraft_motion::machining2d (contour_link,
//! contour_way_cut).

use camcraft_motion::cl::{Move, MoveKind, Toolpath};
use camcraft_motion::geo2d::Region;
use camcraft_motion::machining2d::{ContourParams, Lead, Side, contour};

use super::contour_blend_arc::arc_params;
use super::contour_blend_ramp::{deepest_under, frame, ring};

const TOOL_R: f64 = 3.0;
const UNCUT: &str = "more than one stepdown of stock on the arc's lead chord";

fn tabbed(side: Side, lead: Lead, stepdown: f64, bottom_z: f64, carried: f64) -> ContourParams {
    let tabs = ContourParams { tab_count: 2, tab_width: 4.0, tab_height: 1.0, ..arc_params(true, lead, bottom_z) };
    let mut p = ContourParams { side, stepdown, ..tabs };
    p.links.approach.stock_top = Some(p.top_z + carried);
    p.links.approach.material_top = Some(p.top_z + carried);
    p
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

/// The flat feeds at `z` that a descending feed follows: the lead chords of
/// the stay-down arcs under `z`.
fn chords_at(t: &Toolpath, z: f64) -> usize {
    let flat = |m: &Move| m.kind == MoveKind::Feed && near(m.from.z, z) && near(m.to.z, z);
    let down = |m: &Move| m.kind == MoveKind::Feed && near(m.from.z, z) && m.to.z < z - 1e-6;
    t.moves.windows(2).filter(|w| flat(&w[0]) && down(&w[1])).count()
}

/// Levels 36.5, 35, 34.5 (the tab top) and 33.5. Over the chord at Z 35 the
/// raw stock is 2.0 mm thick, which is the stepdown: no level has to cut it.
#[test]
fn an_arc_under_raw_stock_of_one_stepdown_stays() {
    for side in [Side::Outside, Side::Inside] {
        let mut p = tabbed(side, Lead::None, 2.0, 33.5, 0.5);
        p.links.approach.equal_steps = true;
        let t = contour(&frame(), &p).expect("a legal contour");
        assert!(chords_at(&t, 35.0) > 0, "{side:?}: a stay-down arc leaves Z 35: {:?}", t.notes);
        assert!(!t.notes.iter().any(|n| n.contains(UNCUT)), "{side:?}: {:?}", t.notes);
        let deep = deepest_under(&t, 0.5);
        assert!((1.0..=2.0 + 1e-6).contains(&deep), "{side:?}: a feed cuts {deep:.3} mm deep");
    }
}

fn to_segment(q: (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let l = dx * dx + dy * dy;
    let u = if l > 0.0 { (((q.0 - a.0) * dx + (q.1 - a.1) * dy) / l).clamp(0.0, 1.0) } else { 0.0 };
    (q.0 - a.0 - u * dx).hypot(q.1 - a.1 - u * dy)
}

/// How far the tool on the way `a`-`e` reaches past all that `moves` cut at
/// or below `z` (mm), on points 0.04 mm apart.
fn strip(moves: &[Move], a: (f64, f64), e: (f64, f64), z: f64) -> f64 {
    let cuts: Vec<_> = moves
        .iter()
        .filter(|m| m.kind != MoveKind::Rapid)
        .flat_map(|m| m.segments3(0.0005))
        .filter(|(p, q)| p.z.max(q.z) <= z + 1e-6)
        .map(|(p, q)| ((p.x, p.y), (q.x, q.y)))
        .collect();
    let mut widest = f64::NEG_INFINITY;
    for i in -100..=100 {
        for j in -100..=100 {
            let q = (a.0 + f64::from(i) * 0.04, a.1 + f64::from(j) * 0.04);
            if to_segment(q, a, e) <= TOOL_R {
                let past = cuts.iter().map(|c| to_segment(q, c.0, c.1)).fold(f64::INFINITY, f64::min) - TOOL_R;
                widest = widest.max(past);
            }
        }
    }
    widest
}

/// Levels 36.5, 32.5, 31.5 (the tab top) and 30.5 in a V. The chord of an
/// arc from Z 32.5 to Z 31.5 leaves the rounded ring: a strip more than
/// 0.1 mm wide stands there to the top of the carried stock. The feed would
/// cut it `4 mm + carried` deep, so the path plunges at the seam, by name.
#[test]
fn an_arc_whose_chord_meets_an_uncut_strip_gives_way_by_name() {
    let v = ring(&[(-20.0, -20.0), (20.0, -20.0), (20.0, 20.0), (0.0, -5.0), (-20.0, 20.0)]);
    let v = Region::new(vec![v]).expect("V");
    for carried in [0.01, 1.0, 9.0] {
        let t = contour(&v, &tabbed(Side::Inside, Lead::Linear { length: 1.5 }, 4.0, 30.5, carried)).expect("a legal contour");
        let link = t.moves.iter().position(|m| m.kind != MoveKind::Rapid && near(m.from.z, 32.5) && near(m.to.z, 31.5));
        let link = link.unwrap_or_else(|| panic!("{carried} mm: the descent to the tab top: {:?}", t.notes));
        let m = t.moves[link];
        assert_eq!(m.kind, MoveKind::Plunge, "{carried} mm: {m:?}");
        assert!(t.notes.iter().any(|n| n.contains("no stay-down arc onto Z 31.500") && n.contains(UNCUT)), "{:?}", t.notes);
        // The chord that the arc would have: 1 mm back from the seam.
        let seam = (m.from.x, m.from.y);
        let wide = strip(&t.moves[..link], seam, (-12.838_818, 5.836_18), 36.5);
        assert!(wide > 0.1, "{carried} mm: the strip is {wide:.3} mm wide");
        assert!(strip(&t.moves[..link], seam, seam, 36.5) < 0.01, "control: the seam itself is cut");
    }
}
