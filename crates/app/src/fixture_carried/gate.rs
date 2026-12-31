//! The post-gate reading of one carried fixture (#321, #8432, #8467, #8503).
//!
//! One reading gives every verdict of one fixture: the box flags, the
//! mesh judges what it flagged (#1530); the recorded mesh error chooses
//! the judge (#8432, #8467 - the real faces at or below the limit on a
//! stock with continuous history, the box above it, unknown or absent
//! history); and on a stock with no continuous history the open-stock
//! rules name what the column lines cannot see (#8503). Where two of
//! these speak of one fixture, the stricter reading wins.
//!
//! Provenance: the same as the parent module (our own design; plain
//! re-clamp practice from machine-tool handbooks). No vendor material
//! consulted.

use flecs_ecs::prelude::{Entity, World};

use super::{
    CARRIED_CONTACT_TOL, FIXTURE_HOLD_NOT_JUDGED, FIXTURE_IN_CARRIED, MESH_JUDGE_MAX_CHORD,
    MESH_VISIT_BUDGET, box_depth, material, mesh_penetration_within, penetration_within, scan,
};
use crate::fixture::{FIXTURE_HIT_TOL, FixtureBox};
use crate::geometry::Point3;
use crate::model;
use crate::stock_sim::{Body, SCAN_WORK_BUDGET, ScanWork};
use camcraft_sim::fixture_mesh::{FixtureMesh, PrismReading};

/// Clear, a proven depth (mm), or steel within one cell of material on a
/// stock with no continuous history (#8503). That last one is not a depth.
enum HoldRead {
    Clear,
    Depth(f64),
    OpenStock,
}

/// `b`, one cell wider each way in X and Y.
fn one_cell_wider(body: &Body, b: &FixtureBox) -> FixtureBox {
    let c = body.dex.cell;
    FixtureBox {
        min: Point3::new(b.min.x - c, b.min.y - c, b.min.z),
        max: Point3::new(b.max.x + c, b.max.y + c, b.max.z),
    }
}

/// How far column `k`'s floor and its top each rise or fall to the next
/// columns, in millimetres (#8503). The pair is `(floor pad, top pad)`.
/// Each pad is the step along X plus the step along Y, and each step is
/// the larger change to the next column that way. A face tilted about two
/// axes sits above the column centre by that sum, so the larger step alone
/// misses steel in the corner. A step taller than four cells is not this
/// slope: a pad that large holds a vise whose floor only touches the part.
/// Past such a step, or past the last column, the face can still run on
/// for part of a cell: a tilted rib one column wide has no slope to read.
/// There the step is at least one cell of [`Body::lean`], the steepest
/// that the turns stood a level or an upright face. It is 0 with no tilt.
fn slope_pads(body: &Body, k: usize) -> (f64, f64) {
    let d = &body.dex;
    let (i, j) = (k % d.nx, k / d.nx);
    let step = |u: usize, v: usize| -> (Option<f64>, Option<f64>) {
        if u >= d.nx || v >= d.ny {
            return (None, None);
        }
        let n = u + v * d.nx;
        if body.empty_at(n) {
            return (None, None);
        }
        let read = |s: f64| Some(s.abs()).filter(|s| *s <= 4.0 * d.cell);
        (
            read(body.floor_at(n) - body.floor_at(k)),
            read(d.top_at(n) - d.top_at(k)),
        )
    };
    let run_on = d.cell * body.lean();
    let along = |a: Option<f64>, b: Option<f64>| match (a, b) {
        (Some(a), Some(b)) => a.max(b),
        (a, b) => a.or(b).unwrap_or(0.0).max(run_on),
    };
    let x = (step(i.wrapping_sub(1), j), step(i + 1, j));
    let y = (step(i, j.wrapping_sub(1)), step(i, j + 1));
    (
        along(x.0.0, x.1.0) + along(y.0.0, y.1.0),
        along(x.0.1, x.1.1) + along(y.0.1, y.1.1),
    )
}

/// The box within one cell of material, on stock with no continuous
/// history (#8503): the broad phase of [`open_wall`]. In Z the box also
/// grows by [`slope_pads`], so a ridge or a two-axis corner above the
/// column centres is near. A flat stock adds nothing, and a recorded
/// history stays clear here: the boundary scan reads a wall the columns miss.
fn open_neighbour(body: &Body, b: &FixtureBox) -> bool {
    if body.has_continuous_history() {
        return false;
    }
    let wide = one_cell_wider(body, b);
    scan(body, &wide, |k, _, _, found| {
        if found.is_some() {
            return None; // one near column is enough
        }
        let (floor_pad, top_pad) = slope_pads(body, k);
        let grown = FixtureBox {
            min: Point3::new(wide.min.x, wide.min.y, b.min.z - top_pad),
            max: Point3::new(wide.max.x, wide.max.y, b.max.z + floor_pad),
        };
        let d = box_depth(body, &grown, k);
        (d.is_finite() && d > FIXTURE_HIT_TOL).then_some(1.0)
    })
    .is_some()
}

/// Steel of `mesh` within one cell of a material column, on stock with no
/// continuous history (#8503). The material of a column ends less than
/// one cell from its centre, and the span grows by the X step plus the Y
/// step, so a wall, a ridge or a two-axis corner that stands in the part
/// is that near. Steel more than one cell clear, and more than that sum
/// above or below, never is. A prism that is not read (budget spent)
/// counts as near.
fn open_wall(body: &Body, b: &FixtureBox, mesh: &FixtureMesh, budget: &mut u64) -> bool {
    if body.has_continuous_history() {
        return false;
    }
    let c = body.dex.cell;
    scan(body, &one_cell_wider(body, b), |k, p, _, found| {
        if found.is_some() {
            return None; // one near column is enough
        }
        let (floor_pad, top_pad) = slope_pads(body, k);
        let mut near = |&span: &(f64, f64)| {
            let (x, y) = ((p.x - c, p.x + c), (p.y - c, p.y + c));
            let grown = (span.0 - floor_pad, span.1 + top_pad);
            mesh.steel_in_prism(x, y, grown, CARRIED_CONTACT_TOL, budget) != PrismReading::Clear
        };
        material(body, k).iter().any(&mut near).then_some(1.0)
    })
    .is_some()
}

/// One fixture's verdict in `body`: the reading it carries, and whether
/// its real faces judged it (#8432, #8467).
struct FixtureJudge {
    /// The reading: the box flags, the mesh judges what it flagged
    /// (#1530). `Clear` is no verdict of penetration; `OpenStock` is
    /// steel within one cell of material on a stock with no continuous
    /// history (#8503) - not a depth, and it holds the post.
    read: HoldRead,
    /// True when the mesh ran to its end and judged: the real faces
    /// chose the verdict, not the box round them (#8467). A spent visit
    /// budget is a partial box judgement, never a mesh one: the warning
    /// does not ride it.
    mesh_judged: bool,
}

/// One fixture's verdict in `body`: the box flags, the mesh judges what
/// it flagged (#1530). The recorded mesh error chooses the judge
/// (#8432, #8467): a known error of at most [`MESH_JUDGE_MAX_CHORD`]
/// lets the real faces judge on a stock with continuous history; a
/// larger error, an unknown one, or a stock without history keeps the
/// box verdict, logged (#8467's review: on a stock without history the
/// boundary scan returns at once, and a side wall the column lines
/// cannot see is not read there). No recorded error - the default
/// fidelity - judges the mesh, as before #8432. A coarse-fidelity
/// fixture (#864) or a mesh that refuses keeps the box verdict, logged.
/// On stock with no continuous history, one rule holds for each shape
/// (#8503): a fixture with no proven depth is named as not judged only
/// within one cell of material. The error only chooses the judge: it
/// never widens the sideways allowance (the audit of #8432 - a widened
/// allowance let a lip up to twice the tolerance wide slip between the
/// column lines).
fn fixture_judge(
    world: &World,
    fname: &str,
    fe: &Entity,
    body: &Body,
    work: &mut ScanWork,
) -> FixtureJudge {
    let clear = FixtureJudge {
        read: HoldRead::Clear,
        mesh_judged: false,
    };
    let Some(a) = model::entity_world_aabb(world, fe) else {
        return clear;
    };
    let b = FixtureBox {
        min: a.min,
        max: a.max,
    };
    let boxed = penetration_within(body, &b, work);
    if boxed.is_none() && !open_neighbour(body, &b) {
        return clear;
    }
    let by_box = boxed.map_or(HoldRead::OpenStock, HoldRead::Depth);
    // #8432/#8467: the recorded mesh error chooses the judge. A known
    // error within the limit lets the real faces judge, but only on a
    // stock with continuous history; an unknown error, a larger one, or
    // no history keeps the box. An unrecorded error (None) judges the
    // mesh, as every reading before #8432 did.
    let mesh_judges = match crate::model_fidelity::chord_of(world, fe) {
        None => true,
        Some(c) if crate::model_fidelity::is_unknown(c) || c > MESH_JUDGE_MAX_CHORD => false,
        Some(_) => body.has_continuous_history(),
    };
    if !mesh_judges {
        return FixtureJudge {
            read: by_box,
            mesh_judged: false,
        };
    }
    let Some(tris) = model::world_facets(world, fe) else {
        return FixtureJudge {
            read: by_box,
            mesh_judged: false,
        };
    };
    match FixtureMesh::build(&tris) {
        Ok(mesh) => {
            let mut budget = MESH_VISIT_BUDGET;
            let read = match boxed {
                Some(_) => mesh_penetration_within(body, &b, &mesh, &mut budget, work),
                None => None, // no column in the box: only the near wall is open
            };
            let hold = match read {
                Some(d) => HoldRead::Depth(d),
                // #8503: on a stock with no continuous history, steel
                // within one cell of material is named, not passed.
                None if open_wall(body, &b, &mesh, &mut budget) => HoldRead::OpenStock,
                None => HoldRead::Clear,
            };
            if budget == 0 {
                tracing::info!(fixture = %fname, "carried-stock hold partly judged by the bounding box: the mesh visit budget ran out");
            }
            FixtureJudge {
                read: hold,
                mesh_judged: budget > 0,
            }
        }
        Err(why) => {
            tracing::info!(fixture = %fname, "carried-stock hold judged by the bounding box: {why}");
            FixtureJudge {
                read: by_box,
                mesh_judged: false,
            }
        }
    }
}

/// #8467: one carried fixture whose real faces judged the verdict the
/// post accepted, and the recorded mesh error that chose the judge.
/// `op` is the setup's first operation in program order, `setup` the
/// setup that carries the stock, `text` the warning line.
#[derive(Debug, Clone, PartialEq)]
pub struct MeshJudged {
    pub op: String,
    pub setup: String,
    pub text: String,
}

/// The gate's carried-workholding clause from one scan: the refusals
/// and the #8467 mesh-judged warnings together, so one post pays one
/// history read for both.
#[derive(Debug, Default)]
pub struct CarriedVerdicts {
    pub problems: Vec<String>,
    pub mesh_judged: Vec<MeshJudged>,
}

/// The gate's carried-workholding clause: per setup entered with a
/// carried body, one problem per tagged fixture standing in it. The
/// setup's first op in program order reads the chain (every op of a
/// setup is entered with the same body).
#[must_use]
pub fn carried_fixture_problems(world: &World) -> Vec<String> {
    carried_fixture_verdicts(world).problems
}

/// [`carried_fixture_problems`] paid from `work`: one budget for every
/// carried fixture of the program (#7147). A fixture judged after `work`
/// is spent is a "could not judge" problem, never a pass.
#[must_use]
pub fn carried_fixture_problems_with(world: &World, work: ScanWork) -> Vec<String> {
    carried_fixture_verdicts_with(world, work).problems
}

/// [`carried_fixture_problems`] and the #8467 warnings of one scan: a
/// fixture the real faces judged and the post accepted rides
/// `mesh_judged`, named with its recorded mesh error.
#[must_use]
pub fn carried_fixture_verdicts(world: &World) -> CarriedVerdicts {
    carried_fixture_verdicts_with(world, ScanWork::new(SCAN_WORK_BUDGET))
}

/// [`carried_fixture_problems_with`] and the #8467 warnings of one scan,
/// paid from `work`: one budget for every carried fixture of the program
/// (#7147).
#[must_use]
pub fn carried_fixture_verdicts_with(world: &World, mut work: ScanWork) -> CarriedVerdicts {
    let mut problems = Vec::new();
    let mut mesh_judged = Vec::new();
    let program = crate::held_stock::Program::new(world);
    let mut seen: Vec<Option<String>> = Vec::new();
    for (name, e) in crate::setup::operation_order(world) {
        let Some(op) = model::operation_of(world, &e) else {
            continue;
        };
        let setup = crate::setup::effective(world, op.setup.as_deref());
        if seen.contains(&setup) {
            continue;
        }
        seen.push(setup.clone());
        let fixtures = crate::fixture::tagged(world, setup.as_deref());
        if fixtures.is_empty() {
            continue;
        }
        let tool_r = model::find_by_name(world, &op.tool)
            .and_then(|t| model::tool_of(world, &t))
            .map_or(0.0, |t| t.diameter * 0.5);
        // A refused carry is refused by every op's own generation.
        let Some(stock) = super::stock::Stock::of(&program, &name, setup.as_deref(), tool_r) else {
            continue;
        };
        let to = setup.as_deref().unwrap_or_default();
        for (fname, fe) in fixtures {
            let judge = |body: &Body| fixture_judge(world, &fname, &fe, body, &mut work);
            let (judge, body, origin) = match stock.read(&fname, judge, |j| matches!(j.read, HoldRead::Clear)) {
                Some(Ok(said)) => said,
                Some(Err(line)) => { problems.push(line); continue }
                None => continue,
            };
            if work.spent() {
                problems.push(format!(
                    "setup '{to}': fixture '{fname}' {FIXTURE_HOLD_NOT_JUDGED} setup '{origin}': the hold check spent its \
                     work budget ({} of {} history reads, {} regions) - the post is held; re-check the hold, or simplify \
                     the fixture mesh or the program",
                    work.used(),
                    work.total(),
                    work.regions()
                ));
            } else {
                match judge.read {
                    HoldRead::Depth(d) => {
                        let why = super::words::judged_by_the_box(world, &fe, body, judge.mesh_judged);
                        // #10010: the way out of a hold that only the block of the chain has.
                        // It is a text, so it gets a small part of the work: with no answer the way is named too.
                        let clear = |b: &Body| {
                            let mut work = ScanWork::new(SCAN_WORK_BUDGET / 50);
                            matches!(fixture_judge(world, &fname, &fe, b, &mut work).read, HoldRead::Clear) || work.spent()
                        };
                        let way = stock.way_out(body, clear);
                        problems.push(format!(
                            "setup '{to}': fixture '{fname}' {FIXTURE_IN_CARRIED} setup '{origin}' ({d:.2} mm deep) - \
                             the part that setup leaves cannot be held as modelled; move the fixture or re-check the hold{why}{way}"
                        ));
                    }
                    HoldRead::OpenStock => problems.push(format!(
                        "setup '{to}': fixture '{fname}' {FIXTURE_HOLD_NOT_JUDGED} setup '{origin}': that stock keeps \
                         no continuous history (its stock model is not a closed mesh, or the part is tilted between the \
                         setups), so steel within one grid cell ({:.3} mm) of it in X and Y, or within the slope to the \
                         next columns (at most four cells on each axis) in Z, contact included, is not judged - the \
                         post is held; use a stock model with a closed mesh or a box stock, or give '{to}' its own stock",
                        body.dex.cell
                    )),
                    HoldRead::Clear => {
                        if judge.mesh_judged && let Some(c) = crate::model_fidelity::chord_of(world, &fe) {
                            // #8467: the real faces judged the fixture and the post
                            // accepts it. The warning names the recorded mesh error:
                            // real steel can stand in the part by up to about that
                            // error, because the judgement reads the mesh, not the
                            // true surface. An unrecorded error (the default fidelity)
                            // names nothing and warns nothing.
                            if !crate::model_fidelity::is_unknown(c) {
                                mesh_judged.push(MeshJudged {
                                    op: name.clone(),
                                    setup: to.to_string(),
                                    text: format!(
                                        "setup '{to}': fixture '{fname}' was judged by its real faces against the stock carried \
                                         from setup '{origin}'; the recorded mesh error is {c:.3} mm, so real steel can stand in \
                                         the part by up to about that error"
                                    ),
                                });
                            }
                        }
                    }
                }
            }
        }
    }
    CarriedVerdicts { problems, mesh_judged }
}

/// Was the stock that comes into `setup` read, and is it clear of `fixture`, by the judge of this gate?
pub(crate) fn clear_of_the_real_stock(world: &World, setup: &str, fixture: &str) -> bool {
    let Some(e) = model::find_by_name(world, fixture) else { return false };
    super::stock::is_clear(world, setup, |body| {
        let mut work = ScanWork::new(SCAN_WORK_BUDGET);
        matches!(fixture_judge(world, fixture, &e, body, &mut work).read, HoldRead::Clear) && !work.spent()
    })
}

#[cfg(test)]
#[path = "gate_tests.rs"]
mod tests;
