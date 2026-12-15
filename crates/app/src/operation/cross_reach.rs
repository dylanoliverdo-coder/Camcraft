//! Detect holes on a mill names its radial holes instead of storing them (#3448).
//! Provenance: our own reach rule - a mill drills along the setup's Z only; cross holes need a turret.

use flecs_ecs::prelude::World;

use crate::drilling::CrossHole;

/// The radial holes a Drill op may store from detection, and one sentence
/// for each one left out. A mill has no turret to plunge a cross hole
/// from, and Generate refuses a cross list there, so on a mill every
/// radial hole goes to `skipped` and none to the op's `cross` list.
pub(super) fn keep_reachable(world: &World, setup: Option<&str>, radial: Vec<CrossHole>) -> (Vec<CrossHole>, Vec<String>) {
    if crate::machine::kind_of_setup(world, setup) != crate::machine::Kind::Mill {
        return (radial, Vec::new());
    }
    let skipped = radial.iter().map(skip_sentence).collect();
    (Vec::new(), skipped)
}

/// The `skipped` sentence for one radial hole on a mill.
/// A bottom-face bore is named before it reaches here (#6780). A side
/// hole whose setup turn points the mouth down stays this sentence.
fn skip_sentence(h: &CrossHole) -> String {
    format!(
        "the {:.3} mm radial hole at ({:.3}, {:.3}, {:.3}) along ({:.3}, {:.3}, {:.3}) was skipped: \
         the machine is a mill with no turret - drill it in a setup that faces it",
        h.radius * 2.0,
        tidy(h.origin.x),
        tidy(h.origin.y),
        tidy(h.origin.z),
        tidy(h.dir.x),
        tidy(h.dir.y),
        tidy(h.dir.z)
    )
}

/// A printed coordinate without a "-0.000".
fn tidy(v: f64) -> f64 {
    if v.abs() < 5e-4 { 0.0 } else { v }
}

#[cfg(test)]
mod tests {
    use crate::geometry::Point3;

    use super::*;

    /// #3555: a hole along -Z (the #3448 case) is not reached "only from
    /// the side", and on a mill the only hole list is the Z list - typing
    /// the radial hole there drills a Z hole at its place. The sentence
    /// keeps only the correct advice.
    #[test]
    fn skip_sentence_keeps_only_the_setup_advice() {
        let h = CrossHole {
            origin: Point3::new(10.0, 5.0, 0.0),
            dir: Point3::new(0.0, 0.0, -1.0),
            radius: 2.5,
            entry_d: 0.0,
            floor_d: -8.0,
            through: false,
        };
        let s = skip_sentence(&h);
        assert!(s.starts_with("the 5.000 mm radial hole at (10.000, 5.000, 0.000) along (0.000, 0.000, -1.000) was skipped"), "{s}");
        assert!(s.contains("mill with no turret"), "{s}");
        assert!(s.ends_with("drill it in a setup that faces it"), "{s}");
        assert!(!s.contains("only from the side"), "{s}");
        assert!(!s.contains("hole list by hand"), "{s}");
    }

    /// #3555 / #6780: a cross hole that plunges +Z is still a hole the
    /// mill cannot face. The bottom-face sentence is chosen from the
    /// mesh earlier; this layer must not replace the setup advice.
    #[test]
    fn skip_sentence_names_a_downward_mouth_as_a_radial_hole() {
        let h = CrossHole {
            origin: Point3::new(10.0, 0.0, -35.0),
            dir: Point3::new(0.0, 0.0, 1.0),
            radius: 3.0,
            entry_d: 0.0,
            floor_d: -8.0,
            through: false,
        };
        let s = skip_sentence(&h);
        assert!(s.contains("6.000 mm radial hole"), "{s}");
        assert!(s.contains("along (0.000, 0.000, 1.000)"), "{s}");
        assert!(s.contains("drill it in a setup that faces it"), "{s}");
        assert!(!s.contains("opens on the bottom"), "{s}");
        assert!(!s.contains("raise"), "{s}");
    }
}
