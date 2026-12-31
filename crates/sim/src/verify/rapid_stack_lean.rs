//! Law (d7), the whole tool on a leaning rapid (#9056, #9395) - our own reading of the shop rule "the whole tool, not the tip, must clear the work on a rapid" (machine-tool handbooks) on the verifier's rest model and the tilted band of [`super::tilt_band`]; no vendor material consulted.
//!
//! Law (d) stands down where the tip is at or over the stock top. That is
//! exact for an upright tool. A leaning tool carries its holder beside the
//! tip, and the rim of the holder stands under the tip's own height. Its flutes
//! do the same: law (d) reads them as an upright disc about the tip. This law
//! reads the flutes ([`flutes`]) and each shank and holder band of a leaning
//! rapid, at each pose that the rapid holds ([`super::midpose`]), whatever the
//! height of the tip.
//!
//! The rapid is read at poses no more than [`STEP`] of travel apart at the far
//! end of the stack, both ends included. At each point of a lattice the law
//! keeps the lowest height at which a band stands ([`tilt_band::line_meets`],
//! the exact capped cylinder), and it reads the lowest point of each band's rim
//! at its own place, because that corner falls between the points. The rapid is named when stock stands over that
//! height: the lower of what the program ahead left (else the raw solid) and
//! what the cuts of this path before the rapid left, as law (d6) reads them
//! ([`super::rapid_stack`]).
//!
//! Air under an overhang of the part: a point with part material over the
//! band's highest point there is not read, as in [`super::rapids_posed`]. The
//! part itself is the solid law's (b2), which sweeps the whole stack of each
//! rapid.
//!
//! A straight rapid along its own axis, away from the tip, goes back through
//! the place where the stack stood, and law (c) reads the feed that put it
//! there. Only the far end of a band goes into new space. So that rapid is read
//! as the bands' far ends drawn out by the length of the run ([`far_ends`]):
//! the exact new space, at one pose.
//!
//! The finding is [`Warning::ShankHit`] for the stack behind the flutes and for
//! each run up the own axis, and [`Warning::RapidInStock`] where the flutes
//! alone meet stock. A rapid gets one of them. What can not be read (a number
//! that is not finite, a lattice of too many points, a rapid too long for the
//! pose count) proves nothing: the rapid is named.
//!
//! A straight rapid out of a cut, under its pose, may scrape the wall of that
//! cut by [`SCRAPE`]: over its widest line a leaning cutter leaves the wall
//! standing, and a lift up Z goes through it. Stock that this cut did not come
//! so near to is read in full ([`meets`]).
//!
//! An upright rapid after a leaning cut (#10002): laws (d) and (d6) read that cut as an
//! upright disc, so the metal over its tip is gone for them, and a leaning tool left some
//! of it. This law reads the whole upright tool for that metal alone ([`Rapid::discs`]).
//!
//! Limits. A sliver of stock that is thinner than half a cell can pass between
//! the points of the lattice. An upright cut of this path is a vertical disc of
//! the cutter's radius about its tip, as law (c) reads it. A cut that leaned
//! clears the place of its flutes alone ([`super::rapid_stack_lean_cuts`],
//! #9769), and never more than that. A thin wall that they left can pass between the
//! points too. So for the shank and the holder they take a finding away only where the
//! half cell round each point is cut as well; else a rapid that the upright disc of
//! each cut names stays named ([`sure`]). The flutes are as wide as their own slot and
//! have no half cell to spare, so they are read at the points alone. Raw stock under
//! an overhang of the part is read as air also where nothing cut it: a column
//! can not tell the two apart. Law (d) has the same limit.

use super::midpose::{self, Pose};
use super::probe::Cutter;
use super::rapid_stack_lean_cuts::{first_leaning_cut, upright_only_path, LeaningCuts};
use super::dive_proof::CutAhead;
use super::rapid_stack::StandingStock;
use super::rest::Rest;
use super::stock_top_shell::closed_shell;
use super::tilt_band;
use super::types::{Mode, VerifyContext, Warning};
use super::upright::is_upright;

use crate::cl::{normalize_axis, Move, MoveKind, Toolpath};
use crate::geo2d::Point2;
use crate::geometry::Point3;

#[path = "rapid_stack_lattice.rs"]
mod lattice;
use lattice::Placed;
#[path = "rapid_stack_flutes.rs"]
pub(super) mod flutes;
use flutes::Flutes;
#[path = "rapid_stack_meets.rs"]
mod meets;
use meets::{meets, Rapid};
#[path = "rapid_stack_places.rs"]
mod places;
use places::{places, walks, Walks};
#[path = "rapid_stack_lean_sure.rs"]
mod sure;

/// The most travel at the stack's far end between two poses, mm:
/// [`midpose`]'s own interval. A wider one is a walk at its count cap.
const STEP: f64 = 0.5;
/// The ladder that the overhang planes are rounded up to, mm
/// ([`super::rapids_posed`]'s).
const PLANE: f64 = 0.5;
/// How far the flutes may scrape the wall of the cut that a straight rapid comes
/// out of, mm: the finest cell of the lattice, which is what this law resolves.
const SCRAPE: f64 = 0.2;
/// How many bands of an upright rapid are read on one lattice.
const PART: usize = 128;
/// How many bands of one more way of a half turn are read on one lattice (#10007): 130 to
/// 260 mm of travel at the far end. One lattice for all the ways is as wide as it is long,
/// and a long tool then has more points than one lattice holds.
const SIDE_PART: usize = 512;
/// Off-axis travel that a withdrawal along the axis may carry, mm: rounding.
const LIFT_TOL: f64 = 1e-6;
/// A band `(bottom over the tip, radius, length)`.
type Band = (f64, f64, f64);
/// The tip and the unit axis at one place of the rapid.
type At = (Point3, [f64; 3]);

/// The tool as this law reads it.
struct Tool {
    flutes: Option<Flutes>,
    /// The flutes less [`SCRAPE`], for a rapid out of a cut.
    scraped: Option<Flutes>,
    stack: Vec<Band>,
}

/// The part of the tool that one reading is of.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    Flutes,
    /// The flutes of a rapid straight out of a cut ([`leaves_cut`]).
    Scraped,
    Stack,
}

impl Tool {
    /// `None` in the modes whose tools other laws read. The tolerance never
    /// takes all of a thin cutter.
    fn of(cx: &VerifyContext) -> Option<Self> {
        if matches!(cx.mode, Mode::Undercut | Mode::Radial | Mode::Rotary | Mode::Revolve) {
            return None;
        }
        let flutes = |less: f64| Flutes::of(&Cutter::judged(cx.tool, cx.cutter), cx.model_excess.max(0.0) - less.min(0.5 * cx.tool.radius));
        Some(Self { flutes: flutes(cx.gouge_tol), scraped: flutes(cx.gouge_tol + SCRAPE), stack: bands(cx) })
    }
}

/// The flutes as a band: their cylinder.
fn cylinder(flutes: Option<&Flutes>) -> Option<Band> {
    flutes.map(|f| (0.0, f.r, f.len))
}

/// Whether rapid `i` is a straight one that starts where a cut under the same
/// pose ended (as #4855 lets an edge keep the engagement of its cut). The wall
/// of that cut is read less [`SCRAPE`], and each other stock in full.
fn leaves_cut(path: &Toolpath, i: usize, pose: (Pose, Pose)) -> bool {
    let cut = i.checked_sub(1).and_then(|j| path.moves.get(j));
    let out = path.moves.get(i).zip(cut).is_some_and(|(m, c)| m.arc.is_none() && c.kind != MoveKind::Rapid && c.to == m.from);
    out && midpose::change(pose.0, pose.1).is_none()
}

/// The shank and holder bands, each radius grown by the model excess and less
/// the gouge tolerance, as law (d6) reads them. A leaning band stands beside
/// the cutter, so a band no wider than it is read too, as law (c) does.
fn bands(cx: &VerifyContext) -> Vec<Band> {
    let judged = Cutter::judged(cx.tool, cx.cutter);
    let grow = cx.model_excess.max(0.0) - cx.gouge_tol;
    let real = |&(_, r, len): &Band| !(len <= 0.0 || r <= 0.0);
    judged.shank_bands().into_iter().chain(judged.holder_bands()).filter(real).map(|(above, r, len)| (above, (r + grow).max(0.0), len)).collect()
}

/// Whether this law reads `m`: a rapid with a held or stated pose off the
/// upright, a pose that is no direction included.
fn reads(m: &Move, pose: (Pose, Pose)) -> bool {
    let off = |a: Pose| a.is_some_and(|a| normalize_axis(a).is_none_or(|a| !is_upright(&a)));
    m.kind == MoveKind::Rapid && (off(pose.0) || off(pose.1))
}

/// The unit axis and the length of `m` where it is a straight run up its own
/// axis under one pose.
fn withdraws(m: &Move, pose: (Pose, Pose)) -> Option<([f64; 3], f64)> {
    let a = pose.1.and_then(normalize_axis)?;
    if m.arc.is_some() || midpose::change(pose.0, pose.1).is_some() {
        return None;
    }
    let d = [m.to.x - m.from.x, m.to.y - m.from.y, m.to.z - m.from.z];
    let h = d[0] * a[0] + d[1] * a[1] + d[2] * a[2];
    let off = [d[0] - a[0] * h, d[1] - a[1] * h, d[2] - a[2] * h];
    (h >= 0.0 && off[0].hypot(off[1]).hypot(off[2]) <= LIFT_TOL).then_some((a, h))
}

/// The space that `bands` enter on a run of `run` up their own axis, as bands
/// at the start of the run: each far end drawn out by `run`, up to the next
/// band that is as wide and ends farther out. Past that one, the wide band's
/// own place and its own far end hold the narrow one.
fn far_ends(bands: &[Band], run: f64) -> Vec<Band> {
    let far = |&(above, r, len): &Band| {
        let end = above + len;
        let wide = bands.iter().filter(|b| b.1 >= r && b.0 + b.2 > end);
        let to = wide.map(|b| b.0).fold(end + run, f64::min);
        (to > end).then_some((end, r, to - end))
    };
    bands.iter().filter_map(far).collect()
}

/// The plan boxes and the bottoms of the bands along `at`, those alone that
/// come under `top`. `flutes` are the shape inside the one band that is their
/// cylinder. `None` when one of them is no number.
fn low_bands<'f>(bands: &[Band], flutes: Option<&'f Flutes>, at: &[At], excess: f64, top: f64) -> Option<Vec<Placed<'f>>> {
    let mut out = Vec::new();
    for &(tip, a) in at {
        for &(above, r, len) in bands {
            let col = tilt_band::lean(&a, above, r, len);
            let low = tip.z + col.lo - col.dip - excess;
            let c = Point2::new(tip.x + col.off.0, tip.y + col.off.1);
            if !(low.is_finite() && c.x.is_finite() && c.y.is_finite() && col.r.is_finite()) {
                return None;
            }
            if low < top {
                out.push(Placed { tip, a, band: (above, r, len), flutes, c, r: col.r });
            }
        }
    }
    Some(out)
}

/// What the raw geometry says of rapid `m`.
enum Reading<'f> {
    /// Each band stays at or over the stock top.
    Clear,
    /// The bands that come under it, on each entry of [`Walks`] ([`parts`]).
    Low(Vec<Vec<Placed<'f>>>),
    /// It proves nothing.
    Unread,
}

/// The bands that are read on one lattice each. A leaning rapid has its first entry on one,
/// and each more way of a half turn in parts of its own. An upright rapid is read in
/// parts: its length alone is no reason to name it (#10002).
fn parts<'p, 'f>(placed: &'p [Vec<Placed<'f>>], leans: bool) -> impl Iterator<Item = &'p [Placed<'f>]> {
    placed.iter().enumerate().flat_map(move |(k, way)| {
        let most = if !leans { PART } else if k == 0 { way.len().max(1) } else { SIDE_PART };
        way.chunks(most)
    })
}

fn read<'f>(m: &Move, pose: (Pose, Pose), tool: &'f Tool, part: Part, cx: &VerifyContext) -> Reading<'f> {
    let flutes = match part {
        Part::Flutes => tool.flutes.as_ref(),
        Part::Scraped => tool.scraped.as_ref(),
        Part::Stack => None,
    };
    let bands = if part == Part::Stack { tool.stack.clone() } else { cylinder(flutes).into_iter().collect() };
    if bands.is_empty() && part != Part::Stack {
        return Reading::Clear;
    }
    let reach = bands.iter().map(|&(above, _, len)| above + len).fold(0.0, f64::max);
    let top = cx.stock_top_z - cx.z_tol;
    if !top.is_finite() {
        return Reading::Unread;
    }
    let excess = cx.model_excess.max(0.0);
    if let Some((a, run)) = withdraws(m, pose) {
        // One reading for the whole tool: the flutes are the lowest band.
        if part != Part::Stack {
            return Reading::Clear;
        }
        let whole: Vec<Band> = cylinder(tool.flutes.as_ref()).into_iter().chain(bands).collect();
        return match low_bands(&far_ends(&whole, run), None, &[(m.from, a)], excess, top) {
            None => Reading::Unread,
            Some(p) if p.is_empty() => Reading::Clear,
            Some(p) => Reading::Low(vec![p]),
        };
    }
    let Some(Walks { ways, widest }) = walks(m, pose, reach, cx.gouge_tol) else { return Reading::Unread };
    // A walk at its count cap: between two of its poses the stack can come
    // lower by that much, so only a rapid that is clear by more is clear.
    let coarse = widest > STEP + 1e-6;
    let top = if coarse { top + widest } else { top };
    match ways.iter().map(|at| low_bands(&bands, flutes, at, excess, top)).collect::<Option<Vec<_>>>() {
        None => Reading::Unread,
        Some(p) if p.iter().all(Vec::is_empty) => Reading::Clear,
        Some(_) if coarse => Reading::Unread,
        Some(p) => Reading::Low(p),
    }
}

/// The leaning rapids of `path`, and each rapid after a leaning cut, with flutes, or a
/// shank or holder band, under the stock top. Cheap: it reads no grid and no cut, so the caller cuts the program
/// ahead only when a rapid is left.
#[must_use]
pub fn leaning_stack_suspects(path: &Toolpath, cx: &VerifyContext) -> Vec<usize> {
    let Some(tool) = Tool::of(cx) else { return Vec::new() };
    let poses = midpose::poses(path);
    let first = first_leaning_cut(path, &poses);
    let after = |i: usize, m: &Move| m.kind == MoveKind::Rapid && first.is_some_and(|k| k < i);
    let rapids = path.moves.iter().zip(poses).enumerate().filter(|(i, (m, pose))| reads(m, *pose) || after(*i, m));
    let low = |m: &Move, pose, part| !matches!(read(m, pose, &tool, part, cx), Reading::Clear);
    rapids.filter(|&(_, (m, ref pose))| low(m, *pose, Part::Flutes) || low(m, *pose, Part::Stack)).map(|(i, _)| i).collect()
}

/// Name each of the `suspects` ([`leaning_stack_suspects`]) whose flutes, shank
/// or holder meet stock that stands at the rapid. `warns` are the findings so
/// far: a rapid that they name as a rapid in stock or a shank hit is not named
/// again. `bodies` as [`super::verify_bodies`] reads them.
pub fn leaning_stack_hits(
    path: &Toolpath,
    cx: &VerifyContext,
    bodies: &[std::ops::Range<usize>],
    suspects: &[usize],
    stock: &StandingStock<'_>,
    warns: &mut Vec<Warning>,
) {
    leaning_stack_hits_under(path, cx, bodies, suspects, (stock, None), warns);
}

/// [`leaning_stack_hits`] with a proof of what the program ahead cut
/// ([`super::DiveProof::cut_ahead`]), read beside the grid of `stock`.
pub fn leaning_stack_hits_under(
    path: &Toolpath,
    cx: &VerifyContext,
    bodies: &[std::ops::Range<usize>],
    suspects: &[usize],
    (stock, ahead): (&StandingStock<'_>, Option<&CutAhead<'_>>),
    warns: &mut Vec<Warning>,
) {
    let named: std::collections::HashSet<usize> = warns
        .iter()
        .filter_map(|w| match *w {
            Warning::ShankHit { at, .. } | Warning::RapidInStock { at } => Some(at),
            _ => None,
        })
        .collect();
    let open: Vec<usize> = suspects.iter().copied().filter(|i| !named.contains(i)).collect();
    if open.is_empty() {
        return;
    }
    let Some(tool) = Tool::of(cx) else { return };
    let poses = midpose::poses(path);
    // #9769: the rest model reads the upright cuts alone, and `lean_cuts` the others.
    let upright_path = upright_only_path(path, &poses, cx.mode);
    let rest = Rest::new(upright_path.as_ref().unwrap_or(path), cx, cx.gouge_tol, bodies);
    let lean_cuts = if upright_path.is_some() { LeaningCuts::new(path, &poses, cx, 0.0) } else { LeaningCuts::empty() };
    // An open shell bounds nothing: the raw stock then stands to its cap.
    let stock = &StandingStock { solid: stock.solid.filter(|s| stock.prior.is_none() && closed_shell(s)), ..*stock };
    // What the law names with each cut as an upright disc stays named, but where the
    // leaning cuts are sure to have the metal.
    let before = sure::Upright::new(path, &poses, cx, bodies, &tool.stack, stock);
    let stack = Tool { flutes: None, scraped: None, stack: tool.stack.clone() };
    let cut_by = |i: usize| lean_cuts.first().is_some_and(|k| k < i);
    for i in open {
        let (Some(m), Some(&pose)) = (path.moves.get(i), poses.get(i)) else { continue };
        let (leans, discs) = (reads(m, pose), |q| before.leaves(q, i));
        let rapid = Rapid { path, poses: &poses, at: i, discs: if leans { None } else { Some(&discs) } };
        let hit = |part: Part, scrape: bool| match read(m, pose, &tool, part, cx) {
            Reading::Clear => false,
            Reading::Unread => true,
            Reading::Low(placed) => parts(&placed, leans).any(|p| meets(&rest, &lean_cuts, (stock, ahead), &rapid, p, scrape)),
        };
        let doubt = || match read(m, pose, &stack, Part::Stack, cx) {
            Reading::Low(placed) => parts(&placed, leans).any(|p| before.names((stock, ahead), &rapid, p)) && !before.sure(&rest, stock, i),
            _ => false,
        };
        let out = leaves_cut(path, i, pose);
        // Law (d6) reads an upright rapid with each cut as an upright disc.
        if hit(Part::Stack, false) || leans && cut_by(i) && doubt() {
            warns.push(Warning::ShankHit { at: i, part: false, point: None, short_mm: 0.0 });
        } else if (out && hit(Part::Scraped, false)) || hit(Part::Flutes, out) {
            warns.push(Warning::RapidInStock { at: i });
        }
    }
}

#[cfg(test)]
#[path = "rapid_stack_lean_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "rapid_stack_lean_9769_tests.rs"]
mod tests_9769;

#[cfg(test)]
#[path = "rapid_stack_lean_10002_tests.rs"]
mod tests_10002;
