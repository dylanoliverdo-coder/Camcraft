//! A machine that has an A and a B rotary, and one of them with a line that
//! the joint solver cannot read (#10196): no stated axis, or a line that is
//! not along X (A) or Y (B). [`super::tilt_chain::Chain`] has no pair then,
//! and the pose letters are not the joint angles of that machine. A pose
//! that turns such a rotary is refused by name.
//!
//! A pose that turns only the rotary that can be read is right: the other
//! one stands at zero, so the letter is the joint angle in each nest.
//!
//! Provenance: our own rule over the pose law of `cl::pose` and the serial
//! chain of `cl::tilt_chain` (J. J. Craig, "Introduction to Robotics",
//! ch. 2-4).

use super::tilt_chain::{DUST, lattice_angle, num};
use serde_json::Value;

pub(super) const NOT_FINITE: &str = "tilted move has a non-finite pose angle";

/// The first rotary named `letter` in the `rotaries` array. The array
/// carries the rotaries under `name` (the script's `machine.rotaries`) or
/// under `letter` (the machine mirror's `kinematics.static.rotaries`): the
/// same rotaries, in the two shapes the post grammar states them.
pub(super) fn named<'a>(rotaries: &'a [Value], letter: &str) -> Option<&'a Value> {
    rotaries.iter().find(|r| {
        r.get("name")
            .or_else(|| r.get("letter"))
            .and_then(Value::as_str)
            .is_some_and(|n| n.eq_ignore_ascii_case(letter))
    })
}

/// The stated direction of a rotary. None when it states none, or no line.
pub(super) fn line_of(r: &Value) -> Option<[f64; 3]> {
    let d = r.get("direction").and_then(Value::as_array).filter(|d| d.len() == 3)?;
    let direction = [num(d.first())?, num(d.get(1))?, num(d.get(2))?];
    (direction.iter().map(|v| v * v).sum::<f64>() > 0.0).then_some(direction)
}

/// The direction of `r` lies along component `k` (0 X, 1 Y, 2 Z) within
/// 0.998 of its length squared - the posts' own test.
pub(super) fn along(r: &Value, k: usize) -> bool {
    line_of(r).is_some_and(|d| d[k] * d[k] >= 0.998 * d.iter().map(|v| v * v).sum::<f64>())
}

/// The refusal of a turn of a rotary that is stated along -`axis`.
pub(super) fn reversed(name: &str, axis: &str) -> String {
    format!(
        "tilted move turns rotary {name}, stated along -{axis} in a two-rotary tilt chain - the post writes the pose angle unnegated, so the machine would turn the other way"
    )
}

/// The A and the B of a machine whose joint angles cannot be solved.
#[derive(Clone, Debug, PartialEq)]
pub struct Unread {
    /// Why a turn of A, and of B, is refused. None for a rotary that can be read.
    refusals: [Option<String>; 2],
    platter: bool,
}

impl Unread {
    /// None when the machine does not have the two rotaries.
    pub(super) fn of(rotaries: &[Value]) -> Option<Self> {
        let (a, b) = (named(rotaries, "A")?, named(rotaries, "B")?);
        // The trunnion that the Haas post solves: a table A along X that
        // carries a table B along Z.
        let table = |r: &Value| r.get("turnsPart").and_then(Value::as_bool) != Some(false);
        let on_a = b.get("parent").and_then(Value::as_str).is_some_and(|p| p.eq_ignore_ascii_case("A"));
        let platter = on_a && table(a) && table(b) && along(a, 0) && along(b, 2);
        Some(Self { refusals: [refusal(a, "A", 0, "X"), refusal(b, "B", 1, "Y")], platter })
    }

    /// The machine is a trunnion with a platter about Z. The post that
    /// serves it solves its angles by itself.
    pub(super) fn is_platter(&self) -> bool {
        self.platter
    }

    /// # Errors
    /// The pose `letters` [A, B, C] turns a rotary whose angle is not known.
    pub(super) fn judge(&self, letters: [f64; 3]) -> Result<(), String> {
        if !letters.iter().all(|v| v.is_finite()) {
            return Err(NOT_FINITE.to_owned());
        }
        for (why, v) in self.refusals.iter().zip(letters) {
            if let Some(why) = why
                && lattice_angle(v).abs() > DUST
            {
                return Err(why.clone());
            }
        }
        Ok(())
    }
}

fn refusal(r: &Value, letter: &str, k: usize, axis: &str) -> Option<String> {
    match line_of(r) {
        None => Some(format!(
            "tilted move turns rotary {letter} - the machine file states no axis for it, so its joint angle is unknown: state its axis in the machine file"
        )),
        Some(d) if !along(r, k) => {
            let [x, y, z] = d.map(|v| (v * 1e4).round() / 1e4 + 0.0);
            Some(format!(
                "tilted move turns rotary {letter} - the machine file states its axis as [{x}, {y}, {z}], not along {axis}, so its joint angle is unknown: the joint angles are solved only for an A about X with a B about Y"
            ))
        }
        Some(d) => (d[k] < 0.0).then(|| reversed(letter, axis)),
    }
}
