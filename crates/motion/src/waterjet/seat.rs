//! The seat of a jet cut on a closed contour with no tabs (#1883,
//! #5107): where the cut starts on the kerf ring - the plate edge, an
//! outside corner, or the middle of the longest edge - and the leads in
//! the contour's own styles and lengths (the sheet lead plan), the ride
//! with its corner loops and overcut, and the programmed contour under
//! G41/G42. The plasma seat (`crate::plasma`) reads the same plan by the
//! same rules; the jet keeps its tight-hole rule.
//!
//! Provenance: moved out of `super::plan` (see the module head of
//! `super`); the lead styles, the corner start and the edge start are
//! `crate::sheet::lead` and `crate::sheet::start` (#4586). Our own code.

use crate::cl::{CompSide, ContourRole};
use crate::geo2d::{Point2, Region};
use crate::machining2d::GenError;
use crate::sheet::corner::{overcut_tail, ride_looped, Seat as LoopSeat};
use crate::sheet::lead::{cross, lead, ride, LeadAsk, LeadStyle, Piece, LEAD_TRIES};
use crate::sheet::lead_plan::ContourLeads;
use crate::sheet::nest::Contour;
use crate::sheet::ring::{dist, longest_mid, nearest, unit, walk_from};
use crate::sheet::start::{corner_seats, edge_seat, CORNER_MIN_TURN};

use super::plan::{ccw_of, tight_hole, waste, Plan};
use super::{LeadShape, WaterjetParams};

/// What a lead must stay clear of, and the plate that an edge start
/// leaves: the part grown by the kerf radius, and the plate outline.
#[derive(Clone, Copy)]
pub(super) struct Ground<'a> {
    pub forbidden: Option<&'a Region>,
    pub plate: Option<&'a Region>,
}

/// The leads of contour `k` (an index into the contour list) as the
/// operation asks them: the plan's styles and lengths, the override of
/// that contour applied, and the operation's [`LeadShape::Straight`]
/// laying an arc style as the perpendicular line (#5107: a file from
/// before the plan cuts as it always did).
pub(super) fn asked(p: &WaterjetParams, k: usize) -> ContourLeads {
    let mut l = p.leads.of(k, p.lead_in, p.lead_out);
    if p.lead_shape == LeadShape::Straight {
        (l.style_in, l.style_out) = (l.style_in.straightened(), l.style_out.straightened());
    }
    l
}

/// The leads of one run from `s` (travel `t_in`) to `e` (travel `t_out`)
/// in the styles and lengths of `l`: the pierce and the lead pieces, or
/// the end (`in`, `out`) that finds no room even shortened. `edge` is the
/// pierce of an edge start: the lead-in is then the straight line from
/// it, already judged for room. Under G41/G42 a lead is tried one time:
/// its length is the entry rule's.
#[allow(clippy::too_many_arguments)]
pub(super) fn leads(
    (s, t_in): (Point2, Point2),
    (e, t_out): (Point2, Point2),
    (inner, ccw): (bool, bool),
    l: &ContourLeads,
    edge: Option<Point2>,
    p: &WaterjetParams,
    forbidden: Option<&Region>,
    (notes, label): (&mut Vec<String>, &str),
) -> Result<(Point2, Vec<Piece>, Vec<Piece>), &'static str> {
    let tries = if p.control_comp { 1 } else { LEAD_TRIES };
    let ask_in = LeadAsk { s, t: t_in, n: waste(t_in, inner, ccw), len: l.lead_in, style: l.style_in, entry: true };
    let ask_out = LeadAsk { s: e, t: t_out, n: waste(t_out, inner, ccw), len: l.lead_out, style: l.style_out, entry: false };
    let (pierce, lead_in) = match edge {
        // A start that stands off the plate already needs no lead.
        Some(q) if dist(q, s) <= 1e-9 => (s, Vec::new()),
        Some(q) => (q, vec![Piece::Line(s)]),
        None => lead(ask_in, forbidden, tries, notes, (p.voice.short, label)).ok_or("in")?,
    };
    let (_, lead_out) = lead(ask_out, forbidden, tries, notes, (p.voice.short, label)).ok_or("out")?;
    Ok((pierce, lead_in, lead_out))
}

/// Why a seat gives no cut: no room for a lead at that end - another
/// start can still have room - or a law of the contour's finish (#4584),
/// which a corner start never steps round in silence.
enum Miss {
    Room(&'static str),
    Law(GenError),
}

/// One closed contour to seat: its kerf `ring` and its leads.
pub(super) struct Seat<'a> {
    pub c: &'a Contour,
    pub ring: &'a [Point2],
    pub p: &'a WaterjetParams,
    pub leads: ContourLeads,
    pub ground: Ground<'a>,
    pub label: &'a str,
}

impl Seat<'_> {
    fn inner(&self) -> bool {
        self.c.role == ContourRole::Inner
    }

    fn invalid(&self, why: String) -> GenError {
        self.p.voice.invalid(why)
    }

    /// The plate outline that an edge start reads - refused by name when
    /// the setup gives none, never a guessed edge.
    pub(super) fn plate(&self) -> Result<&Region, GenError> {
        self.ground.plate.ok_or_else(|| {
            self.invalid(format!(
                "{}: an edge start needs the outline of the plate, and the setup gives no stock to read it from - define the stock, or clear the edge start",
                self.label
            ))
        })
    }

    /// Choose the start and lay the cut. An edge start with no clear path
    /// from the plate edge is refused by name. A corner start falls back
    /// to the automatic start, with a note, when no outside corner has
    /// room. The automatic start keeps the tight-hole rule of a hole.
    pub(super) fn lay(&self, notes: &mut Vec<String>) -> Result<Plan, GenError> {
        let (p, label) = (self.p, self.label);
        if p.leads.edge_start {
            return self.lay_from_edge(notes);
        }
        if self.leads.corner_start {
            let seats = corner_seats(self.c, self.ring, p.kerf * 0.5, ccw_of(self.c.role, p));
            for (seg, s) in &seats {
                let mut own = Vec::new();
                match self.try_at(*seg, *s, None, &mut own) {
                    Ok(done) => {
                        notes.extend(own);
                        notes.push(format!(
                            "{}: {label} starts at its outside corner near X{:.3} Y{:.3} - the pierce mark stands in the scrap beside the corner",
                            p.voice.short, s.x, s.y
                        ));
                        return Ok(done);
                    }
                    Err(Miss::Law(e)) => return Err(e),
                    Err(Miss::Room(_)) => {}
                }
            }
            notes.push(if seats.is_empty() {
                format!("{}: {label} has no outside corner of {CORNER_MIN_TURN:.0} degrees or more - it keeps the automatic start", p.voice.short)
            } else {
                format!("{}: {label} has no outside corner with room for its leads - it keeps the automatic start", p.voice.short)
            });
        }
        let (seg, s) = longest_mid(self.ring);
        match self.try_at(seg, s, None, notes) {
            Ok(done) => Ok(done),
            Err(Miss::Law(e)) => Err(e),
            Err(Miss::Room(end)) if self.inner() => {
                let ccw = ccw_of(self.c.role, p);
                tight_hole(self.ring, ccw, self.leads.lead_out, p, self.ground.forbidden, notes, label)
                    .map_err(|e| self.invalid(format!("{label}: the lead-{end} finds no room beside the part, and {e}")))
            }
            Err(Miss::Room(end)) => Err(self.invalid(format!(
                "{label}: the lead-{end} finds no room beside the part - shorten it, or cut this contour with the leads off"
            ))),
        }
    }

    /// The edge start: a straight lead from off the plate to the point of
    /// the ring with the shortest clear lead.
    fn lay_from_edge(&self, notes: &mut Vec<String>) -> Result<Plan, GenError> {
        let (p, label) = (self.p, self.label);
        let plate = self.plate()?;
        let (seg, s, pierce) = edge_seat(self.ring, plate, self.ground.forbidden, p.kerf * 0.5).ok_or_else(|| {
            self.invalid(format!(
                "{label}: the edge start finds no clear straight path from the plate edge onto this contour - a part or the plate itself stands in the way; move the contour to the plate edge, or clear the edge start"
            ))
        })?;
        let done = match self.try_at(seg, s, Some(pierce), notes) {
            Ok(done) => done,
            Err(Miss::Law(e)) => return Err(e),
            Err(Miss::Room(end)) => {
                return Err(self.invalid(format!(
                    "{label}: the lead-{end} finds no room beside the part - shorten it, or cut this contour with the leads off"
                )))
            }
        };
        notes.push(if dist(pierce, s) <= 1e-9 {
            format!(
                "{}: {label} starts off the plate edge at X{:.3} Y{:.3}, where its cut stands off the plate - no lead-in and no pierce on the plate",
                p.voice.short, s.x, s.y
            )
        } else {
            format!(
                "{}: {label} starts off the plate edge at X{:.3} Y{:.3} - a straight lead-in of {:.3} mm onto the contour, with no pierce on the plate",
                p.voice.short,
                pierce.x,
                pierce.y,
                dist(pierce, s)
            )
        });
        Ok(done)
    }

    /// Lay the cut from `s` on edge `seg` of the ring. `edge` is the
    /// pierce of an edge start.
    fn try_at(&self, seg: usize, s: Point2, edge: Option<Point2>, notes: &mut Vec<String>) -> Result<Plan, Miss> {
        let Seat { c, ring, p, label, .. } = *self;
        let forbidden = self.ground.forbidden;
        let inner = self.inner();
        let ccw = ccw_of(c.role, p);
        let walk = walk_from(ring, seg, s, ccw);
        // #4584: the overcut runs on past the start; the lead-out leaves
        // where it ends.
        let ext = overcut_tail(&walk, p.finish.overcut, p.voice, label).map_err(Miss::Law)?;
        let e = ext.last().copied().unwrap_or(s);
        let before_e = if ext.len() >= 2 { ext[ext.len() - 2] } else { s };
        let t_in = unit(s, walk[1]);
        let t_out = if ext.is_empty() { unit(walk[walk.len() - 2], s) } else { unit(before_e, e) };
        // Under G41/G42 each lead is a straight line (the entry rule).
        let mut l = self.leads;
        if p.control_comp {
            (l.style_in, l.style_out) = (l.style_in.straightened(), l.style_out.straightened());
        }
        let (pierce, lead_in, lead_out) =
            leads((s, t_in), (e, t_out), (inner, ccw), &l, edge, p, forbidden, (notes, label)).map_err(Miss::Room)?;
        let mut lit = lead_in;
        let seat = LoopSeat { c, r: p.kerf * 0.5, ccw, forbidden, voice: p.voice, label };
        lit.extend(ride_looped(&walk, p.finish.corner_loops.as_ref(), seat, notes).map_err(Miss::Law)?);
        lit.extend(ext.iter().copied().map(Piece::Line));
        if !ext.is_empty() {
            notes.push(format!("{}: {label} is cut on {:.3} mm past its start (overcut)", p.voice.short, p.finish.overcut));
        }
        lit.extend(lead_out.iter().copied());
        let comp = if p.control_comp {
            // G41/G42: the control offsets the PART contour; the engage
            // and cancel blocks are the straight leads.
            let (nseg, s_nom) = nearest(&c.pts, s);
            let nominal = walk_from(&c.pts, nseg, s_nom, ccw);
            let far = lead_out.last().map_or(s, |q| q.to());
            let mut prog = vec![Piece::Line(s_nom)];
            prog.extend(ride(&nominal));
            prog.push(Piece::Line(far));
            let left = cross(t_in, waste(t_in, inner, ccw)) > 0.0;
            Some((if left { CompSide::Left } else { CompSide::Right }, prog))
        } else {
            None
        };
        Ok(Plan { pierce, lit, comp })
    }
}

/// Is a style one that a tab turns square to the cut, though it is no
/// arc (an arc beside a tab has its own note)?
pub(super) fn leans(s: LeadStyle) -> bool {
    s != LeadStyle::Arc && s != s.beside_tab()
}
