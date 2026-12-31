//! Workholding in a carried setup (#321): a setup entered with the body
//! the earlier setups machined (#317) holds THAT body, not its declared
//! block - so its fixtures are read against the carried stock. A fixture
//! standing inside the material the program really carries in (a vise
//! jaw modelled into a wall setup 1 left standing, a clamp on a face that
//! is still there) is workholding that cannot be where it is modelled:
//! every fixture verdict of that setup judged steel the machine will not
//! hold there, and the post is refused by name.
//!
//! Provenance: our own design per #308's research decision (the carried
//! body is the incoming stock, read through each setup's transform);
//! plain re-clamp practice from machine-tool handbooks. No vendor
//! material consulted.
//!
//! ## The laws here
//!
//! - **The carried body, not the declared block.** Only the body the
//!   setup is ENTERED with is read (`rest::entered_body`, the carried-body
//!   cache's entry): a clamp seated in a pocket setup 1 cut, inside the
//!   declared block but clear of the real material, is no conflict. The rest
//!   chain starts at an own stock in the same hold. Where a cut of a setup
//!   before it is in that stock, the body of the program simulation is read
//!   (`stock`, #10010), after the chain and never in its place.
//! - **Penetration, not contact.** A column counts when its centre lies
//!   strictly inside the fixture's footprint and its material
//!   (`floor..top`) overlaps the fixture's steel by more than the
//!   contact tolerance - jaws gripping a side face and a part seated on
//!   a plate or in a nest are contact by design. When continuous stock
//!   history is absent, a footprint narrower than a cell is judged by
//!   the column under its own centre.
//! - **The shape, not the box (#1530, #1580).** The box is the broad
//!   phase; a fixture it flags is then judged by its closed world mesh,
//!   in two readings plus sub-pitch boundary subdivision:
//!   - **On each column** whose centre the box holds: the steel on the
//!     column's vertical line (and on four lines [`CARRIED_CONTACT_TOL`]
//!     beside it - a face at the column centre is contact) against the
//!     column's material.
//!   - **Between the columns**: every rectangle spanned by four
//!     neighbouring material columns (trimmed by the tolerance) is read
//!     WHOLE against the material all four agree on
//!     (`camcraft_sim::fixture_mesh::FixtureMesh::steel_in_prism`) - a post or a lip narrower than
//!     the pitch standing in the part cannot pass between the lines.
//!   - **At side faces and steps (#1580)**: where continuous stock
//!     history is retained, boundary tiles where corners disagree or
//!     material meets air are subdivided against the continuous stock
//!     and fixture mesh down to sub-pitch tolerances. With no history
//!     (#8503: an open stock mesh, or a tilted turn) steel within one
//!     cell of material is named as not judged, contact included: not
//!     passed, and not a depth. Steel more than one cell clear passes.
//!
//!   A vise is its jaws, not the box that spans the part they grip; a
//!   nest is its walls and floor. The mesh only acquits: an open,
//!   refused or coarse-fidelity mesh, a line or rectangle it cannot read
//!   (budget spent, inconsistent winding), keeps the box verdict. A
//!   recorded mesh error of at most [`MESH_JUDGE_MAX_CHORD`] (#8432)
//!   lets the real faces judge on a stock with continuous history; a
//!   larger error, an unknown one, or a stock without history (#8467's
//!   review: the boundary scan returns at once there, and a side wall
//!   the column lines cannot see is not read) keeps the box, and the
//!   refusal says what was judged and what helps. The error never
//!   widens the sideways contact allowance: the audit of #8432 showed a
//!   widened allowance let a lip up to twice the tolerance wide slip
//!   between the column lines.
//! - **Live, like every workholding law.** Read at the post gate against
//!   the steel as it stands now, never baked into a stamp (`fixture`'s
//!   live-gate law). The machine table is not read: the table is what the
//!   setup's stock stands on, not steel placed against it.
//! - **Bounded, never "clear" by exhaustion (#7147).** The boundary scans
//!   of all carried fixtures of one gate run share one work budget
//!   ([`crate::stock_sim::SCAN_WORK_BUDGET`]). A fixture whose scan did not finish is a
//!   "could not judge" problem with the numbers - it holds the post.
//! - **Unreadable is not clear.** A carry the gate cannot read leaves the
//!   ops of that setup refused by their own generation (#318/#319); this
//!   clause adds nothing for it, it never reads the declared block instead.

use crate::fixture::{FIXTURE_HIT_TOL, FixtureBox};
use crate::geo2d::Point2;
use crate::stock_sim::{Body, ScanWork, boundary_box_penetration, boundary_box_penetration_within};

pub use crate::fixture_carried_mesh::{mesh_penetration, MESH_VISIT_BUDGET};
pub(crate) use crate::fixture_carried_mesh::mesh_penetration_within;

/// The phrase every carried-workholding refusal carries.
pub const FIXTURE_IN_CARRIED: &str = "stands inside the stock carried from";

/// The phrase of a carried hold the gate could not finish judging (#7147).
pub const FIXTURE_HOLD_NOT_JUDGED: &str = "could not be judged against the stock carried from";

/// How far a fixture's MESH may reach into the carried material and
/// still be contact, in millimetres (#1530): a jaw face on a side face,
/// a part seated on a nest floor. Ten microns - below any fit a jaw or
/// nest is modelled to, above the float dust of a carried body.
pub const CARRIED_CONTACT_TOL: f64 = 0.01;

/// The largest recorded mesh error (#8432) a fixture's real faces are
/// still judged with: at or below it the mesh judgement reads, above it
/// or unknown the box verdict stands. The error only chooses the judge;
/// every line of the mesh judgement keeps [`CARRIED_CONTACT_TOL`].
pub const MESH_JUDGE_MAX_CHORD: f64 = 0.1;

/// The stable kind name of the mesh-judged warning (#8467): the gate
/// report's warning and the post's warning channel both read it. A change
/// of this name is a change of the MCP answer.
pub const MESH_JUDGED_KIND: &str = "fixture_mesh_judged";

/// The cell index span `lo..hi` covers (one cell of slack each side),
/// clamped to the grid: float -> index through a clamp, never an
/// unchecked cast.
pub(crate) fn cell_span(lo: f64, hi: f64, o: f64, cell: f64, n: usize) -> (usize, usize) {
    let top = n as f64;
    let i0 = ((lo - o) / cell - 1.0).floor().clamp(0.0, top);
    let i1 = ((hi - o) / cell + 1.0).ceil().clamp(0.0, top);
    (i0 as usize, i1 as usize)
}

/// `b`'s footprint, ordered, when every bound of it is finite.
pub(crate) fn footprint(b: &FixtureBox) -> Option<(f64, f64, f64, f64)> {
    let (bx0, bx1) = (b.min.x.min(b.max.x), b.max.x.max(b.min.x));
    let (by0, by1) = (b.min.y.min(b.max.y), b.max.y.max(b.min.y));
    let all = [bx0, bx1, by0, by1, b.min.z, b.max.z];
    all.iter()
        .all(|v| v.is_finite())
        .then_some((bx0, bx1, by0, by1))
}

/// Walk the columns `b`'s footprint holds (centre strictly inside), and
/// the column under the footprint's centre when it holds none, taking
/// the worst depth `judge(k, centre, inside, worst so far)` reports.
pub(crate) fn scan(
    body: &Body,
    b: &FixtureBox,
    mut judge: impl FnMut(usize, Point2, bool, Option<f64>) -> Option<f64>,
) -> Option<f64> {
    let dex = &body.dex;
    let (bx0, bx1, by0, by1) = footprint(b)?;
    if !(dex.cell.is_finite() && dex.cell > 0.0) {
        return None;
    }
    let (ix0, ix1) = cell_span(bx0, bx1, dex.x0, dex.cell, dex.nx);
    let (iy0, iy1) = cell_span(by0, by1, dex.y0, dex.cell, dex.ny);
    let mut worst: Option<f64> = None;
    let mut any_inside = false;
    let take = |worst: &mut Option<f64>, d: Option<f64>| {
        if let Some(d) = d {
            *worst = Some(worst.map_or(d, |w: f64| w.max(d)));
        }
    };
    for iy in iy0..iy1 {
        for ix in ix0..ix1 {
            let c = dex.center(ix, iy);
            let inside = c.x > bx0 + FIXTURE_HIT_TOL
                && c.x < bx1 - FIXTURE_HIT_TOL
                && c.y > by0 + FIXTURE_HIT_TOL
                && c.y < by1 - FIXTURE_HIT_TOL;
            if inside {
                any_inside = true;
                let k = ix + iy * dex.nx;
                if !body.empty_at(k) {
                    let d = judge(k, c, true, worst);
                    take(&mut worst, d);
                }
            }
        }
    }
    // A footprint narrower than a cell holds no column centre: the column
    // under its own centre speaks for it, never nothing.
    let mid = Point2::new((bx0 + bx1) * 0.5, (by0 + by1) * 0.5);
    if !any_inside
        && !body.has_continuous_history()
        && let Some(k) = dex.col(mid)
        && !body.empty_at(k)
    {
        let d = judge(k, mid, false, worst);
        take(&mut worst, d);
    }
    worst
}

/// Column `k`'s material overlap with the box's Z span.
pub(crate) fn box_depth(body: &Body, b: &FixtureBox, k: usize) -> f64 {
    let (bz0, bz1) = (b.min.z.min(b.max.z), b.max.z.max(b.min.z));
    overlap(&material(body, k), bz0, bz1)
}

/// An unread exact ray keeps the conservative column hull.
pub(crate) fn material(body: &Body, k: usize) -> Vec<(f64, f64)> {
    if body.needs_continuous_column(k) {
        let c = body.dex.center(k % body.dex.nx, k / body.dex.nx);
        if let Ok(spans) = body.continuous_spans_at(c.x, c.y) {
            return spans;
        }
    }
    body.material_spans_at(k)
        .unwrap_or_else(|_| vec![(body.floor_at(k), body.dex.top_at(k))])
}

/// How deep `b` stands in `body`'s material: the largest Z overlap of a
/// column whose centre lies strictly inside the box's footprint, or
/// `None` when no column overlaps beyond [`FIXTURE_HIT_TOL`].
#[must_use]
pub fn penetration(body: &Body, b: &FixtureBox) -> Option<f64> {
    boundary_box_penetration(body, b, box_columns(body, b))
}

/// [`penetration`] paid from `work` (#7147): a spent `work` is no verdict.
fn penetration_within(body: &Body, b: &FixtureBox, work: &mut ScanWork) -> Option<f64> {
    boundary_box_penetration_within(body, b, box_columns(body, b), work)
}

fn box_columns(body: &Body, b: &FixtureBox) -> Option<f64> {
    scan(body, b, |k, _, _, _| {
        Some(box_depth(body, b, k)).filter(|d| d.is_finite() && *d > FIXTURE_HIT_TOL)
    })
}

/// Material `lo..hi` overlapped by `spans`, in millimetres.
pub(crate) fn overlap(spans: &[(f64, f64)], lo: f64, hi: f64) -> f64 {
    spans.iter().map(|&(a, b)| (b.min(hi) - a.max(lo)).max(0.0)).sum()
}

mod gate;
mod stock;
mod words;
pub(crate) use gate::clear_of_the_real_stock;
pub use gate::{
    CarriedVerdicts, MeshJudged, carried_fixture_problems, carried_fixture_problems_with,
    carried_fixture_verdicts, carried_fixture_verdicts_with,
};
