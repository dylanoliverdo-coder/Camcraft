//! Turning pick links against the setup's fixtures and chuck.
//! Provenance: the existing lathe insert footprints, bore spans and continuous holder/steel intersection law.

use camcraft_tools::lathe_holder::Reach;

use crate::cl::{MoveKind, Toolpath};
use crate::fixture::FixtureBox;
use crate::geometry::Triangle;
use crate::tools::{Tool, ToolKind};
use crate::turning::profile::Frame;
use crate::verify::{FixturePart, Warning};

use super::OpParams;
use super::turning_holder_steel::{meets, read};
use super::turning_pick_verdict::{Links, picks};
use super::turning_rapids::SignedMeridian;

/// A conservative box around the full cutting profile in the tool frame.
/// On a boring bar the head and the shank also extend up the bore from
/// the nose. The holder, if modelled, has its own independent steel check.
fn tool_bands(tool: &Tool) -> Result<Vec<(f64, f64, Reach, FixturePart)>, String> {
    let profile = crate::stock_sim::lathe::profile_of(tool).ok_or("no turning tool profile")?;
    let (outline, round) = profile.swept_outline(0.0, 0.0, 0.0, 0.0).map_err(|e| e.to_string())?;
    let span = |axis: usize| {
        outline.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| {
            (lo.min(p[axis] - round), hi.max(p[axis] + round))
        })
    };
    let reach = |(x_lo, x_hi), half| Reach {
        x_lo,
        x_hi,
        y_lo: 0.0,
        y_hi: half,
    };
    let (lo, hi) = span(1);
    let lateral = if tool.kind == ToolKind::Bore {
        tool.nose_radius
    } else {
        tool.diameter.max(tool.width) * 0.5
    };
    let mut bands = vec![(lo, hi, reach(span(0), lateral), FixturePart::Flute)];
    if tool.kind == ToolKind::Bore {
        let [head, shank] = crate::turning::bar_spans(tool.diameter, tool.shank_d);
        bands.push((
            0.0,
            tool.flute_len,
            reach(head, tool.diameter * 0.5),
            FixturePart::Flute,
        ));
        bands.push((
            tool.flute_len,
            tool.flute_len + tool.shank_len,
            reach(shank, tool.shank_d * 0.5),
            FixturePart::Shank,
        ));
    }
    Ok(bands)
}

pub(super) fn hits(
    params: &OpParams,
    path: &Toolpath,
    part: &[Triangle],
    tool: &Tool,
    (turning, fixed): (&[FixtureBox], &[FixtureBox]),
) -> Result<Vec<Warning>, String> {
    if (turning.is_empty() && fixed.is_empty()) || picks(params).is_none() {
        return Ok(Vec::new());
    }
    let frame = Frame::about(part).map_err(|e| e.to_string())?;
    let links = Links::of(params, path, &frame).ok_or("no turning pick path to check against the fixtures")?;
    let sm = SignedMeridian::of(&frame, path);
    let boxes = turning
        .iter()
        .map(|b| (b, true))
        .chain(fixed.iter().map(|b| (b, false)));
    let steel = boxes
        .map(|(b, turns)| {
            read(&sm, b, turns, super::GOUGE_TOL, 1.0)
                .map(|st| (st, turns))
                .ok_or("the fixture box is not finite")
        })
        .collect::<Result<Vec<_>, _>>()?;
    let bands = tool_bands(tool)?;
    let mut hits = Vec::new();
    for (i, m) in path.moves.iter().enumerate().filter(|(i, _)| links.role(*i).is_some()) {
        if m.arc.is_some() || !sm.in_plane(m.from, super::Z_TOL) || !sm.in_plane(m.to, super::Z_TOL) {
            return Err("cannot check a turning pick link outside the straight meridian path".into());
        }
        let (p, q) = (sm.sr(m.from), sm.sr(m.to));
        if let Some((_, _, _, band)) = bands.iter().find(|(z0, z1, reach, _)| {
            steel.iter().any(|(st, turns)| {
                // A circular boring bar's full signed diameter already gives
                // both extreme radii against spinning steel.
                let revolved = Reach { y_hi: 0.0, ..*reach };
                let band = if *turns && tool.kind == ToolKind::Bore {
                    &revolved
                } else {
                    reach
                };
                meets(p, q, *z0, *z1, band, st)
            })
        }) {
            let fixture_part = if *band == FixturePart::Flute && m.kind == MoveKind::Rapid {
                FixturePart::Rapid
            } else {
                *band
            };
            hits.push(Warning::FixtureHit { at: i, fixture_part });
        }
    }
    Ok(hits)
}

/// The same check against live fixtures at post time: their placement can
/// change while the generated toolpath remains current.
pub(crate) fn picked_tool_steel_hits(
    world: &flecs_ecs::prelude::World,
    op: &crate::schema::Operation,
    path: &Toolpath,
    tool: &Tool,
    steel: (&[FixtureBox], &[FixtureBox]),
) -> Result<Vec<Warning>, String> {
    if picks(&op.params).is_none() || (steel.0.is_empty() && steel.1.is_empty()) {
        return Ok(Vec::new());
    }
    let part = super::material_of(world, op.setup.as_deref(), &op.src).map_err(|e| e.to_string())?;
    hits(&op.params, path, &part.facets, tool, steel)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cl::PathBuilder;
    use crate::geometry::Point3;
    use crate::operation::Height;
    use crate::path_picks::{PathPick, PathPicks};

    #[test]
    fn the_centred_boring_bar_clears_a_spinning_jaw_outside_its_circular_reach() {
        let part = crate::geometry::cylinder(20.0, 100.0, 32);
        let f = Frame::about(&part.facets).unwrap();
        let centre = 4.8;
        let at = |r, z| f.point(r, f.station_of(z));
        let mut b = PathBuilder::new(at(centre, 60.0));
        b.push(MoveKind::Rapid, at(centre, 20.0), None);
        b.push(MoveKind::Feed, at(centre, 0.0), Some(40.0));
        b.push(MoveKind::Feed, at(5.6, 0.0), Some(40.0));
        let path = b.finish();
        let start = PathPick {
            xy: crate::geo2d::Point2::new(centre, 0.0),
            z: Some(20.0),
        };
        let p = OpParams::BoringTurning {
            feed: 120.0,
            plunge_feed: 40.0,
            tolerance: 0.05,
            clearance_z: Height::fixed(60.0),
            bottom_z: Height::fixed(0.0),
            top_z: Height::fixed(40.0),
            picks: PathPicks {
                start: vec![start],
                exit: vec![],
            },
        };
        let bar = crate::tools::catalog()
            .into_iter()
            .find(|(name, _)| *name == "BR-1000")
            .unwrap()
            .1;
        let jaw = |r| FixtureBox {
            min: Point3::new(r, -0.05, 5.0),
            max: Point3::new(r + 0.2, 0.05, 6.0),
        };
        assert!(
            hits(&p, &path, &part.facets, &bar, (&[jaw(5.6)], &[]))
                .unwrap()
                .is_empty()
        );
        assert!(
            !hits(&p, &path, &part.facets, &bar, (&[jaw(5.0)], &[]))
                .unwrap()
                .is_empty()
        );
    }
}
