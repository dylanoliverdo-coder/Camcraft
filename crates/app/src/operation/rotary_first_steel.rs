//! The fixtures of a setup on the first turn of a rotary operation (#9993),
//! for `rotary_first_law`: which steel there is, in which frame it stands on
//! the mounted machine, and the ways that a table can go round.
//!
//! A fixture that rides the part is read in the frame of the part. A fixture
//! that stands still, and the machine table, are read in the frame of the
//! machine: under a head that tilts that is the same frame, and under a table
//! the part turns away from the steel (as in #9833 and #9841). What cannot be
//! read is refused by name and never passes.
//!
//! Provenance: our own wiring of `verify::FirstTurnSteel` (its sources are
//! cited there); no vendor material consulted.

use flecs_ecs::prelude::World;

use crate::fixture::{self, FixtureBox, MeshedFixture};
use crate::fixture_table_head::{other_way, way_unknown};
use crate::geometry::Point3;
use crate::machine::{AxisLimits, Machine};
use crate::posting::index_swing::{self, RotaryLine};
use crate::posting::swing_pivot;
use crate::schema::Operation;
use crate::verify::{other_ways, FirstTurn, FirstTurnSteel, RotaryAxis, SteelBand, TablePose, TurnTable, TurnWay};

use super::rotary_first_law::{lone_a, NO_TURN};
use super::rotary_first_words::why_unread;

/// The letters of the joints and the line that each one turns on.
const LETTERS: [(&str, [f64; 3]); 2] = [("A", [1.0, 0.0, 0.0]), ("B", [0.0, 1.0, 0.0])];

struct Fixture {
    name: String,
    steel: FixtureBox,
    /// It does not turn with the part.
    fixed: bool,
}

/// The fixtures of the setup of one operation, and its tool.
pub(super) struct Fixtures {
    all: Vec<Fixture>,
    meshes: Vec<MeshedFixture>,
    stack: Vec<SteelBand>,
    /// What the control can leave the path by (#5773), mm.
    pad: f64,
    /// A point of the lines of the tables. None: the setup does not state its
    /// WCS origin from the rotary pivot.
    pivot: Option<Point3>,
}

/// The fixtures that a turn goes through.
#[derive(Debug, Default, PartialEq)]
pub(super) struct Struck {
    pub(super) names: Vec<String>,
    /// Only a way round that is not the posted one goes there: which one.
    pub(super) other_way: Option<String>,
}

/// One way that the rotaries can go to the first pose.
pub(super) struct Way {
    pub(super) turn: FirstTurn,
    /// The words for a way that is not the posted one.
    pub(super) other: Option<String>,
}

impl Fixtures {
    /// None: the setup has no fixture and no machine table.
    ///
    /// # Errors
    /// By name: a fixture or a tool body that cannot be read.
    pub(super) fn of(world: &World, op: &Operation, machine: &Machine) -> Result<Option<Self>, String> {
        let setup = op.setup.as_deref();
        if let Some(name) = fixture::unreadable_for(world, setup).first() {
            return Err(format!("fixture {name} has no body that can be read"));
        }
        let mut all = Vec::new();
        fixture::for_each_workholding_box(world, setup, |name, steel, fixed| all.push(Fixture { name: name.to_owned(), steel, fixed }));
        if all.is_empty() {
            return Ok(None);
        }
        let stack = crate::fixture_struck::steel_stack_of(world, op, machine)?.ok_or_else(|| format!("tool {} is not there", op.tool))?;
        // The WCS origin in place of a pivot that nobody stated is no reading.
        let about = swing_pivot::about(world, setup);
        let pivot = about.stated.then(|| Point3::new(about.point[0], about.point[1], about.point[2]));
        let (meshes, pad) = (fixture::meshes_for(world, setup), crate::smoothing::deviation_of(world, op));
        Ok(Some(Self { all, meshes, stack, pad, pivot }))
    }

    /// The fixtures that the tool goes through on `turn`. `ways` gives the
    /// ways of the axes for the joints of a turn.
    ///
    /// # Errors
    /// A fixture that cannot be read on this turn, by name.
    pub(super) fn struck(&self, machine: &Machine, turn: &FirstTurn, ways: &dyn Fn(&FirstTurn) -> Vec<TurnWay>) -> Result<Struck, String> {
        let mut out = Struck::default();
        let mut posted = false;
        for f in &self.all {
            let frames = if f.fixed { frames(machine, turn, self.pivot) } else { Ok(vec![Vec::new()]) };
            let frames = frames.map_err(|why| format!("{} stands still, and {why}", f.name))?;
            let mesh = self.meshes.iter().find(|m| m.name == f.name && m.aabb == f.steel);
            for way in rounds(machine, turn) {
                let axes = ways(&way.turn);
                let mut hits = Vec::with_capacity(frames.len());
                for tables in &frames {
                    let read = FirstTurnSteel::new(&way.turn, tables, &self.stack, self.pad).map_err(str::to_owned);
                    let read = read.and_then(|r| r.meets(&axes, &f.steel, mesh).map_err(|why| why_unread(machine, &way.turn, why)));
                    hits.push(read.map_err(|why| format!("{}: {why}", f.name))?);
                }
                if !hits.contains(&true) {
                    continue;
                }
                if hits.contains(&false) {
                    return Err(format!(
                        "{} stands still, and {} does not state whether its rotaries turn the part or tilt the head: the fixture is not clear in both cases - load the machine again",
                        f.name, machine.model
                    ));
                }
                out.names.push(f.name.clone());
                posted |= way.other.is_none();
                out.other_way = out.other_way.or(way.other);
                break;
            }
        }
        if posted {
            out.other_way = None;
        }
        Ok(out)
    }
}

fn rotary<'m>(machine: &'m Machine, letter: &str) -> Option<&'m AxisLimits> {
    machine.axes.iter().find(|a| a.rotary && a.name.trim().eq_ignore_ascii_case(letter))
}

/// The tables that carry the part on `turn`, the one nearest to the part
/// first. More than one answer: the machine does not state for a rotary that
/// turns whether it turns the part, and the steel must be clear in each.
///
/// # Errors
/// A table with no line that can be read: also one that is stated along -X or
/// -Y (as in `fixture_table_head`), and one with no stated pivot. A lone A can
/// state -X (the shipped microARC on the right side): its post negates the
/// words, and the pose gives the sense of the turn. An A/B pair
/// that states nothing (a job saved before #804) counts as a head there (the
/// decision of #9702): it has no line to read as a table.
fn frames(machine: &Machine, turn: &FirstTurn, pivot: Option<Point3>) -> Result<Vec<Vec<TurnTable>>, String> {
    // The outer factor of the tool axis is the rotary nearest to the part.
    let order = if turn.a_outer { [0, 1] } else { [1, 0] };
    // Each answer has its tables, and if a head turned already.
    let mut out: Vec<(Vec<TurnTable>, bool)> = vec![(Vec::new(), false)];
    let old_pair = LETTERS.iter().all(|(letter, _)| rotary(machine, letter).is_some_and(|a| a.turns_part.is_none()));
    let as_head = pivot.is_none() && old_pair;
    for joint in order.into_iter().filter(|k| turn.joints[*k].abs() > NO_TURN) {
        let (letter, dir) = LETTERS[joint];
        let Some(axis) = rotary(machine, letter) else { return Err(format!("{} has no rotary {letter}", machine.model)) };
        let along = |u: [f64; 3]| {
            let on = (0..3).map(|k| u[k] * dir[k]).sum::<f64>();
            if lone_a(machine) { on.abs() } else { on }
        };
        let line = match index_swing::rotary_line(axis) {
            _ if index_swing::off_origin(axis) => Err(format!("the stated pivot or offset of {letter} moves its line off the WCS origin")),
            RotaryLine::Horizontal(u) if along(u) >= 1.0 - 1e-9 => {
                pivot.map(|origin| RotaryAxis { origin, dir }).ok_or_else(|| {
                    format!(
                        "the place of the line of {letter} is not known ({}): state the WCS origin from the rotary pivot on the setup's Machine page (or set_setup_wcs_from_pivot)",
                        swing_pivot::PIVOT_NOT_STATED
                    )
                })
            }
            _ => Err(format!("the line of {letter} is not along +{}", if joint == 0 { "X" } else { "Y" })),
        };
        let mut next = Vec::new();
        for (tables, head) in out {
            if axis.turns_part != Some(true) {
                next.push((tables.clone(), true));
            }
            // A head carries no table.
            if axis.turns_part != Some(false) && !head && !as_head {
                next.push(([tables, vec![TurnTable { joint, line: line.clone()? }]].concat(), false));
            }
        }
        out = next;
    }
    if out.is_empty() {
        return Err(format!("the order of the rotaries of {} cannot be read", machine.model));
    }
    Ok(out.into_iter().map(|(tables, _)| tables).collect())
}

/// The posted way to the first pose, then each other way round that a control
/// can take with a table (#9841).
pub(super) fn rounds(machine: &Machine, turn: &FirstTurn) -> Vec<Way> {
    let mut out = vec![Way { turn: *turn, other: None }];
    for (joint, (letter, _)) in LETTERS.into_iter().enumerate() {
        let Some(table) = rotary(machine, letter).filter(|a| a.turns_part != Some(false) && way_unknown(a)) else { continue };
        let poses = [0.0, turn.joints[joint]].map(|table| TablePose { table, head: 0.0 });
        let ends: Vec<f64> = other_ways(&poses).iter().filter_map(|run| run.last().map(|p| p.table)).collect();
        for k in 0..out.len() {
            for &end in &ends {
                let mut to = out[k].turn;
                to.joints[joint] = end;
                out.push(Way { turn: to, other: Some(other_way(table)) });
            }
        }
    }
    out
}

#[cfg(test)]
#[path = "rotary_first_steel_tests.rs"]
mod tests;
