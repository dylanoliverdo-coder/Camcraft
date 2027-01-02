//! The post gate's reading of the first rapid of a rotary kind (#9914): the
//! turn from the upright tool to the first pose, on the machine and the post
//! that are mounted now.
//!
//! A post that writes poses under tool centre point control (Fanuc, Doosan
//! DNM) goes to Z at the clearance, or at the target Z where that is higher
//! (`traverseZ`), then to the target X/Y with the rotaries at A0 B0. The
//! first rapid of the path then takes Z down and turns the rotaries. Each
//! section starts at A0 B0, also after a tilted one (`uprightAfterTilt`).
//! The path has no record of this turn, so Generate cannot judge it. The
//! turn is read against the part and the stock, and against each fixture of
//! the setup (#9993, `rotary_first_steel`).
//!
//! Provenance: our own wiring of `verify::FirstTurnLaw` (its sources are
//! cited there) and of the move order of our own posts; no vendor material
//! consulted.

use flecs_ecs::prelude::World;

use crate::cl::{Move, MoveKind};
use crate::geometry::Point3;
use crate::machine::tilt_chain::JointTrack;
use crate::machine::{AxisLimits, Machine};
use crate::model;
use crate::post::dialect::solves_joints;
use crate::schema::{Operation, PostRef};
use crate::verify::{self, FirstTurn, FirstTurnLaw, FirstTurnProof, TurnWay};

use super::avoid::ScriptOf;
use super::rotary_first_steel::{rounds, Fixtures, Struck};
use super::rotary_first_words::{as_written, why_work_unread, Words};
use super::rotary_turn_law::Named;
use super::{first_traverse_posed, rotary_law, stock_top_law, OpParams};

/// The most that the search for a clear height goes up, mm.
const MOST_RAISE: u32 = 1024;
/// The step of the search for a clear first angle, degrees.
const ANGLE_STEP: f64 = 5.0;
/// Joints smaller than this are no turn: under the rounding of the words.
pub(super) const NO_TURN: f64 = 5e-4;

/// Whether a script turns the rotaries on the rapid that goes down. A script
/// that turns them first says so (`rotariesBeforeTraverse`: Haas, Tormach).
/// Each other shipped post without the joint solver turns A alone at a safe
/// height or refuses a tilted move. A user's own script that says nothing is
/// read the strict way.
fn turns_going_down(text: &str) -> bool {
    let shipped = || crate::posting::shipped_posts().is_ok_and(|all| all.iter().any(|(_, t)| *t == text));
    !first_traverse_posed::declares_first(text) && (solves_joints(text) || !shipped())
}

/// A first rapid that turns the rotaries, on the machine and the post that
/// write it.
struct Turning {
    name: String,
    op: Operation,
    first: Move,
    joints: [f64; 2],
    machine: Machine,
    /// The words for the post that writes the turn.
    writer: String,
}

/// Each operation of the program whose first rapid turns the rotaries: through
/// the mounted post (`None`), or through a script that is given at the post,
/// where the mounted post did not judge it already.
fn turning(world: &World, script: Option<&ScriptOf<'_>>) -> Vec<Turning> {
    let mut out = Vec::new();
    // A program that cannot be listed is refused by the clause that lists it.
    for (name, e) in crate::posting::program_ops(world).unwrap_or_default() {
        let (Some(op), Some(tp)) = (model::operation_of(world, &e), model::toolpath_of(world, &e)) else { continue };
        // A path that states the spindle C goes to the live-tool law (#3096).
        if rotary_law::rotary_tolerance(&op.params).is_none() || tp.path.moves.iter().any(|m| m.rotary.is_some()) {
            continue;
        }
        let Some(&first) = tp.path.moves.first() else { continue };
        let Some(machine) = crate::machine::of_setup(world, op.setup.as_deref()).1 else { continue };
        let Some(joints) = joints_at(&machine, &first) else { continue };
        // A mounted post that cannot be read is refused by its own name;
        // here it takes the strict reading.
        let post = crate::setup_mount::post_of(world, op.setup.as_deref());
        let own = crate::posting::script_of(&post);
        let mounted = own.as_ref().map_or(true, |(_, text)| turns_going_down(text));
        let judged = match script {
            None => mounted,
            Some(f) => !mounted && f(op.setup.as_deref()).is_none_or(|text| turns_going_down(&text)),
        };
        if !judged {
            continue;
        }
        // The mounted post is read also where a script is given (as for #9876),
        // so the finding says which of the two writes the turn.
        let writer = match (&own, &post) {
            _ if script.is_some() => "the given post".to_owned(),
            (Ok((label, _)), PostRef::Builtin | PostRef::Named(_)) => format!("the selected post, {label},"),
            _ => "the selected post".to_owned(),
        };
        out.push(Turning { name, op, first, joints, machine, writer });
    }
    out
}

/// Each operation of the program whose first turn strikes the work or a
/// fixture.
pub(super) fn judge(world: &World, script: Option<&ScriptOf<'_>>) -> Named {
    let mut out = Named::default();
    for t in turning(world, script) {
        for mut why in problems(world, &t) {
            if script.is_none() {
                why.push_str(". If a different post writes the program, select that post first");
            }
            out.1.push((out.0.len(), vec![t.name.clone()]));
            out.0.push(why);
        }
    }
    out
}

/// What the first turn of an operation does to the fixtures of its setup.
pub(crate) enum OnFixtures {
    Struck,
    /// Not judged, and why.
    Unjudged(String),
}

/// Each operation of the program that does not clear the fixtures on its first
/// turn, by its key: for the report of the fixtures (`get_fixture_findings`).
/// The post is held by [`judge`].
pub(crate) fn on_fixtures(world: &World) -> Vec<(String, OnFixtures)> {
    let read = |t: Turning| {
        let struck = || {
            let Some(steel) = Fixtures::of(world, &t.op, &t.machine)? else { return Ok(false) };
            let job = super::collect_job(world, &t.op, &t.name).map_err(|e| e.to_string())?;
            let turn = first_turn(&t, job.hs.clearance)?;
            steel.struck(&t.machine, &turn, &|turn| ways(&t.machine, turn)).map(|s| !s.names.is_empty())
        };
        let found: Result<bool, String> = struck();
        match found {
            Ok(false) => None,
            Ok(true) => Some((t.name, OnFixtures::Struck)),
            Err(why) => Some((t.name, OnFixtures::Unjudged(format!("move 1: {UNJUDGED}{why}")))),
        }
    };
    turning(world, None).into_iter().filter_map(read).collect()
}

/// The only rotary of `machine` is an A.
pub(super) fn lone_a(machine: &Machine) -> bool {
    let mut rotaries = machine.axes.iter().filter(|a| a.rotary);
    rotaries.next().is_some_and(|a| a.name.trim().eq_ignore_ascii_case("A")) && rotaries.next().is_none()
}

/// The joints [A, B] that `mv` turns to from A0 B0. None where nothing turns:
/// no rotary, an upright pose, or a pose that has no solution (the machine
/// check refuses it by name). A lone A has no B to turn: the pose is one turn
/// about X there (A0 B180 is its A180), the short way, as the posts for a 4th
/// axis write it.
fn joints_at(machine: &Machine, mv: &Move) -> Option<[f64; 2]> {
    if !machine.axes.iter().any(|a| a.rotary) {
        return None;
    }
    let step = JointTrack::new(machine).step(mv)?.ok()?;
    let joints = match mv.axis {
        Some([x, y, z]) if lone_a(machine) && x.abs() < 1e-9 => {
            // Straight down is A180, not A-180. The other way round of a table
            // is read by the law of the fixtures.
            let a = (-y).atan2(z).to_degrees();
            [if a <= NO_TURN - 180.0 { 180.0 } else { a }, 0.0]
        }
        _ => [step.joints[0], step.joints[1]],
    };
    joints.iter().any(|v| v.abs() > NO_TURN).then_some(joints)
}

/// The rapid rates of Z, A and B that the machine states.
fn rates(machine: &Machine) -> [Option<f64>; 3] {
    let rate = |rotary: bool, k: usize, letter: &str| {
        let along = |a: &&AxisLimits| a.rotary == rotary && a.axis.map_or(a.name.eq_ignore_ascii_case(letter), |v| v[k].abs() > 0.9);
        machine.axes.iter().find(along).and_then(|a| a.rapid)
    };
    [rate(false, 2, "Z"), rate(true, 0, "A"), rate(true, 1, "B")]
}

/// The ways of the turn at the rapid rates that the machine states.
fn ways(machine: &Machine, turn: &FirstTurn) -> Vec<TurnWay> {
    verify::turn_ways(travel(turn), rates(machine))
}

/// Whether `turn` is proven clear of the work with the tool and the spindle
/// housing, on the posted way and on each other way round of a table (#10108).
fn proven(proof: Option<&FirstTurnProof>, machine: &Machine, turn: &FirstTurn) -> bool {
    proof.is_some_and(|proof| rounds(machine, turn).iter().all(|way| proof.clears(&way.turn)))
}

fn travel(turn: &FirstTurn) -> [f64; 3] {
    [turn.to.z - turn.from_z, turn.joints[0], turn.joints[1]]
}

/// The axes of the turn whose rapid rate the machine does not state, by name.
pub(super) fn unstated(machine: &Machine, turn: &FirstTurn) -> String {
    let (travel, rates) = (travel(turn), rates(machine));
    let missing = |k: &usize| travel[*k].abs() > NO_TURN && !rates[*k].is_some_and(|r| r.is_finite() && r > 0.0);
    let names: Vec<&str> = (0..3).filter(missing).map(|k| ["Z", "A", "B"][k]).collect();
    names.join(" and ")
}

const UNJUDGED: &str = "the turn to its first pose on this machine cannot be judged: ";

/// The first turn of `t` from the clearance height `clearance`.
fn first_turn(t: &Turning, clearance: f64) -> Result<FirstTurn, String> {
    if t.first.kind != MoveKind::Rapid {
        return Err("the path starts with a cut".to_owned());
    }
    if !clearance.is_finite() {
        return Err("its clearance height is not known".to_owned());
    }
    let (to, a_outer) = (t.first.to, JointTrack::new(&t.machine).a_outer());
    Ok(FirstTurn { to, from_z: clearance.max(to.z), joints: t.joints, a_outer })
}

fn problems(world: &World, t: &Turning) -> Vec<String> {
    let Turning { name, op, first, joints, machine, writer } = t;
    let refused = |why: &str| format!("{name}: move 1: {UNJUDGED}{why}");
    let (Some(axis), Some(tolerance)) = (first.axis, rotary_law::rotary_tolerance(&op.params)) else { return Vec::new() };
    let job = match super::collect_job(world, op, name) {
        Ok(job) => job,
        Err(e) => return vec![refused(&e.to_string())],
    };
    let clearance = job.hs.clearance;
    let turn = match first_turn(t, clearance) {
        Ok(turn) => turn,
        Err(why) => return vec![refused(&why)],
    };
    let each = |turn: &FirstTurn| ways(machine, turn);
    // The fixtures are read on their own: a fixture that is not clear is said
    // also where the work cannot be read.
    let mut unread = Vec::new();
    let steel = Fixtures::of(world, op, machine).unwrap_or_else(|why| {
        unread.push(refused(&why));
        None
    });
    let struck = steel.as_ref().map_or_else(|| Ok(Struck::default()), |s| s.struck(machine, &turn, &each)).unwrap_or_else(|why| {
        unread.push(refused(&why));
        Struck::default()
    });

    let (part, mesh) = (&job.material.facets, job.stock_facets.as_deref());
    // The true round of a declared bar, as `rotary_turn_law` gives it (#9852).
    let stock = (mesh, stock_top_law::round_bar(job.analytic_stock, stock_top_law::kerf_stock(mesh, &job.src, part)));
    let geom = job.tool.geom();
    let holder = crate::tool_body::stack(&geom, job.body.as_ref()).with_neck(job.neck.clone());
    let cutter = verify::Cutter::of(&job.tool).with_body(&geom, &holder);
    let law = rotary_law::law_of(tolerance, job.material.excess);
    let work = rotary_law::axis_or_fit(job.rotary_axis.0.as_ref(), part).ok_or_else(|| "its axis cannot be read".to_owned()).and_then(|ax| {
        let mut out_of_reach = FirstTurnLaw::stays_out(&turn, &each(&turn), &ax, stock, part, &cutter, &law) == Some(true);
        if out_of_reach && struck.names.is_empty() {
            return Ok(None);
        }
        let housing = crate::fixture_housing::housing_of(Some(machine)).map(|(r, len)| (holder.top, r, len));
        let proof = FirstTurnProof::new(&ax, stock, part, &cutter, housing);
        out_of_reach |= proven(proof.as_ref(), machine, &turn);
        if out_of_reach && struck.names.is_empty() {
            return Ok(None);
        }
        let read = FirstTurnLaw::new(&ax, stock, part, &cutter, &law)?;
        let hit = if out_of_reach { None } else { read.strikes(&turn, &each(&turn)).map_err(|why| why_work_unread(machine, &turn, why))? };
        Ok(Some(((read, proof), hit)))
    });
    let mut out = Vec::new();
    let (read, hit) = match work {
        Ok(Some((read, hit))) => (Some(read), hit),
        Ok(None) => return unread,
        Err(why) => {
            out.push(refused(&why));
            (None, None)
        }
    };

    let words = Words::of(world, op.setup.as_deref());
    let ([x, y, from_z], [.., z]) = (words.at([turn.to.x, turn.to.y, turn.from_z]), words.at([0.0, 0.0, turn.to.z]));
    let [a, b] = as_written(machine, *joints);
    let said = |what: &str, cure: &str| {
        format!(
            "{name}: move 1: {writer} goes to X{x:.3} Y{y:.3} Z{from_z:.3} with the tool at A0 B0, then one rapid goes to Z{z:.3} and turns the rotaries to A{a} B{b}, and the tool goes through {what} on that turn{} - {cure}",
            words.from,
        )
    };
    // A turn in proportion that is clear can be clear at the true rates too.
    let missing = unstated(machine, &turn);
    let in_proportion = [TurnWay::Stops(vec![[1.0; 3]])];
    let with_rates = |clear: bool, cure: String| {
        if missing.is_empty() || !clear {
            return cure;
        }
        format!("the machine states no rapid rate for {missing}, so each order of the axes is read: state it in the machine file, or: {cure}")
    };
    let zero = crate::posting::wcs_context(world, op.setup.as_deref()).1[2];
    let start = read.as_ref().map(|(read, proof)| Start { read, proof: proof.as_ref(), steel: steel.as_ref(), machine, turn, axis, clearance, zero });
    if let (Some(part), Some(start)) = (hit, &start) {
        // A height or a pose that a fixture was not read for is no advice.
        let cure = if unread.is_empty() {
            start.cure(&words, matches!(op.params, OpParams::RotaryFlow { .. }))
        } else {
            "a start that is clear can be named only when each fixture can be read: do the step of that finding first".to_owned()
        };
        let clear = start.read.strikes(&turn, &in_proportion) == Ok(None);
        out.push(said(if part { "the part" } else { "the stock" }, &with_rates(clear, cure)));
    }
    if let Some(steel) = steel.as_ref().filter(|_| !struck.names.is_empty()) {
        let aside = "move the fixture out of the way of that turn";
        let cure = match start.as_ref().and_then(Start::clear_height) {
            Some(z) => format!("a clearance height at {} is clear on that turn, or {aside}", words.height(z)),
            None => aside.to_owned(),
        };
        let clear = steel.struck(machine, &turn, &|_| in_proportion.to_vec()).is_ok_and(|s| s.names.is_empty());
        let on = struck.other_way.map_or_else(String::new, |way| format!(" on {way}"));
        out.push(said(&format!("the workholding ({}){on}", struck.names.join(", ")), &with_rates(clear, cure)));
    }
    out.extend(unread);
    out
}

/// A first turn that strikes, and the search for one that is clear. Each
/// answer is read itself, not worked out.
struct Start<'a> {
    read: &'a FirstTurnLaw,
    proof: Option<&'a FirstTurnProof>,
    /// The fixtures, which must be clear too.
    steel: Option<&'a Fixtures>,
    machine: &'a Machine,
    turn: FirstTurn,
    axis: [f64; 3],
    clearance: f64,
    /// The Z of the work zero in the document.
    zero: f64,
}

impl Start<'_> {
    fn clear(&self, turn: &FirstTurn) -> bool {
        let each = |turn: &FirstTurn| ways(self.machine, turn);
        (proven(self.proof, self.machine, turn) || matches!(self.read.strikes(turn, &each(turn)), Ok(None)))
            && self.steel.is_none_or(|s| s.struck(self.machine, turn, &each).is_ok_and(|s| s.names.is_empty()))
    }

    /// What the user can do. No kind has a setting for its first pose
    /// (`start_exit` of `list_operation_types`): the climb flag and the order of
    /// the two edges move it in Rotary Flow (`flow`), and nothing in the others.
    fn cure(&self, words: &Words, flow: bool) -> String {
        if let Some(z) = self.clear_height() {
            return format!("a clearance height at {} is clear on that turn", words.height(z));
        }
        let turned = "cut this side in a second setup with the part turned over";
        match self.clear_pose().map(|pose| as_written(self.machine, pose)) {
            Some([a, b]) if flow => format!("no clearance height is clear on that turn, but a first pose at A{a} B{b} is: change Climb or the order of the two edges, so that the passes start on that side, or {turned}"),
            Some([a, b]) => format!("no clearance height is clear on that turn, but a first pose at A{a} B{b} is, and this operation has no setting for it: {turned}"),
            None => format!("no clearance height is clear on that turn: {turned}"),
        }
    }

    /// The first clearance height, in whole mm, that is clear in a search that
    /// doubles its step. The start of the path can stay at its own radius or
    /// go out with the height, so the two are read.
    fn clear_height(&self) -> Option<f64> {
        let base = self.clearance.floor();
        let reach = self.machine.axis(2).and_then(AxisLimits::program_travel).map_or(f64::INFINITY, |(lo, hi)| lo.max(hi));
        // The travel is that of the program, from the work zero (`check_path`).
        let fits = |up: &u32| base + f64::from(*up) - self.zero <= reach;
        let clear = |up: &u32| {
            let z = base + f64::from(*up);
            let out = z - self.clearance;
            let to = self.turn.to;
            let moved = Point3::new(to.x + self.axis[0] * out, to.y + self.axis[1] * out, to.z + self.axis[2] * out);
            [to, moved].iter().all(|to| self.clear(&FirstTurn { to: *to, from_z: z.max(to.z), ..self.turn }))
        };
        let ups = std::iter::successors(Some(1u32), |up| (up * 2 <= MOST_RAISE).then_some(up * 2));
        ups.take_while(fits).find(clear).map(|up| base + f64::from(up))
    }

    /// The joints of the pose nearest to the first one, turned about the work
    /// towards the upright tool, that is clear.
    fn clear_pose(&self) -> Option<[f64; 2]> {
        let lift = |deg: f64| self.read.about(self.turn.to, self.axis, deg).1[2];
        let sense = if lift(1.0) >= lift(-1.0) { 1.0 } else { -1.0 };
        let chain = crate::machine::tilt_chain::of_machine(self.machine);
        (1..36).map(|k| f64::from(k) * ANGLE_STEP * sense).find_map(|deg| {
            let (to, axis) = self.read.about(self.turn.to, self.axis, deg);
            let mv = Move { axis: Some(axis), ..Move::new(MoveKind::Rapid, to, to, None) };
            // A pose that the rotaries cannot hold is no advice.
            let joints = joints_at(self.machine, &mv).filter(|&[a, b]| chain.travel_refusal([a, b, 0.0]).is_none())?;
            self.clear(&FirstTurn { to, from_z: self.clearance.max(to.z), joints, ..self.turn }).then_some(joints)
        })
    }
}

#[cfg(test)]
#[path = "rotary_first_law_tests.rs"]
mod tests;
