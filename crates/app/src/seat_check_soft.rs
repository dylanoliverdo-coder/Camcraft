//! A vise that grips through soft jaws (#8305, `seat_check`): the part meets
//! the faces of the soft jaws, not those of the vise, and in a nest it sits
//! on the nest's floor.
//!
//! The height is judged as for a plain vise, and so is each side: at the face
//! of its soft jaw, at the wall of the nest in it, or, with no soft jaw on
//! that side, at the vise's own jaw. In a nest a part has the play that the
//! nest was cut with. Steel in the part is `fixture_carried`'s to refuse.
//!
//! Provenance: our own geometry over `accessory::nest` and the vise frame;
//! soft jaws bored to the part are plain shop practice.

use super::jaw;
use super::shims::{self, Kind, Shim};
use super::{Finding, Scene, Steel, Step, carriers};
use crate::accessory::Accessory;
use crate::accessory::nest::{Nest, NestShape};
use crate::geometry::{Point3, quat_rotate_point};
use crate::held_stock::{Plan, Range, TOL};
use crate::vise::ViseParams;
use crate::vise_grip::{self, around};

/// A soft jaw between the jaws of a vise.
pub(super) struct Soft<'a> {
    steel: &'a Steel,
    width: f64,
    height: f64,
    thickness: f64,
    nest: Option<&'a Nest>,
    /// On the side of the vise frame's +y.
    fixed_side: bool,
}

/// The soft jaws between the jaws of vise `v`, which stands on `plan`.
pub(super) fn in_the_jaws<'a>(tagged: &'a [Steel], v: &Steel, p: &ViseParams, plan: &Plan) -> Vec<Soft<'a>> {
    let (lo, hi) = vise_grip::jaws(p);
    tagged
        .iter()
        .filter_map(|o| {
            let Some(Accessory::SoftJaw { width, height, thickness, spec }) = &o.def.accessory else { return None };
            // Its frame is at its clamping face, its body behind it.
            let b = o.solid?;
            let (along, across) = plan.local(0.5 * (b.min.x + b.max.x), 0.5 * (b.min.y + b.max.y));
            let inside = across > lo && across < hi && along.abs() < 0.5 * (p.width + width);
            let level = o.at.pos.z < v.at.pos.z + p.jaw_height && o.at.pos.z + height > v.at.pos.z;
            (inside && level).then_some(Soft {
                steel: o,
                width: *width,
                height: *height,
                thickness: *thickness,
                nest: spec.nest.as_ref(),
                fixed_side: across > 0.5 * (lo + hi),
            })
        })
        .collect()
}

/// The finding on vise `v`, whose part is between the soft jaws `soft`.
pub(super) fn judge(s: &Scene, v: &Steel, p: &ViseParams, plan: &Plan, shims: Vec<Shim>, soft: &[Soft]) -> Option<Finding> {
    let mut f = s.hold(&v.name);
    let mut jaws = vise_grip::jaws(p);
    for j in soft {
        if j.fixed_side { jaws.1 -= j.thickness } else { jaws.0 += j.thickness }
    }
    // A pair beyond the vise, with no stock over its own bars (#9536), carries
    // nothing: its height and its floor say nothing about the seat. The height of
    // one within the vise says nothing then too (`shims::highest`), and its floor
    // is read. A block with no stock over it
    // carries nothing too, and its place is read whatever carries (#9669): the
    // stock over its footprint decides the seat, not the reading of its place.
    let (shims, spare): (Vec<Shim>, Vec<Shim>) = shims.into_iter().partition(|t| match t.kind {
        Kind::Bars { .. } => t.carries || !beyond(t, p, plan),
        Kind::Block { .. } => shims::lowest(&s.held, &[t], plan, jaws).is_some(),
    });
    // What carries: the highest nest floor, else the parallels or the floor.
    let nests: Vec<(f64, f64)> = soft.iter().filter_map(|j| carriers::gap_over_top(s, j.steel)).collect();
    let up = if let Some((_, gap)) = nests.iter().copied().max_by(|a, b| a.0.total_cmp(&b.0)) {
        gap
    } else {
        let on_top = shims::highest(&shims);
        let low = if on_top.is_empty() {
            s.held.heights(plan, (around(0.0, p.width), jaws)).map(|r| r.0)
        } else {
            shims::lowest(&s.held, &on_top, plan, jaws)
        };
        low.unwrap_or(s.all.min.z) - v.at.pos.z - on_top.first().map_or(0.0, |t| t.height)
    };
    let up = if up.abs() > s.held.tol { up } else { 0.0 };
    let mut what = Vec::new();
    if up != 0.0 {
        let on = if nests.is_empty() { "where it lies in the vise" } else { "the nest of its soft jaws" };
        what.push(if up > 0.0 {
            format!("{} starts {up:.3} mm over {on}", s.held.words())
        } else {
            format!("{} reaches {:.3} mm under {on}", s.held.words(), -up)
        });
    }
    for t in shims.iter().filter(|t| t.over.abs() > TOL) {
        what.push(t.off_the_floor());
        f.refusal = Some(format!("set the {} on its floor", t.word()));
    }
    // It reads the jaws of the vise too, so it covers `Shim::jaw` (#9461): a pair
    // whose bar stands in the jaw steel is held and named, one time.
    for t in shims.iter().chain(&spare) {
        let Some((why, advice)) = out_of_place(t, v, p, plan, soft) else { continue };
        what.push(why);
        f.refusal = Some(advice);
        // Of a pair across the jaws it says no depth.
        if !t.across() {
            f.in_jaw.push(t.steel.name.clone());
        }
    }
    let mut touch = true;
    // Each side of the grip, with the vise `up` higher than it stands.
    let sides = |up: f64| {
        let mut sides: Vec<(String, Result<f64, String>)> = Vec::new();
        for j in soft {
            let z: Range = (j.steel.at.pos.z + up, j.steel.at.pos.z + up + j.height);
            let gap = match j.nest {
                Some(n) => in_the_nest(s, j, n, z.1),
                None => s.held.faces(plan, z, around(0.0, j.width)).map(|on| side_gap(jaws, on, j.fixed_side)),
            };
            sides.push((format!("soft jaw '{}'", j.steel.name), gap));
        }
        for fixed in [true, false] {
            if !soft.iter().any(|j| j.fixed_side == fixed) {
                let floor = v.at.pos.z + up;
                let on = s.held.faces(plan, (floor, floor + vise_grip::jaw_reach(p)), around(0.0, p.jaw_width));
                sides.push(("jaw with no soft jaw on it".into(), on.map(|on| side_gap(jaws, on, fixed))));
            }
        }
        sides
    };
    for (name, gap) in sides(up) {
        let gap = match gap {
            Ok(gap) => gap,
            Err(why) => {
                what.push(format!("the grip of the {name} cannot be judged: {why}"));
                touch = false;
                continue;
            }
        };
        if gap.abs() <= s.held.tol {
            continue;
        }
        touch = false;
        what.push(if gap.is_finite() {
            format!("the {name} stands {:.3} mm {} the stock", gap.abs(), if gap > 0.0 { "off" } else { "in" })
        } else {
            format!("the {name} does not reach the stock")
        });
        f.refusal = Some("the soft jaws do not touch the part: place them and the vise again".into());
    }
    if what.is_empty() {
        // Plain jaws on an edge of the stock, as the jaws of the vise itself.
        let edge = soft.iter().filter(|j| j.nest.is_none()).find_map(|j| {
            let (z, wide) = ((j.steel.at.pos.z, j.steel.at.pos.z + j.height), around(0.0, j.width));
            super::edge::on_an_edge(s, plan, z, wide, s.held.faces(plan, z, wide).ok()??)
        });
        return edge.and_then(|what| super::unless_seen(s.unchecked(&v.name, what), s.word.as_ref(), v));
    }
    f.what = what.join(", ");
    f.up = up;
    let steel: Vec<&Steel> = std::iter::once(v).chain(soft.iter().map(|j| j.steel)).chain(shims.iter().map(|t| t.steel)).collect();
    if up != 0.0 {
        for t in &steel {
            let mut to = t.at;
            to.pos.z += up;
            f.steps.push(Step::Move(t.name.clone(), to));
        }
    }
    // They must touch it where they stand now, not where they would go.
    let holds_it = || sides(0.0).iter().all(|(_, gap)| gap.as_ref().is_ok_and(|gap| gap.abs() <= s.held.tol));
    if up > s.held.tol && touch && f.refusal.is_none() && holds_it() {
        let key = [jaws.0, jaws.1, p.opening, p.jaw_height].into_iter();
        f.hang = Some(s.hang(key.chain(soft.iter().flat_map(|j| [j.width, j.height, j.thickness])).collect(), &steel));
    }
    s.unless_said(f, v)
}

/// The parallels and blocks between the jaws, as [`shims::between`] has them,
/// and those along a soft jaw that is wider than the vise.
pub(super) fn shims_between<'a>(tagged: &'a [Steel], stock: Option<&Scene>, v: &Steel, p: &ViseParams, plan: &Plan, soft: &[Soft]) -> Vec<Shim<'a>> {
    let jaws: Vec<Range> = std::iter::once(around(0.0, p.width)).chain(soft.iter().map(|j| j.steel_box(plan)[0])).collect();
    let far = jaws.iter().fold(0.0_f64, |far, r| far.max(-r.0).max(r.1));
    // #9733: the height range of a block is asked against the steel that can
    // meet it: a soft jaw is taller than the vise's own jaw, and a block that
    // reaches into a soft jaw above the top of the vise's jaw is still in the
    // vise. The range goes over both, also down to a soft jaw that is drawn
    // under the frame of the vise.
    let heights = soft.iter().map(|j| j.steel_box(plan)[2]).fold((0.0, p.jaw_height), |r: Range, z| (r.0.min(z.0 - v.at.pos.z), r.1.max(z.1 - v.at.pos.z)));
    let mut all = shims::between(tagged, stock, v, &ViseParams { width: 2.0 * far, ..p.clone() }, plan, heights);
    all.retain(|t| {
        // #9669 review, BLOCKER 1: the along span of the real footprint, not
        // the centre and the nominal length, so the same steel is kept
        // whichever way its sizes are typed.
        let own = match &t.kind {
            Kind::Bars { rails, .. } => around(plan.local(t.steel.at.pos.x, t.steel.at.pos.y).0, rails.length),
            Kind::Block { foot, .. } => shims::block_spans(t.steel, *foot, t.height, plan)[0],
        };
        jaws.iter().any(|r| own.0 < r.1 && r.0 < own.1)
    });
    all
}

/// Does it stand past the end of the vise's own jaws, along a wider soft jaw?
fn beyond(t: &Shim, p: &ViseParams, plan: &Plan) -> bool {
    let [.., length] = t.sizes();
    plan.local(t.steel.at.pos.x, t.steel.at.pos.y).0.abs() >= 0.5 * (p.width + length)
}

/// Do two ranges share more than a touch?
fn meet(a: Range, b: Range) -> bool {
    a.1.min(b.1) - a.0.max(b.0) > TOL
}

/// A span of the plan `plan` read in the frame of the jaw `own`, which is
/// parallel to it: the two along axes differ by a sign and a shift, so the
/// same steel is read in both frames (#9669 review, BLOCKER 2).
fn into_jaw(span: Range, own: &Plan, plan: &Plan) -> Range {
    let (o0, p0) = (own.local(0.0, 0.0).0, plan.local(0.0, 0.0).0);
    let sign = (own.local(1.0, 0.0).0 - o0) * (plan.local(1.0, 0.0).0 - p0)
        + (own.local(0.0, 1.0).0 - o0) * (plan.local(0.0, 1.0).0 - p0);
    let (lo, hi) = (sign * span.0 + o0 - sign * p0, sign * span.1 + o0 - sign * p0);
    (lo.min(hi), lo.max(hi))
}

impl Soft<'_> {
    /// Its steel (along, across, Z) with no nest in it, from the corners of the
    /// box: a plain jaw that faces the other way is the same steel.
    fn steel_box(&self, plan: &Plan) -> [Range; 3] {
        let (at, half) = (&self.steel.at, 0.5 * self.width);
        let mut out = [(f64::INFINITY, f64::NEG_INFINITY); 3];
        for k in 0..8 {
            let pick = |bit: i32, a: f64, b: f64| if k & bit == 0 { a } else { b };
            let corner = Point3::new(pick(1, -half, half), pick(2, 0.0, self.thickness), pick(4, 0.0, self.height));
            let d = quat_rotate_point(at.rot, corner);
            let (along, across) = plan.local(at.pos.x + d.x, at.pos.y + d.y);
            for (r, v) in out.iter_mut().zip([along, across, at.pos.z + d.z]) {
                *r = (r.0.min(v), r.1.max(v));
            }
        }
        out
    }

    /// How far into this jaw it is open for a pair or a block that stands in
    /// it, read from the spans `along` and `z` of [`out_of_place`] and not from
    /// the origin of the steel (#9669 review, BLOCKER 2): to the wall of a
    /// nest that has no floor at its height (cut through), as it is cut, with
    /// its clearance. 0 where steel can meet it: the jaw then counts as a full
    /// block.
    fn open(&self, along: Range, z: Range, plan: &Plan) -> f64 {
        let foot = self.steel.at.pos.z;
        let Some(n) = self.nest else { return 0.0 };
        let Some(own) = Plan::of(&self.steel.at).filter(|q| q.parallel_to(plan)) else { return 0.0 };
        let floor = (foot, foot + self.height - n.depth);
        // The nest opens at y = 0 of the jaw, which must be the side of the part.
        let (a, b) = (own.world(0.0, 0.0), own.world(0.0, 1.0));
        let faces_part = (plan.local(b.0, b.1).1 > plan.local(a.0, a.1).1) == self.fixed_side;
        if !faces_part || meet(z, floor) {
            return 0.0;
        }
        let (bar, jaw) = (into_jaw(along, &own, plan), around(0.0, self.width));
        n.cut().map_or(0.0, |cut| open_depth(&cut, (bar.0.max(jaw.0) + TOL, bar.1.min(jaw.1) - TOL)))
    }
}

/// Why a pair of parallels or a block cannot stand where it is drawn (#9470,
/// #9499), and what to do: it runs across the jaws, or it reaches past the
/// clamping face of a soft jaw that it meets in height and along the jaws, or
/// past the vise's own jaw, which it must meet in height (#9669 review). A cut
/// that clears the drawn bar can go into the real one.
///
/// A soft jaw stands against the vise's jaw, so its face is where its thickness
/// ends, also when it is drawn deeper. A bar on the vise floor meets the steel
/// under a nest; only one that is cut through has room for it ([`Soft::open`]).
pub(super) fn out_of_place(t: &Shim, v: &Steel, p: &ViseParams, plan: &Plan, soft: &[Soft]) -> Option<(String, String)> {
    let name = &t.steel.name;
    if t.across() {
        return Some((format!("the parallels '{name}' do not run along its jaws"), PAIR_ADVICE.into()));
    }
    let (deep, whose, gap) = deepest(t, v, p, plan, soft);
    let (stand, advice) = match &t.kind {
        Kind::Bars { rails, spacing, .. } if spacing + 2.0 * rails.thickness > gap + TOL => {
            ("stand", format!("{PAIR_ADVICE}: a narrower pair, at most {gap:.3} mm over both bars"))
        }
        Kind::Bars { .. } => ("stand", PAIR_ADVICE.to_owned()),
        Kind::Block { .. } => ("stands", BLOCK_ADVICE.to_owned()),
    };
    (deep > TOL).then(|| (format!("the {} '{name}' {stand} {deep:.3} mm in {whose}", t.word()), advice))
}

/// What to do with a pair, and with a block, that stands in a jaw.
pub(super) const PAIR_ADVICE: &str = "stand the parallels between the jaws, along them";
pub(super) const BLOCK_ADVICE: &str = "stand the block between the jaws";

/// How far a pair or a block reaches into the steel of a jaw, in which jaw, and the room
/// between the faces that it must stand between ([`out_of_place`]).
pub(super) fn deepest(t: &Shim, v: &Steel, p: &ViseParams, plan: &Plan, soft: &[Soft]) -> (f64, String, f64) {
    let at = t.steel.at.pos;
    // The footprint of the pair or of the block in the vise plan: its (along,
    // across, Z) spans. A block reads its eight corners through its own
    // rotation, as [`Soft::steel_box`] reads a jaw; a pair reads its rails.
    let (along, across, z) = match &t.kind {
        Kind::Bars { rails, spacing, .. } => {
            let wide = spacing + 2.0 * rails.thickness;
            (around(rails.along, rails.length), around(plan.local(at.x, at.y).1, wide), (at.z, at.z + t.height))
        }
        Kind::Block { foot, .. } => {
            // #9669: the one footprint rule, shared with the selection; the Z
            // span is the block's real height range through its rotation
            // (review, BLOCKER 2). The across span here cuts the block to the
            // range of the vise; each soft jaw reads its own cut below.
            let spans = shims::block_spans(t.steel, *foot, t.height, plan);
            let across = shims::block_across_within(t.steel, *foot, t.height, plan, &[(-0.5 * p.width, 0.5 * p.width)]);
            (spans[0], across, spans[2])
        }
    };
    let own = vise_grip::jaws(p);
    // #9721 review of the rework, SHOULD-FIX: a block reads each jaw with that
    // one jaw's along range, and the reading keeps the largest true depth.
    // One joined span read the steel beside the vise as steel beside a
    // shorter soft jaw. A pair reads its one span against every face, as it
    // did before.
    let cut = |x: &[(f64, f64)]| match &t.kind {
        Kind::Block { foot, .. } => shims::block_across_within(t.steel, *foot, t.height, plan, x),
        _ => across,
    };
    let (mut deep, mut whose) = (f64::NEG_INFINITY, None::<&Soft>);
    // The faces that it must stand between, and the soft jaw that has them. The
    // steel of the vise itself (`seat_check_jaw`) counts only where it meets it
    // in height (#9669 review, SHOULD-FIX): a block that stands on top of a soft
    // jaw stands over the vise's jaw too, and names no depth in steel it does
    // not touch.
    let (mut lo, mut hi) = ((f64::NEG_INFINITY, None::<&Soft>), (f64::INFINITY, None::<&Soft>));
    for part in jaw::steel(p) {
        let floor = v.at.pos.z;
        let span = match &t.kind {
            Kind::Block { foot, .. } => part.wide_span(t.steel, *foot, t.height, plan, floor, around(0.0, p.width)),
            Kind::Bars { .. } => part.meets(z, floor).then_some(across),
        };
        let Some(past) = span.and_then(|on| part.past(on)) else { continue };
        deep = past.max(deep);
        if part.plus { hi.0 = part.face().min(hi.0) } else { lo.0 = part.face().max(lo.0) }
    }
    for j in soft {
        let [jaw_along, jaw_across, jz] = j.steel_box(plan);
        if !meet(along, jaw_along) || !meet(z, jz) {
            continue;
        }
        let open = j.open(along, z, plan);
        let span = cut(&[jaw_along]);
        if j.fixed_side {
            let face = jaw_across.0.min(own.1 - j.thickness) + open;
            let d = span.1 - face;
            if d > deep {
                deep = d;
                whose = Some(j);
            }
            if face < hi.0 {
                hi = (face, Some(j));
            }
        } else {
            let face = jaw_across.1.max(own.0 + j.thickness) - open;
            let d = face - span.0;
            if d > deep {
                deep = d;
                whose = Some(j);
            }
            if face > lo.0 {
                lo = (face, Some(j));
            }
        }
    }
    let whose = whose.map_or("a jaw".to_owned(), |j| format!("the soft jaw '{}'", j.steel.name));
    (deep, whose, (hi.0 - lo.0).max(0.0))
}

/// How far the jaw on one side stands off the faces `on`.
fn side_gap(jaws: Range, on: Option<Range>, fixed: bool) -> f64 {
    on.map_or(f64::INFINITY, |on| if fixed { jaws.1 - on.1 } else { on.0 - jaws.0 })
}

/// How far soft jaw `j` must close before the wall of its nest meets the part,
/// past the play that the nest was cut with; 0 when it meets it. `top`: the
/// height of the jaw's top.
fn in_the_nest(s: &Scene, j: &Soft, n: &Nest, top: f64) -> Result<f64, String> {
    let own = Plan::of(&j.steel.at).ok_or("it is tilted")?;
    let faces = s.held.outline(&own, (top - n.depth, top), around(0.0, j.width))?;
    let near = faces.iter().filter_map(|(x, face)| {
        let wall = wall_at(&n.shape, *x).unwrap_or(0.0).max(0.0);
        // Past the back of the jaw the nest is open: no wall there.
        (wall < j.thickness).then_some(wall - face)
    });
    let gap = near.fold(f64::INFINITY, f64::min);
    // The part can lie against the wall of the other jaw: twice the clearance.
    Ok(if gap <= 2.0 * n.clearance + s.held.tol { 0.0 } else { gap })
}

/// The wall of a nest at `x` along its jaw, furthest into the jaw.
fn wall_at(shape: &NestShape, x: f64) -> Option<f64> {
    match shape {
        NestShape::Circle { diameter, centre } => {
            let half = 0.25 * diameter * diameter - (x - centre[0]).powi(2);
            (half >= 0.0).then(|| centre[1] + half.sqrt())
        }
        NestShape::Outline { loops } => {
            let edges = loops.iter().flat_map(|l| l.iter().zip(l.iter().cycle().skip(1)));
            let cross = edges.filter(|(a, b)| (a[0] - x) * (b[0] - x) <= 0.0 && a[0] != b[0]);
            cross.map(|(a, b)| a[1] + (b[1] - a[1]) * (x - a[0]) / (b[0] - a[0])).reduce(f64::max)
        }
    }
}

/// How deep a nest is open from the face of its jaw (y = 0) over all of `x`:
/// the highest box on the face that no wall of the nest goes into. 0 when a wall
/// stands at the face there.
fn open_depth(shape: &NestShape, x: Range) -> f64 {
    if x.1 <= x.0 {
        return 0.0;
    }
    match shape {
        // Its walls come nearest at the ends of `x`.
        NestShape::Circle { diameter, centre } => {
            let half = |x: f64| (0.25 * diameter * diameter - (x - centre[0]).powi(2)).max(0.0).sqrt();
            let half = half(x.0).min(half(x.1));
            if half > 0.0 && centre[1] - half <= TOL { (centre[1] + half).max(0.0) } else { 0.0 }
        }
        NestShape::Outline { loops } => {
            let (mut depth, mut inside, middle) = (f64::INFINITY, false, 0.5 * (x.0 + x.1));
            for (a, b) in loops.iter().flat_map(|l| l.iter().zip(l.iter().cycle().skip(1))) {
                let y = |x: f64| a[1] + (b[1] - a[1]) * (x - a[0]) / (b[0] - a[0]);
                let (from, to) = (a[0].min(b[0]).max(x.0), a[0].max(b[0]).min(x.1));
                if from > to {
                    continue;
                }
                // This wall over `x`: a level or slanted one, or one straight in.
                let (y0, y1) = if a[0] == b[0] { (a[1], b[1]) } else { (y(from), y(to)) };
                if y0.max(y1) > TOL {
                    depth = depth.min(y0.min(y1));
                }
                if (a[0] > middle) != (b[0] > middle) && y(middle) > TOL {
                    inside = !inside;
                }
            }
            if inside && depth > TOL && depth.is_finite() { depth } else { 0.0 }
        }
    }
}

#[cfg(test)]
#[path = "seat_check_soft_tests.rs"]
mod tests;
