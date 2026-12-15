//! Provenance: document lifetime and cache ownership from the #6555 design.

use std::sync::Arc;

use crate::model;
use crate::stock_sim::{self, Backend};
use crate::tools::ToolKind;
use crate::world::new_world;

use super::tests::{TOOL_RADIUS, add_op, blank, pass, set_path, verify_plan};

#[test]
fn stock_chain_world_destruction_releases_cache() {
    let mut other_context = 1u8;
    let world = new_world();
    let store = super::store::of(&world);
    let weak = Arc::downgrade(&store);
    let ctx = (&raw mut other_context).cast();
    world.set_context(ctx, None);

    let same_store = super::store::of(&world);
    assert!(Arc::ptr_eq(&store, &same_store));
    assert_eq!(world.context(), ctx);
    drop(same_store);
    drop(store);
    assert!(weak.upgrade().is_some());
    drop(world);
    assert!(weak.upgrade().is_none());
}

#[test]
fn stock_chain_new_document_detaches_live_job() {
    stock_sim::with_carry_engine(Backend::Column, || {
        let world = blank();
        let cut = add_op(&world, 0, ToolKind::EndMill, TOOL_RADIUS, vec![pass(0.0, 1.0)]);
        add_op(&world, 1, ToolKind::EndMill, TOOL_RADIUS, vec![]);
        let original = super::store::of(&world);
        verify_plan(&world, 1, TOOL_RADIUS).simulate().unwrap();
        assert_eq!(original.usage().0, 1);
        set_path(&world, cut, vec![pass(0.0, 2.0)]);
        let staged = verify_plan(&world, 1, TOOL_RADIUS);
        let old = Arc::downgrade(&original);
        drop(original);

        model::clear_named(&world);
        let current = super::store::of(&world);
        let clean = (current.usage(), current.stats());
        assert_eq!(clean, ((0, 0), (0, 0)));
        assert!(old.upgrade().is_some(), "the staged job still owns its store");
        staged.simulate().unwrap();
        assert_eq!(old.upgrade().unwrap().usage().0, 2, "the old job publishes to its own store");
        assert_eq!((current.usage(), current.stats()), clean);
        drop(staged);
        assert!(old.upgrade().is_none());
    });
}
