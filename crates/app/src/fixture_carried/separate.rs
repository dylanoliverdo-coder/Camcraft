//! Disconnected fixture shells. The stock between two parallels can fill
//! their joint box. An unread tile must charge the reach of actual rail
//! bounds, never a span through the empty gap between them.
use super::{Columns, FixtureBox, FixtureMesh, box_proof, mesh_proof};
use crate::geometry::{Mesh, Triangle};

/// `accessory::mesh` emits two consecutive twelve-triangle cuboids. Count
/// only selects a cheap candidate. Require strictly disjoint XY boxes and
/// independent closure, using every original world facet. No name, pose or
/// accessory metadata is trusted. Otherwise retain the whole-mesh proof.
fn pair(tris: &[Triangle]) -> Option<[(FixtureBox, FixtureMesh); 2]> {
    if tris.len() != 24 {
        return None;
    }
    let (left, right) = tris.split_at(12);
    let bounds = |t: &[Triangle]| {
        let a = Mesh::from_facets(t.to_vec()).bounds()?;
        Some(FixtureBox { min: a.min, max: a.max })
    };
    let (a, b) = (bounds(left)?, bounds(right)?);
    if !(a.max.x < b.min.x || b.max.x < a.min.x || a.max.y < b.min.y || b.max.y < a.min.y) {
        return None;
    }
    let shell = |t: &[Triangle]| {
        let m = FixtureMesh::build(t).ok()?;
        (m.len() == t.len()).then_some(m)
    };
    Some([(a, shell(left)?), (b, shell(right)?)])
}

pub(super) fn judge(
    columns: &mut Columns<'_>,
    bounds: &FixtureBox,
    tris: &[Triangle],
    mesh: &FixtureMesh,
    budget: &mut u64,
) -> Option<f64> {
    let Some(rails) = pair(tris) else {
        return mesh_proof(columns, bounds, mesh, budget);
    };
    // The same body, column cache, tolerances and one shared visit budget.
    rails.iter().filter_map(|(b, rail)| {
        box_proof(columns, b)?;
        mesh_proof(columns, b, rail, budget)
    }).reduce(f64::max)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::{Point3, cube};
    use crate::stock_sim::{Body, Dexel};

    #[test]
    fn only_two_provably_disjoint_complete_shells_can_split() {
        let p = Point3::new;
        let mut tris = cube(p(0., 0., 0.), p(2., 1., 1.)).facets.to_vec();
        tris.extend_from_slice(&cube(p(0., 2., 0.), p(2., 3., 1.)).facets);
        assert!(pair(&tris).is_some());
        tris.swap(0, 12);
        assert!(pair(&tris).is_none());
        tris.swap(0, 12);
        tris[1] = tris[0];
        assert!(pair(&tris).is_none());
        tris.truncate(12);
        tris.extend_from_slice(&cube(p(0., 0.5, 0.), p(2., 2., 1.)).facets);
        assert!(pair(&tris).is_none());
    }

    fn rails(left: f64, right: f64, visits: u64) -> Option<f64> {
        let p = Point3::new;
        let stock = cube(p(0., 0., 0.), p(4., 4., 2.));
        let body = Body::on_mesh(Dexel::block(0., 0., 4., 4., 2., 0.2).unwrap(), &stock.facets);
        let bounds = FixtureBox { min: p(-2., 0., 1.), max: p(6., 4., 3.) };
        let mut pair = cube(bounds.min, p(left, 4., 3.)).facets.to_vec();
        pair.extend_from_slice(&cube(p(right, 0., 1.), bounds.max).facets);
        let mesh = FixtureMesh::build(&pair).unwrap();
        let mut budget = visits;
        assert_eq!(super::super::penetration(&body, &bounds), Some(1.));
        judge(&mut Columns::new(&body), &bounds, &pair, &mesh, &mut budget)
    }

    #[test]
    fn no_steel_between_two_closed_rails_even_on_a_tight_budget() {
        for visits in [0, 64] {
            assert_eq!(rails(0., 4., visits), None);
            assert_eq!(rails(-0.2, 4.2, visits), None);
        }
    }

    #[test]
    fn either_rail_still_refuses_a_sub_cell_intrusion() {
        for visits in [0, super::super::MESH_VISIT_BUDGET] {
            assert!(rails(0.05, 4.2, visits).is_some());
            assert!(rails(-0.2, 3.95, visits).is_some());
        }
    }
}
