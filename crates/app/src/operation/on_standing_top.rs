//! #9272: a first rapid at the exact height of the stock that an earlier setup
//! left standing. The laws hold a start that is under a top. A start on that
//! top slides on the stock, and the posted number is rounded, so it can go
//! under it.
//!
//! The same laws run a second time, on the standing stock alone and with the
//! start as low as the posted number can put it. The setup's own stock and the
//! steel are judged as before.
//!
//! #9330: the stock that a setup takes from the one before it is standing stock
//! too, with or without a block of its own in the chain. It is read in addition
//! to the other stock, because it can be higher.
//!
//! #9329: a rotary kind can start under the bar, where a lower Z is farther out
//! along the tool axis. Its laws read the start lowered along that axis first.
//!
//! Provenance: our own reading of the shop rule "never traverse through uncut
//! stock"; no vendor material consulted.

use crate::cl::{Move, TiltedFrame, Toolpath};
use crate::geometry::Point3;
use crate::verify::{POSTED_ROUNDING, Warning};

use super::OpParams;
use super::carried_top::Carried;
use super::first_traverse::{self, Over, Turned};
use super::first_traverse_posed::{self, Posed};

/// Adds the finding of a start on the standing stock or on the stock that is
/// `carried` in to `warns`. A first traverse that is held already has its
/// finding, so nothing is added to it. `path`, `over` and `posed` are the inputs
/// of the two laws before this one.
pub(super) fn judge(
    path: &Toolpath,
    params: &OpParams,
    mill: bool,
    frame: Option<&TiltedFrame>,
    laws: (&Over<'_>, &Posed<'_>),
    (standing, carried): (&[Point3], &Carried<'_>),
    warns: &mut Vec<Warning>,
) {
    if warns.iter().any(|w| matches!(w, Warning::FirstTraverseLow { .. })) {
        return;
    }
    let Some(first) = path.moves.first() else { return };
    let with = |carried: Vec<Point3>| {
        let stock: Vec<Point3> = standing.iter().copied().chain(carried).collect();
        on(first, params, mill, frame, laws, &stock)
    };
    // No cut makes a block higher: with no finding on the uncut block, there is
    // none on what is left of it, and the cuts are not simulated.
    let uncut = carried.uncut();
    if !with(uncut.corners()).is_empty() {
        warns.extend(with(carried.left(&uncut)));
    }
}

/// The findings of the `first` move, with its start lower by the rounding, on
/// `standing` alone.
fn on(
    first: &Move,
    params: &OpParams,
    mill: bool,
    frame: Option<&TiltedFrame>,
    (over, posed): (&Over<'_>, &Posed<'_>),
    standing: &[Point3],
) -> Vec<Warning> {
    if standing.is_empty() {
        return Vec::new();
    }
    let height = |p: &Point3| frame.map_or(p.z, |f| f.z_local(*p));
    let clearance = over.clearance - POSTED_ROUNDING;
    let over = Over {
        stock_top: standing.iter().map(height).fold(f64::NEG_INFINITY, f64::max),
        fixtures: &[],
        names: &[],
        rotaries: over.rotaries,
        z_stroke: over.z_stroke,
        turned: over.turned.map(|t| Turned { axis: t.axis, rides: standing, turning: &[], fixed: &[] }),
        clearance,
    };
    let posed = Posed { turn: posed.turn, rides: standing, fixtures: &[], names: &[], clearance, rotaries: posed.rotaries };
    let mut found = Vec::new();
    // The second read stays for a rotary kind: the tip law reads Z, and a start
    // with no tool axis, or beside a vertical rotary, is lower in Z only.
    let along = over.turned.as_ref().and_then(|_| lower_along_axis(first));
    for start in along.into_iter().chain([lower_in_z(first)]) {
        let path = Toolpath::new(vec![start]);
        // Its note is about the machine table, which this read does not have.
        let _ = first_traverse::judge(&path, params, mill, frame, &over, &mut found);
        first_traverse_posed::judge(&path, params, frame, &posed, &mut found);
        if !found.is_empty() {
            break; // one start has one finding
        }
    }
    for w in &mut found {
        // The finding names the height that the user set.
        if let Warning::FirstTraverseLow { height_mm, .. } = w {
            *height_mm += POSTED_ROUNDING;
        }
    }
    found
}

/// `first` with its start lower by the rounding along its tool axis. `None` for
/// a move that states no axis.
fn lower_along_axis(first: &Move) -> Option<Move> {
    let [x, y, z] = first.axis?;
    let from = Point3::new(first.from.x - x * POSTED_ROUNDING, first.from.y - y * POSTED_ROUNDING, first.from.z - z * POSTED_ROUNDING);
    Some(Move { from, ..*first })
}

/// The same, and never less than the rounding lower in Z.
fn lower_in_z(first: &Move) -> Move {
    let mut m = lower_along_axis(first).unwrap_or(*first);
    m.from.z = m.from.z.min(first.from.z - POSTED_ROUNDING);
    m
}

#[cfg(test)]
mod tests {
    use super::super::Height;
    use super::*;
    use crate::cl::MoveKind;
    use crate::machine::AxisLimits;
    use crate::verify::RotaryAxis;

    const TOP: f64 = 20.0;

    /// The findings of a rotary start at `from`, over standing stock whose top is
    /// [`TOP`] at each angle of the work about `dir`. The clearance is far under it.
    fn found(from: Point3, axis: Option<[f64; 3]>, dir: [f64; 3], rotaries: Option<&[AxisLimits]>) -> Vec<Warning> {
        let params = OpParams::RotaryContour {
            pass_lead: Default::default(), tolerance: 0.05, chord_tolerance: None, clearance_z: Height::fixed(5.0), retract_z: None,
            top_z: Height::fixed(6.0), bottom_z: Height::fixed(-8.0), clearance_r: None, retract_r: None, top_r: None, bottom_r: None,
            feed: 500.0, plunge_feed: 100.0, climb: true, lead_deg: 0.0, lag_deg: 0.0, max_tilt_deg: 60.0, stated_axis: None,
            picks: Default::default(),
        };
        let standing = [Point3::new(0.0, 0.0, TOP)];
        let turned = Turned { axis: RotaryAxis { origin: Point3::new(0.0, 0.0, 0.0), dir }, rides: &[], turning: &[], fixed: &[] };
        let over = Over { stock_top: TOP, fixtures: &[], names: &[], rotaries, z_stroke: None, turned: Some(turned), clearance: 5.0 };
        let posed = Posed { turn: None, rides: &[], fixtures: &[], names: &[], clearance: 5.0, rotaries };
        let mut b = crate::cl::PathBuilder::new(from);
        b.push(MoveKind::Rapid, Point3::new(0.0, 0.0, 6.0), None);
        let mut path = b.finish();
        path.moves[0].axis = axis;
        on(&path.moves[0], &params, true, None, (&over, &posed), &standing)
    }

    /// #9329: at each angle of the first tool axis a start in the rounding is held,
    /// with one finding that has the height that the user set. The step that the
    /// text asks for is free. (Between the two, the read in Z holds a leaned tool
    /// a little longer.)
    #[test]
    fn a_rotary_start_on_the_top_is_held_at_each_angle_of_its_tool() {
        for deg in [0.0, 41.0, 90.0, 110.0, 120.0, 129.0, 150.0, 180.0_f64] {
            let (s, c) = deg.to_radians().sin_cos();
            for (over, held) in [(0.0, true), (0.001, true), (0.0019, true), (0.01, false)] {
                let r = TOP + over;
                let start = Point3::new(3.0, r * s, r * c);
                let table = [AxisLimits { name: "A".into(), rotary: true, axis: Some([1.0, 0.0, 0.0]), turns_part: Some(true), ..Default::default() }];
                let swept = found(start, Some([0.0, s, c]), [1.0, 0.0, 0.0], Some(&table));
                match swept[..] {
                    [Warning::FirstTraverseLow { height_mm, top_mm, fixture: false, .. }] if held => {
                        assert!((height_mm - r).abs() < 1e-9 && (top_mm - TOP).abs() < 1e-9, "{deg} deg, {over} over: {swept:?}");
                    }
                    [] if !held => {}
                    _ => panic!("{deg} deg, {over} over: {swept:?}"),
                }
                // Without a machine the tip law reads a low start too: one finding.
                let any = found(start, Some([0.0, s, c]), [1.0, 0.0, 0.0], None);
                assert!(!held || any.len() == 1, "{deg} deg, {over} over, no machine: {any:?}");
            }
        }
    }

    /// The starts that are lower in Z only: a machine whose head alone tilts, a
    /// move with no tool axis, and a tool on its side beside a vertical rotary.
    #[test]
    fn a_rotary_start_that_is_read_in_z_is_still_held() {
        let head = [AxisLimits { name: "B".into(), rotary: true, axis: Some([0.0, 1.0, 0.0]), turns_part: Some(false), ..Default::default() }];
        let (s, c) = 60.0_f64.to_radians().sin_cos();
        for (over, held) in [(0.0, true), (0.0013, true), (0.01, false)] {
            let from = Point3::new(3.0, 0.0, TOP + over);
            let rows = [
                ("a head that tilts", found(from, Some([s, 0.0, c]), [1.0, 0.0, 0.0], Some(&head))),
                ("no tool axis", found(from, None, [1.0, 0.0, 0.0], None)),
                ("a vertical rotary", found(from, Some([1.0, 0.0, 0.0]), [0.0, 0.0, 1.0], None)),
            ];
            for (row, warns) in rows {
                assert_eq!(warns.len(), usize::from(held), "{row}, {over} over the top: {warns:?}");
            }
        }
    }
}
