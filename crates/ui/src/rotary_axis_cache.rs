//! The draft rotation-axis readback (#4250) caches the display result on State.
//! Provenance: our own UI over the rotary operation's axis resolver.

use std::collections::HashSet;
use std::sync::{Arc, Weak};

use camcraft_app::geometry::Triangle;
use camcraft_app::operation::{OpParams, OpType, SrcRef};
use camcraft_app::rotary_stated::{self, ResolvedAxis};
use camcraft_app::{machine, model, setup, setup_align};
use flecs_ecs::prelude::World;

use super::pose_bits;

struct Body {
    facets: Weak<[Triangle]>,
    pose: Option<[u64; 7]>,
}

impl PartialEq for Body {
    fn eq(&self, other: &Self) -> bool {
        self.facets.ptr_eq(&other.facets) && self.pose == other.pose
    }
}

#[derive(PartialEq)]
struct MachineAxisInput {
    name: String,
    turns_part: Option<bool>,
    direction: Option<[u64; 3]>,
}

#[derive(PartialEq)]
struct Input {
    kind: OpType,
    src: SrcRef,
    setup: Option<String>,
    stock: Option<String>,
    alignment: Option<[u64; 7]>,
    offset: Option<[u64; 7]>,
    stated: Option<[u64; 3]>,
    machine_axes: Vec<MachineAxisInput>,
    bodies: Vec<Option<Body>>,
}

#[derive(Default)]
pub(crate) struct RotaryAxisCache {
    entry: Option<(Input, Option<ResolvedAxis>)>,
    #[cfg(test)]
    builds: usize,
}

impl RotaryAxisCache {
    pub(crate) fn read(
        &mut self,
        world: &World,
        setup: Option<&str>,
        src: SrcRef,
        params: &OpParams,
    ) -> Option<ResolvedAxis> {
        let _span = crate::frame_cost::span("ui/properties.op.fields.rotary_axis");
        let stated = rotary_stated::op_stated(params).map(|dir| dir.map(f64::to_bits));
        let machine_axes = if stated.is_none() {
            machine::of_setup(world, setup)
                .1
                .into_iter()
                .flat_map(|machine| machine.axes)
                .filter(|axis| axis.rotary)
                .map(|axis| MachineAxisInput {
                    name: axis.name,
                    turns_part: axis.turns_part,
                    direction: axis.axis.map(|dir| dir.map(f64::to_bits)),
                })
                .collect()
        } else {
            Vec::new()
        };
        let stock = matches!(src, SrcRef::Stock).then(|| setup::stock_entity_name(world, setup));
        let body = |name: &str| {
            let entity = model::find_by_name(world, name)?;
            let facets = model::facets_of(world, &entity)?;
            Some(Body {
                facets: Arc::downgrade(&facets),
                pose: setup_align::pose_in(world, &entity, setup).as_ref().map(pose_bits),
            })
        };
        let bodies = match &src {
            SrcRef::Stock => stock.iter().map(|name| body(name)).collect(),
            SrcRef::Entity(name) => vec![body(name)],
            SrcRef::Selection(items) => {
                let mut seen = HashSet::new();
                items
                    .iter()
                    .map(|item| item.entity.as_str())
                    .filter(|name| seen.insert(*name))
                    .map(body)
                    .collect()
            }
        };
        let input = Input {
            kind: params.kind(),
            src,
            setup: setup::effective(world, setup),
            stock,
            alignment: setup_align::alignment(world, setup).as_ref().map(pose_bits),
            offset: setup::wcs_entity(world, setup)
                .and_then(|e| model::transform_of(world, &e))
                .as_ref()
                .map(pose_bits),
            stated,
            machine_axes,
            bodies,
        };
        if let Some((key, result)) = &self.entry
            && *key == input
        {
            return *result;
        }

        let result = rotary_stated::preview_axis_of(world, setup, &input.src, params);
        self.entry = Some((input, result));
        #[cfg(test)]
        {
            self.builds += 1;
        }
        result
    }

    #[cfg(test)]
    pub(crate) fn builds(&self) -> usize {
        self.builds
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use camcraft_app::operation::{FeatureSel, GeoSel};

    #[test]
    fn selection_cache_key_keeps_each_pick_and_reads_each_model_once() {
        let world = camcraft_app::world::new_world();
        let params = crate::operations::quick_params(OpType::RotaryFlow as usize);
        let mut cache = RotaryAxisCache::default();
        let pick = |entity: &str, chain| GeoSel { entity: entity.into(), feature: FeatureSel::Chain(chain) };
        let src = SrcRef::Selection(vec![pick("first", 1), pick("second", 2), pick("first", 3)]);

        assert!(cache.read(&world, None, src.clone(), &params).is_none());
        let (key, _) = cache.entry.as_ref().expect("the draft is cached");
        assert_eq!(key.src, src);
        assert_eq!(key.bodies.len(), 2);
    }
}
