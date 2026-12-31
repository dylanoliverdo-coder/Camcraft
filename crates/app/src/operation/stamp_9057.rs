//! The scoped salt of #9057: a 2D Contour with the level link Keep down and
//! a "Do not touch" item no longer stays down onto a level whose lead-out
//! runs over uncut stock. A cache made before can hold a feed that cuts all
//! levels at once there, so it reads Stale once.
//!
//! #9096: the same contours no longer stay down where the ring itself runs
//! over uncut stock (a corner blend that the item changed). It has its own
//! salt, so a path cached between the two fixes reads Stale too.
//!
//! Scope, read from the motion code: only the stated Keep down link stays
//! down beside an item (`contour_avoid_stay`); the Auto link lifts there.
//! Which lead-out an item moves needs the whole plan, so each such contour
//! is salted, and no other operation.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the #8529
//! pattern); no vendor material.

use std::hash::Hasher;

use super::{OpParams, Operation};
use crate::links::Link;

/// Whether #9057 or #9096 can change the path of this operation.
fn applies(op: &Operation) -> bool {
    matches!(&op.params, OpParams::Contour { links, .. } if links.level == Link::KeepDown) && !op.area.do_not_touch.is_empty()
}

/// Write the #9057 and #9096 salts into `h` where [`applies`] holds.
pub(super) fn write(op: &Operation, h: &mut std::hash::DefaultHasher) {
    if applies(op) && !skip_salt() {
        h.write(b"camcraft-contour-keep-down-lead-out-9057");
        if !skip_ring_salt() {
            h.write(b"camcraft-contour-keep-down-ring-9096");
        }
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam (#9057): digest as a project saved before the salt did.
    static SKIP_9057: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Test seam (#9096): digest as a project saved after #9057 and before #9096.
    static SKIP_9096: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_ring_salt() -> bool {
    SKIP_9096.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_ring_salt() -> bool {
    false
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_9057.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::super::contour_items_8397_tests::{beside_item, scene};
    use super::*;
    use crate::commands::GenerateOperation;
    use crate::model;
    use crate::operation::{AreaControls, OpStatus, OpType, op_stamp, seed_params, status_of};

    fn with_level(params: &OpParams, level: Link) -> OpParams {
        let mut p = params.clone();
        if let OpParams::Contour { links, .. } | OpParams::Pocket { links, .. } = &mut p {
            links.level = level;
        }
        p
    }

    #[test]
    fn only_a_kept_down_contour_beside_an_item_takes_the_9057_salt() {
        let (world, _) = scene();
        let e = model::find_by_name(&world, "C").expect("the op");
        let mut op = model::operation_of(&world, &e).expect("op");
        let contour = op.params.clone();
        let mut moves = |params: OpParams, area: AreaControls| {
            (op.params, op.area) = (params, area);
            SKIP_9057.set(true);
            let old = op_stamp(&world, &op, "C");
            SKIP_9057.set(false);
            let now = op_stamp(&world, &op, "C");
            assert!(old.is_some() && now.is_some(), "both laws digest");
            old != now
        };
        assert!(moves(with_level(&contour, Link::KeepDown), beside_item(&world)), "the cache of the deep feed reads stale");
        assert!(!moves(with_level(&contour, Link::KeepDown), AreaControls::default()), "no item");
        for level in [Link::Auto, Link::Clearance, Link::Retract] {
            assert!(!moves(with_level(&contour, level), beside_item(&world)), "{level:?} lifts between the levels");
        }
        let pocket = with_level(&seed_params(OpType::Pocket.ordinal()), Link::KeepDown);
        assert!(!moves(pocket, beside_item(&world)), "another kind keeps its stamp");
    }

    #[test]
    fn a_path_cached_between_9057_and_9096_reads_stale() {
        let (world, _) = scene();
        let e = model::find_by_name(&world, "C").expect("the op");
        let mut op = model::operation_of(&world, &e).expect("op");
        op.params = with_level(&op.params, Link::KeepDown);
        for (area, stale) in [(beside_item(&world), true), (AreaControls::default(), false)] {
            op.area = area;
            SKIP_9096.set(true);
            let old = op_stamp(&world, &op, "C");
            SKIP_9096.set(false);
            let now = op_stamp(&world, &op, "C");
            assert!(old.is_some() && now.is_some(), "both laws digest");
            assert_eq!(old != now, stale, "only a contour beside an item takes the #9096 salt");
        }
    }

    #[test]
    fn a_kept_down_path_from_before_9057_never_posts_and_generates_again() {
        let (world, mut h) = scene();
        let e = model::find_by_name(&world, "C").expect("the op");
        let mut op = model::operation_of(&world, &e).expect("op");
        op.params = with_level(&op.params, Link::KeepDown);
        op.area = beside_item(&world);
        e.entity_view(&world).set(op);
        h.execute(&world, GenerateOperation::new(&world, "C").expect("generate"));
        assert_eq!(status_of(&world, &e), OpStatus::Ok, "a fresh path is current");
        let mut op = model::operation_of(&world, &e).expect("op");
        SKIP_9057.set(true);
        op.stamp = op_stamp(&world, &op, "C");
        SKIP_9057.set(false);
        e.entity_view(&world).set(op);
        assert_eq!(status_of(&world, &e), OpStatus::Stale, "the old cache reads stale");
        let err = crate::posting::post_setup_unwritten(&world).map(|_| ()).expect_err("a stale cache never posts");
        assert!(err.contains("C: inputs moved since generation"), "{err}");
        h.execute(&world, GenerateOperation::new(&world, "C").expect("it generates again"));
        assert_eq!(status_of(&world, &e), OpStatus::Ok);
    }
}
