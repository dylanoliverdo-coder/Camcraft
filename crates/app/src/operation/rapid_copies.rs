//! What a path of a pattern folder meets at each of its copies (#9281).
//!
//! The path is judged one time, at the first place, and the post writes it at each enabled copy. The law of the shank and the holder
//! ([`super::rapid_stack`], #9212) runs first and its findings stand. This reading comes after it and only adds findings: the cutter,
//! and a rapid straight down, at each copy by itself. It reads the stock over the first block or beside it, less what the program
//! cuts there before this copy and less the own cuts of the path.
//!
//! - A rapid straight up starts where the move before it ended. Of the feeds, only one straight down with a tool that does not cut
//!   at its centre is read ([`super::plunge_copies`], #9347); of the others the shank and
//!   the holder are read ([`super::feed_copies`], #9342).
//! - The traverse from one copy to the next is at the clearance plane. The first-traverse law holds a plane under the stock top.
//! - A place where only an operation of another folder cuts, ahead or later in the program, shows a block too (#9280, #9299, #9356, #9431). So a path
//!   in no folder is read here when there is such a place: it has one copy, at its own place.
//! - A copy more never ends a finding: the blocks, the grid and the cuts of one copy do not depend on which others are on.
//!
//! Provenance: our own reading of the shop rule "the whole tool must clear the work on a rapid", for the document model of #3012.

use std::collections::HashMap;

use crate::cl::{Move, Toolpath};
use crate::geometry::{Point3, Triangle};
use crate::stock_sim::{Columns, DeclaredGaps, Dexel};
use crate::verify::{self, Reads, StandingStock, VerifyContext, Warning};

use super::drill_prior::PriorCell;
use super::box_cover::covers;
use super::rapid_clip::ClippedBlocks;
use super::rapid_on_the_part::OnThePart;
use super::rapid_stack::{self, RawStock, Span, TrueStock, share_a_point};
use super::stands_there::{self, There, Uncut};

pub(super) type V = [f64; 3];

/// The stock of a path for the two readings.
pub(super) struct Stock {
    pub first: TrueStock,
    copies: Copies,
}

/// The copies of a path that a pattern folder posts at more than its own place.
struct Copies {
    /// Number and shift; empty for a path that is read at the first place only.
    places: Vec<(u32, V)>,
    /// The places where only an operation of another folder cuts, less the ones that are proved to be on the part of the first
    /// place. None when they cannot be read.
    others: Option<Vec<V>>,
    /// How much longer each shift can be meant than it is (#9402).
    stretch: f64,
    /// What the part proves that earlier setups cut. None where none did: its uncut shape decides.
    one_part: Option<OnThePart>,
    /// How far a stock of this setup stands past its mesh.
    own_error: f64,
    /// What the operations ahead cut at each copy.
    cuts: Option<crate::rest::CutsThere>,
    /// A feed straight down into stock is a fault of this operation with its tool (#9347).
    plunges: bool,
    /// What stands at a place that is not on the first part, where an earlier setup cut the carried one (#9809). `Err`: not known.
    uncut: Result<Vec<Uncut>, String>,
}

/// The most copies and the most places of other folders with a block of their own that are read one by one, the most blocks near a path,
/// and the most facets of them all.
const MOST_COPIES: usize = 256;
pub(super) const MOST_OTHERS: usize = 1024;
pub(super) const MOST_SOLIDS: usize = 1024;
pub(super) const MOST_FACETS: usize = 4_000_000;
/// Two shifts nearer than this (mm) are one.
pub(super) const SAME: f64 = 1e-6;

pub(super) fn near(v: V) -> bool {
    v.iter().all(|x| x.abs() < SAME)
}

pub(super) fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

impl Stock {
    /// For the operation; `boxed`: its stock is judged as the box round it.
    pub(super) fn of(world: &flecs_ecs::prelude::World, op_name: &str, setup: Option<&str>, src: &super::SrcRef, boxed: bool, plunges: bool) -> Self {
        let mut first = TrueStock::of(world, op_name, setup, src, boxed);
        let places = crate::rest::numbered_places(world, op_name);
        let mut others = crate::rest::places_of_others(world, op_name, setup).ok();
        let stretch = crate::rest::pitch_stretch(world);
        if places.iter().all(|(_, c)| *c == [0.0; 3]) && others.as_ref().is_some_and(Vec::is_empty) {
            return Self { first, copies: Copies { places: Vec::new(), others, stretch, one_part: None, own_error: 0.0, cuts: None, plunges: false, uncut: Ok(Vec::new()) } };
        }
        let behind = crate::rest::BehindClip::of(world, op_name, setup);
        first.behind = super::rapid_clip::ClippedBlocks::of(world, &behind);
        let one_part = OnThePart::of(world, (op_name, setup), &places, &mut others, &behind, boxed);
        let own_error = if boxed { 0.0 } else { super::contour_stock::allowance(world, setup).unwrap_or(0.0) };
        // While no earlier setup cut the carried stock, the setup reads that block itself.
        let cut = crate::rest::cut_before(world, op_name, setup);
        let uncut = stands_there::uncut_blocks(world, op_name, setup, &first.behind).map(|all| all.into_iter().filter(|u| cut || u.behind).collect());
        Self { first, copies: Copies { places, others, stretch, one_part, own_error, cuts: crate::rest::CutsThere::of(world, op_name, setup).ok(), plunges, uncut } }
    }
}

impl Stock {
    /// The shift of each place where the program cuts the path (#8648).
    pub(super) fn shifts(&self) -> Vec<V> {
        if self.copies.places.is_empty() { vec![[0.0; 3]] } else { self.copies.places.iter().map(|(_, c)| *c).collect() }
    }

    /// The same in the frame of a 3+2 plane, without the cuts: they are upright. The post writes a tilted path at no copy, so the
    /// second reading is for an index of A0 B0, and for the own place beside a block of another folder (#9280).
    pub(super) fn in_plane(&self, frame: &crate::cl::TiltedFrame) -> Self {
        let zero = frame.to_local(Point3::new(0.0, 0.0, 0.0));
        let turned = |c: &V| {
            let p = frame.to_local(Point3::new(c[0], c[1], c[2]));
            [p.x - zero.x, p.y - zero.y, p.z - zero.z]
        };
        let others = self.copies.others.as_ref().map(|o| o.iter().map(turned).collect::<Vec<_>>());
        let beside = others.as_ref().is_none_or(|o| !o.is_empty());
        let places = if frame.is_upright() { self.copies.places.iter().map(|(n, c)| (*n, turned(c))).collect() } else if beside { vec![(1, [0.0; 3])] } else { Vec::new() };
        Self { first: self.first.in_plane(frame), copies: Copies { places, others, stretch: self.copies.stretch, one_part: self.copies.one_part.clone(), own_error: self.copies.own_error, cuts: None, plunges: self.copies.plunges, uncut: self.copies.uncut.as_ref().map(|all| all.iter().map(|u| u.in_plane(frame)).collect()).map_err(Clone::clone) } }
    }
}

/// What the program cuts of a stock at the copy with that index.
pub(super) type CutAt<'a> = &'a dyn Fn(usize, Dexel) -> Dexel;

/// The blocks near a path, each one at a place where a copy has it, and for each copy the ones that it has.
#[derive(Default)]
pub(super) struct AtCopies {
    pub(super) solids: Vec<Vec<Triangle>>,
    pub(super) of: Vec<Vec<usize>>,
    /// The solid is one of the setup, and it stands as at the first place, where the path was planned.
    pub(super) unmoved: Vec<bool>,
}

impl Copies {
    /// The blocks that can stand: the one of the first place, and one for each copy that does not surely share it (`shared`: a point
    /// of the stock is in the two). That proof is not made between two other copies: where the block of the one is, is not known. Each
    /// one of `others` shows a block in the same way. With each: does it stand on the first block that is on the table, by `on_the_first`
    /// and by the part that is left of it? That can be so where a narrower declared stock proves nothing (#9445, #9809).
    fn blocks(&self, others: &[V], shared: impl Fn(V) -> bool, on_the_first: impl Fn(V) -> bool) -> Vec<(V, bool)> {
        // The proof by the cut part is one more condition, or it has the cuts of the stock itself.
        let (part, declared) = (self.one_part.as_ref(), |c: V| self.one_part.as_ref().is_some_and(|p| p.alone) || shared(c));
        let copies = self.places.iter().enumerate().map(|(i, (_, c))| (*c, part.is_none_or(|p| p.copies.get(i) == Some(&true))));
        let others = others.iter().enumerate().map(|(i, c)| (*c, part.is_none_or(|p| p.others.get(i) == Some(&true))));
        let past = copies.chain(others).filter(|(c, left)| !(*left && declared(*c))).map(|(c, left)| (c, near(c) || left && on_the_first(c)));
        std::iter::once(([0.0; 3], true)).chain(past).collect()
    }

    /// The cut part proves each place, however many they are. In a carried stock the proved ones of the others are out.
    fn all_proved(&self) -> bool {
        self.others.as_ref().is_some_and(Vec::is_empty) && self.one_part.as_ref().is_some_and(|p| p.alone && p.copies.iter().all(|on| *on))
    }

    /// [`Self::blocks`] for the stock `solids`. `None` when that is too much to read. `true_shape`: the solids are the stock and not a
    /// box round it. `behind` must agree with each proof: the stock can be declared larger than the block that stands (#9445).
    fn blocks_of(&self, solids: &[&[Triangle]], true_shape: bool, behind: &ClippedBlocks) -> Option<Vec<(V, bool)>> {
        if self.places.len() > MOST_COPIES {
            return None;
        }
        let others = self.others.as_ref()?;
        // A place on the first block costs only its proof, so many of them refuse no path (#9299).
        let facets = solids.iter().fold(0usize, |n, s| n.saturating_add(s.len()));
        if others.len() > MOST_OTHERS && others.len().saturating_mul(facets) > MOST_FACETS {
            return None;
        }
        let blocks = self.blocks(others, |v| true_shape && behind.shared(v) && solids.iter().any(|a| solids.iter().any(|b| share_a_point(a, b, v, self.stretch))), |v| behind.on_the_first(v));
        (blocks.len() <= MOST_COPIES + MOST_OTHERS).then_some(blocks)
    }

    /// `solids` as the copies have them, in the frame of the path, where they come into `reach`. `None` when that is too much to read,
    /// and when the work is cancelled. The uncut block at a place that is not on the first one is [`stands_there`]'s.
    fn at_copies(&self, blocks: &[(V, bool)], solids: &[&[Triangle]], reach: Span) -> Option<AtCopies> {
        let spans: Vec<Span> = solids.iter().map(|f| Span::of(f.iter().flat_map(|t| [t.a, t.b, t.c]))).collect();
        let (mut out, mut known, mut facets) = (AtCopies::default(), HashMap::new(), 0usize);
        for (_, c) in &self.places {
            camcraft_motion::cancel::check_inner().ok()?;
            let mut mine = Vec::new();
            for v in blocks.iter().map(|(b, _)| sub(*c, *b)) {
                for (k, (f, _)) in solids.iter().zip(&spans).enumerate().filter(|(_, (_, own))| own.moved([-v[0], -v[1]]).meets(reach)) {
                    let key = (k, v.map(|x| (x / SAME).round() as i64));
                    if let Some(at) = known.get(&key) {
                        mine.push(*at);
                        continue;
                    }
                    facets = facets.saturating_add(f.len());
                    if out.solids.len() >= MOST_SOLIDS || facets > MOST_FACETS {
                        return None;
                    }
                    let to = |p: Point3| Point3::new(p.x - v[0], p.y - v[1], p.z - v[2]);
                    known.insert(key, out.solids.len());
                    mine.push(out.solids.len());
                    out.unmoved.push(near(v));
                    out.solids.push(f.iter().map(|t| Triangle::new(to(t.a), to(t.b), to(t.c))).collect());
                }
            }
            out.of.push(mine);
        }
        Some(out)
    }
}

/// The points that hold `m` between them: an arc can go far past its two ends.
fn held(m: &Move, tol: f64) -> Vec<Point3> {
    if m.arc.is_none() { vec![m.from, m.to] } else { m.segments3(tol).into_iter().flat_map(|(a, b)| [a, b]).chain([m.from, m.to]).collect() }
}

/// The area that the tool sweeps on the moves `at` of `path`.
pub(super) fn swept(path: &Toolpath, cx: &VerifyContext, at: &[usize]) -> Span {
    Span::of(at.iter().filter_map(|i| path.moves.get(*i)).flat_map(|m| held(m, cx.gouge_tol))).grown(widest(cx) + 1.0)
}

/// One side of a column for all copies: from the tool, and from the area of all the moves `at`.
pub(super) fn side(path: &Toolpath, cx: &VerifyContext, at: &[usize]) -> f64 {
    let [x0, y0, x1, y1] = swept(path, cx, at).0;
    (cx.tool.radius / 8.0).clamp(0.05, 1.0).max((x1 - x0).max(y1 - y0) / 1000.0)
}

/// The columns of `solids` that stand over the first block or beside it, near the moves `at` of `path`, less what `cut` takes: the
/// grid of the program ahead does not have them. `None` when there is no such one. The mesh error `cx.model_excess` grows the raw
/// stock here and not the tool: what a cut took is known, so the cutter goes back into its own slot in a stock of a coarse mesh.
/// The columns have the side `cell` and lie on one lattice for all copies. A column that a part of such stock touches has the height of
/// that part, also where the stock is thinner than the column (#9331).
///
/// # Errors
/// A solid or a lattice that cannot be read.
pub(super) fn past_the_first(path: &Toolpath, cx: &VerifyContext, (at, cell): (&[usize], f64), (solids, first): (&[&[Triangle]], &[Triangle]), cut: impl FnOnce(Dexel) -> Dexel) -> Result<Option<Dexel>, String> {
    // A column at the edge of the window reads the ones round it.
    let more = cx.model_excess + 3.0 * cell;
    let stock = Span::of(solids.iter().copied().flatten().flat_map(|t| [t.a, t.b, t.c]));
    let area = swept(path, cx, at).grown(more).meet(stock.grown(more));
    let [x0, y0, x1, y1] = area.0;
    if x1 <= x0 || y1 <= y0 {
        return Ok(None);
    }
    if let Some((bottom, top)) = covers(first, area.meet(stock))
        && solids.iter().copied().flatten().flat_map(|t| [t.a.z, t.b.z, t.c.z]).all(|z| z >= bottom - SAME && z <= top + SAME)
    {
        return Ok(None);
    }
    let (low, high) = (|v: f64| (v / cell).floor() * cell, |v: f64| (v / cell).ceil() * cell);
    let lattice = Dexel::block(low(x0), low(y0), high(x1), high(y1), cx.stock_top_z, cell).map_err(|e| e.to_string())?;
    // A first block that is no closed shell bounds nothing, so it takes no part of the others away.
    let shell = if verify::closed_solids(&[first.to_vec()]) { first } else { &[] };
    let go = || camcraft_motion::cancel::check_inner().map_err(|e| e.to_string());
    let mut all: Option<DeclaredGaps> = None;
    for solid in solids {
        go()?;
        all = match (all, crate::rest::gaps_touched(&lattice, solid, (first, shell), go)?) {
            (Some(all), Some(here)) => Some(all.and(&here)?),
            (all, here) => all.or(here),
        };
    }
    let Some(gaps) = all else { return Ok(None) };
    let air = lattice.with_tops(&vec![f64::NEG_INFINITY; lattice.nx * lattice.ny]);
    Ok(Some(cut(grown(&gaps.fill(&air, Ok)?, cx.model_excess)?)))
}

/// `dex` with each column as high as the highest one within `by` of it, plus `by`.
fn grown(dex: &Dexel, by: f64) -> Result<Dexel, String> {
    if by <= 0.0 {
        return Ok(dex.clone());
    }
    let cells = (by / dex.cell).ceil();
    if !cells.is_finite() || cells > 64.0 {
        return Err("the mesh error of the stock is too large".into());
    }
    let (n, nx, ny) = (cells as usize, dex.nx, dex.ny);
    let high = |of: &dyn Fn(usize) -> f64, at: usize, len: usize| (at.saturating_sub(n)..(at + n + 1).min(len)).map(of).fold(f64::NEG_INFINITY, f64::max);
    let along: Vec<f64> = (0..nx * ny).map(|k| high(&|i| dex.top_at(i + k / nx * nx), k % nx, nx)).collect();
    let tops: Vec<f64> = (0..nx * ny).map(|k| high(&|j| along[k % nx + j * nx], k / nx, ny) + by).collect();
    Ok(dex.with_tops(&tops))
}

/// The box round `facets`; `None` for no facet, and for a point that is no number.
pub(super) fn box_round(facets: &[Triangle]) -> Option<Vec<Triangle>> {
    if facets.iter().any(|t| ![t.a, t.b, t.c].iter().all(|p| p.is_finite())) {
        return None;
    }
    let b = crate::setup_align::bounds(facets.iter().flat_map(|t| [t.a, t.b, t.c]))?;
    Some(crate::geometry::cube(b.min, b.max).facets.to_vec())
}

/// The largest radius of the cutter, the shank and the holder.
fn widest(cx: &VerifyContext) -> f64 {
    verify::wide_bands(cx.tool, cx.cutter, cx.model_excess).iter().map(|(_, r)| *r).fold(cx.tool.radius + cx.model_excess.max(0.0), f64::max)
}

/// [`rapid_stack::judge`], and then each rapid of the whole tool, each plunge, and the shank and the holder on each feed, at each copy. A note names the first copy where
/// such a reading finds more.
pub(super) fn judge(path: &Toolpath, cx: &VerifyContext, bodies: &[std::ops::Range<usize>], raw: &RawStock<'_>, stock: &Stock, prior: Option<&mut PriorCell>, warns: &mut Vec<Warning>) -> Vec<String> {
    rapid_stack::judge(path, cx, bodies, raw, prior, warns);
    let copies = &stock.copies;
    let Some(first) = raw.solid.filter(|_| !copies.places.is_empty()) else { return Vec::new() };
    let carried = raw.carried.carried.as_ref();
    let (solids, error) = carried.map_or_else(|| (vec![first], 0.0), |c| (c.solids.iter().map(Vec::as_slice).collect(), c.error));
    // The copies of one folder are on one level. A block of another folder can stand higher along the tool: in a turned setup, and
    // for a tilted tool (#9280).
    let rise = copies.others.iter().flatten().map(|c| c[2]).fold(0.0, f64::max);
    // A mesh of unknown fidelity, or one that is no closed shell, bounds nothing: the box round it does.
    let known = (raw.known || carried.is_some()) && solids.iter().all(|s| verify::closed_solids(&[s.to_vec()]));
    let round: Option<Vec<Vec<Triangle>>> = if known { Some(Vec::new()) } else { solids.iter().map(|s| box_round(s)).collect() };
    let bounded = round.is_some();
    let round = round.unwrap_or_default();
    let solids = if known { solids } else { round.iter().map(Vec::as_slice).collect() };
    let true_shape = known && (carried.is_some() || !raw.carried.boxed);
    let behind = &raw.carried.behind;
    let blocks = copies.blocks_of(&solids, true_shape, behind);
    let beside = if blocks.as_ref().is_some_and(|b| b.iter().all(|(_, first)| *first)) { 0.0 } else { behind.error };
    // The true side of a round bar stands past the flats of its mesh.
    let cx = &VerifyContext { model_excess: (raw.excess.max(0.0) + error).max(copies.own_error).max(beside), stock_top_z: cx.stock_top_z + rise, ..cx.clone() };
    // Carried bodies can sit lower than the bounding box in `raw.solid` (#9539).
    let carried_first: Vec<Triangle> = carried.map(|_| solids.iter().copied().flatten().copied().collect()).unwrap_or_default();
    let first = if carried.is_some() { carried_first.as_slice() } else { first };
    let reach = Span::of(path.moves.iter().flat_map(|m| held(m, cx.gouge_tol))).grown(widest(cx) + 1.0);
    let unproved = blocks.as_ref().map(|b| b.iter().filter(|(_, first)| !first).map(|(b, _)| *b).collect::<Vec<V>>()).or_else(|| (copies.all_proved() && behind.standing() == Ok(None)).then(Vec::new));
    let near = blocks.and_then(|blocks| copies.at_copies(&blocks, &solids, reach)).filter(|_| bounded && cx.model_excess.is_finite());
    // Each copy has the box of the first place under it: nothing stands past that box, when no block of another folder is higher (#9280).
    let on_its_level = copies.others.as_ref().is_some_and(|o| copies.places.iter().map(|(_, c)| c).chain(o).all(|c| c[2] == 0.0));
    let all_in_it = |at: &[usize]| cx.model_excess.is_finite() && !raw.carried.boxed && on_its_level && covers(first, swept(path, cx, at)).is_some();
    let there = |k: usize, dex: Dexel| match (&copies.cuts, copies.places.get(k)) {
        (Some(cuts), Some((_, at))) => cuts.cut(*at, dex),
        _ => dex,
    };
    let there: Option<CutAt<'_>> = Some(&there);
    let plunges = copies.plunges.then(|| super::plunge_copies::judge(path, cx, bodies, (&copies.places, there), near.as_ref(), &all_in_it, warns)).flatten();
    let rapids = rapids(path, cx, bodies, (&copies.places, there, first, Some(stands_there::highest(copies.uncut.as_deref()) + rise)), near.as_ref(), &all_in_it, warns);
    let feeds = super::feed_copies::judge(path, cx, bodies, (&copies.places, there, first), near.as_ref(), &all_in_it, warns);
    let there = There { places: &copies.places, unproved, uncut: copies.uncut.as_deref(), cuts: copies.cuts.as_ref(), plunges: copies.plunges, rise };
    let beside = stands_there::judge(path, cx, bodies, &there, warns);
    rapids.into_iter().chain(plunges).chain(feeds).chain(beside).collect()
}

/// The copies, what is cut at each, the first place, and the highest uncut block for the note (`None`: the uncut blocks are read).
type Read<'a> = (&'a [(u32, V)], Option<CutAt<'a>>, &'a [Triangle], Option<f64>);

/// Each rapid of the whole tool at each copy, against the solids `near`; `None` where they cannot be read.
pub(super) fn rapids(path: &Toolpath, cx: &VerifyContext, bodies: &[std::ops::Range<usize>], (places, cuts, first, high): Read<'_>, near: Option<&AtCopies>, all_in_it: &dyn Fn(&[usize]) -> bool, warns: &mut Vec<Warning>) -> Option<String> {
    let low = verify::rapid_suspects(path, cx, None, Reads::Whole);
    if low.is_empty() {
        return None;
    }
    let Some(near) = near else {
        return if all_in_it(&low) { None } else { unread(path, cx, &low, warns) };
    };
    let mut hit: Vec<Vec<usize>> = Vec::with_capacity(near.solids.len());
    for s in &near.solids {
        if camcraft_motion::cancel::check_inner().is_err() {
            return unread(path, cx, &low, warns);
        }
        hit.push(verify::rapid_unproved(path, cx, std::slice::from_ref(s), 0.0, &low, Reads::Whole));
    }
    let cell = side(path, cx, &low);
    let exact = VerifyContext { model_excess: 0.0, stock_top_z: cx.stock_top_z + cx.model_excess, ..cx.clone() };
    let mut said = None;
    for (i, ((n, at), mine)) in places.iter().zip(&near.of).enumerate() {
        let met = || mine.iter().filter(|k| !hit[**k].is_empty());
        let mut struck: Vec<usize> = met().flat_map(|k| hit[*k].iter().copied()).collect();
        struck.sort_unstable();
        struck.dedup();
        if struck.is_empty() {
            continue;
        }
        let solids: Vec<&[Triangle]> = met().map(|k| near.solids[*k].as_slice()).collect();
        let before = warns.len();
        match past_the_first(path, cx, (&struck, cell), (&solids, first), |dex| match cuts {
            Some(cuts) => cuts(i, dex),
            None => dex,
        }) {
            Ok(None) => {}
            Ok(Some(grid)) => {
                let standing = StandingStock { solid: None, outline: None, facets: None, prior: Some(&Columns::of_grid(&grid)) };
                verify::rapid_hits(path, &exact, bodies, (&struck, Reads::Whole), &standing, warns);
            }
            Err(_) => return unread(path, cx, &low, warns),
        }
        if warns.len() > before && said.is_none() {
            let whose = whose(places, *n, *at);
            // With an uncut block beside a copy a cut ahead need not end the hold, so no note offers it then.
            let (top, way) = high.map_or((exact.stock_top_z, "the uncut block"), |h| if h.is_finite() { (exact.stock_top_z.max(h), "it") } else { (exact.stock_top_z, "it, or cut that stock ahead at each copy") });
            said = Some(format!("{whose}: a rapid goes into stock that stands there, up to Z{top:.3} at most, and not at the first place - raise the R plane or the Retract over {way}"));
        }
    }
    said
}

/// How a note starts for a path that is read at its own place only, beside a block of another folder.
pub(super) const SHOWN: &str = "a copy of another pattern folder shows a block here";

/// The copy `n` at `at` for a note, or [`SHOWN`].
pub(super) fn whose(places: &[(u32, V)], n: u32, at: V) -> String {
    if places.len() > 1 || at != [0.0; 3] { format!("copy {n} of the pattern folder") } else { SHOWN.to_owned() }
}

/// The stock at the copies cannot be read, so no low rapid is clear.
pub(super) fn unread(path: &Toolpath, cx: &VerifyContext, low: &[usize], warns: &mut Vec<Warning>) -> Option<String> {
    let stack = verify::rapid_stack_suspects(path, cx, None);
    let named = |at: usize| warns.iter().any(|w| matches!(*w, Warning::ShankHit { at: i, .. } | Warning::RapidInStock { at: i } if i == at));
    let new: Vec<usize> = low.iter().copied().filter(|at| !named(*at)).collect();
    warns.extend(new.iter().map(|&at| if stack.contains(&at) { Warning::ShankHit { at, part: false, point: None, short_mm: 0.0 } } else { Warning::RapidInStock { at } }));
    (!new.is_empty()).then(|| "the stock at the copies of the pattern folder cannot be read, so each rapid under the stock top is held - put the R plane and the Retract over the stock".to_owned())
}
