//! Provenance: staged stock-chain publication fixtures from the issue #6555 design notes.

use super::{TOOL_RADIUS, add_op, assert_grid_bits, batch, blank, op_name, pass, verify_plan};
use crate::rest::PriorPlan;
use crate::rest::stock_state::{Kind, Source, store, with_prefix_checkpoint};
use crate::stock_sim::{self, Backend, Dexel};
use crate::tools::ToolKind;
use crate::world::new_world;
use camcraft_motion::cancel::Scope;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

#[test]
fn stock_chain_caches_pose_refusal_without_recomputing() {
    stock_sim::with_carry_engine(Backend::Column, || {
        let world = blank();
        let posed = pass(0.0, 1.0).with_axis([1.0, 0.0, 0.0]);
        add_op(&world, 0, ToolKind::EndMill, TOOL_RADIUS, vec![pass(-1.0, 1.0)]);
        add_op(&world, 1, ToolKind::EndMill, TOOL_RADIUS, vec![posed]);
        add_op(&world, 2, ToolKind::EndMill, TOOL_RADIUS, vec![pass(1.0, f64::NAN)]);
        add_op(&world, 3, ToolKind::EndMill, TOOL_RADIUS, vec![]);
        let first = verify_plan(&world, 2, TOOL_RADIUS);
        let Source::Chain(plan) = &first.source else { panic!("expected a Column chain") };
        let store = store::of(&world);

        for (kind, read) in [
            (Kind::Left, PriorPlan::simulate as fn(&PriorPlan) -> Result<Dexel, String>),
            (Kind::Sure, PriorPlan::simulate_sure),
        ] {
            let before = store.chain_misses();
            let message = read(&first).unwrap_err();
            assert!(message.contains("op 1 move 0:"), "{message}");
            assert!(message.contains(stock_sim::POSED_REFUSAL), "{message}");
            assert_eq!(store.chain_misses(), before + 1);
            assert_eq!(read(&verify_plan(&world, 2, TOOL_RADIUS)).unwrap_err(), message);
            assert_eq!(store.chain_misses(), before + 1, "the refused prefix must not run again");
            let (depth, state) = store.deepest(kind, plan.root, &plan.keys, true).unwrap();
            assert_eq!(depth, plan.keys.len());
            assert_eq!(state.unwrap_err().as_ref(), message.as_str());

            let longer = read(&verify_plan(&world, 3, TOOL_RADIUS)).unwrap_err();
            assert!(longer.contains("op 2 carries a non-finite move"), "{longer}");
        }
    });
}

#[test]
fn stock_chain_cancel_after_pending_cut_publishes_nothing() {
    stock_sim::with_carry_engine(Backend::Column, || {
        for read in [
            PriorPlan::simulate as fn(&PriorPlan) -> Result<Dexel, String>,
            PriorPlan::simulate_sure,
        ] {
            // Cancel with another cut to do, then cancel at the publish boundary.
            for cancel_at in [1, 2] {
                let world = blank();
                add_op(&world, 0, ToolKind::EndMill, TOOL_RADIUS, vec![pass(-1.0, 1.0)]);
                add_op(&world, 1, ToolKind::EndMill, TOOL_RADIUS, vec![pass(0.0, 1.5)]);
                add_op(&world, 2, ToolKind::EndMill, TOOL_RADIUS, vec![pass(1.0, 1.75)]);
                add_op(&world, 3, ToolKind::EndMill, TOOL_RADIUS, vec![]);
                let store = store::of(&world);
                read(&verify_plan(&world, 1, TOOL_RADIUS)).unwrap();
                let staged = verify_plan(&world, 3, TOOL_RADIUS);
                let before = store.usage();
                let sweeps = store.op_sweeps();
                assert_eq!(before.0, 1, "only the real first cut is resident");

                let flag = Arc::new(AtomicBool::new(false));
                let pending = Arc::new(AtomicUsize::new(0));
                let cancel = Arc::clone(&flag);
                let successful = Arc::clone(&pending);
                let message = {
                    let _cancel = Scope::install(flag);
                    with_prefix_checkpoint(
                        move || {
                            if successful.fetch_add(1, Ordering::Relaxed) + 1 == cancel_at {
                                cancel.store(true, Ordering::Relaxed);
                            }
                        },
                        || read(&staged).unwrap_err(),
                    )
                };
                assert!(message.contains("cancelled"), "{message}");
                assert_eq!(pending.load(Ordering::Relaxed), cancel_at);
                assert_eq!(store.op_sweeps() - sweeps, cancel_at);
                assert_eq!(store.usage(), before, "no successful suffix may publish after cancellation");

                read(&staged).unwrap();
                assert_eq!(store.usage().0, before.0 + 2, "the same staged job can finish after cancellation clears");
            }
        }
    });
}

#[test]
fn stock_chain_uses_production_budget_and_finishes_after_staged_base_is_evicted() {
    stock_sim::with_carry_engine(Backend::Column, || {
        assert_eq!(store::of(&new_world()).budget_for_test(), 268_435_456);
        let world = blank();
        // A 64 x 64 tile of f64 heights is 32 KiB. This fixed budget
        // leaves room for one such tile, its receipts and the cache records.
        let store = store::with_budget_for_test(&world, 48 * 1024);
        add_op(&world, 0, ToolKind::EndMill, TOOL_RADIUS, vec![pass(-1.0, 1.0)]);
        add_op(&world, 1, ToolKind::EndMill, TOOL_RADIUS, vec![pass(1.0, 2.0)]);
        add_op(&world, 2, ToolKind::EndMill, TOOL_RADIUS, vec![]);

        let first = verify_plan(&world, 1, TOOL_RADIUS);
        let Source::Chain(base) = &first.source else { panic!("expected a Column chain") };
        first.simulate().unwrap();
        assert_eq!(store.usage().0, 1);
        let staged = verify_plan(&world, 2, TOOL_RADIUS);
        let Source::Chain(extension) = &staged.source else { panic!("expected a Column chain") };
        assert_eq!(extension.left.0, 1, "the staged job pins a swept base");

        verify_plan(&world, 1, 0.75 * TOOL_RADIUS).simulate().unwrap();
        assert_eq!(store.usage().0, 1);
        assert!(store.deepest(Kind::Left, base.root, &base.keys, false).is_none());
        let expected = batch(&world, &op_name(2), TOOL_RADIUS, false).0;
        let sweeps = store.op_sweeps();
        assert_grid_bits(&staged.simulate().unwrap(), &expected);
        assert_eq!(store.op_sweeps(), sweeps + 1, "only the suffix is swept after eviction");
    });
}
