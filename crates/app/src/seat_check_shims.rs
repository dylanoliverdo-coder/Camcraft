//! What lifts the part between the jaws of a vise (#8305, `seat_check`): a pair
//! of parallels, or a block under it. The part lies on the highest ones.
//! Provenance: our own geometry over `vise_grip`; a block in place of parallels
//! is plain shop practice.

use super::bars;
use super::jaw::{self, JawSteel};
use super::{Scene, Steel};
use crate::accessory::Accessory;
use crate::geometry::{Point3, quat_rotate_point};
use crate::held_stock::{Foot, Held, Plan, Range, TOL};
use crate::vise::ViseParams;
use crate::vise_grip::{self, Rails, around};

/// Parallels or a block between the jaws of a vise.
pub(super) struct Shim<'a> {
    pub(super) steel: &'a Steel,
    pub(super) height: f64,
    /// How far its bottom stands over the vise floor: the origin of a pair of
    /// parallels, the real Z span bottom of a block (#9669 review, BLOCKER 1).
    pub(super) over: f64,
    /// How far one of its bars, or one face of it, stands in a jaw of the
    /// vise, mm; 0.0 when none does (#9447, #9674).
    pub(super) jaw: f64,
    /// Does the part stand over it? A pair says yes where stock stands over
    /// one of its own bars (#9536, `seat_check_bars`); a block only
    /// when its footprint reaches the opening between the jaws and stock
    /// stands over it (#9674, #9721 review of the rework, BLOCKER 1).
    pub(super) carries: bool,
    /// The seat moves this pair with the jaws of a vise that is open so far
    /// now (#9536, `bars::bring`). `None`: it is read where it stands.
    pub(super) goes: Option<f64>,
    pub(super) kind: Kind,
}

pub(super) enum Kind {
    /// `along`: do they run along the jaws?
    Bars { rails: Rails, spacing: f64, along: bool },
    /// `plan`: none when the block stands tilted, with no upright plan of its
    /// own; its eight corners still read its place (#9669 review).
    Block { plan: Option<Plan>, foot: Foot },
}

impl Shim<'_> {
    /// Where the part lies on it, with the jaws of the vise on `plan` at `on`.
    fn feet(&self, plan: &Plan, on: Range) -> Vec<(Plan, Foot)> {
        match &self.kind {
            // #9536: the bars where they stand, not at the faces of the jaws.
            Kind::Bars { rails, spacing, .. } => match (self.goes, bars::where_they_stand(self.steel, *rails, *spacing)) {
                (Some(opening), _) => bars::where_they_go(*rails, *spacing, opening, on).map(|f| (*plan, f)).to_vec(),
                (None, Some(stand)) => stand.to_vec(),
                (None, None) => rails.feet(on).map(|f| (*plan, f)).to_vec(),
            },
            // A tilted block keeps no feet in the vise plan: it carries nothing
            // (#9669 review, BLOCKER 2).
            Kind::Block { plan, foot } => plan.iter().map(|q| (*q, *foot)).collect(),
        }
    }

    /// Are its place and its floor read for the seat? Those of a pair always, also of a
    /// spare one (#9536); those of a block only where it carries (#9721).
    pub(super) fn counts(&self) -> bool {
        self.carries || matches!(self.kind, Kind::Bars { .. })
    }

    /// Bars that run across the jaws.
    pub(super) fn across(&self) -> bool {
        matches!(self.kind, Kind::Bars { along: false, .. })
    }

    /// "the block 'B' is 2.000 mm off its floor"
    pub(super) fn off_the_floor(&self) -> String {
        let are = if matches!(self.kind, Kind::Bars { .. }) { "are" } else { "is" };
        format!("the {} '{}' {are} {:.3} mm off its floor", self.word(), self.steel.name, self.over.abs())
    }

    pub(super) fn word(&self) -> &'static str {
        if matches!(self.kind, Kind::Bars { .. }) { "parallels" } else { "block" }
    }

    /// Its sizes, for the word that the part hangs.
    pub(super) fn sizes(&self) -> [f64; 4] {
        match &self.kind {
            Kind::Bars { rails, spacing, .. } => [self.height, *spacing, rails.thickness, rails.length],
            Kind::Block { foot, .. } => [self.height, 0.0, foot.1.1 - foot.1.0, foot.0.1 - foot.0.0],
        }
    }
}

/// The parallels between the jaws of the vise `v` that stands on `plan`, and
/// the blocks there. `heights` is the range, over the frame of the vise, in
/// which a block between the jaws is read: that of the vise's own jaw, and of
/// the soft jaws where the caller has them (#9733). `stock`: none for a vise
/// that is asked for its own steel only (#10009): nothing is carried then.
///
/// A pair counts while any of its span stands between the jaws (#9447): its
/// middle can be on a jaw face or past it, and a bar still stands in the vise
/// then. `jaw` tells how far one of its bars stands in a jaw of the vise.
///
/// A block counts by its footprint (#9674), as a pair counts by its span: the
/// spans of its eight corners turned with it, not its centre and not its
/// nominal length (#9669 review). It stays while its height range meets the
/// vise - the question is whether the range meets the vise, not where the
/// range starts (#9733) - and it reaches a jaw steel band, the opening, or
/// stock over its footprint. `jaw` reads how far its steel stands inside a jaw
/// band, clamped to the finite depth of the band (#9721). One that only stands
/// in a jaw says nothing of the height of the part (#9674), and the stock over
/// its footprint decides only what it carries, never what is read of its place
/// (#9669 review).
pub(super) fn between<'a>(tagged: &'a [Steel], stock: Option<&Scene>, v: &Steel, p: &ViseParams, plan: &Plan, heights: Range) -> Vec<Shim<'a>> {
    let (jaws, steel) = (vise_grip::jaws(p), jaw::steel(p));
    let tall = stock.map_or(0.0, |s| s.all.max.z - s.all.min.z);
    tagged
        .iter()
        .filter_map(|o| {
            let own = Plan::of(&o.at);
            let (along, across) = plan.local(o.at.pos.x, o.at.pos.y);
            // #9669 review, BLOCKER 1: the height reading comes from the real
            // Z span of the accessory, not from its origin: an upside-down
            // block has its origin over the part while its steel stands on
            // the vise floor.
            let over = o.at.pos.z - v.at.pos.z;
            let (height, kind, jaw, inside, zsel, carries) = match *o.def.accessory.as_ref()? {
                Accessory::Parallels { height, thickness, length, spacing } => {
                    let rails = Rails { thickness, length, along };
                    // The outer faces of its bars, and how far they reach past
                    // a jaw face: the steel of a jaw is where a bar cannot stand.
                    let half = 0.5 * (spacing + 2.0 * thickness);
                    let (lo, hi) = (across - half, across + half);
                    let deep = (jaws.0 - lo).max(hi - jaws.1);
                    let jaw = if deep > TOL && lo < jaws.1 && hi > jaws.0 { deep } else { 0.0 };
                    let stands = lo < jaws.1 && hi > jaws.0;
                    let inside = along.abs() < 0.5 * (p.width + length) && stands;
                    // Under the vise, or over the part, they are not in it.
                    let level = over > -p.base_height && over < p.jaw_height + tall;
                    let carries = stock.is_some_and(|s| bars::carry(s, o, rails, spacing));
                    (height, Kind::Bars { rails, spacing, along: own.is_some_and(|q| q.parallel_to(plan)) }, jaw, inside && level, over, carries)
                }
                Accessory::Block { length, width, height } => {
                    let foot = (around(0.0, length), around(0.0, width));
                    // #9674: the place of a block is read by its footprint, as
                    // the bars of a pair are read (#9447): the steel of a jaw
                    // is where a block cannot stand. #9669 review: the spans
                    // are the eight corners turned with the block, so a
                    // rotated block is read by its real box, and the along-jaw
                    // selection reads spans[0], not the centre and the nominal
                    // length (BLOCKER 1). A tilted block stays in the reading
                    // with no plan of its own (BLOCKER 2).
                    let spans = block_spans(o, foot, height, plan);
                    // #9721 review, SHOULD-FIX: the across span is cut to the X
                    // range of the vise before it is read: a slanted block that
                    // lies past the end of the vise says nothing of the jaw
                    // steel where no corner of its footprint stands.
                    let (lo, hi) = block_across_within(o, foot, height, plan, &[(-0.5 * p.width, 0.5 * p.width)]);
                    let (zbot, ztop) = (spans[2].0 - v.at.pos.z, spans[2].1 - v.at.pos.z);
                    // #9721 review of the rework, BLOCKER 1: a block carries
                    // the part in the vise only where it stands in the opening
                    // between the jaws and the stock stands over its footprint.
                    // A packing on the jaw top, a support under an overhang,
                    // or a packing on the bed clear behind the jaw, with the
                    // flange of a stepped part over it, stands beside the
                    // vise: the part does not lie on it, and the seat never
                    // sets the floor, the height steps, the offered seat or
                    // the saved word by it.
                    // A touch at the face of the opening is not a stand in it.
                    let stands = hi.min(jaws.1) - lo.max(jaws.0) > TOL;
                    // #9721 review, BLOCKER 1: what the block carries is read
                    // before the height gate. Stock drawn with its top at or
                    // under the vise floor still stands over the block, and
                    // the seat then refuses the job by number instead of
                    // dropping the block (its floor text names how far the
                    // stock stands over the floor).
                    let carries = stands && own.zip(stock).is_some_and(|(q, s)| s.held.heights(&q, foot).is_some());
                    // #9733: the selection asks whether the height range of the
                    // block meets the vise, not where the range starts: a block
                    // that stands on the table and reaches up into the vise is
                    // in it; one that is fully under it carries nothing and
                    // stays out. #9721 review, BLOCKER 1: a block that carries
                    // stock stays in the reading while it stands within the
                    // reach of the vise in height, as the bars of a pair do.
                    let meets = (zbot < heights.1 && ztop > heights.0 + TOL)
                        || (carries && zbot > -p.base_height && zbot < p.jaw_height + tall);
                    // The steel of the vise's own jaws is where a block cannot
                    // stand (`seat_check_jaw`): under a grip step, over it, and up
                    // to the real top of the jaw. The reading is the overlap with
                    // that finite steel (#9721 pre-check, cause 1), so a block over
                    // the jaw stands over the vise, not in it (cause 3). A touch
                    // within TOL is not steel in steel, on each axis (#9721 review
                    // of the rework, BLOCKER 1).
                    let wide = around(0.0, p.width);
                    let beside = spans[0].1.min(wide.1) - spans[0].0.max(wide.0) > TOL;
                    let deep = |j: &JawSteel| j.span(o, foot, height, plan, v.at.pos.z, wide).map_or(0.0, |on| j.depth(on));
                    let deep = steel.iter().map(deep).fold(0.0, f64::max);
                    let in_steel = deep > TOL;
                    // #9721: the along-jaw gate is the width of the vise alone.
                    // The across position is one of the three readings below,
                    // not a gate of its own: a block that lies wholly past a jaw
                    // face still stands in the steel of that jaw (the
                    // back_overlap rows of the pre-check), and gating it out
                    // here would silence exactly those.
                    // It is `beside`: a touch of the end of the vise is not in it.
                    let jaw = if in_steel { deep } else { 0.0 };
                    // #9721: the block stays in the reading while it meets the
                    // vise in height and reaches a jaw steel band or the
                    // opening; stock over its footprint keeps it only where the
                    // footprint reaches the opening (#9674, #9721 review of
                    // the rework, BLOCKER 1).
                    // The steel under a grip step is under the height that `meets`
                    // asks for, so a block in steel needs no more.
                    let keep = in_steel || (beside && meets && (stands || carries));
                    (height, Kind::Block { plan: own, foot }, jaw, keep, zbot, carries)
                }
                _ => return None,
            };
            inside.then_some(Shim { steel: o, height, over: zsel, jaw, carries, goes: None, kind })
        })
        .collect()
}

/// The eight corners of a block, turned with it and read in the plan `plan`
/// (#9669): (along, across, Z) of each. The selection of what stands between
/// the jaws, the reading of its place, its height range and its across span
/// share this one rule, so a rotated block that reaches the jaws is kept
/// whichever of the reads it, and a block that lies on its side is read by
/// its real box. The pattern is `Soft::steel_box`'s.
pub(super) fn block_corners(steel: &Steel, foot: Foot, height: f64, plan: &Plan) -> [(f64, f64, f64); 8] {
    let at = &steel.at;
    let mut out = [(0.0, 0.0, 0.0); 8];
    for k in 0..8 {
        let pick = |bit: i32, a: f64, b: f64| if k & bit == 0 { a } else { b };
        let corner = Point3::new(pick(1, foot.0.0, foot.0.1), pick(2, foot.1.0, foot.1.1), pick(4, 0.0, height));
        let d = quat_rotate_point(at.rot, corner);
        let (along, across) = plan.local(at.pos.x + d.x, at.pos.y + d.y);
        out[k as usize] = (along, across, at.pos.z + d.z);
    }
    out
}

/// The (along, across, Z) spans of a block's eight corners through its own
/// rotation, in the plan `plan` (#9669).
pub(super) fn block_spans(steel: &Steel, foot: Foot, height: f64, plan: &Plan) -> [Range; 3] {
    let mut spans = [(f64::INFINITY, f64::NEG_INFINITY); 3];
    for (a, b, z) in block_corners(steel, foot, height, plan) {
        for (r, v) in spans.iter_mut().zip([a, b, z]) {
            *r = (r.0.min(v), r.1.max(v));
        }
    }
    spans
}

/// The convex hull of the points, counter-clockwise (monotone chain). A
/// block footprint is convex, so its hull is the footprint itself; a degenerate
/// block (all corners in one place) gives an empty hull.
fn hull(pts: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let mut p: Vec<(f64, f64)> = pts.to_vec();
    p.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    p.dedup();
    let cross = |o: (f64, f64), a: (f64, f64), b: (f64, f64)| (a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0);
    let mut lower: Vec<(f64, f64)> = Vec::new();
    for q in &p {
        while lower.len() >= 2 && cross(lower[lower.len() - 2], lower[lower.len() - 1], *q) <= 0.0 {
            lower.pop();
        }
        lower.push(*q);
    }
    let mut upper: Vec<(f64, f64)> = Vec::new();
    for q in p.iter().rev() {
        while upper.len() >= 2 && cross(upper[upper.len() - 2], upper[upper.len() - 1], *q) <= 0.0 {
            upper.pop();
        }
        upper.push(*q);
    }
    lower.pop();
    upper.pop();
    lower.extend(upper);
    lower
}

/// Clip the convex polygon `poly` to the slab `x_lo <= first <= x_hi`
/// (Sutherland-Hodgman), one pass per bound: an edge with both ends outside
/// the slab can still cross it, so one pass would be wrong.
fn clip_x(poly: &[(f64, f64)], x_lo: f64, x_hi: f64) -> Vec<(f64, f64)> {
    if poly.is_empty() {
        return Vec::new();
    }
    let half = |inp: &[(f64, f64)], bound: f64, keep_less: bool| -> Vec<(f64, f64)> {
        let side = |q: (f64, f64)| if keep_less { q.0 <= bound } else { q.0 >= bound };
        let mut out: Vec<(f64, f64)> = Vec::new();
        for i in 0..inp.len() {
            let (a, b) = (inp[i], inp[(i + 1) % inp.len()]);
            if side(a) {
                out.push(a);
                if side(b) != side(a) {
                    let t = (bound - a.0) / (b.0 - a.0);
                    out.push((bound, a.1 + t * (b.1 - a.1)));
                }
            } else if side(b) {
                let t = (bound - a.0) / (b.0 - a.0);
                out.push((bound, a.1 + t * (b.1 - a.1)));
                out.push(b);
            }
        }
        out
    };
    let first = half(poly, x_lo, false);
    half(&first, x_hi, true)
}

/// The across span of a block's footprint, cut to each of the `x` along
/// ranges first (#9721 review, SHOULD-FIX): the hull of the eight corners,
/// clipped to each range and read by its across span. A range the footprint
/// does not reach says nothing and adds nothing; when no range is reached the
/// span is empty (INFINITY, NEG_INFINITY), and every reader of it takes that
/// for "no steel here". An axis-aligned block whose along span meets a range
/// reads its full across span, as before.
pub(super) fn block_across_within(steel: &Steel, foot: Foot, height: f64, plan: &Plan, x: &[(f64, f64)]) -> Range {
    let pts: Vec<(f64, f64)> = block_corners(steel, foot, height, plan).into_iter().map(|(a, b, _)| (a, b)).collect();
    let poly = hull(&pts);
    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
    for &(x_lo, x_hi) in x {
        for q in clip_x(&poly, x_lo, x_hi) {
            lo = lo.min(q.1);
            hi = hi.max(q.1);
        }
    }
    (lo, hi)
}

/// Those of `all` that the seat of a vise with no soft jaws reads: each pair of parallels,
/// and each block that can carry the part. The facts of a hold read the same ones.
///
/// #9669: this path reads a block for no place, and a shim with no stock
/// over it carries nothing: it stays out of the seat, as the soft path
/// keeps it out in its `spare`. #9669 review, BLOCKER 3: the centre rule
/// of main held the seat until #9674 gave the plain vise its full answer,
/// which #9721 is: the seat reads the blocks that carry the part, the
/// footprint that reaches the opening with the stock over it. Only the
/// page facts call this filter now, and it keeps the centre rule of main
/// there.
pub(super) fn in_the_seat<'a>(s: &Scene, all: Vec<Shim<'a>>, plan: &Plan, jaws: Range) -> Vec<Shim<'a>> {
    all.into_iter()
        .filter(|t| match &t.kind {
            Kind::Bars { .. } => true,
            Kind::Block { foot, .. } => {
                let spans = block_spans(t.steel, *foot, t.height, plan);
                let mid = 0.5 * (spans[1].0 + spans[1].1);
                mid > jaws.0 && mid < jaws.1 && lowest(&s.held, &[t], plan, jaws).is_some()
            }
        })
        .collect()
}

/// The highest ones that carry the part: the part lies on these. A block that
/// only stands in a jaw of the vise carries nothing, and it says nothing of
/// the height at which the part lies (#9674, #9721). Neither does a pair with
/// no stock over its bars (#9536).
pub(super) fn highest<'s, 'a>(all: &'s [Shim<'a>]) -> Vec<&'s Shim<'a>> {
    let top = all.iter().filter(|t| t.carries).map(|t| t.height).fold(0.0, f64::max);
    all.iter().filter(|t| t.carries && top - t.height <= TOL).collect()
}

/// The lowest Z of the part over `on_top`, with the jaws at `on`.
pub(super) fn lowest(h: &Held, on_top: &[&Shim], plan: &Plan, on: Range) -> Option<f64> {
    on_top.iter().flat_map(|t| t.feet(plan, on)).filter_map(|(q, f)| h.heights(&q, f)).map(|r| r.0).reduce(f64::min)
}

/// Does the part lie flat on `on_top`, and on `also` at the same time?
///
/// # Errors
/// It does not reach over both parallels, or it tips.
pub(super) fn seat(h: &Held, on_top: &[&Shim], plan: &Plan, on: Range, also: &[(Plan, Foot)]) -> Result<f64, String> {
    if on_top.iter().any(|t| t.across()) {
        return Err("the parallels do not run along the jaws: place them again".into());
    }
    let feet = |skip: usize| on_top.iter().enumerate().filter(move |(k, _)| *k != skip).flat_map(|(_, t)| t.feet(plan, on));
    for (k, t) in on_top.iter().enumerate() {
        if let Kind::Bars { rails, .. } = &t.kind {
            let more: Vec<(Plan, Foot)> = feet(k).chain(also.iter().copied()).collect();
            return rails.seat(h, plan, on, &more);
        }
    }
    let low = lowest(h, on_top, plan, on).ok_or("nothing of the part stands over the block")?;
    vise_grip::flat(h, low, feet(usize::MAX).chain(also.iter().copied()).collect())
}
