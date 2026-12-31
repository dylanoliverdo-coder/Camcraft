//! #9001: generate's wiring of `verify::rapid_stack_hits` - the shank and the holder on a lateral rapid, read against the stock that stands beside or under the cutter; our own reading of the shop rule "the whole tool must clear the work on a rapid", no vendor material consulted.

use crate::cl::Toolpath;
use crate::geometry::{Point3, Triangle, slice};
use crate::stock_sim::{Columns, DeclaredGaps, Dexel};
use crate::verify::{self, StandingStock, VerifyContext, Warning};

use super::drill_prior::PriorCell;
use super::material::FOOTPRINT_SAMPLES;
use super::rapid_clip::ClippedBlocks;

#[path = "rapid_stack_carried.rs"]
mod carried;
pub(super) use carried::Carried;

/// The raw stock that [`judge`] reads, in the frame of the path.
pub(super) struct RawStock<'a> {
    /// The solid of the raw stock (`stock_top_law::kerf_stock`). In a setup that
    /// takes its stock from an earlier one it is the box round that stock.
    pub solid: Option<&'a [Triangle]>,
    /// Its chord is known (#1056).
    pub known: bool,
    /// `material::judged_excess`.
    pub excess: f64,
    /// The true shape of a carried stock, and the places of the copies.
    pub carried: &'a TrueStock,
}

/// Where the stock is, beside the box that the other laws read.
pub(super) struct TrueStock {
    /// The true shape of a carried stock, where it is proved.
    pub(super) carried: Option<Carried>,
    /// The solid that holds the true round of an uncut round stock (#9258). It
    /// is read in place of the raw solid, a mesh in that round.
    cover: Option<Vec<Triangle>>,
    /// Its stock is judged as the box round it.
    pub(super) boxed: bool,
    /// The places of a path that a pattern folder posts at more than its own
    /// one (#9212). Empty for a path that is read at the first place only.
    places: Vec<[f64; 3]>,
    /// There are more copies than are read one by one.
    too_many: bool,
    /// An earlier setup has cut the carried stock: two of the parts can stand
    /// nearer to each other than their uncut blocks could.
    cut_before: bool,
    /// How much longer each shift can be meant than it is (#9402).
    stretch: f64,
    /// What the operations ahead cut at each copy in the same way.
    cuts: Option<crate::rest::SharedCuts>,
    /// The blocks that stand where the setup declares a stock of another size.
    pub(super) behind: ClippedBlocks,
}

/// The most copies, and the most blocks near a path, that are read one by one.
const MOST_COPIES: usize = 256;
/// Two shifts nearer than this (mm) are one.
const SAME: f64 = 1e-6;

impl TrueStock {
    /// For the operation; `boxed`: its stock is judged as the box round it.
    pub(super) fn of(world: &flecs_ecs::prelude::World, op_name: &str, setup: Option<&str>, src: &super::SrcRef, boxed: bool) -> Self {
        let cover = if boxed { None } else { super::round_cover::of(world, setup, src) };
        let carried = boxed.then(|| Carried::of(world, op_name, setup)).flatten();
        let places = crate::rest::places(world, op_name);
        let (too_many, stretch) = (places.len() > MOST_COPIES, crate::rest::pitch_stretch(world));
        if places == [[0.0; 3]] || too_many {
            return Self { carried, cover, boxed, places: Vec::new(), too_many, cut_before: false, stretch, cuts: None, behind: ClippedBlocks::NONE };
        }
        let cut_before = boxed && crate::rest::cut_before(world, op_name, setup);
        Self { carried, cover, boxed, places, too_many, cut_before, stretch, cuts: crate::rest::SharedCuts::of(world, op_name, setup).ok(), behind: ClippedBlocks::NONE }
    }

    /// The raw solid is a box round what stands (#8770): that box is read.
    pub(super) fn read_the_box(&mut self) {
        (self.carried, self.cover) = (None, None);
    }

    /// The same in the frame of a 3+2 plane, without the cuts: they are upright.
    pub(super) fn in_plane(&self, frame: &crate::cl::TiltedFrame) -> Self {
        let zero = frame.to_local(Point3::new(0.0, 0.0, 0.0));
        let turned = |c: &[f64; 3]| {
            let p = frame.to_local(Point3::new(c[0], c[1], c[2]));
            [p.x - zero.x, p.y - zero.y, p.z - zero.z]
        };
        Self { carried: self.carried.as_ref().map(|c| c.in_plane(frame)), cover: self.cover.as_ref().map(|c| frame.local_facets(c)), boxed: self.boxed, places: self.places.iter().map(turned).collect(), too_many: self.too_many, cut_before: self.cut_before, stretch: self.stretch, cuts: None, behind: self.behind.in_plane(frame) }
    }

    /// How the places see the blocks: the shift of each place from each block.
    /// The block of the first place always stands. Two blocks cannot be in one
    /// place, so a copy stands on a block before it when a point of the stock is
    /// in the two (`shared`). Without that proof it has a block of its own, and
    /// the path is read there too, as at the first place: no width of the stock
    /// decides, so a wrong one can hide no block. The first block is
    /// always read at the first place, also with copy 1 off, as for a path in no
    /// folder: a copy can only add a refusal.
    fn shifts(&self, shared: impl Fn([f64; 3]) -> bool) -> Vec<[f64; 3]> {
        let from = |c: &[f64; 3], b: &[f64; 3]| [c[0] - b[0], c[1] - b[1], c[2] - b[2]];
        let mut blocks = vec![[0.0; 3]];
        for c in &self.places {
            if blocks.iter().all(|b| !shared(from(c, b))) {
                blocks.push(*c);
            }
        }
        let mut out: Vec<[f64; 3]> = blocks.iter().flat_map(|b| self.places.iter().map(|c| from(c, b))).collect();
        out.push([0.0; 3]);
        out.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        out.dedup_by(|a, b| a.iter().zip(b.iter()).all(|(a, b)| (a - b).abs() < SAME));
        out
    }

    /// `solids` as the copies have them, in the frame of the path, where they
    /// come into `reach`. `None` when that is too much to read. `true_shape`:
    /// the solids are the stock and not a box round it. `cover`: the one solid
    /// as it is read. The mesh itself decides which copies share a block: two
    /// covers can meet where the rounds in them do not.
    fn at_copies(&self, solids: &[&[Triangle]], cover: Option<&[Triangle]>, true_shape: bool, reach: Span) -> Option<Vec<Vec<Triangle>>> {
        if self.too_many {
            return None;
        }
        let shifts = self.shifts(|v| true_shape && !self.cut_before && self.behind.shared(v) && solids.iter().any(|a| solids.iter().any(|b| share_a_point(a, b, v, self.stretch))));
        let mut out = Vec::new();
        for f in cover.map_or_else(|| solids.to_vec(), |c| vec![c]) {
            let own = Span::of(f.iter().flat_map(|t| [t.a, t.b, t.c]));
            for c in &shifts {
                if !own.moved([-c[0], -c[1]]).meets(reach) {
                    continue;
                }
                let to = |p: Point3| Point3::new(p.x - c[0], p.y - c[1], p.z - c[2]);
                out.push(f.iter().map(|t| Triangle::new(to(t.a), to(t.b), to(t.c))).collect());
            }
        }
        (out.len() <= MOST_COPIES).then_some(out)
    }
}

/// Is a point found that is in the solid `a` and in `b` moved by `v`? `false`
/// is no proof that there is none. Two that would be clear of each other with a
/// shift that is `stretch` times as long stand beside each other (#9402).
pub(super) fn share_a_point(a: &[Triangle], b: &[Triangle], v: [f64; 3], stretch: f64) -> bool {
    [stretch, 1.0].iter().all(|by| meet_in_a_point(a, b, v.map(|x| x * by)))
}

fn meet_in_a_point(a: &[Triangle], b: &[Triangle], v: [f64; 3]) -> bool {
    let ends = |f: &[Triangle]| crate::setup_align::bounds(f.iter().flat_map(|t| [t.a, t.b, t.c]));
    let (Some(p), Some(q)) = (ends(a), ends(b)) else { return false };
    let lo = [p.min.x.max(q.min.x + v[0]), p.min.y.max(q.min.y + v[1]), p.min.z.max(q.min.z + v[2])];
    let hi = [p.max.x.min(q.max.x + v[0]), p.max.y.min(q.max.y + v[1]), p.max.z.min(q.max.z + v[2])];
    if (0..3).any(|k| lo[k] + SAME >= hi[k]) {
        return false;
    }
    // The middle first; no point is on a plane of symmetry.
    const PARTS: [f64; 5] = [0.503, 0.307, 0.709, 0.103, 0.911];
    let at = |k: usize, f: f64| lo[k] + f * (hi[k] - lo[k]);
    PARTS.iter().any(|z| PARTS.iter().any(|y| PARTS.iter().any(|x| {
        let p = Point3::new(at(0, *x), at(1, *y), at(2, *z));
        inside(a, p) && inside(b, Point3::new(p.x - v[0], p.y - v[1], p.z - v[2]))
    })))
}

/// Is `p` in the closed shell `f`? The line along Z through it goes out through
/// an odd count of facets, up and down. A line through an edge proves nothing.
fn inside(f: &[Triangle], p: Point3) -> bool {
    let (mut up, mut down) = (0usize, 0usize);
    for t in f {
        let side = |a: Point3, b: Point3| (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x);
        let (u, v, w) = (side(t.b, t.c), side(t.c, t.a), side(t.a, t.b));
        if (u < 0.0 || v < 0.0 || w < 0.0) && (u > 0.0 || v > 0.0 || w > 0.0) {
            continue;
        }
        let all = u + v + w;
        if all == 0.0 {
            continue; // a facet along the line
        }
        if u == 0.0 || v == 0.0 || w == 0.0 {
            return false;
        }
        if (u * t.a.z + v * t.b.z + w * t.c.z) / all > p.z { up += 1 } else { down += 1 }
    }
    up % 2 == 1 && down % 2 == 1
}

/// A box in XY: x0, y0, x1, y1.
#[derive(Clone, Copy)]
pub(super) struct Span(pub(super) [f64; 4]);

impl Span {
    pub(super) fn of(points: impl Iterator<Item = Point3>) -> Self {
        let none = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
        Self(points.fold(none, |s, p| [s[0].min(p.x), s[1].min(p.y), s[2].max(p.x), s[3].max(p.y)]))
    }

    pub(super) fn moved(self, v: [f64; 2]) -> Self {
        let s = self.0;
        Self([s[0] + v[0], s[1] + v[1], s[2] + v[0], s[3] + v[1]])
    }

    pub(super) fn grown(self, r: f64) -> Self {
        let s = self.0;
        Self([s[0] - r, s[1] - r, s[2] + r, s[3] + r])
    }

    pub(super) fn meet(self, o: Self) -> Self {
        let (s, o) = (self.0, o.0);
        Self([s[0].max(o[0]), s[1].max(o[1]), s[2].min(o[2]), s[3].min(o[3])])
    }

    /// A box that is not known meets each other one.
    pub(super) fn meets(self, o: Self) -> bool {
        let m = self.meet(o).0;
        !(m[0] > m[2] || m[1] > m[3])
    }
}

/// The columns of `solids` that stand over the first block or beside it, near
/// the rapids `at` of `path`, less `cuts`: the grid of the program ahead does
/// not have them. `None` when there is no such one.
///
/// # Errors
/// A solid or a lattice that cannot be read.
fn past_the_first(path: &Toolpath, cx: &VerifyContext, at: &[usize], (solids, first): (&[Vec<Triangle>], &[Triangle]), cuts: Option<&crate::rest::SharedCuts>) -> Result<Option<Dexel>, String> {
    let ends = at.iter().filter_map(|i| path.moves.get(*i)).flat_map(|m| [m.from, m.to]);
    let stock = Span::of(solids.iter().flatten().flat_map(|t| [t.a, t.b, t.c]));
    let area = Span::of(ends).grown(widest(cx) + 1.0).meet(stock);
    let [x0, y0, x1, y1] = area.0;
    if x1 <= x0 || y1 <= y0 {
        return Ok(None);
    }
    // The side that the holder law has where no grid is ahead.
    let cell = (cx.tool.radius / 8.0).clamp(0.05, 1.0).max((x1 - x0).max(y1 - y0) / 1000.0);
    let lattice = Dexel::block(x0, y0, x1, y1, cx.stock_top_z, cell).map_err(|e| e.to_string())?;
    let mut all: Option<DeclaredGaps> = None;
    for solid in solids {
        camcraft_motion::cancel::check_inner().map_err(|e| e.to_string())?;
        all = match (all, crate::rest::gaps_between(&lattice, solid, first)?) {
            (Some(all), Some(here)) => Some(all.and(&here)?),
            (all, here) => all.or(here),
        };
    }
    let air = lattice.with_tops(&vec![f64::NEG_INFINITY; lattice.nx * lattice.ny]);
    all.map(|gaps| gaps.fill(&air, |dex| match cuts {
        Some(cuts) => cuts.cut(dex),
        None => Ok(dex),
    })).transpose()
}

/// The box round `facets`.
fn box_round(facets: &[Triangle]) -> Option<Vec<Triangle>> {
    let b = crate::setup_align::bounds(facets.iter().flat_map(|t| [t.a, t.b, t.c]))?;
    Some(crate::geometry::cube(b.min, b.max).facets.to_vec())
}

/// The largest radius of a shank or a holder that the law reads.
fn widest(cx: &VerifyContext) -> f64 {
    verify::wide_bands(cx.tool, cx.cutter, cx.model_excess).iter().map(|(_, r)| *r).fold(0.0, f64::max)
}

/// Name each lateral rapid whose shank or holder meets standing stock, in
/// the frame that `cx` was judged in. An unknown chord of the raw stock gives
/// an outline, never a proof of air.
///
/// A carried stock is judged as the box round it, and a round does not fill the
/// corners of that box. So a rapid that meets the box is read against the true
/// solids too ([`Carried`]), and one that clears them is clear. The box stands
/// for each other rapid, and where the shape is not proved.
///
/// A path that a pattern folder posts at more than one place is clear when it
/// clears the true solids at each of them (#9212). The raw stock is the one at
/// the first place, and so is the grid of the program ahead. So what a copy
/// meets over that stock or beside it is read by itself ([`past_the_first`]),
/// less the cuts of this path and of the operations ahead that cut each copy in
/// the same way. What another one cut there counts as standing.
///
/// The program ahead is cut only when the raw stock does not clear a
/// rapid. It is read on the sure grid (#6224); where a carried stock has
/// none, on the grid of this setup's own cuts over the stock that entered
/// it uncut (#7236). With neither, and in a 3+2 plane's frame (`prior` is
/// `None`), the raw stock stands, as for the cutter's own rapid law. The law
/// of the leaning rapids then reads the upright operations ahead alone. For a
/// carried stock it has no grid at all (#10002): the one true solid stands, or the
/// box, also where an earlier setup cut it. And a raw stock of unknown chord
/// stands whole. So that law can name a rapid in such air. The way round is a
/// Retract over the stock, or the operation in the setup of that cut.
///
/// `excess` is `material::judged_excess`, the number that `stamp_9001` reads:
/// the mark of an unknown chord is not in it. As a number the mark would put
/// each holder through the block, and a vouch does not judge the path again.
pub(super) fn judge(
    path: &Toolpath,
    cx: &VerifyContext,
    bodies: &[std::ops::Range<usize>],
    raw: &RawStock<'_>,
    prior: Option<&mut PriorCell>,
    warns: &mut Vec<Warning>,
) {
    // #9258: a round is read to its true circle. Where it does not stand upright
    // the circle is over the top of the mesh too.
    let cover = raw.carried.cover.as_deref().filter(|_| raw.known && raw.solid.is_some());
    let stock = cover.or(raw.solid);
    let stock_top_z = cover.into_iter().flatten().flat_map(|t| [t.a.z, t.b.z, t.c.z]).fold(cx.stock_top_z, f64::max);
    let cx = &VerifyContext { model_excess: raw.excess, stock_top_z, ..cx.clone() };
    let solid = stock.filter(|_| raw.known);
    let mut suspects = verify::rapid_stack_suspects(path, cx, solid);
    // #9056, #9395: the leaning rapids with the whole tool, on the same reading of the stock at the first place.
    let leaning = verify::leaning_stack_suspects(path, cx);
    let TrueStock { carried, boxed, places, too_many, .. } = raw.carried;
    if places.is_empty() && !too_many {
        if let Some(carried) = carried {
            suspects = verify::rapid_stack_unproved(path, cx, &carried.solids, carried.error, &suspects);
        }
    } else if let Some((mesh, first)) = raw.solid.zip(stock) {
        let (solids, error) = carried.as_ref().map_or_else(|| (vec![mesh], 0.0), |c| (c.solids.iter().map(Vec::as_slice).collect(), c.error));
        let cx = &VerifyContext { model_excess: cx.model_excess.max(0.0) + error, ..cx.clone() };
        // A mesh of unknown fidelity gives its outline, as at the first place: the box round it.
        let known = raw.known || carried.is_some();
        let round: Vec<Vec<Triangle>> = if known { Vec::new() } else { solids.iter().filter_map(|s| box_round(s)).collect() };
        let solids = if known { solids } else { round.iter().map(Vec::as_slice).collect() };
        let true_shape = carried.is_some() || known && !boxed;
        let reach = Span::of(path.moves.iter().flat_map(|m| [m.from, m.to])).grown(widest(cx) + 1.0);
        let solids = raw.carried.at_copies(&solids, cover, true_shape, reach);
        // Along a tilted tool a copy can stand lower than the first place.
        let tops = solids.iter().flatten().flatten().flat_map(|t| [t.a.z, t.b.z, t.c.z]);
        let cx = &VerifyContext { stock_top_z: tops.fold(cx.stock_top_z, f64::max), ..cx.clone() };
        let lateral = verify::rapid_stack_suspects(path, cx, None);
        let read = solids.filter(|s| error.is_finite() && verify::closed_solids(s));
        let unproved = |of: &[usize]| read.as_ref().map_or_else(|| of.to_vec(), |s| if s.is_empty() { Vec::new() } else { verify::rapid_stack_unproved(path, cx, s, 0.0, of) });
        let struck = unproved(&lateral);
        match read.as_ref().map(|s| past_the_first(path, cx, &struck, (s, first), raw.carried.cuts.as_ref())) {
            Some(Ok(None)) => {}
            Some(Ok(Some(grid))) => {
                let standing = StandingStock { solid: None, outline: None, facets: None, prior: Some(&Columns::of_grid(&grid)) };
                verify::rapid_stack_hits(path, cx, bodies, &struck, &standing, warns);
            }
            // What cannot be read clears no rapid.
            None | Some(Err(_)) => {
                let named = |at: usize| warns.iter().any(|w| matches!(*w, Warning::ShankHit { at: i, .. } | Warning::RapidInStock { at: i } if i == at));
                let new: Vec<usize> = struck.iter().copied().filter(|at| !named(*at)).collect();
                warns.extend(new.into_iter().map(|at| Warning::ShankHit { at, part: false, point: None, short_mm: 0.0 }));
            }
        }
        // A mesh of unknown fidelity clears nothing.
        if known {
            suspects = unproved(&suspects);
        }
    }
    if suspects.is_empty() && leaning.is_empty() {
        return;
    }
    // The setup's own grid starts at the top of the carried stock. A block that
    // the setup declares higher is not in it, so it proves no air there (#9049).
    let raw_top = raw.solid.map_or(cx.stock_top_z, |s| s.iter().flat_map(|t| [t.a.z, t.b.z, t.c.z]).fold(f64::NEG_INFINITY, f64::max));
    let holds_the_top = |d: &&crate::stock_sim::Dexel| d.stock_z >= raw_top - cx.z_tol;
    let mut prior = prior;
    let sure = prior.as_mut().is_some_and(|p| p.sure().is_some());
    let (dex, ahead) = match prior.as_mut() {
        Some(p) if sure => p.sure_and_ahead().unzip(),
        Some(p) => (p.setup_sure().filter(holds_the_top), None),
        None => (None, None),
    };
    let columns = dex.map(Columns::of_grid);
    // The projected outline: a Stock source has none in its context, and
    // its region is the operation's own, not the block's. It is joined from
    // slices, so the facets are read beside it (#9350).
    let outline = match (&columns, stock) {
        (None, Some(s)) => slice::project(s, FOOTPRINT_SAMPLES).ok().filter(|r| !r.is_empty()),
        _ => None,
    };
    let standing = StandingStock { solid, outline: outline.as_ref(), facets: stock, prior: columns.as_ref() };
    verify::rapid_stack_hits(path, cx, bodies, &suspects, &standing, warns);
    if standing.prior.is_some() || leaning.is_empty() {
        let mut read = |cut: Option<&verify::CutAhead<'_>>| verify::leaning_stack_hits_under(path, cx, bodies, &leaning, (&standing, cut), warns);
        match columns.as_ref().zip(ahead.flatten()).filter(|_| !leaning.is_empty()) {
            Some(ahead) => super::prior_reread::with_cut_ahead(ahead, cx, cover, |cut| read(Some(cut))),
            None => read(None),
        }
        return;
    }
    // #9395: a leaning operation ahead leaves no such grid. The upright ones
    // ahead still cut what they cut. Only the leaning law reads that.
    let upright = prior.and_then(PriorCell::upright_sure).map(Columns::of_grid);
    // #10002: with no grid, the one true solid of a carried stock stands and not the box round it.
    let own = carried.as_ref().filter(|_| upright.is_none() && places.is_empty() && !too_many).and_then(Carried::one_solid);
    if let Some((s, outline, error)) = &own {
        let cx = &VerifyContext { model_excess: cx.model_excess.max(0.0) + error, ..cx.clone() };
        let standing = StandingStock { solid: Some(s), outline: Some(outline), facets: Some(s), prior: None };
        return verify::leaning_stack_hits(path, cx, bodies, &leaning, &standing, warns);
    }
    let standing = StandingStock { solid, outline: outline.as_ref(), facets: stock, prior: upright.as_ref() };
    verify::leaning_stack_hits(path, cx, bodies, &leaning, &standing, warns);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// #9402: the longer shift decides by itself here. No law shows it today, for `rapid_copies` reads each copy after this one.
    #[test]
    fn two_blocks_at_a_rounded_pitch_share_no_point() {
        let block = crate::geometry::cube(Point3::new(-50.0, -20.0, 0.0), Point3::new(50.0, 20.0, 30.0)).facets.to_vec();
        let share = |pitch: f64, stretch| share_a_point(&block, &block, [0.0, -pitch, 0.0], stretch);
        let longer = |pitch: f64| 1.0 + 0.0128 / pitch;
        let inches = 1.5748 * 25.4;
        assert!(share(inches, 1.0), "as it is");
        assert!(!share(inches, longer(inches)), "with the rounding of the pitch");
        assert!(share(39.9, longer(39.9)), "one plate");
        assert!(!share(40.0, 1.0), "two blocks that touch");
    }
}
