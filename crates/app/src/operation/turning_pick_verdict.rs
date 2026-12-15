//! Name the turning pick whose incoming or outgoing moves hit stock or steel.
//! Provenance: the document's existing tool and workholding verdicts.

use std::borrow::Cow;

use crate::cl::{MoveKind, Toolpath};
use crate::geometry::Triangle;
use crate::path_picks::PickRole;
use crate::turning::profile::Frame;
use crate::verify::Warning;

use super::OpParams;

fn axial(path: &Toolpath, i: usize, f: &Frame) -> bool {
    let m = &path.moves[i];
    let (s0, r0) = f.sr(m.from);
    let (s1, r1) = f.sr(m.to);
    (r0 - r1).abs() <= 1e-9 && (s0 - s1).abs() > 1e-9
}

/// A split of a native rapid must clear exactly as that rapid did and gets
/// no credit for removing stock. The selected exit always comes from the
/// native retract, radial or axial. On entry only the centred axial feed is
/// a split rapid; the radial plunge cuts, as do the native wall feeds.
pub(super) fn boring_rapids<'a>(params: &OpParams, path: &'a Toolpath, f: &Frame) -> Cow<'a, Toolpath> {
    let mut proof = Cow::Borrowed(path);
    let OpParams::BoringTurning { picks, .. } = params else {
        return proof;
    };
    for role in [PickRole::Start, PickRole::Exit] {
        if picks.first(role).is_none() {
            continue;
        }
        let mut moves = path.moves.iter();
        let i = match role {
            PickRole::Start => moves.position(|m| m.kind == MoveKind::Feed),
            PickRole::Exit => moves.rposition(|m| m.kind == MoveKind::Feed),
        };
        if let Some(i) = i.filter(|&i| {
            let m = path.moves[i];
            role == PickRole::Exit || (f.sr(m.from).1 - f.sr(m.to).1).abs() <= 1e-9
        }) {
            proof.to_mut().moves[i].kind = MoveKind::Rapid;
        }
    }
    proof
}

pub(super) fn picks(params: &OpParams) -> Option<&crate::path_picks::PathPicks> {
    match params {
        OpParams::Part { picks, .. } | OpParams::FormTurning { picks, .. } | OpParams::BoringTurning { picks, .. }
            if !picks.is_empty() =>
        {
            Some(picks)
        }
        _ => None,
    }
}

/// Inclusive boundaries of the selected approach and withdrawal in the
/// final move list. Native intermediate cuts keep their original verdict.
pub(crate) struct Links {
    start_end: Option<usize>,
    exit_begin: Option<usize>,
}

impl Links {
    pub(super) fn of(params: &OpParams, path: &Toolpath, frame: &Frame) -> Option<Self> {
        let picks = picks(params)?;
        let first = path.moves.iter().position(|m| m.kind == MoveKind::Feed)?;
        let last = path.moves.iter().rposition(|m| m.kind == MoveKind::Feed)?;
        let exterior = !matches!(params, OpParams::BoringTurning { .. });
        let start_end = (!picks.start.is_empty()).then(|| first + usize::from(exterior && axial(path, first, frame)));
        let exit_begin = (!picks.exit.is_empty()).then(|| last.saturating_sub(usize::from(axial(path, last, frame))));
        Some(Self { start_end, exit_begin })
    }

    pub(crate) fn role(&self, at: usize) -> Option<PickRole> {
        if self.start_end.is_some_and(|end| at <= end) {
            Some(PickRole::Start)
        } else if self.exit_begin.is_some_and(|begin| at >= begin) {
            Some(PickRole::Exit)
        } else {
            None
        }
    }
}

pub(crate) fn fixture_pick_links(
    world: &flecs_ecs::prelude::World,
    op: &crate::schema::Operation,
    path: &Toolpath,
) -> Option<Links> {
    picks(&op.params)?;
    let part = super::material_of(world, op.setup.as_deref(), &op.src).ok()?;
    Links::of(&op.params, path, &Frame::about(&part.facets).ok()?)
}

pub(super) fn refusal(params: &OpParams, path: &Toolpath, warnings: &[Warning], part: &[Triangle]) -> Option<String> {
    if warnings.is_empty() || picks(params).is_none() {
        return None;
    }
    let frame = Frame::about(part).ok()?;
    let links = Links::of(params, path, &frame)?;
    for warning in warnings {
        // Ignore finish measurements and whole-operation warnings even when
        // they use the first cut as their reporting location.
        match warning {
            Warning::RapidInStock { .. }
            | Warning::RapidInPart { .. }
            | Warning::Gouge { .. }
            | Warning::ShankHit { .. }
            | Warning::ShankEnclosure { .. }
            | Warning::SweepHit { .. }
            | Warning::FixtureHit { .. }
            | Warning::HolderHit { .. }
            | Warning::AvoidHit { .. } => {}
            _ => continue,
        }
        if let Some(role) = crate::warned_moves::first_move(warning).and_then(|i| links.role(i)) {
            return Some(format!(
                "{}: the {} point has no clear tool path: {warning}",
                params.kind().info().label,
                role.word()
            ));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::refusal;
    use crate::cl::{MoveKind, PathBuilder};
    use crate::geometry::{Point3, Triangle};
    use crate::operation::{Height, OpParams};
    use crate::path_picks::{PathPick, PathPicks, PickRole};
    use crate::turning::profile::Frame;
    use crate::verify::Warning;

    /// A 32-gon bar of radius 10 about Z, from -50 to 50.
    fn bar() -> Vec<Triangle> {
        let v = |j: usize, z: f64| {
            let th = std::f64::consts::TAU * j as f64 / 32.0;
            Point3::new(10.0 * th.cos(), 10.0 * th.sin(), z)
        };
        let mut f = Vec::new();
        for j in 0..32 {
            let (a, b, c, d) = (v(j, -50.0), v(j + 1, -50.0), v(j, 50.0), v(j + 1, 50.0));
            f.extend([Triangle::new(a, b, d), Triangle::new(a, d, c)]);
            f.extend([Triangle::new(Point3::new(0.0, 0.0, -50.0), b, a), Triangle::new(Point3::new(0.0, 0.0, 50.0), c, d)]);
        }
        f
    }

    /// #5645 review: a shank enclosure on a picked link is a finding of
    /// the body, and it refuses the pick by name as a shank hit does. On
    /// a native cut between the links it names no pick.
    #[test]
    fn a_shank_enclosure_on_a_picked_link_refuses_the_pick_by_name() {
        let part = bar();
        let f = Frame::about(&part).expect("a bar has an axis");
        let mut picks = PathPicks::default();
        let point = |r, z| PathPick { xy: crate::geo2d::Point2::new(r, 0.0), z: Some(z) };
        picks.start.push(point(5.0, -10.0));
        picks.exit.push(point(5.1, 40.0));
        let params = OpParams::BoringTurning {
            tolerance: 0.05, clearance_z: Height::fixed(60.0), top_z: Height::fixed(40.0),
            bottom_z: Height::fixed(-10.0), feed: 120.0, plunge_feed: 40.0, picks,
        };
        let p = |r, z| f.point(r, f.station_of(z));
        let mut b = PathBuilder::new(p(4.8, -10.0));
        b.push(MoveKind::Rapid, p(5.0, -10.0), None);
        b.push(MoveKind::Feed, p(5.6, -10.0), Some(40.0));
        b.push(MoveKind::Feed, p(5.6, 40.0), Some(120.0));
        b.push(MoveKind::Feed, p(5.1, 40.0), Some(120.0));
        b.push(MoveKind::Rapid, p(4.8, 40.0), None);
        let path = b.finish();
        let enclosed = |at| refusal(&params, &path, &[Warning::ShankEnclosure { at, part: false, over_mm: 0.4 }], &part);
        let (start, exit) = (enclosed(1).expect("the start link"), enclosed(3).expect("the exit link"));
        for (why, role) in [(&start, PickRole::Start), (&exit, PickRole::Exit)] {
            assert!(why.contains(&format!("the {} point has no clear tool path", role.word())), "{why}");
        }
        assert!(enclosed(2).is_none(), "the native wall cut is no picked link");
    }
}
