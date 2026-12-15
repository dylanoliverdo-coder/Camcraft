//! #6366: a tangent-faces pick whose outline crosses itself is refused by
//! name. Provenance: our own refusal text over `Region::new`'s contract
//! (a loop that crosses itself bounds nothing); no outside source.

use super::*;

/// [`push_loop`] for one boundary ring of a picked smooth patch, after a
/// check that the ring bounds something. A double-click takes every tangent
/// face round the click (#5890): on a plate that is the top, its fillets and
/// its walls, and the projected outline can cross itself. The refusal then
/// names that cause and the fix, where the generator would only say that a
/// loop crosses itself. Only a tangent band gets that text (`band_of`): a
/// single curved face has no flat face to click, so its crossing outline
/// keeps the plain refusal from `push_loop`. The band lookup runs only on a crossing.
/// A lone cylinder wall or fillet has the same id in both lists, so a band is
/// an id of the tangent list that no single curved face carries.
pub(super) fn push_patch_ring(
    label: &str,
    band_of: (&feature::Features, feature::PatchId),
    pts: Vec<Point2>,
    loops: &mut Vec<Loop>,
    rims: &mut Vec<Vec<(i64, i64)>>,
) -> Result<(), GenError> {
    if let Ok(ring) = Loop::new(pts.clone())
        && ring.crosses_itself() == Ok(true)
        && is_band(band_of.0, band_of.1)
    {
        return Err(GenError::Invalid(format!(
            "{label} takes the tangent faces round the click, and their outline seen from above crosses itself: click once on the flat face to pick the planar face alone"
        )));
    }
    push_loop(label, pts, loops, rims)
}

/// True when `id` names a tangent band and no single curved face.
fn is_band(features: &feature::Features, id: feature::PatchId) -> bool {
    feature::tangent_patches(features).iter().any(|p| p.id == id)
        && !feature::face_patches(features).iter().any(|p| p.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bowtie() -> Vec<Point2> {
        [(0.0, 0.0), (10.0, 10.0), (10.0, 0.0), (0.0, 40.0)].iter().map(|&(x, y)| Point2::new(x, y)).collect()
    }

    fn refusal_of(features: &feature::Features, id: feature::PatchId) -> String {
        let (mut loops, mut rims) = (Vec::new(), Vec::new());
        push_patch_ring("Face 1", (features, id), bowtie(), &mut loops, &mut rims)
            .expect("a non-band ring is not refused here: the region walk refuses a crossing outline");
        assert_eq!(loops.len(), 1);
        Region::new(loops).expect_err("the outline crosses itself").to_string()
    }

    /// An id that no patch carries gets the plain refusal.
    #[test]
    fn an_unknown_patch_is_not_given_the_band_text() {
        let why = refusal_of(&feature::Features::default(), 7);
        assert!(why.contains("crosses itself") && !why.contains("click once"), "{why}");
    }

    /// A real lone curved face (a cylinder wall: one id in the tangent list
    /// and in the face list) is not a band: plain refusal, no click advice.
    #[test]
    fn a_lone_curved_face_that_crosses_itself_is_not_given_the_band_text() {
        let f = feature::features_of_facets(&crate::geometry::cylinder(20.0, 10.0, 48).facets);
        let wall = feature::face_patches(&f).into_iter().next().expect("the wall is one curved face");
        assert!(feature::tangent_patches(&f).iter().any(|p| p.id == wall.id), "the wall has the same id in both lists");
        let why = refusal_of(&f, wall.id);
        assert!(why.contains("crosses itself") && !why.contains("click once"), "{why}");
    }
}
