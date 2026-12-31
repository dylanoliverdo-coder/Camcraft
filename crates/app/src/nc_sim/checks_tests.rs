//! #4824: the NC verify fixture laws size a tool's stack with
//! `tools::undercut::fixture_geom`, the stack the post gate reads
//! (`fixture_struck`), so a sinker electrode reaches its farthest corner
//! and not half its X size. Provenance: CamCraft's own fixture laws
//! (`sim::verify::laws`); SYNTHETIC fixtures, no vendor material consulted.
//!
//! The tool map refuses an electrode today (`tools::geometry_problem`),
//! so these tests call `verify_sections` directly: they pin the stack
//! for the day a kind with a wider fixture stack is mapped.

use camcraft_sim::fixture::FixtureBox;

use crate::cl::{Move, MoveKind, Toolpath};
use crate::geometry::Point3;

use super::checks::{verify_sections, Resolved};
use super::{NcFinding, NcFindingKind, NcTool, NcToolSource};

/// A 10 x 30 electrode pushed down the Z axis at the origin to Z 22,
/// against one box of steel that stands at Z 20..24.
fn burn_against(lo: [f64; 2], hi: [f64; 2]) -> Vec<NcFinding> {
    move_against(MoveKind::Feed, lo, hi)
}

/// The same electrode and steel, with the move down of the given kind.
fn move_against(kind: MoveKind, lo: [f64; 2], hi: [f64; 2]) -> Vec<NcFinding> {
    let electrode = camcraft_tools::electrode::electrode_tool(10.0, 30.0, 30.0, 15.0);
    let tool = NcTool {
        number: 1,
        name: "E-10x30".into(),
        installed: super::Installed::plain(&electrode),
        tool: electrode,
        source: NcToolSource::Explicit,
    };
    let down = Move::new(kind, Point3::new(0.0, 0.0, 40.0), Point3::new(0.0, 0.0, 22.0), Some(50.0));
    let lines = [3usize];
    let section = Resolved {
        index: 0,
        path: Toolpath::new(vec![down]),
        tool: &tool,
        lines: &lines,
        rpm: None,
        origin: [0.0; 3],
        flip: [false; 3],
    };
    let clamp = FixtureBox { min: Point3::new(lo[0], lo[1], 20.0), max: Point3::new(hi[0], hi[1], 24.0) };
    verify_sections(&[section], &[], (&[clamp], &[]), None, 0.01)
}

#[test]
fn nc_verify_reports_steel_under_the_long_side_of_an_electrode() {
    // X -2..2, Y 9..13: 9 mm from the axis at its nearest - outside X/2
    // (5 mm), inside the 10 x 30 face that the electrode pushes down.
    let found = burn_against([-2.0, 9.0], [2.0, 13.0]);
    assert!(found.iter().any(|f| f.kind == NcFindingKind::Fixture && f.line == 3), "{found:?}");
}

#[test]
fn nc_verify_leaves_steel_past_the_corner_reach_clear() {
    // The farthest corner is hypot(5, 15) = 15.81 mm from the axis.
    let found = burn_against([-2.0, 17.0], [2.0, 21.0]);
    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn nc_verify_reports_a_rapid_into_steel_under_the_long_side_of_an_electrode() {
    // The rapid law reads the same stack as the feed law: the same clamp
    // as above, struck by a G0 move, is a fixture finding on line 3.
    let found = move_against(MoveKind::Rapid, [-2.0, 9.0], [2.0, 13.0]);
    assert!(found.iter().any(|f| f.kind == NcFindingKind::Fixture && f.line == 3), "{found:?}");
}

/// #5883: a Ø6.35 end mill (the `EM-1000-4FL` row resized) held by a
/// Ø35 collar from 38.1 up - SYNTHETIC numbers, the body above the flutes.
fn collared() -> NcTool {
    use camcraft_tools::spun::{SpunPoint, SpunProfile};
    let base = crate::tools::catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").map(|(_, t)| t);
    let base = base.expect("the catalog row");
    let tool = crate::tools::Tool {
        diameter: 6.35,
        flute_len: 14.478,
        shank_d: 6.35,
        shank_len: 50.8,
        holder_d: 35.0,
        holder_len: 29.722,
        ..base
    };
    let pts = [(38.1, 0.0), (38.1, 17.5), (95.0, 17.5), (95.0, 0.0)].map(|(z, r)| SpunPoint::line(z, r));
    let body = SpunProfile::new(pts.to_vec()).expect("a valid spun body").holder_profile();
    let judged = body.enclose(&tool).expect("the body sits above the flutes");
    let installed = super::Installed { judged, body: Some(body), neck: Vec::new() };
    NcTool { number: 1, name: "EM-6.35".into(), installed, tool, source: NcToolSource::Explicit }
}

#[test]
fn the_rapid_check_and_the_solid_law_judge_the_installed_body() {
    // One cutter source (#5883): the rapid-in-stock check's cutter is the
    // CAM's (`operation::generate`) - the installed tip with the installed
    // stack, where the collar rides as drawn bands - never the stored tool.
    use crate::verify::Cutter;
    let nc = collared();
    let installed = &nc.installed;
    let geom = installed.judged.geom();
    let cam = Cutter::of(&installed.judged).with_body(&geom, &installed.stack(&nc.tool));
    let stored = Cutter::judged(&nc.tool.geom(), Some(Cutter::of(&nc.tool)));
    let judged = super::checks::judged_cutter(&nc);
    assert_eq!(judged, Cutter::judged(&geom, Some(cam)), "the CAM's cutter");
    assert!(judged.neck.is_some(), "the collar rides along: {judged:?}");
    assert_ne!(judged, stored, "never the stored cylinder");
    // The dexel rapid law reads only the radius and the tip atom: no verdict moves.
    assert_eq!(judged.radius, stored.radius);
    assert_eq!(judged.lift_at(1.0), stored.lift_at(1.0));
}
