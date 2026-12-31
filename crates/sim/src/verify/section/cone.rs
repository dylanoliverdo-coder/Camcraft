//! The countersink exemption of law (b) (#7129): the loops one cone reading leaves to the solid law. Provenance: our own design and machine-tool handbook cone-point geometry - a drill point's cone radius grows linearly from its tip, so a tool that reads at the cone radius, stays inside its declared mouth and reaches no deeper than the declared floor cuts inside the cone that mouth and floor imply (elementary geometry); no vendor material consulted. Split from `section.rs` for the 400-line law; structure only.

use super::radius::Radius;

use crate::cl::Move;
use crate::geo2d::{Loop, Point2};
use crate::verify::excess::{traces, RIM_MATCH};
use crate::verify::types::VerifyContext;

/// The loops that `m`'s cone reading leaves to the solid law (#7129).
///
/// A countersink tool that finishes a declared hole to its floor reads
/// each axial move at its cone radius ([`Radius::cone_read`]): at the
/// wall top its cone stands at `r`, and it narrows linearly to its tip.
/// The declaration - mouth `mouth` at the wall top, apex `floor` -
/// implies the cone from `floor` up to `mouth` over the same span. When
/// the gates below hold, the tool's cone stands inside the implied cone
/// (both linear, so their difference is bounded by its ends: `r -
/// mouth <= tol` at the top, and `0` at the floor against a tip no
/// deeper than `floor`), and every loop wholly inside that mouth stands
/// behind the finished cone: material the move was never promised to
/// hold off. The loops that judge stay - the declared rims and every
/// loop outside the mouth.
///
/// The gates, all required:
/// - the move reads at its cone radius ([`Radius::cone_read`]);
/// - the move stands on a declared hole's axis, to `RIM_MATCH`, the
///   same precision a rim's own vertices are read at;
/// - the move's tip reaches no deeper than the declared floor, within
///   `z_tol` of float noise;
/// - the cone radius at the wall top does not pass the declared mouth,
///   within `gouge_tol`, the same budget every reading gets;
/// - the region really draws the declared mouth ([`traces`]): a
///   declaration the region does not trace exempts nothing;
/// - every point of a loop stands inside the mouth: a loop that leaves
///   it is a wall beside the cone and judges as it always did.
pub(super) fn exempt<'a>(cx: &VerifyContext<'a>, radius: &Radius, m: &Move, r: f64, rims: &[&'a Loop]) -> Vec<&'a Loop> {
    if cx.cone_holes.is_empty() || !radius.cone_read(m) {
        return Vec::new();
    }
    let axis = Point2::new(m.from.x, m.from.y);
    let tip = m.from.z.min(m.to.z);
    cx.cone_holes
        .iter()
        .filter(|&&(c, mouth, floor)| {
            (axis.x - c.x).hypot(axis.y - c.y) <= RIM_MATCH && tip + cx.z_tol >= floor && r <= mouth + cx.gouge_tol
        })
        .flat_map(|&(c, mouth, _)| {
            let loops = cx.region.loops();
            // The region really draws the declared mouth: a declaration
            // the region does not trace exempts nothing.
            if !loops.iter().any(|l| traces(l, c, mouth)) {
                return Vec::new();
            }
            loops
                .iter()
                .filter(move |l| {
                    !rims.iter().any(|x| std::ptr::eq(*x, *l))
                        && l.points().iter().all(|p| (p.x - axis.x).hypot(p.y - axis.y) <= mouth + cx.gouge_tol)
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

/// The floor law (b) reads a loop at for this move: a loop the cone
/// reading exempts is never near (`0.0`); a declared rim keeps its
/// plain floor (#1057); every other loop reads the tightened floor
/// (#864). Both membership tests are identity (`std::ptr::eq`): a
/// section's loop that merely equals an exempt region loop by value is
/// not it.
pub(super) fn floor_of(l: &Loop, exempt: &[&Loop], rims: &[&Loop], plain: f64, tight: f64) -> f64 {
    if exempt.iter().any(|x| std::ptr::eq(*x, l)) {
        0.0
    } else if rims.iter().any(|x| std::ptr::eq(*x, l)) {
        plain
    } else {
        tight
    }
}

#[cfg(test)]
mod tests {
    use super::exempt;
    use crate::cl::{Move, MoveKind, Toolpath};
    use crate::geo2d::{Loop, Point2, Region};
    use crate::geometry::Point3;
    use crate::verify::section::radius::Radius;
    use crate::verify::{Cutter, Mode, ToolGeom, VerifyContext};

    /// The wall top, the declared mouth and floor, and the tool's cone
    /// slope (a 90 deg point: `rho = depth`, `z1 = 3`).
    const TOP: f64 = 10.0;
    const MOUTH: f64 = 2.0;
    const FLOOR: f64 = 8.0;
    const TOL: f64 = 0.01;

    fn circle(r: f64, n: usize) -> Loop {
        circle_at(r, n, Point2::new(0.0, 0.0))
    }

    fn circle_at(r: f64, n: usize, at: Point2) -> Loop {
        let pts = (0..n)
            .map(|i| {
                let a = 2.0 * std::f64::consts::PI * (i as f64) / (n as f64);
                Point2::new(at.x + r * a.cos(), at.y + r * a.sin())
            })
            .collect();
        Loop::new(pts).expect("a circle is a simple loop")
    }

    /// One countersink scene: a 90 deg cone tool, the declared mouth and
    /// floor, a region of `loops`, and a feed move from the wall top
    /// down to `tip_z`. Returns the exempted loops read as the radius of
    /// their first point: empty exempts nothing.
    fn exempt_radii(loops: Vec<Loop>, tip_z: f64) -> Vec<f64> {
        let geometry = ToolGeom {
            radius: 3.0,
            nose_radius: 0.0,
            flute_len: 10.0,
            shank_radius: 3.0,
            shank_len: 40.0,
            holder_radius: 10.0,
            holder_len: 60.0,
        };
        let region = Region::new(loops).expect("the circles are simple loops");
        let context = VerifyContext {
            region: &region,
            tool: &geometry,
            cutter: Some(Cutter { tip_angle: 90.0, ..Cutter::flat(&geometry) }),
            mode: Mode::Boundary,
            rim_top_z: Some(TOP),
            gouge_tol: TOL,
            z_tol: TOL,
            rims: &[(Point2::new(0.0, 0.0), MOUTH)],
            cone_holes: &[(Point2::new(0.0, 0.0), MOUTH, FLOOR)],
            ..Default::default()
        };
        let movement = Move::new(MoveKind::Feed, Point3::new(0.0, 0.0, TOP), Point3::new(0.0, 0.0, tip_z), Some(80.0));
        let path = Toolpath { moves: vec![movement], ..Default::default() };
        let radius = Radius::new(&path, &context);
        let rims: Vec<&Loop> = region.loops().iter().filter(|l| context.is_rim(l)).collect();
        exempt(&context, &radius, &path.moves[0], radius.at(&path.moves[0]), &rims)
            .iter()
            .map(|l| l.points()[0].x.hypot(l.points()[0].y))
            .collect()
    }

    /// The same countersink scene at a chosen cutter tip angle, with
    /// the loops given: what the move reads (the cone reading active,
    /// the radius at the wall top) and the exempted loops read as the
    /// radius of their first point.
    fn scene(loops: Vec<Loop>, tip_angle: f64, tip_z: f64) -> (bool, f64, Vec<f64>) {
        let geometry = ToolGeom {
            radius: 3.0,
            nose_radius: 0.0,
            flute_len: 10.0,
            shank_radius: 3.0,
            shank_len: 40.0,
            holder_radius: 10.0,
            holder_len: 60.0,
        };
        let region = Region::new(loops).expect("the circles are simple loops");
        let context = VerifyContext {
            region: &region,
            tool: &geometry,
            cutter: Some(Cutter { tip_angle, ..Cutter::flat(&geometry) }),
            mode: Mode::Boundary,
            rim_top_z: Some(TOP),
            gouge_tol: TOL,
            z_tol: TOL,
            rims: &[(Point2::new(0.0, 0.0), MOUTH)],
            cone_holes: &[(Point2::new(0.0, 0.0), MOUTH, FLOOR)],
            ..Default::default()
        };
        let movement = Move::new(MoveKind::Feed, Point3::new(0.0, 0.0, TOP), Point3::new(0.0, 0.0, tip_z), Some(80.0));
        let path = Toolpath { moves: vec![movement], ..Default::default() };
        let radius = Radius::new(&path, &context);
        let reading = (radius.cone_read(&path.moves[0]), radius.at(&path.moves[0]));
        let rims: Vec<&Loop> = region.loops().iter().filter(|l| context.is_rim(l)).collect();
        let exempted = exempt(&context, &radius, &path.moves[0], reading.1, &rims)
            .iter()
            .map(|l| l.points()[0].x.hypot(l.points()[0].y))
            .collect();
        (reading.0, reading.1, exempted)
    }

    #[test]
    fn a_traced_mouth_exempts_the_loops_behind_the_cone() {
        // The declared 2.0 mouth is drawn; the 1.0 bore loop stands
        // wholly behind the finished cone and is the one exempted.
        let radii = exempt_radii(vec![circle(MOUTH, 32), circle(1.0, 32)], FLOOR);
        assert_eq!(radii.len(), 1, "the bore loop behind the cone is exempted, the rim stays");
        assert!((radii[0] - 1.0).abs() <= 2e-6, "the exempted loop is the bore, not the declared rim");
    }

    #[test]
    fn a_mouth_the_region_does_not_trace_exempts_nothing() {
        // The declaration promises a 2.0 mouth; the region draws only
        // the 1.0 bore. A declaration the region does not trace exempts
        // nothing, however honest its numbers are.
        assert!(exempt_radii(vec![circle(1.0, 32)], FLOOR).is_empty());
    }

    #[test]
    fn a_move_past_the_mouth_exempts_nothing() {
        // Depth 2.5 reads a cone radius of 2.5 at the wall top: past the
        // declared mouth plus its tolerance, while the move still reads
        // at its cone radius. The loops judge as they always did.
        let geometry = ToolGeom {
            radius: 3.0,
            nose_radius: 0.0,
            flute_len: 10.0,
            shank_radius: 3.0,
            shank_len: 40.0,
            holder_radius: 10.0,
            holder_len: 60.0,
        };
        let region = Region::new(vec![circle(MOUTH, 32), circle(1.0, 32)]).expect("the circles are simple loops");
        let context = VerifyContext {
            region: &region,
            tool: &geometry,
            cutter: Some(Cutter { tip_angle: 90.0, ..Cutter::flat(&geometry) }),
            mode: Mode::Boundary,
            rim_top_z: Some(TOP),
            gouge_tol: TOL,
            z_tol: TOL,
            rims: &[(Point2::new(0.0, 0.0), MOUTH)],
            cone_holes: &[(Point2::new(0.0, 0.0), MOUTH, FLOOR)],
            ..Default::default()
        };
        let movement = Move::new(MoveKind::Feed, Point3::new(0.0, 0.0, TOP), Point3::new(0.0, 0.0, TOP - 2.5), Some(80.0));
        let path = Toolpath { moves: vec![movement], ..Default::default() };
        let radius = Radius::new(&path, &context);
        assert!(radius.cone_read(&path.moves[0]), "the move still reads at its cone radius");
        let rims: Vec<&Loop> = region.loops().iter().filter(|l| context.is_rim(l)).collect();
        assert!(exempt(&context, &radius, &path.moves[0], radius.at(&path.moves[0]), &rims).is_empty());
    }

    #[test]
    fn a_wide_cone_at_the_floor_exempts_nothing() {
        // Review SHOULD-FIX 1: the radius gate alone. A 100 deg point
        // reads rho = tan(50 deg) * depth, so at the declared floor
        // (depth 2.0; the tip gate holds at 8.0 + tol >= 8.0) its cone
        // stands at 2.384 - past the declared mouth 2.0 plus its
        // tolerance. Deleting `r <= mouth + gouge_tol` would exempt the
        // bore loop here; only this gate refuses the move.
        let (read, r, exempted) = scene(vec![circle(MOUTH, 32), circle(1.0, 32)], 100.0, FLOOR);
        assert!(read, "the move reads at its cone radius");
        assert!(r > MOUTH + TOL, "the cone radius at the wall top passes the mouth: {r}");
        assert!(exempted.is_empty(), "the radius gate alone refuses this move");
    }

    #[test]
    fn a_narrow_cone_below_the_floor_exempts_nothing() {
        // Review SHOULD-FIX 1: the depth gate alone. An 80 deg point
        // reads rho = tan(40 deg) * depth, so at Z 7.9 (depth 2.1) its
        // cone stands at 1.762 - within the declared mouth - but its
        // tip stands below the declared floor 8.0, past z_tol: its cone
        // would cut the countersink surface itself. Deleting
        // `tip + z_tol >= floor` would exempt the bore loop here; only
        // this gate refuses the move.
        let tip_z = FLOOR - 0.1;
        let (read, r, exempted) = scene(vec![circle(MOUTH, 32), circle(1.0, 32)], 80.0, tip_z);
        assert!(read, "the move reads at its cone radius");
        assert!(r <= MOUTH + TOL, "the cone radius at the wall top is within the mouth: {r}");
        assert!(tip_z + TOL < FLOOR, "the tip stands below the floor, past z_tol");
        assert!(exempted.is_empty(), "the depth gate alone refuses this move");
    }

    #[test]
    fn an_extra_loop_outside_the_mouth_stays_judged_beside_the_cone() {
        // Review SHOULD-FIX 2: the wholly-inside clause alone. The move
        // reaches a depth the cone reaches (tip at the floor, the mouth
        // traced) and the 1.0 bore behind the finished cone is exempt -
        // but an extra loop standing outside the mouth is a wall beside
        // the cone and judges as it always did. Deleting
        // `all(points <= mouth + gouge_tol)` would exempt it too. A
        // loop wholly inside the mouth cannot be pinned as judged: it
        // stands behind the finished cone by design, and a loop that
        // straddles the mouth circle would cross the rim loop, which the
        // region fuses.
        let loops = vec![circle(MOUTH, 32), circle(1.0, 32), circle_at(0.8, 32, Point2::new(4.0, 0.0))];
        let (read, _, exempted) = scene(loops, 90.0, FLOOR);
        assert!(read, "the move reads at its cone radius");
        assert_eq!(exempted.len(), 1, "only the bore behind the cone is exempt; the loop outside the mouth judges");
        assert!((exempted[0] - 1.0).abs() <= 2e-6, "the exempted loop is the bore: {}", exempted[0]);
    }
}