//! The generated model of the mounted machine as the viewport draws it
//! (#6868): the active setup's machine, its `.mch` part tree read by the
//! mount path, mapped by the rule `camcraft-sim check` uses
//! (`machine_model::spec_of_tree`) and built by the generator of #2584.
//! Display only: no check and no posted line reads it.
//!
//! This slice draws a 3-axis mill and nothing else: a mill kind, one
//! linear part for each of X, Y and Z along its own letter, no rotary
//! part, and a stated size for the table, each slide and the spindle. A
//! machine that is not one, or that the generator cannot build, gives a
//! named [`Problem`]; no size is guessed.
//!
//! Provenance: our own glue over our own generator and machine-file
//! reader; no vendor machine model consulted.

use flecs_ecs::prelude::World;

use camcraft_sim::machine_model::{
    generate, spec_of_tree, JointKind, MachineModel, SpindleSpec, ToolStationSpec, TreeKind, TreeRow, TreeSide, TreeSpec,
};

use super::{kind, parse_mch_tree, Kind, Machine, MovingSide, PartKind, TreePart};
use crate::posting;

pub use camcraft_sim::machine_model::{Body, BodyKind};

/// The words of the reason for a machine outside this slice.
pub const ONLY_THREE_AXIS: &str = "only 3-axis mills in this version";

/// Why no machine picture can be made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    /// No machine is mounted on the active setup.
    NoMachine,
    /// The machine is not a 3-axis mill; the text says what it is.
    NotThreeAxisMill(String),
    /// The part tree does not read, or the generator cannot build each
    /// steel body; the text is the refusal or the generator's notes.
    Refused(String),
}

/// The generated model of a 3-axis mill, with what a pose needs.
#[derive(Clone, Debug)]
pub struct MillModel {
    pub model: MachineModel,
    /// The id of the linear part that drives X, Y and Z.
    pub axis_parts: [String; 3],
    /// For each part: whether it is on the spindle side (a head, or an
    /// axis that moves the tool). Each other part is on the work side.
    pub head_side: Vec<bool>,
    /// The length of the Z travel, mm.
    pub z_span: f64,
}

impl MillModel {
    /// The bodies with the tool point at `at` (mm along X, Y and Z from
    /// the pose in which the spindle nose stands on the table top).
    /// A part that moves the tool goes with the value and a part that
    /// moves the table goes against it, so the spindle stands at `at`
    /// from the table. No value is judged against a travel.
    pub fn pose(&self, at: [f64; 3]) -> Result<Vec<Body>, String> {
        let [x, y, z] = &self.axis_parts;
        self.model.pose(&[(x.as_str(), at[0]), (y.as_str(), at[1]), (z.as_str(), at[2])])
    }
}

/// The model of the active setup's machine.
pub fn of(world: &World) -> Result<MillModel, Problem> {
    let (path, machine) = super::of(world);
    of_mount(&path, machine.as_ref())
}

/// The model of `machine` as mounted from `path` (what `machine::of`
/// answers): the value a display cache keys on.
pub fn of_mount(path: &str, machine: Option<&Machine>) -> Result<MillModel, Problem> {
    let Some(m) = machine else { return Err(Problem::NoMachine) };
    let name = if m.model.is_empty() { "the machine" } else { m.model.as_str() };
    let k = kind(Some(m));
    if k != Kind::Mill {
        return Err(Problem::NotThreeAxisMill(format!("{name} is a {} machine", k.label())));
    }
    let text = text_of_mount(path).map_err(Problem::Refused)?;
    let tree = parse_mch_tree(&text).map_err(Problem::Refused)?;
    if tree.parts.is_empty() {
        return Err(Problem::Refused(format!("{name} states no part tree (kinematics.default.parts): no model is generated")));
    }
    if let Some(r) = tree.parts.iter().find(|p| p.kind == PartKind::Rotary) {
        return Err(Problem::NotThreeAxisMill(format!("{name} has the rotary part {}", r.id)));
    }
    let rows: Vec<TreeRow<'_>> = tree.parts.iter().map(row).collect();
    let TreeSpec { spec, drives, head_side } = spec_of_tree(&rows).map_err(Problem::Refused)?;
    let mut axis_parts: [Option<usize>; 3] = [None; 3];
    for (i, drive) in drives.iter().enumerate() {
        let Some((k, _)) = *drive else { continue };
        let letter = ["X", "Y", "Z"].get(k).copied().unwrap_or("?");
        let (Some(slot), Some(part)) = (axis_parts.get_mut(k), tree.parts.get(i)) else { continue };
        if slot.replace(i).is_some() {
            return Err(Problem::NotThreeAxisMill(format!("{name} has two linear parts on {letter}")));
        }
        let mut along = [0.0; 3];
        if let Some(a) = along.get_mut(k) {
            *a = 1.0;
        }
        if part.axis.is_some_and(|a| a != along) {
            return Err(Problem::NotThreeAxisMill(format!("the linear part {} of {name} does not run along +{letter}", part.id)));
        }
    }
    let [Some(x), Some(y), Some(z)] = axis_parts else {
        return Err(Problem::NotThreeAxisMill(format!("{name} has no linear part for each of X, Y and Z")));
    };
    let model = generate(&spec).map_err(Problem::Refused)?;
    // Each steel body of the picture has a stated size, or there is none.
    let made = |part: usize, kind: BodyKind| model.bodies.iter().any(|b| b.part == part && b.kind == kind);
    let table = spec.parts.iter().enumerate().any(|(i, p)| {
        p.joint == JointKind::Fixed && !head_side.get(i).copied().unwrap_or(false) && made(i, BodyKind::Block)
    });
    let spindle = model.bodies.iter().any(|b| b.kind == BodyKind::Spindle);
    if !(table && spindle && [x, y, z].iter().all(|&i| made(i, BodyKind::Block))) {
        let why = if model.notes.is_empty() {
            format!("{name}: the model has no table, slide or spindle body")
        } else {
            model.notes.join("; ")
        };
        return Err(Problem::Refused(why));
    }
    let id = |i: usize| spec.parts.get(i).map(|p| p.id.clone()).unwrap_or_default();
    let z_span = spec.parts.get(z).and_then(|p| p.travel).map_or(0.0, |(lo, hi)| hi - lo);
    Ok(MillModel { model, axis_parts: [id(x), id(y), id(z)], head_side, z_span })
}

/// The text of the machine file that the mount path names: a shipped
/// library entry by its name, else the file (the session's copy first).
fn text_of_mount(path: &str) -> Result<String, String> {
    match path.strip_prefix(&posting::builtin_path("")) {
        Some(name) => posting::builtin_machine_text(name).map(str::to_owned),
        None => crate::session_files::read_machine(std::path::Path::new(path))
            .map_err(|e| format!("the machine file {path} cannot be read ({e}): its part tree is not known")),
    }
}

/// One part as a row of the shared map: each fact copied, none decided.
fn row(p: &TreePart) -> TreeRow<'_> {
    TreeRow {
        id: &p.id,
        name: &p.name,
        kind: match p.kind {
            PartKind::Table => TreeKind::Table,
            PartKind::Head => TreeKind::Head,
            PartKind::Linear => TreeKind::Linear,
            PartKind::Rotary => TreeKind::Rotary,
        },
        parent: p.parent,
        travel: p.travel,
        axis: p.axis,
        pivot: p.pivot,
        offset: p.offset,
        side: p.moving_side.map(|s| match s {
            MovingSide::Tool => TreeSide::Tool,
            MovingSide::Table => TreeSide::Table,
        }),
        // The sign is of the posted word (#373), which `camcraft-sim
        // check` reads back. The picture is posed by program values and
        // does not read it.
        sign: 1.0,
        spindle: p.spindle_body.map(|b| SpindleSpec { diameter: b.diameter, length: b.length }),
        tool_station: p.tool_station.map(|t| ToolStationSpec { max_tool_length: t.max_tool_length, max_tool_diameter: t.max_tool_diameter }),
    }
}
