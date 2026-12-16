//! The wording of a STEP solid that was read but not meshed (#5792): the
//! label of the body, the mesher's own refusal, and what the user can
//! change. A bound of the mesher - a face or an edge stopped short of the
//! tolerance, or a plan past its facet cap (#6906) - is said as a limit of
//! the mesher, never as a fault in the file; every other refusal keeps the
//! general advice.
//! Provenance: our own wording over camcraft-kernel's `MeshRefusal`; no
//! HSMWorks material consulted.

use camcraft_kernel::machining_mesh::MeshRefusal;

use crate::step::ADVICE;

/// What follows a refusal where a bound of the mesher stopped a face short
/// of the tolerance.
const FACE_BOUND: &str = "the file was read: this is a limit of the mesher, not a fault in the file. \
    Export the surface of that face again in a simpler form (for example as a degree 3 B-spline surface), or import an STL";

/// What follows a refusal where a bound of the mesher stopped an edge short
/// of the tolerance.
const EDGE_BOUND: &str = "the file was read: this is a limit of the mesher, not a fault in the file. \
    Export the curve of that edge again in a simpler form (for example as a degree 3 B-spline curve), or import an STL";

/// What follows a refusal where the plan of the model is past the mesher's
/// facet cap (#6906). The reason already states the plan and the cap, so the
/// advice names no count, and it never sends the user back to re-export a
/// file that the mesher read: the importer has no chord to raise, thus the
/// way past the cap is fewer triangles.
const FACET_CAP: &str = "the file was read: this is a limit of the mesher, not a fault in the file. \
    Split the model into bodies, or import an STL";

/// The refusal of the body `label` that the mesher refused with `e`: the
/// mesher's reason in full (the face or edge, the sag reached and the
/// tolerance), then what to change.
#[must_use]
pub fn not_meshed(label: &str, e: &MeshRefusal) -> String {
    let advice = match e {
        MeshRefusal::FaceCapped { .. } => FACE_BOUND,
        MeshRefusal::EdgeCapped { .. } => EDGE_BOUND,
        MeshRefusal::TooLarge(_) => FACET_CAP,
        _ => ADVICE,
    };
    format!("{label} could not be tessellated: {e} - {advice}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_face_the_mesher_capped_names_the_bound_and_what_to_change() {
        // The reading of #5792: face 0 at 0.27 mm of sag, 0.005 mm asked.
        let said = not_meshed("solid #15 'part'", &MeshRefusal::FaceCapped { face: 0, sag: 0.2702, tol: 0.005 });
        assert!(said.starts_with("solid #15 'part' could not be tessellated: machining mesh: face 0 capped at 2.702e-1 mm sag, tolerance 5e-3 mm - "), "{said}");
        assert!(said.contains("a limit of the mesher, not a fault in the file"), "{said}");
        assert!(said.contains("Export the surface of that face again in a simpler form"), "{said}");
        assert!(said.ends_with("or import an STL"), "{said}");
        assert!(!said.contains("corrupt") && !said.contains(ADVICE), "{said}");
    }

    #[test]
    fn an_edge_the_mesher_capped_names_its_curve() {
        let said = not_meshed("sheet #7", &MeshRefusal::EdgeCapped { edge: 3, sag: 0.02, tol: 0.005 });
        assert!(said.contains("edge 3 capped at 2.000e-2 mm sag, tolerance 5e-3 mm"), "{said}");
        assert!(said.contains("Export the curve of that edge again in a simpler form"), "{said}");
    }

    #[test]
    fn a_plan_past_the_facet_cap_is_said_as_a_limit_of_the_mesher() {
        // The reading of #6906 (found on #4200): the rotor's redivided plan
        // passes the cap at the importer's chord, so the import ends refused
        // and must not send the user back to re-export a file that was read.
        let said = not_meshed("solid #1 'rotor'", &MeshRefusal::TooLarge(31_000_000));
        assert!(
            said.starts_with(
                "solid #1 'rotor' could not be tessellated: machining mesh: 31000000 triangles is past the 30000000 budget - "
            ),
            "{said}"
        );
        assert!(said.contains("a limit of the mesher, not a fault in the file"), "{said}");
        assert!(said.contains("Split the model into bodies"), "{said}");
        assert!(said.ends_with("or import an STL"), "{said}");
        assert!(!said.contains(ADVICE), "{said}");
    }

    #[test]
    fn every_other_refusal_keeps_the_general_advice() {
        let said = not_meshed("solid #1", &MeshRefusal::NotWatertight { open: 2, over: 0, turned: 0 });
        assert_eq!(said, format!("solid #1 could not be tessellated: machining mesh: not watertight (2 open, 0 over-shared, 0 turned sides) - {ADVICE}"));
    }
}
