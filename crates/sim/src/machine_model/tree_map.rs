//! The map from a machine-file part tree to the input of the generated
//! model (#2584, #6868): which joint each part gets, which program
//! letter a linear part drives, the reversed direction of a part that
//! moves the table, and the numbers of a head. One rule for each reader
//! of a `.mch` part tree (`camcraft-sim check`, the viewport's machine
//! picture).
//!
//! This crate has no edge to the machine-file reader (#2574), so the
//! rule reads plain rows ([`TreeRow`]): the caller copies each fact of
//! its part tree into one row, field for field, and decides nothing.
//!
//! Provenance: our own rule, moved unchanged from `camcraft-simview`'s
//! `check/model.rs` (#2586); ISO 841 axis nomenclature. No vendor
//! material consulted.

use super::{JointKind, MachineSpec, PartSpec, SpindleSpec, ToolStationSpec};

/// What a part of the tree is: the `type` word of the machine file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TreeKind {
    Table,
    Head,
    Linear,
    Rotary,
}

/// Which side of the machine a part moves (#2583).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TreeSide {
    Tool,
    Table,
}

/// One part of a machine-file part tree, as its file states it. Lengths
/// are in mm; `None` is "not stated".
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TreeRow<'a> {
    pub id: &'a str,
    /// The `name` of the part (its `id` where the file states none).
    pub name: &'a str,
    pub kind: TreeKind,
    /// The index of the parent row; `None` on a root.
    pub parent: Option<usize>,
    pub travel: Option<(f64, f64)>,
    pub axis: Option<[f64; 3]>,
    pub pivot: Option<[f64; 3]>,
    pub offset: Option<[f64; 3]>,
    /// The side a linear or rotary part moves.
    pub side: Option<TreeSide>,
    /// The sign of a posted axis word against the program value: -1 on
    /// a part whose direction is inverted (#373), else 1.
    pub sign: f64,
    /// The spindle body numbers of a head.
    pub spindle: Option<SpindleSpec>,
    /// The tool station numbers of a head.
    pub tool_station: Option<ToolStationSpec>,
}

/// The model input of a part tree, with what a pose and a check need to
/// know of each part.
#[derive(Clone, Debug, PartialEq)]
pub struct TreeSpec {
    pub spec: MachineSpec,
    /// For each part: the program letter (0 = X, 1 = Y, 2 = Z) that it
    /// drives and the sign of its value; `None` on a part that is not
    /// linear.
    pub drives: Vec<Option<(usize, f64)>>,
    /// For each part: whether it is on the spindle side - a head, or an
    /// axis that moves the tool. A table is on the work side.
    pub head_side: Vec<bool>,
}

/// The letter (0 = X, 1 = Y, 2 = Z) that a linear part drives: its name, else its id.
fn letter(p: &TreeRow<'_>) -> Option<usize> {
    [p.name, p.id].iter().find_map(|w| match w.to_ascii_uppercase().as_str() {
        "X" => Some(0),
        "Y" => Some(1),
        "Z" => Some(2),
        _ => None,
    })
}

/// The model input of the tree `rows` (each parent ahead of its
/// children); a refusal names the part.
pub fn spec_of_tree(rows: &[TreeRow<'_>]) -> Result<TreeSpec, String> {
    let mut parts = Vec::with_capacity(rows.len());
    let mut drives = Vec::with_capacity(rows.len());
    let mut head_side = Vec::with_capacity(rows.len());
    for p in rows {
        let joint = match p.kind {
            TreeKind::Table | TreeKind::Head => JointKind::Fixed,
            TreeKind::Linear => JointKind::Linear,
            TreeKind::Rotary => JointKind::Rotary,
        };
        let mut s = PartSpec::new(p.id, p.parent, joint);
        s.travel = p.travel;
        s.pivot = p.pivot;
        s.offset = p.offset.unwrap_or([0.0; 3]);
        s.axis = p.axis;
        let mut drive = None;
        if p.kind == TreeKind::Linear {
            let k = letter(p).ok_or_else(|| format!("linear part {} names no X, Y or Z", p.id))?;
            let mut axis = p.axis.unwrap_or_else(|| {
                let mut a = [0.0; 3];
                a[k] = 1.0;
                a
            });
            // A part on the table side moves the work: it runs against the program axis.
            if p.side == Some(TreeSide::Table) {
                axis = [-axis[0], -axis[1], -axis[2]];
            }
            s.axis = Some(axis);
            drive = Some((k, p.sign));
        }
        if p.kind == TreeKind::Head {
            s.spindle = Some(p.spindle.unwrap_or_default());
            s.tool_station = p.tool_station;
        }
        parts.push(s);
        drives.push(drive);
        head_side.push(p.kind == TreeKind::Head || p.side == Some(TreeSide::Tool));
    }
    Ok(TreeSpec { spec: MachineSpec { parts }, drives, head_side })
}
