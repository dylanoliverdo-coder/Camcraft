//! #9219: offset-ring fillets leave corner rest. A level-change rapid must
//! stop at the plunge height over that rest, not over the previous floor
//! as if the sharp corner had been cut. A straight feed that takes more than
//! one stepdown of that rest, and that is not in the path planned without
//! the rest, is named with its depth in stock. On a tilted plane the
//! application refuses it: the verifier's plunge laws read world
//! Z only, so they cannot hold the post there.
//!
//! The column reading matches the verifier (`verify` rest chords): a flat
//! cut clears its disc down to its Z; a sloped cut clears its span only
//! at the shallower Z and its deep end at that end's Z. Samples are the
//! verifier's footprint rings. A point outside the blend's material
//! region is not stock. No region (blend off) leaves the planned top.
//! Provenance: the rapid-to-R-plane convention, applied to stock the
//! fillet did not remove. No vendor material consulted.

use crate::cl::{Move, MoveKind, PathBuilder, Toolpath};
use crate::entry::Entry3D;
use crate::geo2d::{Point2, Region};

use super::descent::{Descent, Lvl, plan, start};
use super::gen_error::GenError;
use super::ladder_links::LevelWalk;
use super::levels::Motion;
use super::start_plane::lifted_from;

/// Slack of a height comparison (mm).
const EPS: f64 = 1e-9;

/// Chord sagitta the verifier's rest chords use (mm).
const CHORD: f64 = 0.01;

/// Rim samples of one footprint ring, matching the verifier's disc.
const RIM: usize = 16;

/// Rings of the footprint disc out to the tool radius.
const RINGS: usize = 8;

/// One cutting chord and the Z it clears a column down to.
struct Span {
    a: Point2,
    b: Point2,
    z: f64,
}

/// #9219: the descent of [`plan`] from over the blend rest at its own start,
/// with the material top it was planned for. `None` where no rest stands
/// over the previous floor there: the planned descent is right as it is.
/// A second start (the plan can move it) over a higher rest is planned from
/// over the stock top.
#[allow(clippy::too_many_arguments)]
pub(super) fn plan_over(
    b: &PathBuilder, d: &Descent, arm: Entry3D, zig: bool, l: &Lvl, leg: Point2, lv: &LevelWalk, tz: f64, m: &Motion,
) -> Option<(Descent, f64)> {
    let stand = rapid_top(b, start(d, l, leg, m), lv.prev_z, m);
    if stand <= lv.prev_z + EPS {
        return None;
    }
    let over = |top: f64| {
        let high = Lvl { mat_top: top, ..*l };
        plan(arm, zig, &high, leg, lv.z, lifted_from(top, tz, m.links.approach.plunge_height), m)
    };
    let raised = over(stand);
    if rapid_top(b, start(&raised, l, leg, m), lv.prev_z, m) <= stand + EPS {
        return Some((raised, stand));
    }
    Some((over(m.top_z), m.top_z))
}

/// #9219: the straight feed at `at` through blend rest that stands to
/// `stand`, for a tool that is not centre-cutting: the helix or the ramp
/// from over the stock top, or the refusal by name. The generator asks, so
/// the frame of the plane does not matter. Rest under the rim alone counts
/// too, as in the verifier's law. `None`: the feed is allowed.
#[allow(clippy::too_many_arguments)]
pub(super) fn not_center_cutting(b: &PathBuilder, at: Point2, stand: f64, l: &Lvl, leg: Point2, lv: &LevelWalk, tz: f64, m: &Motion) -> Option<Descent> {
    let a = &m.links.approach;
    if a.center_cutting || stand <= lv.prev_z + EPS || !m.over_stock(at) {
        return None;
    }
    Some(super::descent_dive::restart(b, l, leg, lv.z, lifted_from(m.top_z.max(stand), tz, a.plunge_height), tz, m))
}

/// Material top the rapid stops over. `mat_top` unless blend rest still
/// stands higher inside the tool disc.
pub(super) fn rapid_top(b: &PathBuilder, xy: Point2, mat_top: f64, m: &Motion) -> f64 {
    standing(b.moves(), xy, mat_top, m)
}

/// [`rapid_top`] after the moves `prior`.
fn standing(prior: &[Move], xy: Point2, mat_top: f64, m: &Motion) -> f64 {
    let Some(region) = m.blend_rest.as_ref().map(|r| &r.region) else {
        return mat_top;
    };
    let r = m.tool_r();
    let top = m.top_z;
    if !(r.is_finite() && r > 0.0 && mat_top.is_finite() && top.is_finite() && top > mat_top) {
        return mat_top;
    }
    let r2 = (r + 1e-9) * (r + 1e-9);
    let cuts = spans(prior);
    let mut stand = mat_top;
    for q in footprint(xy, r) {
        if stand >= top - 1e-9 {
            break;
        }
        if !region.contains(q) {
            continue;
        }
        let z = column(&cuts, q, r2, top);
        if z > stand {
            stand = z;
        }
    }
    stand
}

/// The verifier's footprint about `c`, out to radius `d`: the centre,
/// then ring k at `d k / RINGS`.
fn footprint(c: Point2, d: f64) -> Vec<Point2> {
    let mut pts = vec![c];
    for k in 1..=RINGS {
        let rad = d * k as f64 / RINGS as f64;
        let n = (RIM * k).div_ceil(RINGS).max(1);
        for j in 0..n {
            let t = std::f64::consts::TAU * j as f64 / n as f64;
            pts.push(Point2::new(c.x + rad * t.cos(), c.y + rad * t.sin()));
        }
    }
    pts
}

/// Cutting spans of the moves already posted, deepest Z first.
fn spans(moves: &[Move]) -> Vec<Span> {
    let mut v = Vec::new();
    for m in moves {
        if m.kind == MoveKind::Rapid {
            continue;
        }
        let (z0, z1) = (m.from.z, m.to.z);
        let sloped = z0.is_finite() && z1.is_finite() && z0 != z1;
        let span = if sloped { z0.max(z1) } else { z1 };
        for (a, b) in m.chords(CHORD) {
            v.push(Span { a, b, z: span });
        }
        if sloped {
            let deep = if z1 < z0 { m.to } else { m.from };
            let p = Point2::new(deep.x, deep.y);
            v.push(Span {
                a: p,
                b: p,
                z: deep.z,
            });
        }
    }
    v.sort_by(|p, q| p.z.total_cmp(&q.z));
    v
}

/// Height of material still in q's column: the deepest posted cut that
/// reaches it, else the stock top.
fn column(cuts: &[Span], q: Point2, r2: f64, top: f64) -> f64 {
    for c in cuts {
        if c.z >= top {
            break;
        }
        if dist2(q, c.a, c.b) <= r2 {
            return c.z;
        }
    }
    top
}

fn dist2(p: Point2, a: Point2, b: Point2) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let dd = dx * dx + dy * dy;
    let t = if dd > 0.0 && dd.is_finite() {
        (((p.x - a.x) * dx + (p.y - a.y) * dy) / dd).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let (ex, ey) = (p.x - a.x - t * dx, p.y - a.y - t * dy);
    ex * ex + ey * ey
}

/// Start of the note on a straight feed that takes more than one stepdown of
/// the blend rest. The depth in stock and the place follow.
pub const BLEND_REST_FEED: &str = "entry: a straight feed goes through corner rest that Blend turns left";

/// The material region of the blend and the stepdown of the operation.
#[derive(Clone)]
pub(super) struct BlendRest {
    pub region: Region,
    pub stepdown: f64,
}

/// A straight feed through blend rest: the column, the rest top it meets (or
/// its own start, where that is lower) and the Z it ends at.
pub(super) struct RestFeed {
    at: Point2,
    top: f64,
    z: f64,
}

impl RestFeed {
    /// The same column, with at least the stock of `o` in it.
    pub(super) fn covers(&self, o: &RestFeed) -> bool {
        const SAME: f64 = 1e-6;
        (self.at.x - o.at.x).hypot(self.at.y - o.at.y) <= SAME && self.top >= o.top - SAME && self.z <= o.z + SAME
    }
}

/// Is the bite from `top` to `z` deeper than one stepdown? A number that
/// cannot be read is deep.
fn too_deep(top: f64, z: f64, m: &Motion) -> bool {
    const SLACK: f64 = 1e-6;
    m.blend_rest.as_ref().is_some_and(|r| (top - z).partial_cmp(&(r.stepdown + SLACK)).is_none_or(|o| o.is_gt()))
}

/// #9219: each straight feed of `moves` after `n0` that takes more than one
/// stepdown through rest that stands over `prev_z`. Feeds that follow each
/// other down one column are one bite. The depth is the stock under the feed,
/// not its length: air over the rest (a plunge height of zero, a high feed
/// start) never counts, and without Blend turns there is no rest.
pub(super) fn deep_feeds(moves: &[Move], n0: usize, prev_z: f64, m: &Motion) -> Vec<RestFeed> {
    let axial = |mv: &Move| mv.kind != MoveKind::Rapid && mv.from.x == mv.to.x && mv.from.y == mv.to.y && mv.to.z < mv.from.z;
    let mut out = Vec::new();
    if m.blend_rest.is_none() {
        return out;
    }
    let mut i = n0;
    while let Some(first) = moves.get(i) {
        let start = i;
        i += 1;
        if !axial(first) {
            continue;
        }
        let mut z = first.to.z;
        while let Some(next) = moves.get(i).filter(|mv| axial(mv)) {
            z = next.to.z;
            i += 1;
        }
        let at = Point2::new(first.to.x, first.to.y);
        let stand = standing(moves.get(..start).unwrap_or_default(), at, prev_z, m);
        let top = stand.min(first.from.z);
        if stand > prev_z + EPS && too_deep(top, z, m) {
            out.push(RestFeed { at, top, z });
        }
    }
    out
}

/// The note of one straight feed through the rest.
pub(super) fn name_feed(b: &mut PathBuilder, f: &RestFeed) {
    b.note_once(&format!("{BLEND_REST_FEED} - {:.3} mm of stock at ({:.3}, {:.3}), down to Z {:.3}", f.top - f.z, f.at.x, f.at.y, f.z));
}

/// The note of a feed down to `z` at `at` that takes the place of a rapid
/// that ended in the rest, where it is deeper than one stepdown.
pub(super) fn name_if_deep(b: &mut PathBuilder, at: Point2, top: f64, z: f64, m: &Motion) {
    if too_deep(top, z, m) {
        name_feed(b, &RestFeed { at, top, z });
    }
}

/// #9219: on a tilted plane the verifier's plunge laws are silent (they read
/// world Z), and a feed is not a rapid. So a job with a [`BLEND_REST_FEED`]
/// is refused there by name, where a rapid into the rest held the post
/// before. An upright plane keeps the feed.
pub fn tilted_blend_hold(tilted: bool, path: &Toolpath) -> Result<(), GenError> {
    match path.notes.iter().find(|n| n.starts_with(BLEND_REST_FEED)) {
        Some(note) if tilted => Err(GenError::Invalid(format!(
            "{note}. On a tilted plane no check reads the depth of this feed, so the operation is refused - turn Blend turns off"
        ))),
        _ => Ok(()),
    }
}
