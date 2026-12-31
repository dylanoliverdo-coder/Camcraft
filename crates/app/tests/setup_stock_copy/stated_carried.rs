//! #9239: a setup takes its stock "from previous" and states a block too. A
//! carry adds no material, so a later setup with a small stock of its own
//! posted a rapid through that block. The post is held by name, with and
//! without an operation in the setup that states the block.
//!
//! Provenance: the jobs of the issue, our own synthetic fixtures; no vendor
//! material.
//!
//! Gate map (#9239): covers app::setup_stock_stated, app::posting,
//! app::stock_sim (route).

use super::*;

impl Job {
    /// The next setup, which takes what `before` leaves, and still has the
    /// unedited copy of the stock of `before`.
    fn carry(&mut self, name: &str, before: &str) {
        self.h.execute(&self.world, CreateSetup::new(&self.world, Some(name), Some(before)).expect("setup"));
        self.source(name, StockSource::FromPrevious);
    }

    fn source(&mut self, name: &str, source: StockSource) {
        self.h.execute(&self.world, SetSetupStockSource::new(&self.world, name, source).expect("source"));
        assert_eq!(setup_stock::effective(&self.world, name), Some(source));
    }

    fn state(&mut self, name: &str, shape: StockShape, z: f64) {
        set_stock(&self.world, &mut self.h, name, shape, z);
        assert!(setup_stock::has_declared_stock(&self.world, Some(name)));
    }

    /// Turn the part over in `name`: Z of Setup1 is 5 - Z there.
    fn flip(&mut self, name: &str) {
        self.h.execute(&self.world, AlignPartToSetup::preset(&self.world, name, AlignPreset::FlipX).expect("flip"));
    }

    #[track_caller]
    fn expect(&self, what: &str, lines: usize) {
        assert_eq!(self.lines().len(), lines, "{what}: {:?}", self.lines());
    }
}

/// Setup1 with a Face, Setup2 "from previous" with the block `second`, and
/// Setup3 with its own `third` and a Drill 1.5 mm over its top (12 mm).
fn carried(second: StockShape, face: Option<f64>, third: StockShape) -> Job {
    let mut j = Job::new(FIRST);
    j.face("Setup1", "Face1", 28.0);
    j.carry("Setup2", "Setup1");
    j.state("Setup2", second, 0.0);
    if let Some(cut) = face {
        j.face("Setup2", "Face2", cut);
    }
    j.own("Setup3", "Setup2", third, 0.0);
    j.drill("Setup3", "Drill3", 12.0);
    j
}

/// The two rows of the issue, and each way out that the line names.
#[test]
fn a_block_stated_over_a_carried_stock_holds_the_post() {
    for face in [None, Some(59.0)] {
        let mut j = carried(LARGE, face, SMALL);
        let why = j.post().expect_err("the block of Setup2 stands round the block of Setup3");
        assert!(why.contains("setup 'Setup2' takes the stock 'from previous' and states a block too"), "{face:?}: {why}");
        let lines = j.lines();
        assert_eq!(lines.len(), 1, "{face:?}: {lines:?}");
        assert!(lines[0].contains("31 mm in +Z") && lines[0].contains("'Setup3'"), "{lines:?}");

        for (setup, shape) in [("Setup2", FIRST), ("Setup1", LARGE), ("Setup3", LARGE)] {
            j.state(setup, shape, 0.0);
            j.expect(setup, 0);
            assert!(j.h.undo(&j.world));
            j.expect("undo", 1);
        }
    }
}

/// The block that is there, and an unedited copy that is larger.
#[test]
fn a_carried_setup_that_states_no_more_than_is_there_is_not_held() {
    for face in [None, Some(27.0)] {
        carried(FIRST, face, sized(10.0, 10.0, 12.0)).expect("the block that is there", 0);
    }

    let mut j = Job::new(LARGE);
    j.face("Setup1", "Face1", 28.0);
    j.carry("Setup2", "Setup1");
    j.own("Setup3", "Setup2", SMALL, 0.0);
    j.drill("Setup3", "Drill3", 12.0);
    j.state("Setup1", FIRST, 0.0);
    assert!(!setup_stock::has_declared_stock(&j.world, Some("Setup2")));
    j.expect("an unedited copy", 0);
}

/// The setup that states the block is planned on the stock that it takes, and
/// so is a setup that takes its stock through it. This clause names neither.
#[test]
fn the_setup_itself_and_a_carry_through_it_get_no_line() {
    let mut j = Job::new(FIRST);
    j.face("Setup1", "Face1", 28.0);
    j.carry("Setup2", "Setup1");
    j.state("Setup2", LARGE, 0.0);
    j.face("Setup2", "Face2", 59.0);
    j.expect("no later setup", 0);
    j.carry("Setup3", "Setup2");
    j.drill("Setup3", "Drill3", 12.0);
    j.expect("a carry through it", 0);
}

/// Setup3 has the small block and no operation, and Setup4 takes it.
#[test]
fn a_carry_that_starts_after_the_stated_block_is_held() {
    for face in [None, Some(59.0)] {
        let mut j = Job::new(FIRST);
        j.face("Setup1", "Face1", 28.0);
        j.carry("Setup2", "Setup1");
        j.state("Setup2", LARGE, 0.0);
        if let Some(cut) = face {
            j.face("Setup2", "Face2", cut);
        }
        j.own("Setup3", "Setup2", SMALL, 0.0);
        j.carry("Setup4", "Setup3");
        j.drill("Setup4", "Drill4", 12.0);
        j.expect("Setup4 stands on Setup3", 1);
        assert!(["'Setup2'", "'Setup3'", "'Setup4'"].iter().all(|s| j.lines()[0].contains(s)), "{:?}", j.lines());
    }
}

/// Nothing cuts in Setup1. The program starts in a later setup, on the block of
/// Setup1, and the stated block is before that setup, in it, or after it.
#[test]
fn a_block_stated_where_the_program_starts_is_read() {
    for (what, stated, cuts) in [("before", "Setup2", "Setup3"), ("in it", "Setup2", "Setup2"), ("after", "Setup3", "Setup2")] {
        let mut j = Job::new(FIRST);
        j.carry("Setup2", "Setup1");
        // Setup3 is made before the edit, so each other copy is a right one.
        j.carry("Setup3", "Setup2");
        j.state(stated, LARGE, 0.0);
        j.face(cuts, "Face", 27.0);
        j.own("Setup4", "Setup3", SMALL, 0.0);
        j.drill("Setup4", "Drill4", 12.0);
        j.expect(what, 1);
        assert!(j.lines()[0].contains(&format!("setup '{stated}' takes")), "{what}: {:?}", j.lines());
        assert!(j.post().is_err(), "{what}");
    }
}

/// A low block clips the stock, and the carry after it states the top again.
#[test]
fn a_carried_setup_that_states_a_clipped_top_again_is_held() {
    let full = sized(80.0, 80.0, 30.0);
    for (last, lines) in [(SMALL, 1), (sized(80.0, 80.0, 12.0), 0)] {
        let mut j = Job::new(full.clone());
        j.face("Setup1", "Face1", 28.0);
        j.own("Setup2", "Setup1", sized(80.0, 80.0, 10.0), 0.0);
        j.carry("Setup3", "Setup2");
        j.state("Setup3", full.clone(), 0.0);
        j.own("Setup4", "Setup3", last, 0.0);
        j.drill("Setup4", "Drill4", 12.0);
        j.expect("20 mm over the low block", lines);
        assert!(j.lines().iter().all(|l| l.contains("20 mm") && l.contains("'Setup3'")), "{:?}", j.lines());
    }
}

/// The part is turned over in the setup that states the block.
#[test]
fn a_turned_carry_is_compared_in_its_own_hold() {
    let full = sized(80.0, 80.0, 30.0);
    let turned = |low: Option<StockShape>, stated: StockShape, z: f64| {
        let mut j = Job::new(full.clone());
        j.face("Setup1", "Face1", 28.0);
        let before = if let Some(low) = low {
            j.own("Low", "Setup1", low, 0.0);
            "Low"
        } else {
            "Setup1"
        };
        j.carry("Setup2", before);
        j.flip("Setup2");
        assert_eq!(setup_stock::effective(&j.world, "Setup2"), Some(StockSource::FromPrevious));
        j.state("Setup2", stated, z);
        j
    };
    // The same block: Z0..Z30 of Setup1 is Z-25..Z5 here.
    let mut j = turned(None, full.clone(), -25.0);
    j.own("Setup3", "Setup2", SMALL, -25.0);
    j.drill("Setup3", "Drill3", -13.0);
    j.expect("the same block", 0);

    let mut j = turned(None, sized(90.0, 80.0, 30.0), -25.0);
    j.own("Setup3", "Setup2", SMALL, -25.0);
    j.drill("Setup3", "Drill3", -13.0);
    j.expect("a wider block", 1);

    // A later setup in the hold of Setup1 has a new block.
    let mut j = turned(None, sized(90.0, 80.0, 30.0), -25.0);
    j.h.execute(&j.world, CreateSetup::new(&j.world, Some("Setup3"), Some("Setup1")).expect("setup"));
    j.source("Setup3", StockSource::Own);
    j.state("Setup3", SMALL, 0.0);
    j.drill("Setup3", "Drill3", 12.0);
    j.expect("a new block in a different hold", 0);

    // The top that the low block took away (Z10..Z30) is Z-25..Z-5 here: under
    // a later stock that covers the outline of the low block.
    for (last, z, lines) in [(sized(90.0, 90.0, 10.0), -5.0, 1), (sized(90.0, 90.0, 30.0), -25.0, 0)] {
        let mut j = turned(Some(sized(80.0, 80.0, 10.0)), full.clone(), -25.0);
        j.own("Setup3", "Setup2", last, z);
        j.drill("Setup3", "Drill3", 5.0);
        j.expect("the lost top is under the turned part", lines);
    }
}
