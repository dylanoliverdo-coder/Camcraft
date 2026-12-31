//! The `edge_source` of each chain row of `list_features` (#6594 S3a):
//! the exact B-rep line and circle edges the chain lies on, each with the
//! gap budget a ride on it would take, or `mesh` with the reason the chain
//! stays the mesh polyline. A readout only: no operation reads it yet.
//! Provenance: our own read-only view over `camcraft_geometry::brep_edge_match`;
//! no vendor material consulted.

use camcraft_geometry::brep_edge_match::{ChainEdges, EdgeMatcher};
use camcraft_geometry::brep_faces::{BrepFaces, EdgeCurve};
use serde_json::{Value, json};

use crate::script::fnum;

/// The reason of a model without a face table (a mesh-only model, or a
/// table that does not tile the model's facets).
pub(super) const NO_TABLE: &str = "the model holds no B-rep face table";

/// The chain sources of one `list_features` call: all its chains share one
/// match budget (`brep_edge_match::WORK_MAX`), so a large or hostile file
/// cannot make the readout hang; the chains after it read `mesh`.
pub(super) struct Sources<'a> {
    matcher: Option<(&'a BrepFaces, EdgeMatcher<'a>)>,
}

impl<'a> Sources<'a> {
    pub(super) fn new(table: Option<&'a BrepFaces>, budget: usize) -> Self {
        Self { matcher: table.map(|t| (t, EdgeMatcher::new(t, budget))) }
    }

    /// The source of the chain `pts` (the model's own frame, a closed
    /// chain without its closing point).
    pub(super) fn view(&mut self, pts: &[[f64; 3]], closed: bool) -> Value {
        match self.matcher.as_mut() {
            Some((table, m)) => source(table, m.chain(pts, closed)),
            None => json!({ "source": "mesh", "why": NO_TABLE }),
        }
    }
}

fn source(table: &BrepFaces, found: ChainEdges) -> Value {
    match found {
        ChainEdges::Mesh { why } => json!({ "source": "mesh", "why": why }),
        ChainEdges::Exact { edges } => {
            let rows: Vec<Value> = edges
                .iter()
                .filter_map(|&id| table.edge(id).map(|e| (id, e)))
                .map(|(id, e)| {
                    let curve = match e.curve {
                        EdgeCurve::Line { .. } => "line",
                        EdgeCurve::Circle { .. } => "circle",
                        EdgeCurve::Other | EdgeCurve::Unread => "other",
                    };
                    // O4: the measured gap is the budget; without one the
                    // stated tolerance stands in, and the readout says so.
                    let (budget, basis) = match e.gap_mm {
                        Some(g) => (g, "measured_gap"),
                        None => (e.tolerance, "stated_tolerance"),
                    };
                    json!({ "edge": id, "curve": curve, "budget_mm": fnum(budget), "budget_basis": basis })
                })
                .collect();
            json!({ "source": "brep_edge", "edges": rows })
        }
    }
}

/// How many of the chain rows take each source.
pub(super) fn tally(rows: &[Value]) -> Value {
    let n = |s: &str| rows.iter().filter(|r| r["edge_source"]["source"] == s).count();
    json!({ "brep_edge": n("brep_edge"), "mesh": n("mesh") })
}

#[cfg(test)]
mod tests {
    use super::*;
    use camcraft_geometry::brep_faces::{BodyKind, BodySpan, BrepEdge};
    use camcraft_geometry::brep_edge_match::{BUDGET_SPENT, WORK_MAX};
    use camcraft_geometry::face_ranges::FacetRange;

    #[test]
    fn an_edge_with_no_measured_gap_shows_the_stated_tolerance_as_its_budget() {
        let (a, b) = ([0.0; 3], [10.0, 0.0, 0.0]);
        let edge = |gap| BrepEdge { curve: EdgeCurve::Line { a, b }, faces: vec![0], seam: false, tolerance: 0.01, gap_mm: gap, ends: [a, b] };
        let table = |gap| BrepFaces {
            ranges: vec![FacetRange { start: 0, end: 0, face: 0 }],
            faces: Vec::new(),
            edges: vec![edge(gap)],
            bodies: vec![BodySpan { kind: BodyKind::Solid, facets: 0..0, faces: 0..0, edges: 0..1 }],
            chord_mm: 0.01,
        };
        let view = |t: Option<&BrepFaces>, pts: &[[f64; 3]]| Sources::new(t, WORK_MAX).view(pts, false);
        let none = table(None);
        let v = view(Some(&none), &[a, b]);
        assert_eq!(v, json!({ "source": "brep_edge", "edges": [{ "edge": 0, "curve": "line", "budget_mm": 0.01, "budget_basis": "stated_tolerance" }] }));
        let measured = table(Some(0.002));
        let v = view(Some(&measured), &[a, b]);
        assert_eq!(v["edges"][0]["budget_basis"], json!("measured_gap"), "{v}");
        assert_eq!(view(None, &[a, b]), json!({ "source": "mesh", "why": NO_TABLE }));
        // One call, one budget: two chains of one test each fit a budget of
        // two; every chain after them reads the mesh with the reason.
        let mut call = Sources::new(Some(&measured), 2);
        for _ in 0..2 {
            assert_eq!(call.view(&[a, b], false)["source"], json!("brep_edge"));
        }
        for _ in 0..500 {
            assert_eq!(call.view(&[a, b], false), json!({ "source": "mesh", "why": BUDGET_SPENT }));
        }
    }
}
