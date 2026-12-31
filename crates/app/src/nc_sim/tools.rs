//! The external NC program's `T` numbers mapped to cutter geometry (#2218):
//! an explicit `T -> tool` map, the document's tool numbers, or a `.camtools`
//! library row. Provenance: RS-274/NGC (NISTIR 6556) tool-select semantics;
//! the atoms follow CamCraft's own stock-sim law (`stock_sim::plan_ops`).

use std::collections::{HashMap, HashSet};

use flecs_ecs::prelude::World;

use camcraft_tools::holder_profile::{HolderBand, HolderProfile, HolderStack};

use crate::model;
use crate::tool_library::LibraryTool;
use crate::tools::{Tool, ToolKind};

use super::NcSimOptions;

/// Where a mapped tool's geometry came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NcToolSource {
    /// The caller's explicit `T -> tool` map.
    Explicit,
    /// A document tool that carries this number.
    Document,
    /// A `.camtools` library row that states this number.
    Library,
}

/// The assembly a mapped tool is installed as (#5854): the tool as the
/// judging laws read it (its holder widened to a body's enclosing
/// cylinder), the body's bands and the drawn neck. A tool with no body
/// and no neck is the plain holder cylinder.
#[derive(Clone, Debug)]
pub struct Installed {
    pub judged: Tool,
    pub body: Option<HolderProfile>,
    pub neck: Vec<HolderBand>,
}

impl Installed {
    /// The plain tool: no body, no neck.
    #[must_use]
    pub fn plain(tool: &Tool) -> Self {
        Self { judged: tool.clone(), body: None, neck: Vec::new() }
    }

    /// What the fixture laws sweep above the tip: exactly the stack the post
    /// gate builds (`fixture_struck::op_hits`).
    #[must_use]
    pub fn stack(&self, stored: &Tool) -> HolderStack {
        let neck = camcraft_tools::neck::shank_with_body(&stored.geom(), self.body.as_ref(), self.neck.clone());
        crate::tool_body::stack(&self.judged.geom(), self.body.as_ref()).with_neck(neck)
    }
}

/// One `T` number with the cutter that the simulation sweeps for it.
#[derive(Clone, Debug)]
pub struct NcTool {
    pub number: u32,
    pub name: String,
    pub tool: Tool,
    pub source: NcToolSource,
    /// The holder body and neck that the mapping carries (#5854).
    pub installed: Installed,
}

/// The result of the tool map: the mapped tools, the `T` numbers with no
/// cutter geometry, and one reason for each unmapped number.
#[derive(Clone, Debug, Default)]
pub struct NcToolMap {
    pub tools: Vec<NcTool>,
    pub unmapped: Vec<u32>,
    pub reasons: Vec<String>,
}

impl NcToolMap {
    #[must_use]
    pub fn get(&self, number: u32) -> Option<&NcTool> {
        self.tools.iter().find(|t| t.number == number)
    }
}

/// The milling kinds a 3-axis stock atom sweeps. Every other kind (a lathe
/// insert, a probe, a torch, a wire, an electrode, an undercut head) has no
/// atom on this path and is refused by name.
const SWEPT: &[ToolKind] = &[
    ToolKind::EndMill,
    ToolKind::BallNose,
    ToolKind::BullNose,
    ToolKind::Drill,
    ToolKind::Tap,
    ToolKind::Bore,
    ToolKind::Taper,
    ToolKind::ThreadMill,
    ToolKind::ThreadMillSingle,
    // #3573: square-front reamers and unpiloted counterbores sweep a cylinder.
    ToolKind::Reamer,
    ToolKind::Counterbore,
    // #897: a spot drill sweeps its point cone (a center drill is refused by name).
    ToolKind::SpotDrill,
];

fn document_tool(world: &World, name: &str) -> Option<Tool> {
    let e = model::find_by_name(world, name)?;
    if !model::is_tool(world, &e) {
        return None;
    }
    model::tool_of(world, &e)
}

fn library_named<'a>(library: &'a [LibraryTool], name: &str) -> Option<&'a LibraryTool> {
    library.iter().find(|r| r.name == name)
}

/// The installed assembly of the document tool `name`: its body and drawn
/// neck, judged as the post gate judges them.
fn document_installed(world: &World, name: &str, tool: &Tool) -> Result<Installed, String> {
    let Some(e) = model::find_by_name(world, name) else { return Ok(Installed::plain(tool)) };
    let neck = crate::tool_cutter::neck_of(world, &e, tool);
    let (judged, body) = crate::tool_body::judged(world, &e, tool.clone()).map_err(|why| format!("tool {name}: {why}"))?;
    Ok(Installed { judged, body, neck })
}

/// The installed assembly of a library row: the body and drawn cutter that
/// the file carries for it.
fn library_installed(row: &LibraryTool) -> Result<Installed, String> {
    let neck = row.cutter.as_ref().map(|s| camcraft_tools::neck::neck_bands(&row.tool, s)).unwrap_or_default();
    let (judged, body) = crate::tool_body::judged_body(row.tool.clone(), row.body.clone()).map_err(|why| format!("tool {}: {why}", row.name))?;
    Ok(Installed { judged, body, neck })
}

fn resolve(
    world: &World,
    number: u32,
    explicit: &HashMap<u32, &str>,
    numbered: &[(String, u32)],
    library: &[LibraryTool],
) -> Result<NcTool, String> {
    let source_of = |name: &str, source| -> Result<NcTool, String> {
        let tool = document_tool(world, name).ok_or_else(|| format!("T{number}: document tool '{name}' has no definition"))?;
        let installed = document_installed(world, name, &tool).map_err(|e| format!("T{number}: {e}"))?;
        Ok(NcTool { number, name: name.to_owned(), tool, source, installed })
    };
    let from_row = |row: &LibraryTool, source| -> Result<NcTool, String> {
        let installed = library_installed(row).map_err(|e| format!("T{number}: {e}"))?;
        Ok(NcTool { number, name: row.name.clone(), tool: row.tool.clone(), source, installed })
    };
    if let Some(&name) = explicit.get(&number) {
        if let Some(row) = library_named(library, name) {
            return from_row(row, NcToolSource::Explicit);
        }
        if document_tool(world, name).is_none() {
            return Err(format!("T{number}: the tool map names '{name}', which is no document tool and no library row"));
        }
        return source_of(name, NcToolSource::Explicit);
    }
    if let Some((name, _)) = numbered.iter().find(|(_, n)| *n == number) {
        return source_of(name, NcToolSource::Document);
    }
    if let Some(row) = library.iter().find(|r| r.number == Some(number)) {
        return from_row(row, NcToolSource::Library);
    }
    Err(format!("T{number}: no document tool, library row or map entry carries this number"))
}

/// Why `tool` cannot be swept as a 3-axis cutter, or `None`.
fn geometry_problem(t: &NcTool) -> Option<String> {
    if !SWEPT.contains(&t.tool.kind) {
        return Some(format!(
            "T{}: '{}' is a {} - the NC simulation sweeps only milling cutters",
            t.number, t.name, t.tool.kind
        ));
    }
    if camcraft_tools::taper::is_unread_tip(&t.tool) {
        return Some(format!(
            "T{}: '{}' has a {} taper tip - the NC simulation cannot verify this tip geometry",
            t.number, t.name, t.tool.tip_form
        ));
    }
    if !t.tool.is_sane() {
        return Some(format!("T{}: '{}' has no sane cutter geometry", t.number, t.name));
    }
    None
}

/// Map each distinct `T` number of the program to cutter geometry.
///
/// # Errors
/// Returns the document's tool-number refusal (`tool_numbers::numbers`).
pub fn map_tools(world: &World, numbers: &[u32], opts: &NcSimOptions) -> Result<NcToolMap, String> {
    let numbered = crate::tool_numbers::numbers(world)?;
    let mut explicit = HashMap::new();
    for (number, name) in &opts.tool_map {
        // The first caller entry for a number takes precedence.
        explicit.entry(*number).or_insert(name.as_str());
    }
    let mut seen = HashSet::new();
    let mut out = NcToolMap::default();
    for &n in numbers {
        if !seen.insert(n) {
            continue;
        }
        match resolve(world, n, &explicit, &numbered, &opts.library) {
            Ok(t) => match geometry_problem(&t) {
                None => out.tools.push(t),
                Some(why) => {
                    out.unmapped.push(n);
                    out.reasons.push(why);
                }
            },
            Err(why) => {
                out.unmapped.push(n);
                out.reasons.push(why);
            }
        }
    }
    Ok(out)
}

/// The stock atom of a mapped cutter, by the same kind law as
/// `stock_sim::plan_ops`.
pub(super) struct Atom {
    pub radius: f64,
    pub ball: bool,
    /// The cone's cotangent of its half-angle (chamfer mill, pointed drill).
    pub cone: Option<f64>,
    /// The bull nose's corner radius.
    pub corner: Option<f64>,
    /// A twist drill's point.
    pub drill: bool,
}

/// The [`Atom`] of a mapped cutter.
///
/// # Errors
/// Refuses a cone or corner that states no sane geometry, by tool name.
pub(super) fn atom(t: &NcTool) -> Result<Atom, String> {
    let tool = &t.tool;
    if let Some(why) = camcraft_tools::hole_kinds::simulation_refusal(tool) {
        return Err(format!("T{} '{}': {why}", t.number, t.name));
    }
    let cone_of = |what: &str| -> Result<f64, String> {
        let tan_half = (tool.tip_angle.to_radians() * 0.5).tan();
        if tan_half.is_finite() && tan_half > 0.0 && tool.tip_angle > 0.0 && tool.tip_angle < 180.0 {
            Ok(1.0 / tan_half)
        } else {
            Err(format!("T{}: {what} '{}' carries no sane cone (tip angle {})", t.number, t.name, tool.tip_angle))
        }
    };
    let (cone, drill) = match tool.kind {
        ToolKind::Taper => (Some(cone_of("chamfer mill")?), false),
        ToolKind::Drill if !tool.is_flat_drill() => (Some(cone_of("drill")?), true),
        ToolKind::SpotDrill => (Some(cone_of("spot drill")?), true),
        _ => (None, false),
    };
    let corner = crate::stock_sim::bull_corner(tool).map_err(|e| format!("T{}: {e}", t.number))?;
    let radius = crate::operation::tool_law::cutting_radius(tool).map_err(|e| format!("T{}: {e}", t.number))?;
    Ok(Atom { radius, ball: tool.kind == ToolKind::BallNose, cone, corner, drill })
}

#[cfg(test)]
#[path = "tools_tests.rs"]
mod tests;
