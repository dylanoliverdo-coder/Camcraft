//! #8731: the Work zero header line `origin_text` reads its words through
//! the `origin_words` cache, not through the uncached sim call (#8577).
//! Provenance: our own cache and page law; the frame-cost rule is
//! `crates/ui/AGENTS.md`. No vendor material.
//!
//! Gate map: `cargo test -p camcraft-ui wcs_origin_text_tests`.

use super::super::wcs_footer::origin_text;
use crate::state::State;
use camcraft_app::commands::setup::guide::{SetupGuideBlock, SetupGuideDraft};
use camcraft_app::geometry::Point3;
use camcraft_app::schema::Location;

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

/// Two reads of the header line on an own-block setup give the same text, and
/// the second one computes nothing: the words are in the cache.
#[test]
fn the_origin_line_reads_its_words_from_the_cache() {
    let state = block_100();
    let first = origin_text(&state);
    let n = crate::stock_corner_cache::computes(&state);
    assert!(n > 0, "the first read put its words in the cache");
    let second = origin_text(&state);
    assert_eq!(second, first);
    assert_eq!(crate::stock_corner_cache::computes(&state), n, "a still header computes nothing");
}
