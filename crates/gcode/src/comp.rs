//! Cutter radius compensation (`G40`, `G41`, `G42`) of 2D part contours in the XY plane (#2223).
//! Provenance: G40/G41/G42 and the `D` register from RS-274/NGC (NISTIR 6556 §3.5.16) and ISO 6983;
//! the span record is CamCraft's own `cl::CompSpan` (`crates/cl/src/cl/comp.rs`).
//!
//! A `G41`/`G42` block arms compensation. The next block with XY motion is the engage and must be
//! a `G0`/`G1` line. From there the programmed blocks are held: the cutter-centre point at the
//! end of a block depends on the block after it. The `G40` block (or the first XY line after a
//! `G40`) is the cancel and must be a `G0`/`G1` line. Then the held span is expanded to
//! cutter-centre moves (`comp_offset`) and laid down, each move on its own NC line, with a
//! `CompSpan` that keeps the programmed contour.

use camcraft_cl::cl::{ArcPlane, CompSide, CompSpan, Move, MoveKind};
use camcraft_geometry::geo2d::Point2;
use camcraft_geometry::geometry::Point3;

use crate::block::{DecodedBlock, Group1G, NonModalG, StopOrEnd};
use crate::comp_offset::{expand, side_code, Element};
use crate::domain::check_len;
use crate::interp::Interpreter;
use crate::offset_data::offset_of_p;
use crate::types::{GcodeError, MotionMode};

/// The cutter radii that compensation (`G41`/`G42`) reads, in millimetres.
///
/// A `D` word reads `d_registers`. With no `D` word in effect, the radius bound to the
/// active tool (`tool_radii`) is used. A register or tool that has no entry is unset.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CutterRadii {
    /// `(D register number, radius mm)`.
    pub d_registers: Vec<(u32, f64)>,
    /// `(T tool number, radius mm)`.
    pub tool_radii: Vec<(u32, f64)>,
}

/// Compensation state across blocks.
#[derive(Debug, Default)]
pub(crate) struct CompState {
    /// The last `D` word. It stays in effect until the next `D` word.
    d: Option<u32>,
    mode: Mode,
}

#[derive(Clone, Copy, Debug)]
struct Engage {
    side: CompSide,
    radius: f64,
}

#[derive(Debug, Default)]
enum Mode {
    #[default]
    Off,
    /// `G41`/`G42` is read; the next block with XY motion is the engage.
    Armed(Engage),
    /// Engaged; the blocks are held until the cancel.
    Active(Box<Held>),
}

#[derive(Debug)]
struct Held {
    cfg: Engage,
    engage: Element,
    body: Vec<Element>,
    /// The line of the `G40` that waits for its XY line.
    cancel: Option<usize>,
}

fn refuse(line: usize, message: String) -> GcodeError {
    GcodeError::CutterComp { line, message }
}

fn plane_code(plane: ArcPlane) -> &'static str {
    match plane {
        ArcPlane::Xy => "G17",
        ArcPlane::Xz => "G18",
        ArcPlane::Yz => "G19",
    }
}

impl<'a> Interpreter<'a> {
    /// True while held blocks wait for the cancel: the section must not change under them.
    pub(crate) fn comp_holds_moves(&self) -> bool {
        matches!(self.comp.mode, Mode::Active(_))
    }

    pub(crate) fn held_move_count(&self) -> usize {
        match &self.comp.mode {
            Mode::Active(held) => held.body.len() + 1,
            _ => 0,
        }
    }

    /// True when `G40` has been read on a block without XY motion and awaits the cancel move or program end (#4785).
    fn comp_has_pending_cancel(&self) -> bool {
        matches!(&self.comp.mode, Mode::Active(h) if h.cancel.is_some())
    }

    fn comp_code(&self) -> &'static str {
        match &self.comp.mode {
            Mode::Off => "G40",
            Mode::Armed(c) => side_code(c.side),
            Mode::Active(h) => side_code(h.cfg.side),
        }
    }

    /// Read the block's `G40`/`G41`/`G42` and `D` words, and refuse what compensation cannot hold.
    pub(crate) fn comp_block(&mut self, b: &DecodedBlock) -> Result<(), GcodeError> {
        let line = b.line;
        if !matches!(self.comp.mode, Mode::Off) {
            self.comp_guard(b)?;
        }
        if let Some(d) = b.d {
            self.comp.d = Some(d);
        }
        if let Some(side) = b.comp_on {
            let code = side_code(side);
            let cycle_after = match b.group1 {
                Some(Group1G::Cycle(_)) => true,
                Some(_) => false,
                None => matches!(self.modal.motion, MotionMode::Cycle(_)),
            };
            if cycle_after {
                return Err(refuse(line, format!("{code} inside a canned cycle: compensation cannot change while a canned cycle is active (cancel it with G80 first)")));
            }
            if self.modal.plane != ArcPlane::Xy {
                let p = plane_code(self.modal.plane);
                return Err(refuse(line, format!("{code} in {p}: compensation runs in the G17 (XY) plane only")));
            }
            let radius = self.comp_radius(line, side)?;
            self.comp.mode = Mode::Armed(Engage { side, radius });
        }
        if b.comp_off {
            match &mut self.comp.mode {
                Mode::Off => {}
                Mode::Armed(_) => self.comp.mode = Mode::Off,
                Mode::Active(h) => h.cancel = Some(line),
            }
        }
        Ok(())
    }

    /// Refusals while compensation is armed or active.
    fn comp_guard(&self, b: &DecodedBlock) -> Result<(), GcodeError> {
        let (line, code) = (b.line, self.comp_code());
        let after = "cancel compensation with G40 first";
        if let Some(side) = b.comp_on {
            return Err(refuse(line, format!("{} while {code} is active: {after}", side_code(side))));
        }
        if let Some(d) = b.d.filter(|d| Some(*d) != self.comp.d) {
            return Err(refuse(line, format!("a new D word (D{d}) while {code} is active: {after}")));
        }
        if matches!(b.group1, Some(Group1G::Cycle(_))) {
            return Err(refuse(line, format!("a canned cycle while cutter compensation ({code}) is active: {after}")));
        }
        let what = match (b.non_modal, b.stop_or_end) {
            _ if b.tool_change => Some("a tool change (M6)"),
            _ if b.g53 => Some("G53"),
            (Some(NonModalG::HomeG28), _) => Some("G28"),
            (Some(NonModalG::SecondaryG30), _) => Some("G30"),
            (_, Some(StopOrEnd::EndM2)) if !(self.comp_has_pending_cancel() || (self.comp_holds_moves() && b.comp_off)) => Some("M2"),
            (_, Some(StopOrEnd::EndM30)) if !(self.comp_has_pending_cancel() || (self.comp_holds_moves() && b.comp_off)) => Some("M30"),
            _ => None,
        };
        if let Some(what) = what {
            return Err(refuse(line, format!("{what} while cutter compensation ({code}) is active: {after}")));
        }
        if self.comp_holds_moves() {
            self.held_span_guard(b, code, after)?;
        }
        if self.comp_holds_moves() && !self.current.state_matches(&self.modal) {
            return Err(refuse(
                line,
                format!("a spindle, coolant, length offset or work offset change while cutter compensation ({code}) is active: {after}"),
            ));
        }
        Ok(())
    }

    /// While compensation holds moves, the moves of the span are not laid down yet: a frame change inside a held
    /// span (a `G10 L2` that writes the active work offset) would move the frame of moves already read (#4733
    /// review). It is refused by line. The events recorded against the move count are refused where they are
    /// recorded ([`Self::refuse_while_held`]).
    fn held_span_guard(&self, b: &DecodedBlock, code: &str, after: &str) -> Result<(), GcodeError> {
        let line = b.line;
        let active = self.modal.work_offset;
        let writes_active = b.non_modal == Some(NonModalG::OffsetData)
            && b.l == Some(2)
            && b.p.and_then(|p| offset_of_p(line, p).ok()) == Some(active)
            && (b.x.is_some() || b.y.is_some() || b.z.is_some());
        if writes_active {
            return Err(refuse(
                line,
                format!("a G10 L2 of the active work offset ({active:?}) while cutter compensation ({code}) is active moves the frame of the held moves: {after}"),
            ));
        }
        Ok(())
    }

    /// One rule for each event recorded against the move count (#4733, third review): a dwell, a program stop
    /// (`M0`/`M1`) and a passive M code. While compensation holds moves (from the engage move until the span is
    /// laid down), the held moves are not counted yet, so the event would be recorded too early: it is refused by
    /// line. The test is made where the event is recorded, after the block's motion. So the engage block, a body
    /// block and a `G40` block with no XY motion are refused, and a `G40` block whose XY move lays the span down
    /// keeps its events.
    pub(crate) fn refuse_while_held(&self, line: usize, what: &str) -> Result<(), GcodeError> {
        let Mode::Active(h) = &self.comp.mode else { return Ok(()) };
        let code = side_code(h.cfg.side);
        let after = if h.cancel.is_some() {
            "the span is laid down by the first XY move after G40; put it on or after that block"
        } else {
            "cancel compensation with G40 first"
        };
        Err(refuse(line, format!("{what} while cutter compensation ({code}) holds the moves of its span: {after}")))
    }

    /// The frame of the held moves is the open section's: its work origin and its A index. A block that turns the
    /// A index (or moves the work origin by any other road) while compensation holds moves is refused by line,
    /// because the held moves would be laid down in the section of the old frame (#4733, fourth review). The test
    /// is made after the block's motion, where the new A index is known.
    pub(crate) fn refuse_frame_change_while_held(&self, line: usize) -> Result<(), GcodeError> {
        if !self.comp_holds_moves() {
            return Ok(());
        }
        if self.current.index_a != self.index_a {
            let what = format!("an A index turn (A{} to A{})", self.current.index_a, self.index_a);
            return self.refuse_while_held(line, &what);
        }
        if self.current.work_origin != self.wcs_origin(self.modal.work_offset) {
            return self.refuse_while_held(line, "a work origin change");
        }
        Ok(())
    }

    pub(crate) fn comp_is_off(&self) -> bool {
        matches!(self.comp.mode, Mode::Off)
    }

    /// Compensation makes arcs (the outside corners), and only lines are turned into the part frame of an A index
    /// other than 0 (#5091, the arc refusal of `motion.rs`). So compensation is read at A0 only: a `G41`/`G42` read at
    /// an A index, and an A index turn while it is armed or active, are refused by line, whatever the radius (#4733,
    /// fifth review). The test is made after the block's motion, where the new A index is known.
    pub(crate) fn refuse_comp_at_a_index(&self, line: usize) -> Result<(), GcodeError> {
        if self.comp_is_off() || self.index_a == 0.0 {
            return Ok(());
        }
        Err(refuse(
            line,
            format!(
                "cutter compensation ({}) at A{} is not read: compensation makes arcs at its corners, and only lines are turned into the part frame of an A index other than 0; program the contour at A0, or cancel compensation with G40 before the index turn",
                self.comp_code(),
                self.index_a
            ),
        ))
    }

    /// The radius of the `D` register in effect, else of the active tool.
    fn comp_radius(&self, line: usize, side: CompSide) -> Result<f64, GcodeError> {
        let code = side_code(side);
        let radii = &self.options.cutter_radii;
        let find = |table: &[(u32, f64)], n: u32| table.iter().find(|(k, _)| *k == n).map(|(_, v)| *v);
        let (what, value) = match self.comp.d {
            Some(d) => {
                let v = find(&radii.d_registers, d).ok_or_else(|| {
                    refuse(line, format!("{code} with D{d}: the D{d} register is unset (no radius is given for it)"))
                })?;
                (format!("D{d}"), v)
            }
            None => {
                let t = self.modal.active_tool.ok_or_else(|| {
                    refuse(line, format!("{code} with no D word and no active tool: no cutter radius is known"))
                })?;
                let v = find(&radii.tool_radii, t)
                    .ok_or_else(|| refuse(line, format!("{code} with no D word: no radius is bound to T{t}")))?;
                (format!("the radius bound to T{t}"), v)
            }
        };
        if !value.is_finite() || value < 0.0 {
            return Err(refuse(line, format!("{code}: {what} holds a negative or non-finite radius ({value} mm)")));
        }
        check_len(line, "cutter radius", value)
    }

    /// Lay down a straight move, or hold it while compensation is active.
    pub(crate) fn emit_line(&mut self, line: usize, kind: MoveKind, to: Point3, feed: Option<f64>) -> Result<(), GcodeError> {
        let e = Element { line, kind, from: self.pos, to, feed, arc: None, machine_z: self.current.z_is_machine };
        match std::mem::take(&mut self.comp.mode) {
            Mode::Off => self.current.push_move(line, kind, to, feed),
            Mode::Armed(cfg) if e.has_xy() => {
                self.comp.mode = Mode::Active(Box::new(Held { cfg, engage: e, body: Vec::new(), cancel: None }));
            }
            Mode::Armed(cfg) => {
                self.comp.mode = Mode::Armed(cfg);
                self.current.push_move(line, kind, to, feed);
            }
            Mode::Active(held) if held.cancel.is_some() && e.has_xy() => self.lay_down(*held, Some(&e))?,
            Mode::Active(mut held) => {
                held.body.push(e);
                self.comp.mode = Mode::Active(held);
            }
        }
        Ok(())
    }

    /// Lay down an arc from `from`, or hold it while compensation is active.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn emit_arc(&mut self, line: usize, from: Point3, to: Point3, feed: f64, centre: Point2, ccw: bool, plane: ArcPlane) -> Result<(), GcodeError> {
        let machine_z = self.current.z_is_machine;
        let lines_only = "must be a G0 or G1 line with XY motion, not an arc";
        match &mut self.comp.mode {
            Mode::Off => self.current.push_arc(line, to, feed, centre, ccw, plane),
            Mode::Armed(c) => {
                return Err(refuse(line, format!("the {} engage block {lines_only}", side_code(c.side))));
            }
            Mode::Active(h) if h.cancel.is_some() => {
                return Err(refuse(line, format!("the G40 cancel block {lines_only}")));
            }
            Mode::Active(_) if plane != ArcPlane::Xy => {
                let p = plane_code(plane);
                return Err(refuse(line, format!("a {p} arc while cutter compensation is active: compensation runs in the G17 (XY) plane only")));
            }
            Mode::Active(h) => {
                h.body.push(Element { line, kind: MoveKind::Feed, from, to, feed: Some(feed), arc: Some((centre, ccw)), machine_z });
            }
        }
        Ok(())
    }

    /// Expand the held span with its optional cancel line, lay down the centre moves and record the span.
    fn lay_down(&mut self, held: Held, cancel: Option<&Element>) -> Result<(), GcodeError> {
        let Held { cfg, engage, body, .. } = held;
        let centre = expand(cfg.side, cfg.radius, &engage, &body, cancel)?;
        let first = self.current.builder.moves_len();
        // The Z words of the span are read, its moves are not laid down: each move has the kind
        // of Z that its own block gave (#9060).
        let after = self.current.z_is_machine;
        for m in &centre {
            self.current.z_is_machine = m.machine_z;
            self.current.push_centre(m.line, m.kind, m.to, m.feed, m.arc);
        }
        self.current.z_is_machine = after;
        let len = self.current.builder.moves_len();
        if cfg.radius > 0.0 && len > first {
            if let Some(cancel_elem) = cancel {
                let programmed = std::iter::once(&engage)
                    .chain(&body)
                    .chain(std::iter::once(cancel_elem))
                    .map(|e| {
                        let m = Move::new(e.kind, e.from, e.to, e.feed);
                        match e.arc {
                            Some((c, ccw)) => m.with_arc(c, ccw),
                            None => m,
                        }
                    })
                    .collect();
                let span = CompSpan { side: cfg.side, radius: cfg.radius, wear: false, first, last: len - 1, programmed };
                self.current.builder.push_comp(span);
            } else {
                self.current.builder.note(
                    "compensation: G40 on a Z-only retract before program end has no XY cancel move - programmed contour span omitted",
                );
            }
        }
        Ok(())
    }

    /// Refuse a program that ends with compensation armed or active without `G40`.
    pub(crate) fn comp_end(&mut self, last_line: usize) -> Result<(), GcodeError> {
        if self.comp_has_pending_cancel()
            && let Mode::Active(held) = std::mem::take(&mut self.comp.mode)
        {
            return self.lay_down(*held, None);
        }
        if matches!(self.comp.mode, Mode::Off) {
            return Ok(());
        }
        Err(refuse(last_line, format!("the program ends with cutter compensation ({}) active: cancel it with G40", self.comp_code())))
    }
}
