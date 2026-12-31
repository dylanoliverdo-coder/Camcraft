//! Issue #6260: generate's re-read of a convicted dive, feed plunge and undercut against the program ahead, on the sure prior grid of #6224 (`PriorCell::sure`); our own design notes (a cell-centre sample is no proof of air), no vendor material consulted.

use crate::cl::{Move, MoveKind, Toolpath};
use crate::geo2d::Point2;
use crate::geometry::{Point3, Triangle};
use crate::pick::winding::{healed, open_at};
use crate::rest::PriorPlan;
use crate::setup_stock_open::TOL as STOCK_GAP;
use crate::stock_sim::{Columns, SimOp};
use crate::tools::{Tool, ToolGeom};
use crate::verify::{self, Cutter, Warning};

use super::drill_prior::PriorCell;
use super::material::{GOUGE_TOL, Z_TOL};
use super::ENTRY_CLEARANCE;

/// The program ahead cut too (#96 review): a dive the column law
/// convicted against the raw block, a feed plunge the depth law
/// convicted against this op's own floor (#3679), and a feed plunge of a
/// tool that is not centre-cutting (#7469) are re-read against what the
/// setup's earlier operations SURELY left standing. A centre-sampled grid
/// reads a ridge narrower than its cell as cut, so it is no proof of air
/// (#6260). No sure grid: the convictions stand. Cut only when one of
/// these laws convicted: the simulation is the costly half, and a clean
/// path needs no second word.
///
/// #7236: a carried stock has no sure grid. The advisory plunge law
/// alone then reads what the operations ahead in this setup surely cut
/// over the stock that entered it uncut ([`PriorCell::setup_sure`]), so
/// a plunge through a pocket that an earlier op of the setup cleared is
/// not named. The rapid law, which holds the post, keeps its conviction -
/// and so does the non-centre-cutting plunge of #7469, which holds it
/// too: an unjudged plunge over carried stock is never clean.
///
/// #9581: a cell shows no contact thinner than itself, at an uncut side or at a
/// wall that a cut ahead left. So a rapid down is cleared by a proof on the moves
/// themselves ([`verify::acquit_dives_by_proof`]), against the metal of the raw
/// stock of `cx`. `round` is the solid of a round stock (#9289, #9335), and `tool`
/// is the tool of `path`: its own cuts count too.
pub(super) fn acquit_dives(path: &Toolpath, tool: &Tool, prior: &mut PriorCell, cx: &verify::VerifyContext<'_>, round: Option<&[Triangle]>, zone: Option<verify::MissedZone<'_>>, warns: &mut Vec<Warning>) {
    if !warns
        .iter()
        .any(|w| matches!(w, Warning::RapidInStock { .. } | Warning::PlungeTooDeep { .. } | Warning::CenterCutPlunge { .. }))
    {
        return;
    }
    let tool_r = cx.tool.radius;
    if let Some((dex, ahead)) = prior.sure_and_ahead() {
        let prior = Columns::of_grid(dex);
        if warns.iter().any(|w| matches!(w, Warning::RapidInStock { .. })) {
            // The path's own cuts before the rapid count too. An undercut head does not take the metal over it.
            let own = verify::own_cut(tool, &path.moves).filter(|_| cx.mode != verify::Mode::Undercut);
            clear_dives(path, own, tool_r, (&prior, ahead), cx, round, warns);
        }
        verify::acquit_plunge_by_prior(path, &prior, tool_r, Z_TOL, warns);
        verify::acquit_center_cut_by_prior(path, &prior, tool_r, Z_TOL, zone, warns);
        return;
    }
    if !warns.iter().any(|w| matches!(w, Warning::PlungeTooDeep { .. })) {
        return;
    }
    if let Some(dex) = prior.setup_sure() {
        verify::acquit_plunge_by_prior(path, &Columns::of_grid(dex), tool_r, Z_TOL, warns);
    }
}

/// The proof of [`acquit_dives`] for a tool of radius `tool_r`: `warns` without each rapid down that is proved clear.
fn clear_dives(path: &Toolpath, own: Option<SimOp<'_>>, tool_r: f64, (prior, ahead): (&Columns<'_>, Option<&PriorPlan>), cx: &verify::VerifyContext<'_>, round: Option<&[Triangle]>, warns: &mut Vec<Warning>) {
    let raw = verify::RawMetal::of(cx, round);
    let healed = if raw.is_bounded() { None } else { gaps_closed(cx.stock_facets) };
    let raw = match &healed {
        Some(facets) => raw.bounded_by(facets),
        None => raw,
    };
    let radii = (tool_r, tool_r - cx.tightened(cx.gouge_tol));
    let mut read = |places: &[verify::Place<'_>]| verify::acquit_dives_by_proof(path, &verify::DiveProof { raw: &raw, prior, places, own, radii, z_tol: Z_TOL }, warns);
    match ahead {
        Some(ahead) => ahead.at_each_place(read),
        None => read(&[]),
    }
}

/// #9418: whether the operations ahead are proved to leave no metal over the centre of a ball of radius `r` that rises from
/// `centre`. The ball goes through the same column as a rapid down to its centre, so the proof is that of [`acquit_dives`].
/// Metal that is not higher than the centre is in the ball before it rises. No sure grid, as for a carried stock: not proved.
pub(super) fn rise_is_open(centre: Point3, r: f64, prior: &mut PriorCell, cx: &verify::VerifyContext<'_>, round: Option<&[Triangle]>) -> bool {
    let Some((dex, ahead)) = prior.sure_and_ahead() else { return false };
    let over = Point3::new(centre.x, centre.y, centre.z + 2.0 * r);
    let down = Toolpath::new(vec![Move::new(MoveKind::Rapid, over, centre, None)]);
    let mut warns = vec![Warning::RapidInStock { at: 0 }];
    clear_dives(&down, None, r, (&Columns::of_grid(dex), ahead), cx, round, &mut warns);
    warns.is_empty()
}

/// #9395: `read` with the proof of [`acquit_dives`] for a tool that leans: whether the program `ahead` took all the metal over a
/// height in a disc. A cell of its grid `prior` that two cuts share stands whole on that grid.
pub(super) fn with_cut_ahead<T>((prior, ahead): (&Columns<'_>, &PriorPlan), cx: &verify::VerifyContext<'_>, round: Option<&[Triangle]>, read: impl FnOnce(&verify::CutAhead<'_>) -> T) -> T {
    let raw = verify::RawMetal::of(cx, round);
    ahead.at_each_place(|places| read(&verify::DiveProof { raw: &raw, prior, places, own: None, radii: (0.0, 0.0), z_tol: Z_TOL }.cut_ahead()))
}

/// The surface of a stock with its gaps up to [`STOCK_GAP`] closed. `None` where the
/// law of the post (`setup_stock_open`) calls the mesh open: nothing says then where
/// its metal ends. So the two laws call the same mesh closed (#9581 review).
fn gaps_closed(facets: Option<&[Triangle]>) -> Option<Vec<Triangle>> {
    let facets = facets?;
    open_at(facets, STOCK_GAP).is_none().then(|| healed(facets, STOCK_GAP).facets)
}

/// #7469: a feed plunge that goes straight down a hole a Drill ahead of
/// the operation proved open for this tool cuts only air the program
/// proved, so the law (d4) `CenterCutPlunge` conviction for it stands
/// down. The proof's own disc is read: a proved hole is open over the
/// tool's disc plus [`ENTRY_CLEARANCE`] a side down to its proved floor,
/// so a plunge whose centre stands within that clearance ring of the
/// hole's centre and whose tip is at or above the floor is a descent
/// into air. Only a straight axial feed descent is re-read here
/// (#7469 review): an arc or a leaning move is no plunge the proof
/// spoke to. A typed entry point proves no hole open (#1449), so it is
/// not in the list. The list is staged only where the grid the program
/// ahead surely left can be read (#7236: the generate site gates the
/// staging on the sure grid). Empty list: nothing stands down. A dive
/// whose disc stands on the missed zone ([`verify::MissedZone`]) keeps
/// its conviction (#7469 review): the acquittals are the prism
/// footprint's alone. The block reads the zone's touch alone, not
/// metal above the tip, so a flange in a hole drilled ahead is refused
/// although `main` posts it when no metal stands above the tip; the
/// strict answer stays.
pub(super) fn acquit_plunges_in_proved_holes(path: &Toolpath, holes: &[(Point2, f64)], zone: Option<verify::MissedZone<'_>>, warns: &mut Vec<Warning>) {
    if holes.is_empty() {
        return;
    }
    warns.retain(|w| match w {
        Warning::CenterCutPlunge { at } => {
            let Some(m) = path.moves.get(*at) else { return true };
            let (dx, dy) = (m.to.x - m.from.x, m.to.y - m.from.y);
            let descent = m.kind != MoveKind::Rapid
                && m.arc.is_none()
                && dx * dx + dy * dy <= Z_TOL * Z_TOL
                && m.to.z < m.from.z;
            let in_zone = zone.is_some_and(|z| z.blocks(Point2::new(m.to.x, m.to.y)));
            let proved = descent
                && !in_zone
                && holes.iter().any(|(centre, floor)| {
                    (m.to.x - centre.x).hypot(m.to.y - centre.y) <= ENTRY_CLEARANCE && m.to.z >= floor - Z_TOL
                });
            !proved
        }
        _ => true,
    });
}

/// #5447: an entry the ramp law convicted as steeper than the tool's
/// maximum ramp angle is re-read against what the program ahead SURELY
/// left, on the same sure grid as the dives (#6260). No sure grid: the
/// (advisory) findings stand.
pub(super) fn acquit_ramps(path: &Toolpath, cx: &verify::VerifyContext, prior: &mut PriorCell, warns: &mut Vec<Warning>) {
    if !warns.iter().any(|w| matches!(w, Warning::RampTooSteep { .. })) {
        return;
    }
    let Some(dex) = prior.sure() else { return };
    verify::acquit_ramp_by_prior(path, cx, &Columns::of_grid(dex), warns);
}

/// #1444: an undercut's Z-move and neck convictions re-read against
/// what the program ahead SURELY left - a slot cut earlier for the neck,
/// a pocket cut earlier for the entry - on the sure grid (#6260). No
/// sure grid: the convictions stand.
pub(super) fn acquit_undercut(path: &Toolpath, geom: &ToolGeom, cutter: Cutter, prior: &mut PriorCell, warns: &mut Vec<Warning>) {
    let ours = |w: &Warning| matches!(w, Warning::UndercutLift { .. } | Warning::ShankHit { part: false, .. });
    if !warns.iter().any(ours) {
        return;
    }
    let Some(dex) = prior.sure() else { return };
    let judged = Cutter::judged(geom, Some(cutter));
    verify::acquit_undercut_by_prior(path, &judged, &Columns::of_grid(dex), Z_TOL, GOUGE_TOL, warns);
}

/// #7112: a sketch mark's depth convictions against the raw stock re-read
/// on what the program ahead SURELY left (a faced top), so the budget is
/// measured from the surface the mark is cut into. `tool_r` is the
/// cutter's widest cutting radius. No sure grid: the convictions stand.
pub(super) fn acquit_marks(path: &Toolpath, prior: &mut PriorCell, tool_r: f64, budget: f64, deep: &mut Vec<Warning>) {
    let Some(dex) = prior.sure() else { return };
    verify::acquit_marks_by_prior(path, &Columns::of_grid(dex), tool_r, budget, GOUGE_TOL, deep);
}

#[cfg(test)]
#[path = "prior_reread_tests.rs"]
mod tests;
