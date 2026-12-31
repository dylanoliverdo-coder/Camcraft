//! A continuous A axis (#2224): an A word beside X, Y and Z on a `G0` or `G1` block, and the `G93`
//! feed of a line. The part turns about X while the tool moves, so the tool's path on the part is a
//! curve. It is laid down as short lines in the part frame, each with its tool axis.
//! Provenance: RS-274/NGC (NISTIR 6556 §2.1.2.5 and §3.5.19: all axes of a line start and end
//! together; an inverse-time F is one over the minutes of the block, stated on each `G1` block);
//! ISO 841 for the sense of A; the error of a chord is the textbook bound on the second derivative.

use camcraft_cl::cl::{angles_to_axis, MoveKind};
use camcraft_geometry::geometry::Point3;

use crate::block::{DecodedBlock, Group1G, NonModalG};
use crate::block_codes::check_unused_words;
use crate::domain::check_feed;
use crate::index_a::{turned, MAX_INDEX_A};
use crate::interp::{check_move_budget, Interpreter};
use crate::section::SectionBuilder;
use crate::types::{AAngles, DistanceMode, FeedMode, GcodeError, MotionMode};

/// The largest distance (mm) between the tool point's path on the part and its short lines.
const CHORD_MM: f64 = 0.005;
/// The largest turn (degrees) of one short line: its tool axis is held through it.
const MAX_STEP_DEG: f64 = 1.0;
/// The most short lines of one block: 277 turns. More is a typo, never a cut.
const MAX_PIECES: f64 = 100_000.0;

/// One line of the tool in the machine's frame, with the A angle at its two ends.
struct TurningLine {
    line: usize,
    kind: MoveKind,
    from: Point3,
    to: Point3,
    a: AAngles,
}

impl TurningLine {
    fn point(&self, u: f64) -> Point3 {
        let mix = |a: f64, b: f64| if u == 1.0 { b } else { a + (b - a) * u };
        Point3::new(mix(self.from.x, self.to.x), mix(self.from.y, self.to.y), mix(self.from.z, self.to.z))
    }

    fn angle(&self, u: f64) -> f64 {
        if u == 1.0 { self.a.to_deg } else { self.a.from_deg + (self.a.to_deg - self.a.from_deg) * u }
    }

    /// The number of short lines. With the angle `w` (radians) and the radius `r` (mm) from the A
    /// axis, the second derivative of the path is at most `w²r + 2w|d|`, and a chord of `1/n` of
    /// the block is at most an eighth of it over `n²` from the path.
    fn pieces(&self) -> f64 {
        let sweep = (self.a.to_deg - self.a.from_deg).abs();
        let (w, r) = (sweep.to_radians(), self.from.y.hypot(self.from.z).max(self.to.y.hypot(self.to.z)));
        let d = (self.to.y - self.from.y).hypot(self.to.z - self.from.z);
        let near = ((w * w * r + 2.0 * w * d) / (8.0 * CHORD_MM)).sqrt();
        near.max(sweep / MAX_STEP_DEG - 1e-9).ceil().max(1.0)
    }
}

pub(crate) fn apart(a: Point3, b: Point3) -> f64 {
    (b.x - a.x).hypot(b.y - a.y).hypot(b.z - a.z)
}

impl Interpreter<'_> {
    /// The feed of a `G1` line of `length` mm: the active `G94` rate, or under `G93` the length
    /// times the block's own F.
    pub(crate) fn line_feed(&self, b: &DecodedBlock, length: f64) -> Result<f64, GcodeError> {
        match self.modal.feed_mode {
            FeedMode::PerMinute => self.require_feed(b.line, "G1"),
            FeedMode::InverseTime => {
                let f = b.f.ok_or_else(|| GcodeError::InvalidModal {
                    line: b.line,
                    message: "G1 under G93 (inverse time) requires an F word on its own block".to_string(),
                })?;
                if !self.comp_is_off() {
                    return Err(GcodeError::InvalidModal {
                        line: b.line,
                        message: "cutter compensation (G41/G42) under G93 is not read: its lines have another length than the block".to_string(),
                    });
                }
                // No motion on the part has no speed.
                if length == 0.0 { Ok(0.0) } else { check_feed(b.line, length * f) }
            }
        }
    }

    /// A block with an A word on a machine with a continuous A axis.
    pub(crate) fn execute_turning_a(&mut self, b: &DecodedBlock, a: f64) -> Result<(), GcodeError> {
        let line = b.line;
        let refuse = |beside: &str| GcodeError::UnsupportedCode {
            line,
            code: format!("A{a}"),
            reason: format!("an A word beside {beside} on one block is not read; A turns on a G0 or G1 line only"),
        };
        if let Some(beside) = beside_turning_a(b) {
            return Err(refuse(beside));
        }
        if let Some(g1) = b.group1 {
            self.set_group1(g1);
        }
        let is_feed = match self.modal.motion {
            MotionMode::Rapid => false,
            MotionMode::Linear => true,
            MotionMode::ArcCw | MotionMode::ArcCcw => return Err(refuse("an active arc mode (G2 or G3)")),
            MotionMode::Cycle(_) => return Err(refuse("an active canned cycle")),
            MotionMode::None => {
                return Err(GcodeError::InvalidModal { line, message: "an A word with no active motion mode (G0/G1)".to_string() });
            }
        };
        let to_deg = if self.modal.distance == DistanceMode::Incremental { self.index_a + a } else { a };
        if !to_deg.is_finite() || to_deg.abs() > MAX_INDEX_A {
            return Err(GcodeError::InvalidModal { line, message: format!("A angle {to_deg} is not a finite angle up to {MAX_INDEX_A}") });
        }
        if to_deg == self.index_a {
            return self.execute_linear(b, is_feed, false, true);
        }
        check_unused_words(b, false, false, false, false, true, false)?;
        // An A word alone needs no G20 or G21: A is in degrees.
        let to = if b.x.is_some() || b.y.is_some() || b.z.is_some() { self.target_point(b, self.require_unit(line)?)? } else { self.pos };
        let kind = if is_feed { MoveKind::Feed } else { MoveKind::Rapid };
        let turning = TurningLine { line, kind, from: self.pos, to, a: AAngles { from_deg: self.index_a, to_deg } };
        self.note_z_word(b);
        self.lay_turning_line(b, &turning)?;
        self.pos = to;
        self.index_a = to_deg;
        Ok(())
    }

    fn lay_turning_line(&mut self, b: &DecodedBlock, t: &TurningLine) -> Result<(), GcodeError> {
        let n = t.pieces();
        if n > MAX_PIECES {
            return Err(GcodeError::OutOfRange {
                line: t.line,
                message: format!("the turn A{} to A{} needs more than {MAX_PIECES} short lines", t.a.from_deg, t.a.to_deg),
            });
        }
        // `n` is a whole number from 1 to MAX_PIECES.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let count = n as u32;
        if let Some(max) = self.max_moves {
            check_move_budget(t.line, self.move_work().saturating_add(count as usize), max)?;
        }
        let mut from_deg = t.a.from_deg;
        for i in 1..=count {
            let u = f64::from(i) / n;
            let to_deg = t.angle(u);
            let to = self.current.on_part(t.point(u), to_deg);
            let feed = match t.kind {
                // Under G93 each short line has 1/n of the block's time. A point on the A axis
                // does not move on the part: its line has no speed to state.
                MoveKind::Feed => Some(self.line_feed(b, apart(self.current.builder.at(), to) * n)?).filter(|f| *f > 0.0),
                _ => None,
            };
            self.current.push_turning(t.line, t.kind, to, feed, AAngles { from_deg, to_deg });
            from_deg = to_deg;
        }
        Ok(())
    }
}

impl SectionBuilder {
    /// The machine point `p` on the part, with the part at A `deg` (the word of the program).
    pub(crate) fn on_part(&self, p: Point3, deg: f64) -> Point3 {
        turned(p, self.sense(deg))
    }

    fn sense(&self, deg: f64) -> f64 {
        if self.a_reversed { -deg } else { deg }
    }

    /// State the A angle `deg` at the start `at` of this empty section. With an indexed axis it
    /// holds for the section. With a `continuous` one the moves are stated on the part from here,
    /// each with its A angles.
    pub(crate) fn start_at_a(&mut self, at: Point3, deg: f64, continuous: bool) {
        if !continuous {
            self.index_a = deg;
            return;
        }
        self.a_angles = Some(Vec::new());
        self.a_now = deg;
        self.builder = camcraft_cl::cl::PathBuilder::new(self.on_part(at, deg));
    }

    /// The point `to` of a move that holds A, and its tool axis. On a machine with no continuous A
    /// axis, and at A0, the point is `to` and the move has no axis.
    pub(crate) fn held(&mut self, to: Point3) -> Point3 {
        if self.a_angles.is_none() {
            return to;
        }
        let to = self.on_part(to, self.a_now);
        // The end of a turn holds the axis of its last short line: a block with no motion must not
        // become a move only because the axis is stated anew.
        if to != self.builder.at() {
            self.hold_axis();
        }
        to
    }

    /// State the tool axis of the angle that A holds; at A0 no axis. A turn leaves the axis of its
    /// last short line, which leans by a half step.
    pub(crate) fn hold_axis(&mut self) {
        if self.a_angles.is_some() {
            let deg = self.sense(self.a_now);
            self.builder.set_axis((deg != 0.0).then(|| angles_to_axis([deg, 0.0, 0.0])).flatten());
        }
    }

    /// The A angles of the moves that a canned cycle laid down: it runs at A0 only.
    pub(crate) fn angles_of_cycle(&mut self) {
        let a = self.held_angles();
        if let Some(angles) = &mut self.a_angles {
            angles.resize(self.move_lines.len(), a);
        }
    }

    /// One short line to the part point `to`. Its tool axis is the one at the middle of its turn.
    fn push_turning(&mut self, line: usize, kind: MoveKind, to: Point3, feed: Option<f64>, a: AAngles) {
        let before = self.builder.moves_len();
        let mid = self.sense(0.5 * (a.from_deg + a.to_deg));
        self.builder.set_axis(angles_to_axis([mid, 0.0, 0.0]));
        self.builder.push(kind, to, feed);
        self.a_now = a.to_deg;
        self.record(line, before, a);
    }

    pub(crate) fn held_angles(&self) -> AAngles {
        AAngles { from_deg: self.a_now, to_deg: self.a_now }
    }

    /// Give each move after the first `before` its NC line, its kind of Z and its A angles.
    pub(crate) fn record(&mut self, line: usize, before: usize, a: AAngles) {
        let new = self.builder.moves_len() - before;
        self.log(line, before);
        if let Some(angles) = &mut self.a_angles {
            angles.extend(std::iter::repeat_n(a, new));
        }
    }
}

/// What a block carries beside its A word that a turning line does not read: an allow-list, as for
/// an indexed A. X, Y, Z, F, S, M and N, and the modes that act before the motion, are read.
fn beside_turning_a(b: &DecodedBlock) -> Option<&'static str> {
    let words = [
        (b.i.is_some() || b.j.is_some() || b.k.is_some() || b.r.is_some(), "an arc word (I, J, K or R)"),
        (b.p.is_some() || b.q.is_some() || b.l.is_some(), "a P, Q or L word"),
        (b.t.is_some() || b.tool_change, "a tool word or a tool change"),
        (
            b.non_modal.is_some_and(|code| code != NonModalG::ResetG92) || b.g53,
            "a non-modal code (G4, G10, G28, G30, G53, G92)",
        ),
        (
            b.cycle_cancel || matches!(b.group1, Some(g) if !matches!(g, Group1G::Rapid | Group1G::Linear)),
            "a motion code other than G0 or G1 (an arc, a cycle or G80)",
        ),
        (b.arc_center.is_some(), "an arc-centre code"),
        (b.comp_off || b.comp_on.is_some(), "a cutter compensation code"),
        (b.cycle_return.is_some() || b.path_control.is_some(), "a cycle return or path control code"),
    ];
    words.into_iter().find_map(|(on, what)| on.then_some(what))
}
