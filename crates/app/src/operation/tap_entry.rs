//! A tap's way in (#5180): a tap cuts only the thread form, between the
//! hole's minor and major diameters, so a tap fed into solid stock breaks.
//! Each tapped hole is read inside the thread's minor diameter, down to
//! the tap's lowest point, as the drilling laws read material over a mouth
//! ([`super::drill_prior::material_tops`]): the raw stock first (a hole
//! the stock already has is open), then, only where it stands in the way,
//! the stock the program ahead leaves (the prior grid
//! #992 reads for a thread mill, [`super::thread_entry`]). A hole still
//! not open is refused by name.
//!
//! Provenance: public handbook tapping (the tap-drill hole is made first,
//! at least to the minor diameter, deeper than the thread); the minor
//! cylinder is #266's ([`super::tool_law::cutting_radius`], the one the
//! program sim sweeps); the prior-grid reading is #992's. No vendor
//! material consulted.

use crate::cl::Toolpath;
use crate::drilling::Hole;
use crate::machining2d::GenError;
use super::drill_prior::{PriorCell, PriorRead};
use super::thread_entry::lowest_in;
use crate::geometry::Triangle;

/// Float slack on the grid's stored heights, mm: a column cut exactly to
/// the tap's lowest point is air there.
const Z_SLACK: f64 = 1e-6;

/// How far inside the minor circle the stock's facets are read, mm: a hole modelled at the minor diameter in flats stands a
/// sagitta inside its circle. A 6H internal thread's minor diameter
/// tolerance is several times wider.
const RIM: f64 = 0.05;

/// Why a tapped hole is not open to the tap, by name, or `Ok` when each
/// hole the path enters is air inside the thread's minor diameter down to
/// the tap's lowest point. `tool` is the tap (its minor cylinder is
/// [`super::tool_law::cutting_radius`]); `stock` the raw stock's facets -
/// for a stock-source operation, its own material; `prior` the grid the
/// setup's earlier operations leave, read only where the raw stock stands
/// in the way (revolved for a lathe's axial hole). The part is not read
/// here: the stock is the material in the tap's way, and the part's own
/// laws judge a tap that enters it. An absent stock (`None`) is never
/// air: only the prior grid can open the hole then. Nothing cut ahead, or
/// a program ahead that cannot be read, is refused: an unjudged hole is
/// never air.
///
/// The stock's facets are read over the minor circle less [`RIM`]; the grid over
/// the minor circle less one cell (the lattice's own resolution: a drill
/// of exactly the minor diameter cuts every column whose centre falls
/// inside it; [`PriorRead::surface`] pads it by half a cell's diagonal,
/// still inside the minor circle).
pub(super) fn judge(
    holes: &[Hole],
    path: &Toolpath,
    tool: &crate::tools::Tool,
    stock: Option<&[Triangle]>,
    prior: &mut PriorCell,
    revolved: bool,
) -> Result<(), GenError> {
    let (diameter, pitch) = (tool.diameter, tool.pitch);
    let core = super::tool_law::cutting_radius(tool).ok().filter(|c| *c > RIM && pitch.is_finite() && pitch > 0.0);
    for hole in holes {
        let Some(low) = lowest_in(path, hole) else {
            continue;
        };
        let (x, y) = (hole.xy.x, hole.xy.y);
        let Some(core) = core else {
            return Err(GenError::Invalid(format!(
                "the hole at ({x:.3}, {y:.3}) cannot be judged for the tap: its diameter {diameter:.3} mm and pitch {pitch:.3} mm give no minor diameter"
            )));
        };
        let minor = 2.0 * core;
        let advice = format!(
            "a tap cuts only the thread form - add a drilling operation of at least the {minor:.3} mm minor diameter, deeper than the tap, before the tap"
        );
        let open = |top: Option<f64>| top.is_none_or(|t| t <= low + Z_SLACK);
        let r = minor * 0.5 - RIM;
        let raw = stock.map(|s| super::drill_reach::top_over(&[], s, x, y, r, None));
        if raw.is_some_and(open) {
            continue;
        }
        let Some(dex) = prior.get() else {
            let stands = match raw.flatten() {
                Some(z) => format!("the stock stands at z {z:.3} inside it, above the tap's lowest point at z {low:.3}"),
                None => "the setup has no stock to read it from".to_owned(),
            };
            return Err(GenError::Invalid(format!(
                "the hole at ({x:.3}, {y:.3}) is not drilled yet: {stands}, and nothing ahead of the tap in this setup's program opens it, or the program ahead cannot be read - {advice}"
            )));
        };
        let read = PriorRead { dex, revolved };
        let Some(ahead) = read.material_top(hole.xy, (minor * 0.5 - dex.cell.abs()).max(0.0), Z_SLACK) else {
            return Err(GenError::Invalid(format!(
                "the hole at ({x:.3}, {y:.3}) cannot be judged: the stock the program ahead leaves is unreadable there - {advice}"
            )));
        };
        let top = match stock {
            Some(s) => super::drill_reach::top_over(&[], s, x, y, r, Some(ahead)),
            None => Some(ahead),
        };
        if !open(top) {
            let top = top.unwrap_or(ahead);
            return Err(GenError::Invalid(format!(
                "the hole at ({x:.3}, {y:.3}) is not drilled yet: the stock the program ahead leaves stands at z {top:.3} inside it, above the tap's lowest point at z {low:.3} - {advice}"
            )));
        }
    }
    Ok(())
}
