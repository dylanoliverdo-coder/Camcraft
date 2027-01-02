//! A bore that must already be there (#5180, #4990, #7547): a tap, a
//! boring bar and a counterbore's pilot cut nothing in the centre of the hole, so each
//! hole they enter is read open down to their lowest point - the raw
//! stock first (a hole the stock already has is open), then, only where
//! it stands in the way, the stock the program ahead leaves (the prior
//! grid #992 reads for a thread mill). The tap's law is [`super::tap_entry`];
//! the bar's ([`bar`]) and the pilot's ([`pilot`]) are here.
//!
//! Provenance: public handbook practice (the tap-drill hole is made
//! first; a counterbore's pilot guides in the drilled hole and does not
//! cut; a boring bar is a single-point tool that enlarges a hole made
//! before it); the prior-grid reading is #992's. Our own code, no vendor
//! material consulted.

use super::drill_prior::{PriorCell, PriorRead};
use super::thread_entry::lowest_in;
use crate::cl::{MoveKind, Toolpath};
use crate::drilling::Hole;
use crate::geo2d::Point2;
use crate::geometry::Triangle;
use crate::machining2d::GenError;
use crate::rest::{DrillAhead, DrillsAhead, MillAhead, MillsAhead};

/// Float slack on the grid's stored heights, mm: a column cut exactly to
/// the tool's lowest point is air there.
pub(super) const Z_SLACK: f64 = 1e-6;

/// How far inside the bore's circle the stock's facets are read, mm: a
/// hole modelled in flats stands a sagitta inside its circle.
pub(super) const RIM: f64 = 0.05;

/// Radius slack (mm) a same-centre drill may be short of the bore and
/// still count as open (#7454). Wider than [`RIM`]: an M6x1 minor radius
/// sits 0.059 mm past a D4.8 tap drill, and that pair posts. Narrower
/// than the D2.5 starter a D3 pilot refuses (0.25 mm short).
const BORE_MARGIN: f64 = 0.10;

/// Two hole centres closer than this (mm) are one hole. The same gap
/// `predrilled_entry` uses; not a second copy of an unpublished credit.
const SAME_HOLE: f64 = 1e-3;

/// Why a hole is not open, when it is not.
#[derive(Clone, Copy)]
pub(super) enum Shut {
    /// Nothing ahead cut, or the program ahead cannot be read; the raw
    /// stock's height inside the bore, if the setup has a stock.
    NothingAhead(Option<f64>),
    /// The prior grid cannot be read at the hole.
    Unreadable,
    /// The stock the program ahead leaves stands at this height.
    Stands(f64),
}

/// Whether the bore of radius `r` about `hole` is air down to `low`.
/// The stock's facets are read first: a hole the stock already has is
/// open. A drill ahead that reached `low` at this centre is then
/// credited by its open radius (the point cone; a flat drill is full
/// radius), with [`BORE_MARGIN`] of slack (#7454). A covering drill
/// overrides a grid that still reads solid. A short drill overrides a
/// grid that reads open, unless flat end mills ahead swept the rest of
/// the bore ([`milled_open`], #9907). Nothing ahead, or a grid that cannot
/// be read, is kept: a turned stock is not a coarse cell (#1631). The grid is
/// over `r` less one cell (a drill of exactly that diameter cuts every
/// column whose centre falls inside it; [`PriorRead::material_top`]
/// pads by half a cell's diagonal, still inside the circle). A bore the
/// program ahead cut below the stock's lowest point is open down to any
/// `low` (#7218). An absent stock is never air from the drill alone:
/// only a prior grid that can be read opens it.
#[allow(clippy::too_many_arguments)]
pub(super) fn open_to(
    hole: &Hole,
    r: f64,
    low: f64,
    stock: Option<&[Triangle]>,
    prior: &mut PriorCell,
    revolved: bool,
    drills: &DrillsAhead,
    mills: &MillsAhead,
) -> Result<(), Shut> {
    let (x, y) = (hole.xy.x, hole.xy.y);
    let open = |top: Option<f64>| top.is_none_or(|t| t <= low + Z_SLACK);
    let raw = stock.map(|s| super::drill_reach::top_over(&[], s, x, y, r - RIM, None));
    if raw.is_some_and(open) {
        return Ok(());
    }
    let grid = (|| -> Result<(), Shut> {
        let Some(dex) = prior.get() else { return Err(Shut::NothingAhead(raw.flatten())) };
        let read = PriorRead { dex, per_place: None, revolved };
        let Some(ahead) = read.material_top(hole.xy, (r - dex.cell.abs()).max(0.0), Z_SLACK) else {
            return Err(Shut::Unreadable);
        };
        let top = match stock {
            Some(s) => super::drill_reach::top_over(&[], s, x, y, r - RIM, Some(ahead)),
            None => Some(ahead),
        };
        // #7218: the program ahead cut every column of the bore below the
        // stock's lowest point - nothing of the stock is left in it, and
        // under the stock is air (as a gap the stock carries is, #5622).
        let through = stock.and_then(lowest).is_some_and(|b| ahead <= b + Z_SLACK);
        if open(top) || through { Ok(()) } else { Err(Shut::Stands(top.unwrap_or(ahead))) }
    })();
    // A lathe hole is read in the meridian; this credit is the mill's XY.
    // #9212: the hole must be right at each place of a pattern folder.
    let patterned = drills.folded();
    drills.each().enumerate().try_for_each(|(i, drills)| {
        let credited = (!revolved).then(|| drilled_radius(drills, hole.xy, low)).flatten();
        let place_mills = if revolved { &[] } else { mills.for_place(i, patterned) };
        answer(grid, credited, r, hole, low, place_mills, || Shut::Stands(raw.flatten().unwrap_or(low)))
    })
}

/// What the grid says, and the widest drill that is `credited` at the centre.
fn answer(
    grid: Result<(), Shut>,
    credited: Option<f64>,
    r: f64,
    hole: &Hole,
    low: f64,
    mills: &[MillAhead],
    narrow: impl Fn() -> Shut,
) -> Result<(), Shut> {
    // The diameter answers a cell. It does not invent a program ahead
    // the column grid could not read (#1631, a turned stock).
    let Some(open_r) = credited else { return grid };
    if open_r + BORE_MARGIN >= r {
        return match grid {
            Err(Shut::Stands(_)) => Ok(()),
            other => other,
        };
    }
    if grid.is_ok() && !milled_open(mills, hole, r - BORE_MARGIN, open_r, low) {
        return Err(narrow());
    }
    grid
}

#[path = "bore_ahead_milled.rs"]
mod milled;
pub(super) use milled::milled_open;

/// The widest open radius (mm) of a drill that reached `low` at the
/// centre `at`, or `None` when none did. A point is full width only
/// above `tip + radius * cot`; a flat drill (`cone: None`) is full width
/// at the tip. #9337: the centre is a point, not a hole record - the R
/// plane credit of [`super::drill_reach::axial_reach`] reads it at a
/// cycle's own centre.
pub(super) fn drilled_radius(drills: &[DrillAhead], at: Point2, low: f64) -> Option<f64> {
    let mut best: Option<f64> = None;
    for d in drills {
        let cot = d.cone.unwrap_or(0.0).max(0.0);
        for m in d.moves.iter().filter(|m| m.kind != MoveKind::Rapid && m.arc.is_none()) {
            let vertical = (m.to.x - m.from.x).hypot(m.to.y - m.from.y) <= 1e-9;
            if !(vertical && m.to.z < m.from.z && m.to.x.is_finite() && m.to.y.is_finite() && m.to.z.is_finite()) {
                continue;
            }
            if (m.to.x - at.x).hypot(m.to.y - at.y) > SAME_HOLE || m.to.z > low + Z_SLACK {
                continue;
            }
            let open = if cot <= f64::EPSILON { d.radius } else { ((low - m.to.z) / cot).min(d.radius).max(0.0) };
            if open.is_finite() {
                best = Some(best.map_or(open, |b| b.max(open)));
            }
        }
    }
    best
}

/// The lowest height (mm) at which the whole disc of radius `body` about
/// `at` stands in air, as the drills of one place prove it: a carrying
/// move proves the disc open above its tip plus `(body + dist) * cot` -
/// the height at which the cone widens to the disc's far edge, `dist`
/// being the offset of the cycle's centre from the hole's axis - or
/// above its tip alone for a flat drill; the lowest such height over
/// the place's carrying moves. A move carries when the hole's radius
/// less the offset still reaches the body at `low`; a move counts only
/// inside the window where the two discs overlap (#9850: a centre
/// 0.01 mm away is not the hole's credit). `None` when no move of the
/// place lies in the window open to the disc - [`hole_ahead`] then says
/// whether a hole stands here at all. #9337: the R plane credit reads
/// the hole's true floor, not `low` (#9850's fourth point).
pub(super) fn drilled_floor(drills: &[DrillAhead], at: Point2, low: f64, body: f64) -> Option<f64> {
    let mut best: Option<f64> = None;
    for d in drills {
        let cot = d.cone.unwrap_or(0.0).max(0.0);
        for m in d.moves.iter().filter(|m| m.kind != MoveKind::Rapid && m.arc.is_none()) {
            let vertical = (m.to.x - m.from.x).hypot(m.to.y - m.from.y) <= 1e-9;
            if !(vertical && m.to.z < m.from.z && m.to.x.is_finite() && m.to.y.is_finite() && m.to.z.is_finite()) {
                continue;
            }
            let dist = (m.to.x - at.x).hypot(m.to.y - at.y);
            if dist > d.radius + body + Z_SLACK || m.to.z > low + Z_SLACK {
                continue;
            }
            // The hole offers its radius less the offset of the cycle's
            // centre from its axis (#9850's third point).
            let (open, floor) = if cot <= f64::EPSILON {
                (d.radius - dist, m.to.z)
            } else {
                ((((low - m.to.z) / cot).min(d.radius) - dist).max(0.0), m.to.z + (body + dist) * cot)
            };
            if open + Z_SLACK >= body && floor.is_finite() {
                best = Some(best.map_or(floor, |b| b.min(floor)));
            }
        }
    }
    best
}

/// Whether a hole of the drills lies under the tool's disc of radius
/// `body` at `at`: the two discs overlap (#9850's third point). A hole
/// here that does not carry the tool is why the row is refused - the
/// padded grid cannot be trusted over the disc - while no hole here
/// leaves the grid's read to stand.
pub(super) fn hole_ahead(drills: &[DrillAhead], at: Point2, body: f64) -> bool {
    drills.iter().any(|d| {
        d.moves.iter().any(|m| {
            m.kind != MoveKind::Rapid
                && m.arc.is_none()
                && (m.to.x - m.from.x).hypot(m.to.y - m.from.y) <= 1e-9
                && m.to.z < m.from.z
                && m.to.x.is_finite()
                && m.to.y.is_finite()
                && m.to.z.is_finite()
                && (m.to.x - at.x).hypot(m.to.y - at.y) <= d.radius + body + Z_SLACK
        })
    })
}

/// The lowest point of the stock's facets (#7218): no stock stands below
/// it. Read over the whole stock, not the bore alone - a stock lower
/// elsewhere only reads lower, never air too soon. `None` for no facet or
/// a non-finite vertex: an unreadable stock has no bottom to run out of.
fn lowest(stock: &[Triangle]) -> Option<f64> {
    let mut lo = f64::INFINITY;
    for p in stock.iter().flat_map(|t| [t.a, t.b, t.c]) {
        if !p.z.is_finite() {
            return None;
        }
        lo = lo.min(p.z);
    }
    lo.is_finite().then_some(lo)
}

/// The bore laws of a hole cycle's tool: a tap's ([`super::tap_entry`],
/// when the path `taps`), a boring bar's ([`bar`], #7547) and a
/// counterbore's pilot ([`pilot`]).
#[allow(clippy::too_many_arguments)]
pub(super) fn judge(
    holes: &[Hole],
    path: &Toolpath,
    tool: &crate::tools::Tool,
    taps: bool,
    stock: Option<&[Triangle]>,
    prior: &mut PriorCell,
    revolved: bool,
    drills: &DrillsAhead,
    mills: &MillsAhead,
) -> Result<(), GenError> {
    if taps {
        super::tap_entry::judge(holes, path, tool, stock, prior, revolved, drills, mills)?;
    }
    bar(holes, path, tool, stock, prior, revolved, drills, mills)?;
    pilot(holes, path, tool, stock, prior, revolved, drills, mills)
}

/// The radius about the hole's axis that must be air ahead of a boring
/// bar, mm (#7547). A Bore tool states no smallest bore and no edge
/// length, so the law reads only what each bar has: no edge on the axis.
/// [`open_to`] reads the stock's facets over this less [`RIM`] and the
/// grid over the columns at the axis.
const BAR_CENTRE: f64 = 2.0 * RIM;

/// Why a boring bar on a hole cycle would enter a hole that is not there,
/// by name, or `Ok` when the centre of each hole the path enters is air
/// down to the bar's lowest point (#7547). The bar cuts with the edge at
/// its wall and has no edge on the hole's axis: a bar into solid stock
/// would be credited to the rest of the program as a hole no tool cut.
/// `stock`, `prior` and the `drills` ahead (#7454) are read as [`pilot`]
/// reads them; an absent stock
/// is never air. Any tool that is not a boring bar passes.
#[allow(clippy::too_many_arguments)]
fn bar(
    holes: &[Hole],
    path: &Toolpath,
    tool: &crate::tools::Tool,
    stock: Option<&[Triangle]>,
    prior: &mut PriorCell,
    revolved: bool,
    drills: &DrillsAhead,
    mills: &MillsAhead,
) -> Result<(), GenError> {
    if tool.kind != crate::tools::ToolKind::Bore {
        return Ok(());
    }
    let advice = "a boring bar cuts at its wall and has no edge on the hole's axis - add a drilling operation, \
                  as deep as the bar's lowest point, before the boring bar";
    for hole in holes {
        let Some(low) = lowest_in(path, hole) else { continue };
        let (x, y) = (hole.xy.x, hole.xy.y);
        let why = match open_to(hole, BAR_CENTRE, low, stock, prior, revolved, drills, mills) {
            Ok(()) => continue,
            Err(Shut::NothingAhead(Some(z))) => format!(
                "the stock stands at z {z:.3} on its axis, above the bar's lowest point at z {low:.3}, and nothing \
                 ahead of the boring bar in this setup's program opens it, or the program ahead cannot be read"
            ),
            Err(Shut::NothingAhead(None)) => "the setup has no stock to read it from, and nothing ahead of the boring \
                                              bar in this setup's program opens it, or the program ahead cannot be read"
                .to_owned(),
            Err(Shut::Unreadable) => "the stock the program ahead leaves is unreadable there".to_owned(),
            Err(Shut::Stands(z)) => format!(
                "the stock the program ahead leaves stands at z {z:.3} on its axis, above the bar's lowest point at z {low:.3}"
            ),
        };
        return Err(GenError::invalid_at(
            format!("the hole at ({x:.3}, {y:.3}) has no hole ahead of the boring bar: {why} - {advice}"),
            crate::geometry::Point3::new(x, y, hole.entry_z),
        ));
    }
    Ok(())
}

/// Why a piloted counterbore's pilot would enter solid stock, by name, or
/// `Ok` when each hole the path enters is air inside the pilot's circle
/// down to the tip (#4990). A pilot is not a cutting edge. `stock` is the
/// raw stock's facets (for a stock-source operation, its own material),
/// `prior` the grid the setup's earlier operations leave. Any other tool
/// passes.
#[allow(clippy::too_many_arguments)]
fn pilot(
    holes: &[Hole],
    path: &Toolpath,
    tool: &crate::tools::Tool,
    stock: Option<&[Triangle]>,
    prior: &mut PriorCell,
    revolved: bool,
    drills: &DrillsAhead,
    mills: &MillsAhead,
) -> Result<(), GenError> {
    let Some((pr, _)) = camcraft_tools::hole_kinds::pilot(tool) else { return Ok(()) };
    let d = 2.0 * pr;
    for hole in holes {
        let Some(low) = lowest_in(path, hole) else { continue };
        let (x, y) = (hole.xy.x, hole.xy.y);
        let advice = format!(
            "a counterbore's pilot guides in a bore and does not cut - add a drilling operation of at least the \
             {d:.3} mm pilot diameter, as deep as the pilot, before the counterbore"
        );
        let why = match open_to(hole, pr, low, stock, prior, revolved, drills, mills) {
            Ok(()) => continue,
            Err(Shut::NothingAhead(Some(z))) => format!(
                "the stock stands at z {z:.3} inside it, above the pilot's tip at z {low:.3}, and nothing ahead of \
                 the counterbore in this setup's program opens it"
            ),
            Err(Shut::NothingAhead(None)) => {
                "the setup has no stock to read it from, and nothing ahead of the counterbore in this setup's program opens it"
                    .to_owned()
            }
            Err(Shut::Unreadable) => "the stock the program ahead leaves is unreadable there".to_owned(),
            Err(Shut::Stands(z)) => format!(
                "the stock the program ahead leaves stands at z {z:.3} inside it, above the pilot's tip at z {low:.3}"
            ),
        };
        return Err(GenError::invalid_at(
            format!("the hole at ({x:.3}, {y:.3}) has no pilot bore ahead: {why} - {advice}"),
            crate::geometry::Point3::new(x, y, hole.entry_z),
        ));
    }
    Ok(())
}

#[cfg(test)]
#[path = "bore_ahead_tests.rs"]
mod tests;
