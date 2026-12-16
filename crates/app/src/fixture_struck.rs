//! Which fixture a warned move strikes (#339 slice 4): a `FixtureHit`
//! names the op, the move and the band, never the steel - the laws judge
//! every box at once. To tint the struck fixture, each fixture is judged
//! ALONE with the very laws the post gate runs ([`op_hits`]), and the
//! warned moves each one reproduces are its own. A warned move no single
//! fixture reproduces (the steel moved since generation, or two boxes
//! only convict together) is reported unresolved - never guessed.
//!
//! The post uses singleton replays to describe an existing live refusal.
//! The viewport uses them to attribute cached warnings.
//!
//! Provenance: our own composition of the existing workholding laws
//! (`camcraft_sim::verify`, the post gate's own call shape); no vendor
//! material consulted.

use std::collections::HashMap;
use std::slice;

use flecs_ecs::prelude::World;

use crate::cl::Toolpath as ClPath;
use crate::fixture::{self, FixtureBox, MeshedFixture, MACHINE_TABLE};
use crate::model;
use crate::operation;
use crate::schema::Operation;
use crate::verify::Warning;

/// The workholding laws (c2)/(d2), mesh-refined (#339), for one op's
/// path against the given steel: exactly the post gate's per-op check.
/// `Err` names a tool body that no longer fits its tool; a missing tool
/// or no steel at all is no hit.
pub fn op_hits(
    world: &World,
    op: &Operation,
    path: &ClPath,
    turning: &[FixtureBox],
    fixed: &[FixtureBox],
    meshes: &[MeshedFixture],
) -> Result<Vec<Warning>, String> {
    let Some((tool_entity, tool)) = model::find_by_name(world, &op.tool)
        .and_then(|t| model::tool_of(world, &t).map(|d| (t, d)))
    else {
        return Ok(Vec::new());
    };
    // #368: the body's enclosing cylinder and band stack; a body that no
    // longer fits its tool is itself the problem, by name.
    // #852: the drawn neck, judged against the stored record.
    // #2199: and any holder band reaching down beside the shank.
    let stored = tool.geom();
    let neck = crate::tool_cutter::neck_of(world, &tool_entity, &tool);
    let (tool, body) =
        crate::tool_body::judged(world, &tool_entity, tool).map_err(|e| format!("tool {}: {e}", op.tool))?;
    let neck = camcraft_tools::neck::shank_with_body(&stored, body.as_ref(), neck);
    // `boxes_for` already folds in the machine-derived table, so empty
    // lists mean no steel this op could strike at all.
    if turning.is_empty() && fixed.is_empty() {
        return Ok(Vec::new());
    }
    // #388: the op's own setup's machine, never the active one.
    let spindle = housing_of(crate::machine::of_setup(world, op.setup.as_deref()).1.as_ref());
    let wh = crate::verify::Workholding { turning, fixed, axis: fixture::rotary_axis_of(world, op) };
    // The holder stands where the real tool puts it; the steel laws
    // sweep the head's whole envelope (#1444: a lollipop's ball runs on
    // above its neck start).
    let holder = crate::tool_body::stack(&tool.geom(), body.as_ref()).with_neck(neck);
    let geom = crate::undercut::fixture_geom(&tool);
    let mut hits = path_hits(path, (&geom, &holder), &wh, spindle, meshes);
    for w in operation::picked_tool_steel_hits(world, op, path, &tool, (turning, fixed))? {
        if !hits.contains(&w) { hits.push(w); }
    }
    // #1037: a lathe holder body against the same steel - the chuck
    // revolved, the tailstock standing - by generation's own law.
    if let Some(lathe) = crate::tool_body_lathe::clearance_of(world, &tool_entity) {
        for w in operation::lathe_steel_hits(world, op, path, &lathe, (turning, fixed)).map_err(|e| format!("tool {}: {e}", op.tool))? {
            if !hits.contains(&w) {
                hits.push(w);
            }
        }
    }
    Ok(hits)
}

/// The spindle housing the fixture laws judge, as `(radius, length)`:
/// only a machine that states both its body diameter and its body length
/// has one. The one read for the fixture check, its coverage line and the
/// NC simulation (#5775).
#[must_use]
pub fn housing_of(machine: Option<&crate::machine::Machine>) -> Option<(f64, f64)> {
    machine.and_then(|m| m.spindle_d.zip(m.spindle_len)).map(|(d, l)| (d * 0.5, l))
}

/// Whether the machine carries its tool in a milling spindle, whose
/// housing the fixture laws can judge: a plasma, waterjet, laser or EDM
/// head, and a lathe turret, have no such housing to be missing. No
/// machine reads as the default mill.
#[must_use]
pub fn spindle_turns(machine: Option<&crate::machine::Machine>) -> bool {
    use crate::machine::Kind;
    matches!(crate::machine::kind(machine), Kind::Mill | Kind::MillTurn)
}

/// The prefix of the coverage line when the spindle housing is unknown.
pub const HOUSING_NOT_JUDGED: &str = "spindle housing not checked against the workholding";

/// #5775: the not-judged line for the ops whose fixture check ran without
/// the spindle housing - their setup has workholding steel, and its
/// machine states no body diameter and length (or no machine is mounted).
/// One clause per machine, the ops in program order. The tool, shank and
/// holder were still judged; no housing size is ever assumed.
#[must_use]
pub fn housing_not_judged(world: &World) -> Option<String> {
    let clauses: Vec<String> = housing_gaps(world)
        .into_iter()
        .map(|(label, names)| format!("{label} ({})", names.join(", ")))
        .collect();
    (!clauses.is_empty()).then(|| {
        format!("{HOUSING_NOT_JUDGED}: {} - only the tool, shank and holder were checked", clauses.join("; "))
    })
}

/// #7025: the same gaps as data, for `get_fixture_findings`: one
/// `(reason, operation keys)` per machine, the ops in program order.
/// Empty when every op beside workholding had its housing judged, and
/// over stale paths (the fixture walk then gives no verdict at all).
#[must_use]
pub fn housing_gaps(world: &World) -> Vec<(String, Vec<String>)> {
    let Ok(ops) = crate::posting::program_ops(world) else { return Vec::new() };
    let mut by_machine: Vec<(String, Vec<String>)> = Vec::new();
    for (name, e) in ops {
        let Some(op) = model::operation_of(world, &e) else { continue };
        if model::toolpath_of(world, &e).is_none() {
            continue;
        }
        let (turning, fixed) = fixture::workholding_for(world, op.setup.as_deref());
        if turning.is_empty() && fixed.is_empty() {
            continue;
        }
        let (path, machine) = crate::machine::of_setup(world, op.setup.as_deref());
        if !spindle_turns(machine.as_ref()) || housing_of(machine.as_ref()).is_some() {
            continue;
        }
        let label = match machine {
            Some(m) => {
                // #7025: name the size the file leaves out, not both when one is stated.
                let missing = match (m.spindle_d, m.spindle_len) {
                    (Some(_), None) => "length",
                    (None, Some(_)) => "diameter",
                    _ => "diameter and length",
                };
                let name = if m.model.is_empty() { path.to_string() } else { m.model.clone() };
                format!("machine '{name}' states no spindle body {missing}")
            }
            None => "no machine is mounted".to_owned(),
        };
        match by_machine.iter_mut().find(|(l, _)| *l == label) {
            Some((_, names)) => names.push(name),
            None => by_machine.push((label, vec![name])),
        }
    }
    by_machine
}

fn single_fixture_hits(
    world: &World,
    op: &Operation,
    path: &ClPath,
    b: &FixtureBox,
    fixed: bool,
    mesh: Option<&MeshedFixture>,
) -> Result<Vec<Warning>, String> {
    let one = slice::from_ref(b);
    let (turning, fixed) = if fixed { (&[][..], one) } else { (one, &[][..]) };
    op_hits(world, op, path, turning, fixed, mesh.map_or(&[][..], slice::from_ref))
}

/// Name the fixtures that reproduce each warning reported by the live gate.
/// The setup selects the steel, which can come from a pattern folder.
pub(crate) fn live_messages(
    world: &World,
    op: &Operation,
    path: &ClPath,
    setup: Option<&str>,
    (turning, fixed): (&[FixtureBox], &[FixtureBox]),
    meshes: &[MeshedFixture],
    hits: &[Warning],
) -> Vec<String> {
    let mut by_move: HashMap<usize, Vec<usize>> = HashMap::new();
    for (i, hit) in hits.iter().enumerate() {
        if let Warning::FixtureHit { at, .. } = hit {
            by_move.entry(*at).or_default().push(i);
        }
    }
    if by_move.is_empty() {
        return hits.iter().map(ToString::to_string).collect();
    }

    let mut names = vec![Vec::new(); hits.len()];
    let mut saw_move = vec![false; hits.len()];
    let mut replayed = 0;
    let mut expected_turning = turning.iter();
    let mut expected_fixed = fixed.iter();
    fixture::for_each_workholding_box(world, setup, |name, b, is_fixed| {
        let checked = if is_fixed { expected_fixed.next() } else { expected_turning.next() };
        if checked != Some(&b) {
            return;
        }
        // The full walk reads duplicate boxes and duplicate owners as boxes.
        // A singleton replay must use the same mesh eligibility.
        let twins = turning.iter().chain(fixed).filter(|other| **other == b).count();
        let mut owners = meshes.iter().filter(|f| f.aabb == b);
        let mesh = match (twins, owners.next(), owners.next()) {
            (1, Some(mesh), None) => Some(mesh),
            _ => None,
        };
        let Ok(single) = single_fixture_hits(world, op, path, &b, is_fixed, mesh) else {
            return;
        };
        replayed += 1;
        for found in single {
            let Warning::FixtureHit { at, .. } = found else { continue };
            if let Some(indices) = by_move.get(&at) {
                for &i in indices {
                    saw_move[i] = true;
                    if hits[i] == found && names[i].last().map(String::as_str) != Some(name) {
                        names[i].push(name.to_owned());
                    }
                }
            }
        }
    });
    let picks = operation::fixture_pick_links(world, op, path);
    let can_be_joint = replayed > 1 && replayed == turning.len() + fixed.len();
    hits.iter()
        .zip(names.into_iter().zip(saw_move))
        .map(|(hit, (names, saw_move))| match hit {
            Warning::FixtureHit { at, .. } => {
                let message = hit_message(hit, &names, can_be_joint, saw_move);
                match picks.as_ref().and_then(|links| links.role(*at)) {
                    Some(role) => format!("{} {} point: {message}", op.params.kind().info().label, role.word()),
                    None => message,
                }
            }
            _ => hit.to_string(),
        })
        .collect()
}

fn hit_message(hit: &Warning, names: &[String], can_be_joint: bool, saw_move: bool) -> String {
    if !names.is_empty() {
        format!("{hit} ({})", names.join(", "))
    } else if can_be_joint && !saw_move {
        format!("{hit} (joint hit from two or more fixtures)")
    } else {
        format!("{hit} (fixture unknown)")
    }
}

/// The per-op workholding laws themselves, world-free: the post gate's
/// verdict ([`op_hits`]) and the generator's - its warnings and the
/// link planner's re-judge (#339 slice 5) - all call this one law over
/// the same inputs, so a routed link is judged exactly as it posts.
#[must_use]
pub fn path_hits(
    path: &ClPath,
    (geom, holder): (&crate::tools::ToolGeom, &camcraft_tools::holder_profile::HolderStack),
    wh: &crate::verify::Workholding<'_>,
    spindle: Option<(f64, f64)>,
    meshes: &[MeshedFixture],
) -> Vec<Warning> {
    // #339: each law's hits on a meshed fixture re-read against its
    // closed mesh - the mesh only ever acquits.
    let stack = crate::verify::steel_stack(geom, holder, spindle);
    let steel = crate::verify::MeshSteel { fixtures: meshes, stack: &stack, chord_tol: operation::GOUGE_TOL };
    let mut hits = crate::verify::mesh_refined(path, wh, &steel, false, |w| {
        crate::verify::bands_vs_workholding_held(path, geom, holder, w, spindle, operation::GOUGE_TOL)
    });
    // The spindle housing rides posed rapids too (M13.8 (1)).
    hits.extend(crate::verify::mesh_refined(path, wh, &steel, true, |w| {
        crate::verify::rapids_vs_workholding_held(path, geom, holder, w, spindle)
    }));
    hits
}

/// The moves an op's cached warnings say strike a fixture, ascending.
#[must_use]
pub fn warned_moves(warnings: &[Warning]) -> Vec<usize> {
    let mut at: Vec<usize> = warnings
        .iter()
        .filter_map(|w| match w {
            Warning::FixtureHit { at, .. } => Some(*at),
            _ => None,
        })
        .collect();
    at.sort_unstable();
    at.dedup();
    at
}

/// Who an op's fixture warnings point at.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Struck {
    /// The fixtures (tagged model names, and [`MACHINE_TABLE`] for the
    /// derived table) that reproduce at least one warned move alone,
    /// name order, table last.
    pub fixtures: Vec<String>,
    /// Warned moves no single fixture reproduces today.
    pub unresolved: Vec<usize>,
    /// Every warned move, ascending.
    pub warned: Vec<usize>,
}

impl Struck {
    /// Whether `name` is one of the struck fixtures.
    #[must_use]
    pub fn names(&self, name: &str) -> bool {
        self.fixtures.iter().any(|f| f == name)
    }
}

/// Resolve the op `op_name`'s cached `FixtureHit` warnings to the
/// fixtures that cause them. `None`: no such op, no cached path, or no
/// fixture warning to resolve.
#[must_use]
pub fn struck_by(world: &World, op_name: &str) -> Option<Struck> {
    let e = model::find_by_name(world, op_name)?;
    let op = model::operation_of(world, &e)?;
    let cache = model::toolpath_of(world, &e)?;
    let warned = warned_moves(&cache.warnings);
    if warned.is_empty() {
        return None;
    }
    let ctx = op.setup.as_deref();
    let mut fixtures = Vec::new();
    let mut covered: Vec<usize> = Vec::new();
    let mut judge = |name: String, b: FixtureBox, fixed: bool, mesh: Option<&MeshedFixture>| {
        // A tool body that no longer fits is the post gate's refusal, not
        // a fixture's: nothing is resolved through it.
        let Ok(hits) = single_fixture_hits(world, &op, &cache.path, &b, fixed, mesh) else {
            return;
        };
        let mine: Vec<usize> = warned_moves(&hits).into_iter().filter(|a| warned.binary_search(a).is_ok()).collect();
        if !mine.is_empty() {
            fixtures.push(name);
            covered.extend(mine);
        }
    };
    for (name, entity) in fixture::tagged(world, ctx) {
        let Some(b) = model::entity_world_aabb(world, &entity) else { continue };
        let b = FixtureBox { min: b.min, max: b.max };
        let mesh = model::world_facets(world, &entity).map(|tris| MeshedFixture::new(name.clone(), b, tris.into()));
        let fixed = fixture::def_of(world, &entity).is_some_and(|d| d.fixed);
        judge(name, b, fixed, mesh.as_ref());
    }
    if let Some(t) = fixture::table_box(world, ctx) {
        judge(MACHINE_TABLE.to_string(), t, true, None);
    }
    let unresolved = warned.iter().copied().filter(|a| !covered.contains(a)).collect();
    Some(Struck { fixtures, unresolved, warned })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::verify::FixturePart;

    #[test]
    fn only_a_complete_replay_without_a_singleton_hit_can_report_joint_attribution() {
        let hit = Warning::FixtureHit { at: 3, fixture_part: FixturePart::Holder };
        assert!(hit_message(&hit, &[], true, false).ends_with("(joint hit from two or more fixtures)"));
        assert!(hit_message(&hit, &[], false, false).ends_with("(fixture unknown)"));
        assert!(hit_message(&hit, &[], true, true).ends_with("(fixture unknown)"));
    }
}
