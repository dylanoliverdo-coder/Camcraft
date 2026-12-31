//! #8731: the `origin_words` cache is held by a changed-input test. A
//! changed stock with the same work zero must show new words, not the old
//! ones from the cache.
//! Provenance: our own cache; the frame-cost rule is `crates/ui/AGENTS.md`.
//! No vendor material.
//!
//! Gate map: `cargo test -p camcraft-ui stock_corner_cache::words_tests`.

use camcraft_app::commands::setup::guide::{SetupGuideBlock, SetupGuideDraft};
use camcraft_app::commands::SetStock;
use camcraft_app::geometry::Point3;
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;

use crate::state::State;

/// A 100 x 60 x 20 block with the work zero on its top (z 20).
fn block_100() -> State {
    let mut state = State::new();
    let draft = SetupGuideDraft {
        name: Some("S1".into()),
        block: Some(SetupGuideBlock {
            size: [100.0, 60.0, 20.0],
            location: Location { pos: Point3::new(50.0, 30.0, 0.0), ..Location::default() },
        }),
        origin: Some(Point3::new(0.0, 0.0, 20.0)),
        ..Default::default()
    };
    draft.finish(&state.world, &mut state.history).expect("guide");
    state
}

/// A replaced stock with the same work zero gives new words from the
/// cache, the same as the uncached call. The old words do not stay.
#[test]
fn a_replaced_stock_changes_the_cached_origin_words() {
    let mut state = block_100();
    let u = state.units();
    let len = |v: f64| camcraft_app::units::len(v, u, 2);
    let before = super::origin_words(&state, None, u, &len);
    assert!(!before.is_empty(), "the first read has words");
    // A still read is served from the cache (the old words stay).
    assert_eq!(super::origin_words(&state, None, u, &len), before);
    state.history.execute(
        &state.world,
        SetStock::new(
            &state.world,
            StockShape::Box { dx: 80.0, dy: 40.0, dz: 12.0 },
            Location { pos: Point3::new(50.0, 30.0, 0.0), ..Location::default() },
        )
        .expect("stock"),
    );
    // read() runs first and stores the new stamp, so only its `.clear()` keeps
    // the old words out of the next origin_words read.
    let _ = super::read(&state, None);
    let after = super::origin_words(&state, None, u, &len);
    let fresh = camcraft_app::setup_origin::origin_words(&state.world, None, &len);
    assert_eq!(after, fresh, "the cached words are the words of the new stock");
    assert_ne!(after, before, "the stock top moved below the work zero, so the words changed");
    // This order (no read() call) pins the stamp check; the read()-first order
    // above pins the `.clear()`.
    state.history.execute(
        &state.world,
        SetStock::new(
            &state.world,
            StockShape::Box { dx: 100.0, dy: 60.0, dz: 20.0 },
            Location { pos: Point3::new(50.0, 30.0, 0.0), ..Location::default() },
        )
        .expect("stock"),
    );
    assert_eq!(
        super::origin_words(&state, None, u, &len),
        before,
        "the stock is back, so the words are the first ones again, not the cached new-stock words"
    );
}
