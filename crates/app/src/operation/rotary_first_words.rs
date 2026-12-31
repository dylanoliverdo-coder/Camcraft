//! The words of the first turn of a rotary operation in the program, for the
//! texts of `rotary_first_law` (#9914, #9993).
//!
//! Provenance: the number and sign rules of our own posts; no vendor material
//! consulted.

use flecs_ecs::prelude::World;

use crate::machine::Machine;

use super::rotary_first_law::NO_TURN;

/// The A and B words that the post writes for `joints`: a table that states
/// `table_rh` turns against the angle of the tool (`angleWord`).
pub(super) fn as_written(machine: &Machine, joints: [f64; 2]) -> [f64; 2] {
    let word = |letter: &str, v: f64| {
        let rotary = machine.axes.iter().find(|a| a.rotary && a.name.eq_ignore_ascii_case(letter));
        let against = rotary.is_some_and(|a| a.sign_convention.unwrap_or_default().word() == "table_rh");
        // The sum with 0.0 takes the sign off a zero.
        if against { 0.0 - v } else { v + 0.0 }
    };
    [word("A", joints[0]), word("B", joints[1])]
}

/// The words of a point of the document in the program: from the work zero,
/// on the flipped axes. A zero that is turned is not carried here: the words
/// are then those of the document, and the text says so.
pub(super) struct Words {
    pub(super) origin: [f64; 3],
    pub(super) sign: [f64; 3],
    /// What the text adds after the numbers.
    pub(super) from: &'static str,
}

impl Words {
    pub(super) fn of(world: &World, setup: Option<&str>) -> Self {
        let carried = crate::posting_program_z::program_z(world, setup, 0.0).is_some() && crate::posting::wcs_yaw(world, setup).is_none();
        if !carried {
            return Self { origin: [0.0; 3], sign: [1.0; 3], from: " (from the zero of the model)" };
        }
        let flip = crate::setup_wcs_flip::of_setup(world, setup);
        Self { origin: crate::posting::wcs_context(world, setup).1, sign: flip.map(|f| if f { -1.0 } else { 1.0 }), from: "" }
    }

    /// The sum with 0.0 takes the sign off a zero.
    pub(super) fn at(&self, p: [f64; 3]) -> [f64; 3] {
        [0, 1, 2].map(|k| (p[k] - self.origin[k]) * self.sign[k] + 0.0)
    }

    /// A height of the document as the user can type it, and as the program
    /// writes it where that is a different number.
    pub(super) fn height(&self, z: f64) -> String {
        let word = self.at([0.0, 0.0, z])[2];
        if (word - z).abs() < NO_TURN { format!("Z{z}") } else { format!("Z{word:.3} of the program (Z{z} from the zero of the model)") }
    }
}
