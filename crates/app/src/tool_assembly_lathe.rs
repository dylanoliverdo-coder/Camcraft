//! #3643: the lathe side of the document's tool derivation - a turning
//! stack (a holder or boring bar with its ISO insert) from the document
//! component table, resolved by `camcraft_tools::lathe_assembly` and
//! landed as the Turning record and its lathe-frame body. Our own design
//! over the public ISO 13399 roles and the LinuxCNC orientation chart;
//! no vendor source consulted.
//!
//! The laws here:
//! - **Turning inserts only.** A grooving, threading or form tool is
//!   refused by name: the resolver states no blade or thread values yet.
//! - **The station comes from the root.** A rectangular shank sits
//!   across the spindle (an OD holder), a round or Weldon shank along it
//!   (a boring bar), and so does a VDI sleeve with a round bore along
//!   its axis (a boring bar in a sleeve, its MCS on the sleeve's stated
//!   bore stop or at its stated overhang; with neither it is refused by
//!   name). Any
//!   other root coupling (a VDI block) and a sleeve bore off the sleeve's
//!   axis are refused by name: their station is not stated yet.
//! - **The geometry states the orientation.** The resolver derives it
//!   from the shank, the seat's hand and the insert. The record keeps the
//!   kind's default as `None`, so a tool that a user types and the same
//!   tool assembled are one record.
//! - **Every resolver refusal is a refusal by name**, with the tool.

use camcraft_tools::lathe_assembly::{LatheAssemblyError, LatheNode, LatheStation, ResolvedLathe, resolve_lathe, shank_of};
use camcraft_tools::orientation;
use camcraft_tools::tool_assembly::AssemblyNode;

use crate::geometry::{Point3, Triangle};
use crate::schema::DocumentComponent;
use crate::tools::{Tool, ToolKind};

use super::{ASSEMBLY_SOURCE, Derived};

/// The turning stack `nodes` (with their table `rows`, in the same
/// order) for the tool `name` of the kind `kind`, resolved: the lathe
/// nodes and the resolver's result. Refused by name: a lathe-held kind
/// that is not a turning insert, and each resolver refusal.
pub(super) fn resolved(
    name: &str,
    kind: ToolKind,
    nodes: Vec<AssemblyNode>,
    rows: &[&DocumentComponent],
) -> Result<(Vec<LatheNode>, ResolvedLathe), String> {
    if kind != ToolKind::Turning {
        return Err(format!(
            "tool '{name}': a {kind} assembly is not resolved yet - only a turning insert in its holder is (#3643)"
        ));
    }
    let station = station(name, &nodes)?;
    let lathe: Vec<LatheNode> =
        nodes.into_iter().zip(rows).map(|(node, row)| LatheNode { node, body: row.lathe_body.clone() }).collect();
    let r = resolve_lathe(&lathe, station, None).map_err(|e| format!("tool '{name}': lathe assembly: {e}"))?;
    Ok((lathe, r))
}

/// Resolve the turning stack `nodes` (with their table `rows`, in the
/// same order) for the tool `name` (now `current`).
pub(super) fn derive(
    name: &str,
    current: &Tool,
    nodes: Vec<AssemblyNode>,
    rows: &[&DocumentComponent],
) -> Result<Derived, String> {
    let (lathe, r) = resolved(name, current.kind, nodes, rows)?;
    let refused = |e: String| format!("tool '{name}': lathe assembly: {e}");
    let p = r.params;
    let mut tool = current.clone();
    let at = lathe.iter().position(|n| n.node.component.insert().is_some());
    if let Some(run) = at.and_then(|i| rows.get(i)).and_then(|row| row.running.as_ref()) {
        tool.tool_material = run.tool_material;
        tool.cutting = run.cutting.clone();
    }
    tool.nose_radius = p.nose_radius;
    tool.orientation = (orientation::default_for(ToolKind::Turning) != Some(p.orientation)).then_some(p.orientation);
    if let Some(ic) = p.ic_mm {
        tool.diameter = ic;
    }
    let body = if r.placed.is_empty() {
        None
    } else {
        let pt = |v: [f64; 3]| Point3::new(v[0], v[1], v[2]);
        let tris = r.placed.iter().map(|t| Triangle::new(pt(t[0]), pt(t[1]), pt(t[2]))).collect();
        // #3643: the bands read from the facets grow by the stack's pad
        // (a meshed body's chord deviation), so they are never smaller
        // than the steel - the same bands as the resolver's clearance.
        // The body keeps the pad, so a rebuild and the file keep it too.
        Some(crate::tool_body_lathe::build_padded(ASSEMBLY_SOURCE, r.placement, None, tris, r.pad).map_err(refused)?)
    };
    Ok(Derived { tool, body, gauge_len: 0.0, seats: r.seats })
}

/// Where the root sits on the lathe, by the stack's shank
/// ([`shank_of`]). No root: the resolver names that refusal.
fn station(name: &str, nodes: &[AssemblyNode]) -> Result<LatheStation, String> {
    if !nodes.iter().any(|n| n.mount.is_none()) {
        return Ok(LatheStation::RADIAL_SHANK);
    }
    match shank_of(nodes) {
        Ok(s) => Ok(s.station),
        Err(LatheAssemblyError::NeedOrientation { name: root, coupling }) => Err(format!(
            "tool '{name}': the root component '{root}' has the coupling {coupling} - a turning stack starts at a rectangular shank, a round boring-bar shank or a VDI sleeve with a round bore (#3643)"
        )),
        Err(e) => Err(format!("tool '{name}': lathe assembly: {e}")),
    }
}
