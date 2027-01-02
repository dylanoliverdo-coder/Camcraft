//! A block or a pair of parallels that stands in the bed of a built-in vise (#9674, #10061,
//! `seat_check`): the steel under the floor, down to the table. No block can stand
//! there on a machine. It stands on the floor, higher than it is drawn, and a program that
//! clears the drawn one can cut into the real one.
//!
//! - **One rule for each vise**: with plain jaws, with soft jaws, with no stock in it,
//!   tilted, or beside a stock that cannot be read. So it is asked here, one time, after
//!   the seat was judged, and not in one of its paths.
//! - **Each bar of a pair is a block of its own** (#10061, [`blocks_of`]): one bar can be over
//!   the bed while the other is beside it. The deeper one is said.
//! - **A touch is not steel in steel**: a share of up to [`TOL`] on an axis of the vise is
//!   none. A block that stands on the floor, against a side of the vise, or under the
//!   vise has no finding.
//! - **The depth is a height**: how much of the block stands between the floor and the
//!   underside of the vise, where it is over the bed.
//! - **The sizes, and not the drawn shape**: `seat_check_real_bed` comes after this one and adds
//!   what stands in the bed by its shape only (#10164).
//! - **The screw housing too** (#10034): its steel over the floor at the front of a plain
//!   vise is read in the same hold, by `seat_check_housing`.
//! - **Not read here**: the jaws, and the step of a grip jaw. `seat_check_in_a_jaw` asks them
//!   for each vise in the same way, and says it with [`say`].
//!
//! Provenance: our own geometry over the profiles of `vise::mesh` and
//! `vise::self_centering`; the cut at a plane is the one of
//! `seat_check_shims`.

use flecs_ecs::prelude::World;

use super::{Finding, HOLDS_NOTHING, Level, OFF_THE_STOCK, Step, finding, housing};
use crate::accessory::Accessory;
use crate::geometry::{Point3, transform_inverse_point, transform_point};
use crate::held_stock::{Range, TOL};
use crate::schema::Location;
use crate::vise::{ViseParams, ViseStyle};
use crate::{fixture, model};

/// A block by its sizes: length, width, height.
type Sizes = [f64; 3];

/// `what` at `at` as blocks, each with its own place: a block is one, and a pair of parallels
/// is its two bars. Nothing for each other accessory.
pub(super) fn blocks_of(what: &Accessory, at: &Location) -> Vec<(Sizes, Location)> {
    match *what {
        Accessory::Block { length, width, height } => vec![([length, width, height], *at)],
        Accessory::Parallels { height, thickness, length, spacing } => [-0.5, 0.5]
            .map(|side| {
                let pos = transform_point(Point3::new(0.0, side * (spacing + thickness), 0.0), at.pos, at.rot);
                ([length, thickness, height], Location { pos, ..*at })
            })
            .into(),
        _ => Vec::new(),
    }
}

/// Name each block and each pair  of setup `declared`, whose stock is from
/// `from`: in the hold that its vise has already, else in one of its own.
pub(super) fn judge(world: &World, declared: Option<&str>, from: &str, out: &mut Vec<Finding>) {
    let setup = declared.unwrap_or_default();
    let (mut vises, mut pieces) = (Vec::new(), Vec::new());
    for (name, e) in fixture::tagged(world, declared) {
        let Some(def) = fixture::def_of(world, &e) else { continue };
        let at = model::transform_of(world, &e).unwrap_or_default();
        if let Some(what @ (Accessory::Block { .. } | Accessory::Parallels { .. })) = def.accessory {
            pieces.push((name, what, at));
        } else if let Some(p) = def.vise {
            vises.push((name, p, at));
        }
    }
    for (vise, p, at) in &vises {
        for (name, piece, stands) in &pieces {
            let pair = matches!(piece, Accessory::Parallels { .. });
            let named = if pair { format!("the parallels '{name}' stand") } else { format!("the block '{name}' stands") };
            for (place, deep) in places(p, at, piece, stands) {
                let still = |steps: &[Step]| still_in(steps, (vise, p, at), (name, piece, stands));
                let advice = if pair { place.pair_advice } else { place.advice };
                say(out, (vise, setup, from), format!("{named} {deep:.3} mm in the {} of the vise", place.name), advice, still);
            }
        }
    }
}

/// Is `f` the hold on the seat of the vise `vise` of `setup`?
pub(super) fn is_hold_on(f: &Finding, vise: &str, setup: &str) -> bool {
    f.level == Level::Hold && f.kind == OFF_THE_STOCK && f.setup == setup && f.fixture == vise
}

/// Say `what` of a block in the steel of `vise`: in the hold that the vise has already, else in
/// one of its own. `still`: does the block stand in that steel after these steps too?
pub(super) fn say(out: &mut Vec<Finding>, (vise, setup, from): (&str, &str, &str), what: String, advice: &str, still: impl Fn(&[Step]) -> bool) {
    // The hold on a vise that is beside the stock is a finding of its own. It offers no seat
    // where this one says that the vise cannot be seated.
    let beside = |f: &&mut Finding| f.kind == HOLDS_NOTHING && f.setup == setup && f.fixture == vise;
    for f in out.iter_mut().filter(beside) {
        f.refusal.get_or_insert_with(|| advice.into());
        f.steps.clear();
    }
    let Some(f) = out.iter_mut().find(|f| is_hold_on(f, vise, setup)) else {
        let mut f = finding(vise, setup, from, Level::Hold, OFF_THE_STOCK, what);
        f.refusal = Some(advice.into());
        out.push(f);
        return;
    };
    f.what = format!("{}, {what}", f.what);
    // No word of the user covers a block that cannot stand where it is.
    f.hang = None;
    // The seat stays only where it takes the vise and the block apart. A refusal that is
    // there already has the first word.
    if f.refusal.is_none() && still(&f.steps) {
        f.refusal = Some(advice.into());
        f.steps.clear();
    }
}

/// A place of the steel of a vise where no block can stand: its name in the hold, and what
/// the hold asks of a block and of a pair of parallels.
struct Place {
    name: &'static str,
    advice: &'static str,
    pair_advice: &'static str,
}

const BED: Place = Place {
    name: "bed",
    advice: "lift the block out of the bed of the vise",
    pair_advice: "lift the parallels out of the bed of the vise",
};
const HOUSING: Place = Place {
    name: "screw housing",
    advice: "take the block out of the screw housing of the vise",
    pair_advice: "take the parallels out of the screw housing of the vise",
};

/// Each place of the vise `p` at `at` that the block or the pair stands in, with its depth
/// there: the deeper bar of a pair, for each place.
fn places(p: &ViseParams, at: &Location, what: &Accessory, stands: &Location) -> Vec<(Place, f64)> {
    let bars = blocks_of(what, stands);
    let deepest = |read: &dyn Fn(Sizes, &Location) -> Option<f64>| bars.iter().filter_map(|(sizes, at)| read(*sizes, at)).reduce(f64::max);
    let bed = deepest(&|sizes, stands| depth(p, at, sizes, stands)).map(|d| (BED, d));
    let housing = deepest(&|sizes, stands| housing::depth(p, &corners(at, sizes, stands))).map(|d| (HOUSING, d));
    bed.into_iter().chain(housing).collect()
}

/// Does the block or the pair stand in the bed or the housing after `steps` too?
fn still_in(steps: &[Step], vise: (&String, &ViseParams, &Location), piece: (&String, &Accessory, &Location)) -> bool {
    let (mut p, mut at, mut stands) = (vise.1, vise.2, piece.2);
    for s in steps {
        match s {
            Step::Vise(n, to) if n == vise.0 => p = to,
            Step::Move(n, to) if n == vise.0 => at = to,
            Step::Move(n, to) if n == piece.0 => stands = to,
            _ => {}
        }
    }
    !places(p, at, piece.1, stands).is_empty()
}

/// Does the block or the pair `what` stand in the bed of the vise `p` at `at` by its sizes, so that
/// [`judge`] names it there?
pub(super) fn is_in_the_bed(p: &ViseParams, at: &Location, what: &Accessory, stands: &Location) -> bool {
    blocks_of(what, stands).iter().any(|(sizes, stands)| depth(p, at, *sizes, stands).is_some())
}

/// The bed in the frame of its vise: along the jaws, across them, and up.
pub(super) fn bed(p: &ViseParams) -> [Range; 3] {
    let across = match p.style {
        ViseStyle::Standard => (p.jaw_body_depth - p.length, p.jaw_body_depth),
        ViseStyle::SelfCentering(_) => (-0.5 * p.length, 0.5 * p.length),
    };
    // The frame of a vise with a grip step is on the step, and its floor is lower.
    let floor = -p.seat_height();
    [(-0.5 * p.width, 0.5 * p.width), across, (floor - p.base_height, floor)]
}

/// How much of the height of a block stands in the bed of the vise `p` at `at`; `None` for
/// no more than a touch.
///
/// The block is convex, and so is the part of it over the bed: its heights are one range,
/// with the ends on the faces of the block.
fn depth(p: &ViseParams, at: &Location, sizes: Sizes, stands: &Location) -> Option<f64> {
    let [along, across, up] = bed(p);
    let corner = corners(at, sizes, stands);
    let mut z = (f64::INFINITY, f64::NEG_INFINITY);
    for face in FACES {
        let mut poly = face.map(|k| corner[k]).to_vec();
        for (axis, r) in [(0, along), (1, across)] {
            poly = cut(&poly, axis, r.0 + TOL, 1.0);
            poly = cut(&poly, axis, r.1 - TOL, -1.0);
        }
        z = poly.iter().fold(z, |z, q| (z.0.min(q[2]), z.1.max(q[2])));
    }
    let deep = z.1.min(up.1) - z.0.max(up.0);
    (deep > TOL).then_some(deep)
}

/// The six faces of a block, by the numbers of its corners in [`corners`].
pub(super) const FACES: [[usize; 4]; 6] = [[0, 1, 3, 2], [4, 5, 7, 6], [0, 1, 5, 4], [2, 3, 7, 6], [0, 2, 6, 4], [1, 3, 7, 5]];

/// The eight corners of a block of `sizes` at `stands`, in the frame of the vise at `at`.
fn corners(at: &Location, [length, width, height]: Sizes, stands: &Location) -> [[f64; 3]; 8] {
    std::array::from_fn(|k| {
        let pick = |bit: usize, a: f64, b: f64| if k & bit == 0 { a } else { b };
        let own = Point3::new(pick(1, -0.5, 0.5) * length, pick(2, -0.5, 0.5) * width, pick(4, 0.0, height));
        let q = transform_inverse_point(transform_point(own, stands.pos, stands.rot), at.pos, at.rot);
        [q.x, q.y, q.z]
    })
}

/// The part of the convex `poly` on the side `sign` of the plane at `bound` on `axis`.
pub(super) fn cut(poly: &[[f64; 3]], axis: usize, bound: f64, sign: f64) -> Vec<[f64; 3]> {
    let off = |q: &[f64; 3]| sign * (q[axis] - bound);
    let mut out = Vec::with_capacity(poly.len() + 1);
    for (a, b) in poly.iter().zip(poly.iter().cycle().skip(1)) {
        let (da, db) = (off(a), off(b));
        if da >= 0.0 {
            out.push(*a);
        }
        // The ends are on two sides, so `da - db` is not zero.
        if (da >= 0.0) != (db >= 0.0) {
            let t = da / (da - db);
            out.push([0, 1, 2].map(|k| a[k] + t * (b[k] - a[k])));
        }
    }
    out
}
