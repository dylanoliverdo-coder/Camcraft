//! Selection staleness lookup helpers for [`super::stale_reason`].
//! Provenance: our own lookup over our own feature ids; no HSMWorks material.

use std::collections::hash_map::Entry;
use std::collections::HashMap;
use std::sync::Arc;

use flecs_ecs::prelude::{Entity, World};

use super::{FeatureSel, GeoSel, SrcRef};
use crate::geometry::{feature, feature::Features, revision};
use crate::model;

/// Lazily sorted per-entity feature ID lists reused across all picked items
/// targeting the same entity in one `stale_reason` check.
struct EntityIds {
    features: Arc<Features>,
    faces: Option<Vec<u64>>,
    patches: Option<Vec<u64>>,
    chains: Option<Vec<u64>>,
    vertices: Option<Vec<u64>>,
}

impl EntityIds {
    fn new(features: Arc<Features>) -> Self {
        Self {
            features,
            faces: None,
            patches: None,
            chains: None,
            vertices: None,
        }
    }

    fn contains(&mut self, sel: &FeatureSel) -> (bool, &'static str) {
        match *sel {
            FeatureSel::Face(id) => {
                let ids = self.faces.get_or_insert_with(|| revision::face_ids(&self.features));
                (ids.binary_search(&id).is_ok(), "face")
            }
            FeatureSel::Patch(id) => {
                let ids = self.patches.get_or_insert_with(|| revision::patch_ids(&self.features));
                (ids.binary_search(&id).is_ok(), "welded face")
            }
            FeatureSel::Chain(id) => {
                let ids = self.chains.get_or_insert_with(|| revision::chain_ids(&self.features));
                // A tangent chain id is in the sorted list. A Run pick or
                // an Alt (segment) pick is not: ask the resolver the
                // generator asks (#6962), memoized per feature set.
                let present = ids.binary_search(&id).is_ok() || crate::model::resolve_chain(&self.features, id).is_some();
                (present, "edge chain")
            }
            FeatureSel::Vertex(id) => {
                let ids = self.vertices.get_or_insert_with(|| feature::vertex_ids(&self.features));
                (ids.binary_search(&id).is_ok(), "vertex")
            }
            FeatureSel::SketchChain(_) | FeatureSel::SketchLayer(_) => (false, "sketch feature"),
        }
    }
}

/// The source question of [`super::stale_reason`] (#6387: one copy, also
/// read by the edit state): is the stock, the source body or each picked
/// feature still there. None when the source stands.
pub(super) fn source_stale_reason(world: &World, setup: Option<&str>, src: &SrcRef) -> Option<String> {
    match src {
        SrcRef::Stock => {
            let stock_name = crate::setup::stock_entity_name(world, setup);
            model::find_by_name(world, &stock_name)
                .is_none()
                .then(|| "the stock no longer exists - set it up again".into())
        }
        SrcRef::Entity(name) => model::find_by_name(world, name)
            .is_none()
            .then(|| format!("its geometry source '{name}' was deleted")),
        SrcRef::Selection(items) => selection_stale_reason(world, items),
    }
}

/// Check picked geometry items for deleted bodies or vanished features using the
/// shared `model::features_of` cache and per-entity sorted ID lists.
pub(super) fn selection_stale_reason(world: &World, items: &[GeoSel]) -> Option<String> {
    let mut cache: HashMap<Entity, EntityIds> = HashMap::new();
    for g in items {
        let Some(e) = model::find_by_name(world, &g.entity) else {
            return Some(format!("'{}' was deleted", g.entity));
        };
        if let Some(sketch) = crate::sketch::sketch_of(world, &e) {
            let ok = match &g.feature {
                FeatureSel::SketchChain(id) => sketch.data.chains().find(*id).is_some(),
                FeatureSel::SketchLayer(layer) => sketch.data.layers().iter().any(|l| l == layer),
                _ => false,
            };
            if !ok {
                return Some(format!(
                    "the picked feature of '{}' no longer exists in the DXF profile",
                    g.entity
                ));
            }
            continue;
        }
        let ids = match cache.entry(e) {
            Entry::Occupied(o) => o.into_mut(),
            Entry::Vacant(v) => {
                let Some(features) = model::features_of(world, &e) else {
                    return Some(format!("'{}' no longer carries geometry", g.entity));
                };
                v.insert(EntityIds::new(features))
            }
        };
        let (present, what) = ids.contains(&g.feature);
        if !present {
            return Some(format!(
                "the picked {what} of '{}' no longer exists - the geometry moved",
                g.entity
            ));
        }
    }
    None
}

// #6387: the edit state reads the selection question above.
#[path = "edit_state.rs"]
pub(super) mod edit_state;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::{Point3, Triangle};

    #[test]
    fn selection_stale_reason_reuses_shared_features_across_many_chains() {
        let world = crate::world::new_world();
        let tri = |a: [f64; 3], b: [f64; 3], c: [f64; 3]| Triangle {
            a: Point3::new(a[0], a[1], a[2]),
            b: Point3::new(b[0], b[1], b[2]),
            c: Point3::new(c[0], c[1], c[2]),
        };
        let mut tris = Vec::new();
        let n = 64usize;
        for i in 0..n {
            let a0 = std::f64::consts::TAU * (i as f64) / (n as f64);
            let a1 = std::f64::consts::TAU * ((i + 1) as f64) / (n as f64);
            let r0 = if i % 2 == 0 { 22.0 } else { 20.0 };
            let r1 = if (i + 1) % 2 == 0 { 22.0 } else { 20.0 };
            let (x0, y0) = (r0 * a0.cos(), r0 * a0.sin());
            let (x1, y1) = (r1 * a1.cos(), r1 * a1.sin());
            tris.push(tri([0.0, 0.0, 5.0], [x0, y0, 5.0], [x1, y1, 5.0]));
            tris.push(tri([0.0, 0.0, 0.0], [x1, y1, 0.0], [x0, y0, 0.0]));
            tris.push(tri([x0, y0, 0.0], [x1, y1, 0.0], [x1, y1, 5.0]));
            tris.push(tri([x0, y0, 0.0], [x1, y1, 5.0], [x0, y0, 5.0]));
        }
        let ent = model::spawn(&world, "plate");
        model::set_facets(&world, &ent, Arc::from(tris));
        let feats = model::features_of(&world, &ent).expect("features");
        let chains: Vec<GeoSel> = feature::chains(&feats)
            .iter()
            .map(|c| GeoSel { entity: "plate".into(), feature: FeatureSel::Chain(c.id) })
            .collect();
        assert!(!chains.is_empty());

        let d0 = model::feature_digests();
        assert_eq!(selection_stale_reason(&world, &chains), None);
        assert_eq!(model::feature_digests() - d0, 0, "selection check must hit shared features_of");

        let mut with_missing = chains;
        with_missing.push(GeoSel { entity: "plate".into(), feature: FeatureSel::Chain(u64::MAX) });
        let reason = selection_stale_reason(&world, &with_missing).expect("missing chain reported");
        assert!(reason.contains("edge chain"), "unexpected reason: {reason}");
    }
}
