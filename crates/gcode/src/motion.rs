//! Motion execution (`G0`/`G1`/`G2`/`G3`, `G4`, `G28`/`G30`/`G53`, canned cycles).
//! Provenance: motion, reference return, and canned-cycle invocation semantics from RS-274/NGC (NISTIR 6556 §3.5) and ISO 6983; G80 in the canned-cycle group from the FANUC milling G-code table (groups 01 and 09).

use camcraft_cl::cl::MoveKind;
use crate::arc::resolve_arc;
use crate::block::{DecodedBlock, Group1G, LengthOp, NonModalG, PathControlG};
use crate::block_codes::check_unused_words;
use crate::domain::{check_dwell, check_len, check_point};
use crate::interp::Interpreter;
use crate::types::{DwellEvent, DwellUnit, GcodeError, MotionMode};

impl<'a> Interpreter<'a> {
    pub(crate) fn execute_motion(&mut self, b: &DecodedBlock) -> Result<(), GcodeError> {
        let line = b.line;
        let g64_consumed = b.path_control == Some(PathControlG::Continuous);
        let allow_h = b.length_op == Some(LengthOp::Apply);

        // Carvera clears the offsets without using the reset block's axis words.
        if b.non_modal == Some(NonModalG::ResetG92) && self.options.dialect.g92_1_ignores_axes {
            if b.group1.is_some() || b.cycle_cancel {
                return Err(GcodeError::InvalidModal {
                    line,
                    message: "Carvera G92.1 cannot share a block with an explicit motion code"
                        .to_string(),
                });
            }
            return check_unused_words(b, false, false, g64_consumed, g64_consumed, allow_h, false);
        }

        // #5091 (review of #5094): an A word is read here, before other motion
        // handlers, so no handler can drop it and leave the index behind.
        if let Some(a) = b.a {
            return if self.options.continuous_a { self.execute_turning_a(b, a) } else { self.execute_index_a(b, a) };
        }
        if b.cycle_cancel {
            // G80 and the cycle codes are all in group 09: two of them on one block is a modal conflict.
            if matches!(b.group1, Some(Group1G::Cycle(_))) {
                return Err(GcodeError::InvalidModal {
                    line,
                    message: "G80 and a canned cycle on one block are both group 09".to_string(),
                });
            }
            self.cancel_cycle_group();
        }

        if b.non_modal == Some(NonModalG::Dwell) {
            return self.execute_dwell(b, allow_h);
        }
        if b.non_modal == Some(NonModalG::OffsetData) {
            return self.execute_offset_data(b, allow_h);
        }

        if let Some(nm @ (NonModalG::HomeG28 | NonModalG::SecondaryG30)) = b.non_modal {
            check_unused_words(b, false, false, g64_consumed, g64_consumed, allow_h, false)?;
            if matches!(b.group1, Some(Group1G::ArcCw | Group1G::ArcCcw | Group1G::Cycle(_))) {
                return Err(GcodeError::InvalidModal {
                    line,
                    message: "G28/G30 cannot share a block with arcs or canned cycles".to_string(),
                });
            }
            if let Some(g1) = b.group1 {
                self.set_group1(g1);
            }
            return self.execute_reference_return(b, nm == NonModalG::HomeG28);
        }

        if b.g53 {
            check_unused_words(b, false, false, g64_consumed, g64_consumed, allow_h, false)?;
            if let Some(g1) = b.group1 {
                self.set_group1(g1);
            }
            return self.execute_g53(b);
        }

        if let Some(g1) = b.group1 {
            if g1 == Group1G::Cancel {
                check_unused_words(b, false, false, g64_consumed, g64_consumed, allow_h, false)?;
                if b.x.is_some() || b.y.is_some() || b.z.is_some() {
                    return Err(GcodeError::InvalidModal {
                        line,
                        message: "axis coordinates are invalid on a G80 cancel block".to_string(),
                    });
                }
                self.active_cycle = None;
                self.modal.motion = MotionMode::None;
                return Ok(());
            }
            self.set_group1(g1);
        }

        let has_coords = b.x.is_some()
            || b.y.is_some()
            || b.z.is_some()
            || b.i.is_some()
            || b.j.is_some()
            || b.k.is_some()
            || b.r.is_some()
            || (!g64_consumed && (b.p.is_some() || b.q.is_some()))
            || b.l.is_some();

        if !has_coords && b.group1.is_none() {
            return Ok(());
        }

        // #5091: only lines are turned into the part frame of an A index.
        if self.index_a != 0.0 && matches!(self.modal.motion, MotionMode::ArcCw | MotionMode::ArcCcw | MotionMode::Cycle(_)) {
            return Err(GcodeError::UnsupportedCode {
                line,
                code: format!("{:?} at A{}", self.modal.motion, self.index_a),
                reason: "an arc or a canned cycle at an A index other than 0 is not read; only lines are turned into the part frame".to_string(),
            });
        }

        match self.modal.motion {
            MotionMode::None => {
                check_unused_words(b, false, false, g64_consumed, g64_consumed, allow_h, false)?;
                Err(GcodeError::InvalidModal {
                    line,
                    message: "axis motion or parameters with no active motion mode (G0/G1/G2/G3/cycle)"
                        .to_string(),
                })
            }
            MotionMode::Rapid => self.execute_linear(b, false, g64_consumed, allow_h),
            MotionMode::Linear => self.execute_linear(b, true, g64_consumed, allow_h),
            MotionMode::ArcCw | MotionMode::ArcCcw => {
                self.execute_arc(b, g64_consumed, allow_h)
            }
            MotionMode::Cycle(cycle_type) => {
                self.execute_cycle(b, cycle_type, allow_h)
            }
        }
    }

    /// An A word alone on its block (#5091): set the A index. The block moves no tool point;
    /// the next motion block starts a section at the new index.
    fn execute_index_a(&mut self, b: &DecodedBlock, a: f64) -> Result<(), GcodeError> {
        let line = b.line;
        let code = format!("A{a}");
        if let Some(beside) = beside_a(b) {
            return Err(GcodeError::UnsupportedCode {
                line,
                code,
                reason: format!(
                    "an A word beside {beside} on one block is not read; an indexed A stands on its block with G0 or G1, G90 or G91, F, S, M and N only"
                ),
            });
        }
        if let Some(g1 @ (Group1G::Rapid | Group1G::Linear)) = b.group1 {
            self.set_group1(g1);
        }
        let next = if self.modal.distance == crate::types::DistanceMode::Incremental { self.index_a + a } else { a };
        if !next.is_finite() || next.abs() > crate::index_a::MAX_INDEX_A {
            return Err(GcodeError::InvalidModal { line, message: format!("A index {next} is not a finite angle up to {}", crate::index_a::MAX_INDEX_A) });
        }
        if next != self.index_a {
            self.index_turns.push(crate::types::IndexTurn { line, from_deg: self.index_a, to_deg: next });
        }
        self.index_a = next;
        Ok(())
    }

    fn execute_dwell(&mut self, b: &DecodedBlock, allow_h: bool) -> Result<(), GcodeError> {
        let line = b.line;
        check_unused_words(b, false, false, true, false, allow_h, false)?;
        if b.y.is_some() || b.z.is_some() {
            return Err(GcodeError::InvalidModal {
                line,
                message: "Y/Z words are invalid with G4 dwell".to_string(),
            });
        }
        if b.p.is_some() && b.x.is_some() {
            return Err(GcodeError::InvalidModal {
                line,
                message: "G4 dwell accepts P or X, not both".to_string(),
            });
        }
        let seconds = if let Some(p) = b.p {
            dwell_to_seconds(line, p, b.p_has_point, self.options.dialect.g4_dwell_unit)?
        } else if let Some(x) = b.x {
            dwell_to_seconds(line, x, b.p_has_point, DwellUnit::Seconds)?
        } else {
            return Err(GcodeError::Syntax {
                line,
                message: "G4 dwell requires a P or X duration".to_string(),
            });
        };
        self.refuse_while_held(line, "a dwell (G4)")?;
        self.dwells.push(DwellEvent {
            line,
            seconds,
            section: self.current.index,
            after_move: self.current.builder.moves_len().checked_sub(1),
        });
        Ok(())
    }

    pub(crate) fn execute_linear(
        &mut self,
        b: &DecodedBlock,
        is_feed: bool,
        g64_consumed: bool,
        allow_h: bool,
    ) -> Result<(), GcodeError> {
        let line = b.line;
        check_unused_words(b, false, false, g64_consumed, g64_consumed, allow_h, false)?;
        if b.x.is_none() && b.y.is_none() && b.z.is_none() {
            return Ok(());
        }
        let unit = self.require_unit(line)?;
        let to = self.target_point(b, unit)?;
        let (kind, feed) = if is_feed {
            (MoveKind::Feed, Some(self.line_feed(b, crate::turning_a::apart(self.pos, to))?))
        } else {
            (MoveKind::Rapid, None)
        };
        self.note_z_word(b);
        self.emit_line(line, kind, to, feed)?;
        self.pos = to;
        Ok(())
    }

    fn execute_arc(
        &mut self,
        b: &DecodedBlock,
        g64_consumed: bool,
        allow_h: bool,
    ) -> Result<(), GcodeError> {
        let line = b.line;
        check_unused_words(b, true, true, g64_consumed, g64_consumed, allow_h, false)?;
        if b.group1.is_none()
            && b.x.is_none()
            && b.y.is_none()
            && b.z.is_none()
            && b.i.is_none()
            && b.j.is_none()
            && b.k.is_none()
            && b.r.is_none()
        {
            return Ok(());
        }
        let unit = self.require_unit(line)?;
        let ccw = self.modal.motion == MotionMode::ArcCcw;
        let feed = self.require_feed(line, if ccw { "G3" } else { "G2" })?;
        let to = self.target_point(b, unit)?;
        let ijk = [
            self.len_word(line, 'I', b.i, unit)?,
            self.len_word(line, 'J', b.j, unit)?,
            self.len_word(line, 'K', b.k, unit)?,
        ];
        let r_mm = self.len_word(line, 'R', b.r, unit)?;
        let resolved = resolve_arc(
            line,
            self.pos,
            to,
            self.modal.plane,
            ccw,
            self.modal.arc_center,
            ijk,
            r_mm,
            self.options.dialect.arc_radius_tolerance_mm,
        )?;
        // A resolved centre or mid point outside the domain is refused here: the
        // builder would replace an arc with a non-finite centre by a straight move.
        let c = resolved.center_words;
        check_len(line, "arc centre", c.x)?;
        check_len(line, "arc centre", c.y)?;
        let (centre, plane) = (resolved.center_words, self.modal.plane);
        let mut from = self.pos;
        self.note_z_word(b);
        if let Some(mid) = resolved.split_mid {
            check_point(line, "arc mid point", mid)?;
            self.emit_arc(line, from, mid, feed, centre, ccw, plane)?;
            from = mid;
        }
        self.emit_arc(line, from, to, feed, centre, ccw, plane)?;
        self.pos = to;
        Ok(())
    }

    /// `G80` in the canned-cycle group (FANUC group 09): stop the cycle and return to
    /// the motion mode from before it. A canned cycle does not change group 01.
    fn cancel_cycle_group(&mut self) {
        self.active_cycle = None;
        if matches!(self.modal.motion, MotionMode::Cycle(_)) {
            self.modal.motion = self.motion_before_cycle;
        }
    }

    pub(crate) fn set_group1(&mut self, g1: Group1G) {
        let next = match g1 {
            Group1G::Rapid => MotionMode::Rapid,
            Group1G::Linear => MotionMode::Linear,
            Group1G::ArcCw => MotionMode::ArcCw,
            Group1G::ArcCcw => MotionMode::ArcCcw,
            Group1G::Cancel => MotionMode::None,
            Group1G::Cycle(ct) => MotionMode::Cycle(ct),
        };
        // Contiguous canned cycles keep their state, also across cycle codes
        // (#3657 review 6): only a non-cycle motion code ends it.
        if !matches!(next, MotionMode::Cycle(_)) {
            self.active_cycle = None;
        } else if !matches!(self.modal.motion, MotionMode::Cycle(_)) {
            self.motion_before_cycle = self.modal.motion;
        }
        self.modal.motion = next;
    }
}

/// Scale a dwell word to seconds by the dialect rule and refuse it outside the domain.
/// `has_point` is the written form of the `P` word (Haas reads `P10.` as seconds).
pub(crate) fn dwell_to_seconds(line: usize, val: f64, has_point: bool, unit: DwellUnit) -> Result<f64, GcodeError> {
    if !val.is_finite() || val < 0.0 {
        return Err(GcodeError::InvalidModal {
            line,
            message: format!("dwell duration ({val}) must be non-negative"),
        });
    }
    check_dwell(line, unit.to_seconds(val, has_point))
}

/// What a block carries beside its A word that an indexed A does not
/// read (#5091, review of #5094): an allow-list, so a code added later is
/// refused until it is read. G0 or G1, G90 or G91, F, S, M and N are read.
fn beside_a(b: &DecodedBlock) -> Option<&'static str> {
    let words = [
        (b.x.is_some() || b.y.is_some() || b.z.is_some(), "an X, Y or Z word"),
        (b.i.is_some() || b.j.is_some() || b.k.is_some() || b.r.is_some(), "an arc word (I, J, K or R)"),
        (b.p.is_some() || b.q.is_some() || b.l.is_some(), "a P, Q or L word"),
        (b.t.is_some() || b.tool_change, "a tool word or a tool change"),
        (b.h.is_some() || b.length_op.is_some(), "a length offset code"),
        (
            b.non_modal.is_some_and(|code| code != NonModalG::ResetG92) || b.g53,
            "a non-modal code (G4, G10, G28, G30, G53, G92)",
        ),
        (
            b.cycle_cancel || matches!(b.group1, Some(g) if !matches!(g, Group1G::Rapid | Group1G::Linear)),
            "a motion code other than G0 or G1 (an arc, a cycle or G80)",
        ),
        (b.plane.is_some() || b.arc_center.is_some(), "a plane or arc-centre code"),
        (b.feed_mode.is_some() || b.units.is_some(), "a feed-mode or units code"),
        (b.comp_off, "a cutter compensation code"),
        (b.work_offset.is_some(), "a work offset code"),
        (b.cycle_return.is_some() || b.path_control.is_some(), "a cycle return or path control code"),
    ];
    words.into_iter().find_map(|(on, what)| on.then_some(what))
}
