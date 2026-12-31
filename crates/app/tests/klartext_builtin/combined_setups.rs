//! #7048: a two-setup job (Setup2 laid on its back, presets 1 and 2) posted
//! to the iTNC 530 Klartext post as ONE program. The default between-setups
//! pause used to stop the post with `unsupported parameter SetupChange`.
//! One Klartext program holds one setup (#6544), so the pause, an optional
//! stop and Run straight on are refused by name, with the option that posts
//! the job: One file per setup. No file is written, and the re-clamp stop is
//! never dropped or run through.
//!
//! Provenance: our own fixtures (the two-setup job of `flipped_setup.rs`);
//! no vendor material.
//! Gate map: covers app::posting_setup_change, app::posting_mounts,
//! assets/posts/heidenhain-klartext.cps.

use camcraft_app::commands::{History, SetPostOptions};
use camcraft_app::posting;
use camcraft_app::schema::{BetweenSetups, PostOptions};

use super::flipped_setup::two_setups;

const SPLIT: &str = "choose One file per setup under Between setups, so that each setup posts as its own program";

/// The refusal of the flipped two-setup job posted as one program with the
/// `between` choice; it asserts that no file is written.
fn refusal(between: BetweenSetups, tag: &str) -> String {
    let world = two_setups(true);
    let next = PostOptions { between_setups: between, ..posting::post_options(&world) };
    History::default().execute(&world, SetPostOptions::new(&world, next).expect("between setups"));
    let dir = std::env::temp_dir().join(format!("camcraft-7048-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    let out = posting::post_mounts(&world, &dir.join("GAUGE.H"));
    let written = std::fs::read_dir(&dir).map(|d| d.count()).unwrap_or(0);
    let _ = std::fs::remove_dir_all(&dir);
    let e = match out {
        Ok(files) => panic!("{tag}: two setups must not post as one Klartext program: {:?}", files.iter().map(|f| &f.posted.program).collect::<Vec<_>>()),
        Err(e) => e,
    };
    assert_eq!(written, 0, "{tag}: a refused post writes no file");
    e
}

#[test]
fn the_default_pause_between_two_klartext_setups_is_refused_with_the_split_option() {
    // The issue's path: the default choice, not a chosen one.
    assert_eq!(BetweenSetups::default(), BetweenSetups::Pause);
    for (between, tag) in [(BetweenSetups::Pause, "pause"), (BetweenSetups::OptionalStop, "optional")] {
        let e = refusal(between, tag);
        assert!(e.contains(&format!("setup Setup2 follows, and this program cannot hold its re-clamp stop - {SPLIT}")), "{tag}: {e}");
        assert!(!e.contains("unsupported parameter"), "{tag}: {e}");
    }
}

#[test]
fn running_straight_on_into_a_second_klartext_setup_names_the_split_option() {
    let e = refusal(BetweenSetups::Continue, "continue");
    assert!(e.contains(&format!("one program requires one setup, blank and preset; setup Setup2 follows - {SPLIT}")), "{e}");
}
