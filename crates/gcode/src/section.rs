//! Toolpath section accumulation and aligned 1-based move-to-line tracking.
//! Provenance: binds RS-274 tool-change and modal-state section splitting to CamCraft's `cl::PathBuilder` and `cl::Toolpath` contract.

use camcraft_cl::cl::{ArcPlane, MoveKind, PathBuilder};
use camcraft_geometry::geo2d::Point2;
use camcraft_geometry::geometry::Point3;

use crate::types::{AAngles, CoolantState, ModalState, ParsedSection, SpindleDir, WorkOffset};

pub struct SectionBuilder {
    pub index: usize,
    pub tool_number: Option<u32>,
    pub work_offset: WorkOffset,
    pub work_origin: Option<Point3>,
    pub length_offset: Option<u32>,
    pub spindle_rpm: Option<f64>,
    pub spindle_dir: SpindleDir,
    pub coolant: CoolantState,
    pub builder: PathBuilder,
    pub move_lines: Vec<usize>,
    /// [`ParsedSection::machine_z`] of the moves up to now.
    pub machine_z: Vec<[bool; 2]>,
    /// Whether the Z of the next move's end is a machine place (#9060).
    pub z_is_machine: bool,
    /// The same for the end of the last move, also of one that the builder left out.
    last_is_machine: bool,
    /// `ParseOptions::keep_nose_moves`.
    pub keep_nose_moves: bool,
    /// The A index (degrees) of an indexed 4th axis (#5091) and its reversed sense.
    pub index_a: f64,
    pub a_reversed: bool,
    /// The A angles of each move on a continuous A axis (#2224); `None` without that axis.
    pub a_angles: Option<Vec<AAngles>>,
    /// The A angle (degrees) at the end of the last move on that axis.
    pub a_now: f64,
}

impl SectionBuilder {
    pub fn new(index: usize, start: Point3, modal: &ModalState) -> Self {
        Self {
            index,
            tool_number: modal.active_tool,
            work_offset: modal.work_offset,
            work_origin: None,
            length_offset: modal.length_offset,
            spindle_rpm: modal.spindle_rpm,
            spindle_dir: modal.spindle_dir,
            coolant: modal.coolant,
            builder: PathBuilder::new(start),
            move_lines: Vec::new(),
            machine_z: Vec::new(),
            z_is_machine: false,
            last_is_machine: false,
            keep_nose_moves: false,
            index_a: 0.0,
            a_reversed: false,
            a_angles: None,
            a_now: 0.0,
        }
    }

    /// This section with the kind of Z that `prev` ended with (#9060).
    #[must_use]
    pub fn after(mut self, prev: &Self) -> Self {
        (self.z_is_machine, self.last_is_machine) = (prev.z_is_machine, prev.last_is_machine);
        self.keep_nose_moves = prev.keep_nose_moves;
        self
    }

    /// Record the NC line and the kind of Z of the moves from `before` on.
    pub(crate) fn log(&mut self, line: usize, before: usize) {
        for _ in before..self.builder.moves_len() {
            self.move_lines.push(line);
            self.machine_z.push([self.last_is_machine, self.z_is_machine]);
            self.last_is_machine = self.z_is_machine;
        }
        self.last_is_machine = self.z_is_machine;
    }

    pub fn has_moves(&self) -> bool {
        self.builder.moves_len() > 0
    }

    /// True when the section's tool, offsets, spindle and coolant equal `modal`.
    pub fn state_matches(&self, modal: &ModalState) -> bool {
        self.tool_number == modal.active_tool
            && self.work_offset == modal.work_offset
            && self.length_offset == modal.length_offset
            && self.spindle_rpm == modal.spindle_rpm
            && self.spindle_dir == modal.spindle_dir
            && self.coolant == modal.coolant
    }

    pub fn push_move(&mut self, line: usize, kind: MoveKind, to: Point3, feed: Option<f64>) {
        let to = self.held(to);
        let before = self.builder.moves_len();
        self.builder.push(kind, to, feed);
        // The same numbers for the tip and for the nose are two places (#9060).
        if self.keep_nose_moves && self.builder.moves_len() == before && self.last_is_machine != self.z_is_machine {
            self.hold_axis();
            self.builder.push_standing(kind, feed);
        }
        self.record(line, before, self.held_angles());
    }

    pub fn push_arc(
        &mut self,
        line: usize,
        to: Point3,
        feed: f64,
        center: Point2,
        ccw: bool,
        plane: ArcPlane,
    ) {
        let to = self.held(to);
        let before = self.builder.moves_len();
        self.builder
            .push_arc_in(MoveKind::Feed, to, Some(feed), center, ccw, plane);
        self.record(line, before, self.held_angles());
    }

    /// Append one cutter-centre move of a compensated span (#2223): a line, or an XY arc
    /// about `arc.0` (`arc.1` = counter-clockwise) of any move kind.
    pub fn push_centre(&mut self, line: usize, kind: MoveKind, to: Point3, feed: Option<f64>, arc: Option<(Point2, bool)>) {
        let Some((center, ccw)) = arc else { return self.push_move(line, kind, to, feed) };
        let to = self.held(to);
        let before = self.builder.moves_len();
        self.builder.push_arc(kind, to, feed, center, ccw);
        self.record(line, before, self.held_angles());
    }

    pub fn finish(self) -> ParsedSection {
        let mut toolpath = self.builder.finish();
        let index_a = (self.index_a != 0.0).then_some(self.index_a);
        if index_a.is_some() {
            let turn = if self.a_reversed { -self.index_a } else { self.index_a };
            crate::index_a::to_part_frame(&mut toolpath.moves, turn);
        }
        ParsedSection {
            index: self.index,
            tool_number: self.tool_number,
            tool_name: None,
            work_offset: self.work_offset,
            work_origin: self.work_origin,
            length_offset: self.length_offset,
            spindle_rpm: self.spindle_rpm,
            spindle_dir: self.spindle_dir,
            coolant: self.coolant,
            toolpath,
            move_lines: self.move_lines,
            machine_z: self.machine_z,
            index_a,
            a_angles: self.a_angles.unwrap_or_default(),
        }
    }
}
