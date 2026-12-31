//! Steel that stands still on a machine with one rotary only, a table
//! (#9833). A 3+2 operation turns that table and the tool stands upright, so
//! a clamp that does not turn is judged about the line of the table, through
//! the rotary pivot of the setup. `fixture::fixed_rotary_axis_of` hands the
//! line to each reader: the warnings of the generation, the clearance report
//! and the post gate. [`judged`] refuses by name what the line cannot read:
//! the frame of the part is no reading of such steel.
//!
//! A kind that turns about its own line (the rotary kinds) keeps the reading
//! of #9702, and is not judged here.
//!
//! Provenance: rotation about a fixed line (J. J. Craig, "Introduction to
//! Robotics", ch. 2) and RS-274 rotary letters, through our own sweep; no
//! vendor source consulted.

use camcraft_sim::verify::{RotaryAxis, Workholding, unstated_on_line};
use camcraft_tools::holder_profile::HolderStack;
use flecs_ecs::prelude::World;

use crate::cl::Toolpath;
use crate::fixture::MeshedFixture;
use crate::fixture_struck::padded_hits;
use crate::fixture_table_head::leans;
use crate::geometry::Point3;
use crate::machine::{self, AxisLimits, Machine};
use crate::operation::{GOUGE_TOL, OpParams};
use crate::posting::index_swing::{self, RotaryLine};
use crate::posting::swing_pivot;
use crate::schema::Operation;

/// The kinds that turn the part about a line of their own
/// (`fixture::rotary_axis_of`).
pub(crate) fn turns_about_its_own_line(params: &OpParams) -> bool {
    matches!(
        params,
        OpParams::RotaryContour { .. }
            | OpParams::RotaryParallel { .. }
            | OpParams::RotaryOffset { .. }
            | OpParams::RotaryFlow { .. }
            | OpParams::RotaryGuided { .. }
    )
}

/// What the only rotary of a machine makes of steel that stands still.
#[derive(Debug)]
enum Lone {
    /// It turns the part about this level line.
    Turns(RotaryAxis),
    /// It turns the part, and its line cannot be read: why.
    Unread(&'static str),
    /// It does not state what it turns (a job saved before #804). The line
    /// that it has if it turns the part; None when that line cannot be read
    /// or when the setup does not state its pivot.
    Unstated(Option<RotaryAxis>),
}

/// The only rotary of `m`. None: no rotary, or more than one.
fn only_rotary(m: &Machine) -> Option<&AxisLimits> {
    let mut rotaries = m.axes.iter().filter(|a| a.rotary);
    let one = rotaries.next()?;
    rotaries.next().is_none().then_some(one)
}

/// The reading of rotary `a` with its pivot at `pivot`. None: it tilts the
/// head, and the part stands still.
fn read(a: &AxisLimits, [x, y, z]: [f64; 3]) -> Option<Lone> {
    let line = match index_swing::rotary_line(a) {
        _ if index_swing::off_origin(a) => Err("its stated pivot or offset moves the line off the WCS origin"),
        RotaryLine::Horizontal(dir) => Ok(RotaryAxis { origin: Point3::new(x, y, z), dir }),
        RotaryLine::Vertical => Err("its line is vertical, and no turn about it stands a leaning tool upright"),
        RotaryLine::Leaning => Err("its line is neither level nor vertical"),
        RotaryLine::Unknown => Err("it states no axis"),
    };
    match (a.turns_part, line) {
        (Some(false), _) => None,
        (Some(true), Ok(line)) => Some(Lone::Turns(line)),
        (Some(true), Err(why)) => Some(Lone::Unread(why)),
        (None, line) => Some(Lone::Unstated(line.ok())),
    }
}

/// The only rotary of a machine, as an operation finds it.
struct Found {
    machine: Machine,
    /// The name of the rotary.
    name: String,
    lone: Lone,
    /// The setup states its WCS origin from the rotary pivot. If not, the
    /// line of [`Lone::Turns`] goes through the WCS origin, and the post
    /// refuses the program by name (`swing_pivot::not_stated`).
    pivot_stated: bool,
}

/// The machine of `op`, its only rotary and the reading of it.
fn of(world: &World, op: &Operation) -> Option<Found> {
    if turns_about_its_own_line(&op.params) {
        return None;
    }
    let m = machine::of_setup(world, op.setup.as_deref()).1?;
    let a = only_rotary(&m)?;
    let about = swing_pivot::about(world, op.setup.as_deref());
    let lone = match read(a, about.point)? {
        // `swing_pivot::not_stated` does not refuse such a rotary: no reading as a table exists.
        Lone::Unstated(_) if !about.stated => Lone::Unstated(None),
        lone => lone,
    };
    let name = a.name.clone();
    Some(Found { machine: m, name, lone, pivot_stated: about.stated })
}

/// The line that the only rotary of the machine turns the part about, for an
/// operation that has no line of its own.
pub(crate) fn line_of(world: &World, op: &Operation) -> Option<RotaryAxis> {
    match of(world, op)?.lone {
        Lone::Turns(line) => Some(line),
        Lone::Unread(_) | Lone::Unstated(_) => None,
    }
}

/// True when `path` turns the part by the spindle C, which
/// `verify::c_steel` reads by itself.
fn on_spindle_c(path: &Toolpath) -> bool {
    path.moves.iter().any(|m| m.rotary.is_some())
}

fn unread(m: &Machine, name: &str, why: &str) -> String {
    format!("a fixture that stands still is not judged: {} turns the part on {name}, and {why}", m.model)
}

/// What to do about the pivot, after another step.
const STATE_PIVOT: &str = ", then state the pivot on the setup's Machine page (or set_setup_wcs_from_pivot)";

fn unstated(m: &Machine, name: &str, pivot_stated: bool) -> String {
    let (why, also) = if pivot_stated {
        ("the fixture is not clear in both cases", "")
    } else {
        ("the setup does not state its WCS origin from the rotary pivot", STATE_PIVOT)
    };
    format!(
        "a fixture that stands still is not judged: {} does not state whether its rotary {name} turns the part or tilts the head, \
         and {why} - load the machine again{also}",
        m.model
    )
}

/// Refuses by name the steel of `wh` that stands still, when the only rotary
/// of the machine cannot give its frame on `path`.
///
/// # Errors
/// The steel is then not judged, never read as clear.
pub(crate) fn judged(
    world: &World,
    op: &Operation,
    path: &Toolpath,
    (geom, holder): (&crate::tools::ToolGeom, &HolderStack),
    wh: &Workholding<'_>,
    spindle: Option<(f64, f64)>,
    (meshes, swell): (&[MeshedFixture], f64),
) -> Result<(), String> {
    if wh.fixed.is_empty() || !leans(path) || on_spindle_c(path) {
        return Ok(());
    }
    let Some(Found { machine: m, name, lone, pivot_stated }) = of(world, op) else { return Ok(()) };
    let off = |line: &RotaryAxis| unstated_on_line(path, geom, holder, line, spindle, GOUGE_TOL, wh.a_turn_short);
    match lone {
        Lone::Turns(line) => match off(&line) {
            None => Ok(()),
            Some(at) => Err(unread(&m, &name, &format!("no turn about its line stands the tool of move {at} upright"))),
        },
        Lone::Unread(why) => Err(unread(&m, &name, why)),
        Lone::Unstated(line) => {
            let clear = |axis: Option<RotaryAxis>| {
                let standing = Workholding { turning: &[], axis, ..*wh };
                padded_hits(path, (geom, holder), &standing, spindle, meshes, (GOUGE_TOL, swell)).is_empty()
            };
            let as_table = line.filter(|l| off(l).is_none()).map(|l| clear(Some(l)));
            // Struck in both cases: the law of the caller reports the strike.
            if as_table == Some(clear(None)) { Ok(()) } else { Err(unstated(&m, &name, pivot_stated)) }
        }
    }
}

/// Why the clearance report cannot give a distance to steel that stands
/// still, or None. A move that the line cannot read is counted by the report.
pub(crate) fn not_measured(world: &World, op: &Operation, path: &Toolpath) -> Option<String> {
    if !leans(path) || on_spindle_c(path) {
        return None;
    }
    let Found { machine: m, name, lone, pivot_stated } = of(world, op)?;
    let not_computed = "clearance to a fixture that stands still is not computed";
    match lone {
        Lone::Turns(_) if pivot_stated => None,
        Lone::Turns(_) => Some(format!(
            "{not_computed}: {} - state the WCS origin from the rotary pivot on the setup's Machine page (or set_setup_wcs_from_pivot)",
            swing_pivot::PIVOT_NOT_STATED
        )),
        Lone::Unread(why) => Some(unread(&m, &name, why)),
        Lone::Unstated(_) => Some(format!(
            "{not_computed}: {} does not state whether its rotary {name} turns the part or tilts the head - load the machine again{}",
            m.model,
            if pivot_stated { "" } else { STATE_PIVOT }
        )),
    }
}

#[cfg(test)]
#[path = "fixture_lone_table_tests.rs"]
mod tests;
