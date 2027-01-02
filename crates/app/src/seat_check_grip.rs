//! The small grip (#8587): how much of the stock a jaw or a top still holds, and the
//! warning when that is too little to hold the part.
//!
//! - **A length is read from the material at the steel**, in the frame of the jaw or of
//!   the top, never from the outermost faces of the section: a gap or a groove is no
//!   hold.
//! - **From the real edges, not from a lattice** (#9489). An uncut stock has its own
//!   surface ([`crate::held_stock::Held::near`]): between two neighbour corners of it
//!   nothing begins and nothing ends, so no contact is too narrow to be found. A stock
//!   that an operation cut has no such list: there a lattice looks ([`scan`]).
//! - **No contact passes in silence.** Steel that touches, and no length found: the
//!   warning says that the length is not known.
//! - **A round side or a corner is no small grip.** It touches in a line, and the width
//!   that a film of it has is a number of the film ([`scan::draws_back`]). The rule
//!   asks for no face that is known exactly, so it is the same for a stock that is cut.
//! - **Scrap that is cut free is no grip.** Only the held piece is read
//!   ([`crate::held_stock::Held::spans_at`]).
//!
//! Provenance: our own design over `held_stock`, with the fixture figures of
//! `accessory::chuck` and `vise_grip`.

use super::{Finding, Level, Scene, finding};
use crate::accessory::{Accessory, chuck};
use crate::held_stock::{Foot, Plan, Range, TOL};
use crate::schema::Location;
use crate::vise_grip::around;

#[path = "seat_check_scan.rs"]
mod scan;

/// A grip of at most this length gets the warning, mm.
const SMALL_GRIP: f64 = 1.0;
/// More than this is no small grip: the limit, with room for the rounding of a sum.
const ENOUGH: f64 = SMALL_GRIP + 1e-6;
/// The kind of a grip too small to hold the part.
pub(crate) const GRIP_SMALL: &str = "fixture_grip_small";

/// What steel that touches the stock has of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Grip {
    /// More than [`SMALL_GRIP`], or the line of a round side or of a corner.
    Held,
    /// This length, mm.
    Small(f64),
    /// It touches, and the length is not known.
    Unread,
}

impl Grip {
    /// The grip of steel that needs each of `all`: the worst one.
    fn worst(all: impl Iterator<Item = Grip>) -> Grip {
        all.fold(Grip::Held, |worst, g| match (worst, g) {
            (Grip::Unread, _) | (_, Grip::Unread) => Grip::Unread,
            (Grip::Small(a), Grip::Small(b)) => Grip::Small(a.min(b)),
            (Grip::Held, g) | (g, Grip::Held) => g,
        })
    }
}

/// The warning on `fixture`, whose grip is `grip`; `in_the`: "in its jaws".
pub(super) fn said(s: &Scene, fixture: &str, grip: Grip, in_the: &str) -> Option<Finding> {
    let what = match grip {
        Grip::Held => return None,
        Grip::Small(left) => format!("only {left:.3} mm of the stock is still {in_the}: the grip is too small to hold the part"),
        Grip::Unread => format!("the stock touches it, and how much of the stock is still {in_the} is not known: the grip can be too small to hold the part"),
    };
    Some(finding(fixture, &s.setup, &s.held.from, Level::Unchecked, GRIP_SMALL, what))
}

/// The warnings on tops that carry the part, each with its height, its name and its
/// grip. One that has a small rest says it only when no other top at its height
/// carries the part.
pub(super) fn said_of_tops(s: &Scene, tops: &[(f64, &str, Grip)]) -> Vec<Finding> {
    let carried = |z: f64| tops.iter().any(|t| (t.0 - z).abs() <= s.held.tol && t.2 == Grip::Held);
    tops.iter().filter(|t| !carried(t.0)).filter_map(|&(_, name, grip)| said(s, name, grip, "on it")).collect()
}

/// A place where steel meets the stock: a foot in a frame, and what a contact is there.
struct Contact<'a> {
    s: &'a Scene<'a>,
    plan: &'a Plan,
    foot: Foot,
    /// The heights where a contact begins and ends.
    z: Range,
    /// The heights that the material is read over, deeper than a film.
    band: Range,
    /// On a top: the material must begin at this height.
    top: Option<f64>,
}

impl Contact<'_> {
    /// Does the stock stand in the contact at this place?
    fn stands(&self, u: f64, v: f64) -> bool {
        let (x, y) = self.plan.world(u, v);
        let on = |&(lo, hi): &Range| {
            self.top.is_none_or(|top| lo <= top + self.s.held.tol) && hi.min(self.band.1) - lo.max(self.band.0) > TOL
        };
        self.s.held.spans_at(x, y).is_ok_and(|spans| spans.iter().any(on))
    }

    /// The pieces of the contact along number `of` of the foot (0 along, 1 across),
    /// until they are [`ENOUGH`].
    fn pieces(&self, of: usize) -> Vec<Range> {
        let ranges = [self.foot.0, self.foot.1];
        // An empty foot has no contact, and the grip says that its length is not known.
        if !ranges.into_iter().all(scan::has_length) {
            return Vec::new();
        }
        let at = |along: f64, over: f64| if of == 0 { self.stands(along, over) } else { self.stands(over, along) };
        let Some(near) = self.s.held.near(self.plan, [self.foot.0, self.foot.1, self.z]) else {
            return scan::pieces(ranges[of], ranges[1 - of], ENOUGH, at);
        };
        let mut out = Vec::new();
        for (from, to) in near.lengths(of, None) {
            let mid = 0.5 * (from + to);
            let on = if self.s.held.exact() {
                near.lengths(1 - of, Some((of, mid))).iter().any(|v| at(mid, 0.5 * (v.0 + v.1)))
            } else {
                // A surface with a gap has no inside: the surface itself is the contact.
                near.stands((of, mid), if self.top.is_some() { -1.0 } else { TOL })
            };
            if on {
                out.push((from, to));
                if scan::sum(&out) > ENOUGH {
                    break;
                }
            }
        }
        joined(out)
    }

    /// The grip that `pieces` are. `deep(u, d)`: is there material at `u`, `d` mm
    /// behind the face of the steel?
    fn grip(&self, pieces: &[Range], deep: impl Fn(f64, f64) -> bool) -> Grip {
        let left = scan::sum(pieces);
        if left > ENOUGH {
            return Grip::Held;
        }
        let edges = self.s.held.near(self.plan, [self.foot.0, self.foot.1, self.z]).is_some();
        // A stock that stands on its edge on a top has no other word, where its edges are known.
        let line = |p: &Range| if edges && self.top.is_some() { scan::is_round(*p, self.s.held.tol, &deep) } else { scan::draws_back(*p, self.s.held.tol, &deep) };
        if pieces.iter().any(line) {
            Grip::Held
        } else if left > 0.0 && (self.s.held.exact() || !edges) {
            Grip::Small(left)
        } else {
            Grip::Unread
        }
    }
}

/// `pieces` in their order, with those that touch as one.
fn joined(mut pieces: Vec<Range>) -> Vec<Range> {
    pieces.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out: Vec<Range> = Vec::new();
    for p in pieces {
        match out.last_mut() {
            Some(last) if p.0 - last.1 <= 1e-6 => last.1 = last.1.max(p.1),
            _ => out.push(p),
        }
    }
    out
}

/// What two jaws have of the stock at the heights `z`, over the width `wide` of `plan`.
/// `on`: the faces of the stock there, which the jaws touch. Each jaw is read at its own
/// face: a wide body between the jaws, or at the other one, holds nothing at this one.
pub(super) fn of_jaws(s: &Scene, plan: &Plan, z: Range, wide: Range, on: Range) -> Grip {
    let film = s.held.tol;
    let jaw = |face: f64, into: f64| {
        let far = face + into * film;
        let c = Contact { s, plan, foot: (wide, (face.min(far), face.max(far))), z: (z.0 + TOL, z.1 - TOL), band: z, top: None };
        // A block that stands at an angle: `vise_grip::on_faces` answers for it.
        c.grip(&c.pieces(0), |u, d| c.stands(u, face + into * d))
    };
    Grip::worst([jaw(on.0, 1.0), jaw(on.1, -1.0)].into_iter())
}

/// What a top at the height `z`, with the feet `feet`, has of the stock: the best of its
/// feet that touch.
pub(super) fn of_feet(s: &Scene, plan: &Plan, z: f64, feet: &[Foot]) -> Grip {
    let film = s.held.tol;
    let foot = |f: &Foot| -> Option<Grip> {
        s.held.heights(plan, *f).filter(|h| (h.0 - z).abs() <= film)?;
        let c = Contact { s, plan, foot: *f, z: (z - film, z + film), band: (z - film, z + film + 4.0 * TOL), top: Some(z) };
        // The contact of the stock itself, along and across. The section at `u` is read where
        // the stock touches over the other way, never at fixed places of the foot: a short
        // contact on a wide plate is between those.
        let on = [c.pieces(0), c.pieces(1)];
        // Is there material `d` mm over the top, over the contact in the section at `u`?
        let deep = |of: usize, u: f64, d: f64| {
            on[1 - of].iter().flat_map(|r| (0..17).map(move |k| r.0 + (r.1 - r.0) * (f64::from(k) + 0.5) / 17.0)).any(|v| {
                let (x, y) = if of == 0 { plan.world(u, v) } else { plan.world(v, u) };
                s.held.spans_at(x, y).is_ok_and(|spans| spans.iter().any(|p| p.0 <= z + d && z + d <= p.1))
            })
        };
        // A foot that is itself narrow says its own width: that is all the stock stands on.
        Some(Grip::worst([0, 1].into_iter().map(|of| c.grip(&on[of], |u, d| deep(of, u, d)))))
    };
    let all: Vec<Grip> = feet.iter().filter_map(foot).collect();
    all.iter().copied().reduce(|a, b| match (a, b) {
        (Grip::Held, _) | (_, Grip::Held) => Grip::Held,
        (Grip::Small(a), Grip::Small(b)) => Grip::Small(a.max(b)),
        (g @ Grip::Small(_), _) | (_, g) => g,
    })
    .unwrap_or(Grip::Held)
}

/// What the jaws of chuck `a` at `at` have, with the end of the work at the height
/// `low`: the length along the axis at the worst jaw. A jaw has what stands at it
/// anywhere over its width, so a keyway there takes nothing from it.
pub(super) fn of_chuck(s: &Scene, a: &Accessory, at: &Location, low: f64) -> Grip {
    let (jaws, wide, r) = match a {
        Accessory::ThreeJawChuck(c) => (3_u32, c.jaw_width, 0.5 * c.grip_diameter),
        Accessory::FourJawChuck(c) => (4, c.jaw_width, 0.5 * c.grip_diameter),
        // A collet closes all round.
        Accessory::ColletChuck(c) => (24, 1.0, 0.5 * c.collet_bore),
        _ => return Grip::Held,
    };
    let (Some(deep), Some(own)) = (chuck::hold_length(a), Plan::of(at)) else { return Grip::Held };
    // As far from the jaw as `other::worst_jaw` takes a round model with flats, into the work.
    let film = super::other::flats_of(a).max(s.held.tol) + TOL;
    let strip = if a.grip() == Some(chuck::Grip::Inside) { (r - s.held.tol, r + film) } else { (r - film, r + s.held.tol) };
    let window = (low, low + deep);
    let jaw = |k: u32| -> Option<Grip> {
        let (sin, cos) = (std::f64::consts::TAU * f64::from(k) / f64::from(jaws)).sin_cos();
        // The frame that has this jaw on its far side.
        let plan = Plan::through(own.world(0.0, 0.0), own.world(sin, -cos))?;
        let foot = (around(0.0, wide), strip);
        let mids = |all: Vec<Range>| all.iter().map(|r| 0.5 * (r.0 + r.1)).collect::<Vec<f64>>();
        let (us, vs) = match s.held.near(&plan, [foot.0, foot.1, window]) {
            // A surface with a gap: its ends are known, and what is between them is not.
            Some(_) if !s.held.exact() => {
                let ends = s.held.heights(&plan, foot)?;
                let left = ends.1.min(window.1) - ends.0.max(window.0);
                return Some(if left > ENOUGH { Grip::Held } else { Grip::Unread });
            }
            Some(near) => (mids(near.lengths(0, None)), mids(near.lengths(1, None))),
            None => {
                let step = |r: Range| (0..17).map(|k| r.0 + (r.1 - r.0) * (f64::from(k) + 0.5) / 17.0).collect::<Vec<f64>>();
                (step(foot.0), step(foot.1))
            }
        };
        let mut pieces: Vec<Range> = Vec::new();
        for &u in &us {
            for &v in &vs {
                let (x, y) = plan.world(u, v);
                let Ok(spans) = s.held.spans_at(x, y) else { continue };
                pieces.extend(spans.iter().map(|p| (p.0.max(window.0), p.1.min(window.1))).filter(|p| p.1 > p.0));
                pieces = joined(pieces);
                if scan::sum(&pieces) > ENOUGH {
                    return Some(Grip::Held);
                }
            }
        }
        Some(if pieces.is_empty() { Grip::Unread } else { Grip::Small(scan::sum(&pieces)) })
    };
    Grip::worst((0..jaws).map(|k| jaw(k).unwrap_or(Grip::Unread)))
}
