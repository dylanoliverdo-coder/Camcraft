//! #8648: the rapids beside the tabbed levels of a 2D Contour rise over the
//! stock as the last change of the path: after the links over the fixtures and
//! over the "Do not touch" items, and before the verification. So the routes,
//! the heights and the notes of these links are those of the path without the
//! lift, and no later step moves a raised rapid.
//!
//! A rapid rises only where the tool is clear with at least the margins of each
//! later check: the verification, the later links over the items and the checks of
//! the post. Where one of them hits, or the steel cannot be read, the rapid stays
//! and a note says so.
//!
//! Provenance: our own order of the laws of this program; no vendor material consulted.

use camcraft_tools::holder_profile::HolderStack;

use crate::cl::{Move, TiltedFrame, Toolpath};
use crate::fixture::MeshedFixture;
use crate::geometry::Point3;
use crate::machine::AxisLimits;
use crate::machining2d::{ARC_FIT_TOL, TAB_LIFT_LEFT, TabLift};
use crate::tools::ToolGeom;
use crate::verify::{AVOID_PAD, AVOID_VERIFY_TOL, AvoidSpec, Cutter, Workholding};

use super::OpParams;
use super::first_traverse_posed::turns_work;

/// The most copies that are judged one by one. With more, no rapid rises (as before #8648).
pub(super) const MOST_PLACES: usize = 256;
/// Two places nearer than this (mm) are one.
const SAME: f64 = 1e-6;
/// The note of a path that has more copies than [`MOST_PLACES`].
pub(super) const TOO_MANY_PLACES: &str = "tabs: this path is cut at more than 256 places, which are not judged one by one - no rapid beside a tabbed level is raised, and each stays at its own plane";

/// What a raised rapid is judged with.
pub(super) struct Judge<'a> {
    pub tool: (&'a ToolGeom, &'a HolderStack),
    /// The fixtures and the steel of the machine, as the post reads them.
    pub wh: Workholding<'a>,
    /// Radius and length of the spindle housing, over the holder.
    pub spindle: Option<(f64, f64)>,
    pub meshes: &'a [MeshedFixture],
    /// A fixture, or the way that the machine turns the work, cannot be read here.
    pub unread: bool,
    /// The protected items, in the frame of the path.
    pub avoid: Option<&'a AvoidSpec>,
    /// The frame of the path; `None`: the world.
    pub frame: Option<&'a TiltedFrame>,
    /// The shift of each place where the program cuts the path, in the world.
    pub places: Vec<[f64; 3]>,
    /// How far the control may leave the path (#5773). It counts also with the
    /// option off: a later change of the post options does not make the path again.
    pub swell: f64,
}

/// Does an axis of the machine turn the work of a path of `params`? The steel that
/// stands is then not where the frame of the part has it, and no law reads a single
/// such axis that way (#1973 reads a nested pair, in the post only). So no rapid of
/// such a path rises, also with no steel yet: a fixture is no part of the stamp.
pub(super) fn turned(params: &OpParams, axes: &[AxisLimits]) -> bool {
    turns_work(params) && axes.iter().any(|a| a.rotary && a.turns_part != Some(false))
}

/// The protected items as a raised rapid must clear them.
struct Items {
    /// The tool, with the gap of the links over the items: no later link moves the rapid.
    tool: AvoidSpec,
    /// The spindle housing as a cylinder of its own, and its height over the tip.
    housing: Option<(AvoidSpec, f64)>,
}

impl Judge<'_> {
    fn items(&self) -> Option<Items> {
        let spec = self.avoid.filter(|spec| !spec.is_empty())?;
        let tool = AvoidSpec { clearance: spec.clearance + AVOID_PAD + self.swell, ..spec.clone() };
        let housing = self.spindle.map(|(radius, flute_len)| {
            let one = ToolGeom { radius, nose_radius: 0.0, flute_len, shank_radius: 0.0, shank_len: 0.0, holder_radius: 0.0, holder_len: 0.0 };
            (AvoidSpec { cutter: Cutter::flat(&one), ..tool.clone() }, self.tool.1.top)
        });
        Some(Items { tool, housing })
    }

    /// Does the tool hit something on these rapids? Also where the work is cancelled, and where
    /// there are more copies than [`MOST_PLACES`]: nothing is judged then, and the rapid stays low.
    fn hits(&self, moves: &[Move], items: Option<&Items>) -> bool {
        if self.places.len() > MOST_PLACES {
            return true;
        }
        let own = Toolpath::new(moves.to_vec());
        let world = self.frame.map_or_else(|| own.clone(), |f| f.world_path(&own, ARC_FIT_TOL));
        let near = |spec: &AvoidSpec, by: Point3, up: f64| spec.hits_named(&moved(&own, by, up), AVOID_VERIFY_TOL).map_or(true, |hits| !hits.is_empty());
        // The own place is read first, also where it is off: a later step reads that place, and would
        // lay a link there. A copy at the own place is the same place, and is judged once.
        let (here, copies) = ([0.0; 3], self.places.iter().filter(|c| c.iter().any(|v| v.abs() > SAME)));
        self.unread
            || std::iter::once(&here).chain(copies).any(|&[x, y, z]| {
                camcraft_motion::cancel::check_inner().is_err() || {
                    let by = Point3::new(x, y, z);
                    !crate::fixture_struck::swollen_hits(&moved(&world, by, 0.0), self.tool, &self.wh, self.spindle, self.meshes, self.swell).is_empty()
                        || items.is_some_and(|items| {
                            // The items stand in the frame of the path, and there the tool is upright.
                            let by = self.frame.map_or(by, |f| f.dir_to_local(by));
                            near(&items.tool, by, 0.0) || items.housing.as_ref().is_some_and(|(spec, up)| near(spec, by, *up))
                        })
                }
            })
    }
}

/// The path shifted by `by` and then up by `up`.
fn moved(path: &Toolpath, by: Point3, up: f64) -> Toolpath {
    let to = |p: Point3| Point3::new(p.x + by.x, p.y + by.y, p.z + by.z + up);
    Toolpath::new(path.moves.iter().map(|m| Move { from: to(m.from), to: to(m.to), ..*m }).collect())
}

/// `path` with its rapids beside the tabbed levels raised.
pub(super) fn last(mut path: Toolpath, lift: TabLift, judge: &Judge<'_>, z_ceiling: Option<f64>) -> Toolpath {
    let items = judge.items();
    if let Some(spec) = judge.avoid.filter(|_| judge.frame.is_none()) {
        // The links over the items come first. The verification lays them once
        // more on the same rapids, and says then what it could not lay.
        let said = path.notes.len();
        let _ = super::avoid::route_links(&mut path, spec, z_ceiling);
        path.notes.truncate(said);
    }
    let had_left = path.notes.iter().any(|n| n == TAB_LIFT_LEFT);
    let raised = lift.raise(&mut path, |moves| judge.hits(moves, items.as_ref()));
    // Only where the limit kept a rapid low: with more copies than the limit each rapid that could rise stays, and `raise` says so.
    if judge.places.len() > MOST_PLACES && !had_left && path.notes.iter().any(|n| n == TAB_LIFT_LEFT) {
        path.notes.push(TOO_MANY_PLACES.into());
    }
    // The note of a link over a fixture names the height of that link.
    if raised > 0 && path.notes.iter().any(|n| n.starts_with("fixture: ") && n.contains("raised over the workholding")) {
        path.notes.push(format!("tabs: {raised} rapid(s) beside the tabbed levels cross at Z {:.3}, over the stock", lift.plane()));
    }
    path
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::operation::{OpType, Tilt, seed_params};

    /// An axis that turns the work, alone or not, and a posed path.
    #[test]
    fn a_posed_path_on_an_axis_that_turns_the_work_is_not_read() {
        let flat = seed_params(OpType::Contour.ordinal());
        let mut posed = flat.clone();
        if let OpParams::Contour { tilt, .. } = &mut posed {
            *tilt = Some(Tilt { basis_version: 1, a_deg: 90.0, b_deg: 0.0, origin: [0.0; 3] });
        }
        let axis = |rotary, turns| AxisLimits { rotary, turns_part: turns, ..Default::default() };
        for (axes, turns) in [(vec![axis(true, Some(true))], true), (vec![axis(true, None)], true), (vec![axis(false, None), axis(true, Some(false))], false), (vec![], false)] {
            assert_eq!(turned(&posed, &axes), turns, "{axes:?}");
            assert!(!turned(&flat, &axes));
        }
    }

    /// A judge with no steel and no items: a rapid is free everywhere, so only the loop is read.
    /// Each stop check is one cancel point: one for each distinct place, the own place once.
    #[test]
    fn a_judge_reads_each_place_once_checks_the_stop_and_has_a_limit() {
        use crate::cl::MoveKind;
        use camcraft_motion::cancel;
        use std::sync::{Arc, atomic::AtomicBool};
        let geom = ToolGeom { radius: 2.0, nose_radius: 0.0, flute_len: 10.0, shank_radius: 2.0, shank_len: 5.0, holder_radius: 10.0, holder_len: 20.0 };
        let holder = HolderStack::cylinder(&geom);
        let wh = Workholding { turning: &[], fixed: &[], axis: None, a_turn_short: false, chain: None };
        let judge = |places: Vec<[f64; 3]>| Judge { tool: (&geom, &holder), wh, spindle: None, meshes: &[], unread: false, avoid: None, frame: None, places, swell: 0.005 };
        let rapid = [Move::new(MoveKind::Rapid, Point3::new(-30.0, 0.0, 22.0), Point3::new(30.0, 0.0, 22.0), None)];
        let points = |places: Vec<[f64; 3]>| {
            let before = cancel::inner_points_reached();
            assert!(!judge(places).hits(&rapid, None), "nothing stands in the way");
            cancel::inner_points_reached().wrapping_sub(before)
        };
        assert_eq!(points(vec![]), 1, "the own place alone");
        assert_eq!(points(vec![[0.0; 3]]), 1, "copy 1 at the own place is the own place");
        assert_eq!(points(vec![[0.0; 3], [400.0, 0.0, 0.0]]), 2, "the own place once, and copy 2");
        assert_eq!(points(vec![[400.0, 0.0, 0.0]]), 2, "copy 1 off: the own place is read too");
        let many = |n: usize| (1..=n).map(|i| [i as f64 * 400.0, 0.0, 0.0]).collect::<Vec<_>>();
        assert_eq!(points(many(MOST_PLACES)), MOST_PLACES as u64 + 1, "256 copies are judged one by one");
        let before = cancel::inner_points_reached();
        assert!(judge(many(MOST_PLACES + 1)).hits(&rapid, None), "more than 256: the rapid stays low");
        assert_eq!(cancel::inner_points_reached(), before, "and nothing is judged");
        let _stop = cancel::Scope::install(Arc::new(AtomicBool::new(true)));
        assert!(judge(vec![[400.0, 0.0, 0.0]]).hits(&rapid, None), "a stopped job raises nothing");
    }
}
