//! #9275: Setup2 states a taller block that the simulation does not have, and
//! the later setup stands on an unedited copy of a lower stock. Nobody stated
//! that lower top, so a rapid over the copy goes through the stated block. The
//! post is held by name. A lower stock that the user states is still free.
//!
//! Provenance: the jobs of the issue, our own synthetic fixtures; no vendor
//! material.
//!
//! Gate map (#9275): covers app::setup_stock_stated, app::setup_stock_copy,
//! app::posting.

use super::*;

const COPY: &str = "a copy of an earlier stock that nobody changed";

fn base() -> StockShape {
    sized(60.0, 60.0, 30.0)
}

fn tall() -> StockShape {
    sized(60.0, 60.0, 61.0)
}

impl Job {
    /// The next setup, with the unedited copy of the stock of `datum`.
    fn copy(&mut self, name: &str, datum: &str, source: StockSource) {
        self.h.execute(&self.world, CreateSetup::new(&self.world, Some(name), Some(datum)).expect("setup"));
        if setup_stock::effective(&self.world, name) != Some(source) {
            self.h.execute(&self.world, SetSetupStockSource::new(&self.world, name, source).expect("source"));
        }
        assert_eq!(setup_stock::effective(&self.world, name), Some(source));
        assert!(!setup_stock::has_declared_stock(&self.world, Some(name)), "{name} is an unedited copy");
    }

    fn state_block(&mut self, name: &str, shape: StockShape) {
        set_stock(&self.world, &mut self.h, name, shape, 0.0);
        assert!(setup_stock::has_declared_stock(&self.world, Some(name)));
    }
}

/// Setup1 with a Face, Setup2 with the stated block `second`, and Setup3 on the
/// unedited copy of `datum`, made before or after that edit, with a Drill.
fn copied(source: StockSource, face: bool, datum: &str, early: bool, second: StockShape) -> Job {
    let mut j = Job::new(base());
    j.face("Setup1", "Face1", 28.0);
    j.copy("Setup2", "Setup1", source);
    if early {
        j.copy("Setup3", datum, StockSource::Own);
    }
    j.state_block("Setup2", second);
    if face {
        j.face("Setup2", "Face2", 59.0);
    }
    if !early {
        j.copy("Setup3", datum, StockSource::Own);
    }
    j.drill("Setup3", "Drill3", 30.0);
    j
}

/// The rows of the issue that posted: a copy of Setup2 from before the edit,
/// and a copy of Setup1.
#[test]
fn a_taller_stated_block_over_an_unedited_lower_copy_holds_the_post() {
    for source in [StockSource::FromPrevious, StockSource::Own] {
        for face in [false, true] {
            for (datum, early) in [("Setup2", true), ("Setup1", false)] {
                let what = format!("{source:?}, Face2 {face}, copy of {datum}");
                let mut j = copied(source, face, datum, early, tall());
                let lines = j.lines();
                assert_eq!(lines.len(), 1, "{what}: {lines:?}");
                assert!([COPY, "31 mm in +Z", "'Setup2'", "'Setup3'"].iter().all(|s| lines[0].contains(s)), "{what}: {lines:?}");
                let why = j.post().expect_err(&what);
                assert!(why.contains(COPY), "{what}: {why}");

                // The user states the same lower block: his word.
                j.state_block("Setup3", base());
                assert_eq!(j.lines(), Vec::<String>::new(), "{what}: stated");
                assert!(j.h.undo(&j.world));
                assert_eq!(j.lines().len(), 1, "{what}: undo");
                j.state_block("Setup3", base());
                j.post().expect(&what);
            }
        }
    }
}

/// The controls of the issue: a copy that has the stated block, and a stated
/// block that is there.
#[test]
fn a_copy_that_covers_the_stated_block_gets_no_line() {
    for source in [StockSource::FromPrevious, StockSource::Own] {
        for (what, datum, second) in [("the copy of the taller block", "Setup2", tall()), ("the block that is there", "Setup1", base())] {
            let j = copied(source, false, datum, false, second);
            assert_eq!(j.lines(), Vec::<String>::new(), "{source:?}, {what}");
        }
    }
}

/// Setup4 takes the stock of the old copy. The cut in Setup2 excuses that copy
/// from the check of #8078, but the simulation never had the stated block.
#[test]
fn a_carry_that_starts_on_the_unedited_lower_copy_is_held() {
    let mut j = Job::new(base());
    j.face("Setup1", "Face1", 28.0);
    j.copy("Setup2", "Setup1", StockSource::Own);
    j.copy("Setup3", "Setup2", StockSource::Own);
    j.state_block("Setup2", tall());
    j.face("Setup2", "Face2", 59.0);
    j.copy("Setup4", "Setup3", StockSource::FromPrevious);
    j.drill("Setup4", "Drill4", 30.0);
    let posted = j.post();
    let lines = j.lines();
    assert_eq!(lines.len(), 1, "{lines:?}, post {posted:?}");
    assert!([COPY, "'Setup2'", "'Setup3'", "'Setup4'"].iter().all(|s| lines[0].contains(s)), "{lines:?}");
    assert!(posted.is_err());
}

/// The part is turned over in Setup2 and Setup3, so the higher part of the
/// stated block can be over the copy or under it. Z of Setup1 is 5 - Z there.
#[test]
fn a_turned_copy_is_compared_in_its_own_hold() {
    for (what, z) in [("over the copy", -25.0), ("under the copy", -56.0)] {
        let mut j = Job::new(base());
        j.face("Setup1", "Face1", 28.0);
        j.copy("Setup2", "Setup1", StockSource::Own);
        j.h.execute(&j.world, AlignPartToSetup::preset(&j.world, "Setup2", AlignPreset::FlipX).expect("flip"));
        assert_eq!(setup_stock::effective(&j.world, "Setup2"), Some(StockSource::FromPrevious));
        j.copy("Setup3", "Setup2", StockSource::Own);
        set_stock(&j.world, &mut j.h, "Setup2", tall(), z);
        j.drill("Setup3", "Drill3", 5.0);
        let lines = j.lines();
        assert_eq!(lines.len(), 1, "{what}: {lines:?}");
        // The material under the copy is the older rule for the bottom.
        let by = if z == -25.0 { COPY } else { "starts over a part of that material" };
        assert!(lines[0].contains("31 mm") && lines[0].contains(by), "{what}: {lines:?}");
    }
}

/// One stepped blank from a model in each setup. The model does not fill its
/// bounds, but the copy is the stated block itself, so nothing is over it.
#[test]
fn a_copy_of_the_same_stepped_blank_gets_no_line() {
    let blank = || StockShape::FromModel { source: "blank".into() };
    let start = || {
        let mut facets = cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(0.0, 30.0, 30.0)).facets.to_vec();
        facets.extend(cube(Point3::new(0.0, -30.0, 0.0), Point3::new(30.0, 30.0, 20.0)).facets.iter().copied());
        let mut j = Job::new(base());
        j.h.execute(&j.world, ImportModel::from_mesh("blank", Mesh { facets: facets.into(), solids: Default::default() }));
        set_stock(&j.world, &mut j.h, "Setup1", blank(), 0.0);
        j.face("Setup1", "Face1", 28.0);
        j.copy("Setup2", "Setup1", StockSource::Own);
        j
    };

    let mut j = start();
    j.state_block("Setup2", blank());
    // Without a cut here the route leaves Setup2 out, and no block is lost.
    j.face("Setup2", "Face2", 27.0);
    j.copy("Setup3", "Setup2", StockSource::Own);
    j.drill("Setup3", "Drill3", 30.0);
    assert_eq!(j.lines(), Vec::<String>::new(), "the same blank");

    // A taller block over the blank: the copy of the blank does not have it.
    let mut j = start();
    j.copy("Setup3", "Setup1", StockSource::Own);
    j.state_block("Setup2", base());
    j.drill("Setup3", "Drill3", 30.0);
    let lines = j.lines();
    assert_eq!(lines.len(), 1, "the full block fills the step: {lines:?}");
    assert!(lines[0].contains(COPY), "{lines:?}");
}

/// The copy is a round bar of 20 mm that lies along X, with its axis at Z10. Its
/// bounds are as high as the stated block, but its shoulders are lower.
#[test]
fn a_copy_of_a_laid_bar_is_read_by_its_round() {
    const H: f64 = std::f64::consts::FRAC_1_SQRT_2;
    let lay = |j: &mut Job, setup: &str| {
        j.h.execute(&j.world, ActivateSetup::new(&j.world, Some(setup)).expect("activate"));
        let at = Location { pos: Point3::new(-40.0, 0.0, 10.0), rot: [0.0, H, 0.0, H] };
        let bar = StockShape::Cylinder { diameter: 20.0, height: 80.0 };
        j.h.execute(&j.world, SetStock::new(&j.world, bar, at).expect("stock"));
    };
    let long = |dy: f64, dz: f64| sized(80.0, dy, dz);

    // The block of Setup4 is lost over the low block of Setup3.
    for (what, dy, dz, held) in [("as high as the bar", 20.0, 20.0, 1), ("in the round over the low block", 8.0, 19.0, 0)] {
        let mut j = Job::new(long(20.0, 30.0));
        j.face("Setup1", "Face1", 28.0);
        j.own("Setup2", "Setup1", long(20.0, 20.0), 0.0);
        lay(&mut j, "Setup2");
        j.own("Setup3", "Setup2", long(20.0, 10.0), 0.0);
        j.own("Setup4", "Setup3", long(dy, dz), 0.0);
        j.copy("Setup5", "Setup2", StockSource::Own);
        j.drill("Setup5", "Drill5", 20.0);
        let lines = j.lines();
        assert_eq!(lines.len(), held, "{what}: {lines:?}");
        assert!(lines.iter().all(|l| l.contains(COPY) && l.contains("4.142 mm out from its round side")), "{what}: {lines:?}");
    }

    // The bar of Setup2 is the lower stock too (#9264): the shoulders of Setup3
    // are lost from its axis up, also those that are lower than its crown.
    for (what, dy, dz, held) in [
        ("as high as the crown", 20.0, 20.0, Some("4.142 mm out")),
        ("lower than the crown", 20.0, 18.0, Some("2.806 mm out")),
        ("in the round", 8.0, 19.0, None),
    ] {
        let mut j = Job::new(long(20.0, 30.0));
        j.face("Setup1", "Face1", 28.0);
        j.own("Setup2", "Setup1", long(20.0, 20.0), 0.0);
        lay(&mut j, "Setup2");
        j.own("Setup3", "Setup2", long(dy, dz), 0.0);
        j.copy("Setup4", "Setup2", StockSource::Own);
        j.drill("Setup4", "Drill4", 20.0);
        let lines = j.lines();
        assert_eq!(lines.len(), usize::from(held.is_some()), "{what}: {lines:?}");
        assert!(lines.iter().all(|l| l.contains(COPY) && held.is_some_and(|by| l.contains(by))), "{what}: {lines:?}");
    }

    // The block of Setup2 is lost beside the bar of Setup1.
    let mut j = Job::new(base());
    lay(&mut j, "Setup1");
    j.face("Setup1", "Face1", 18.0);
    j.own("Setup2", "Setup1", long(20.0, 20.0), 0.0);
    j.copy("Setup3", "Setup1", StockSource::Own);
    j.drill("Setup3", "Drill3", 20.0);
    let lines = j.lines();
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].contains(COPY), "{lines:?}");
}

/// A low block took the top away, Setup3 states it again, and Setup4 has the
/// unedited copy of the low block or of Setup1.
#[test]
fn a_top_that_a_low_block_took_away_is_compared_with_the_copy() {
    for (datum, held) in [("Setup2", 1), ("Setup1", 0)] {
        let mut j = Job::new(base());
        j.face("Setup1", "Face1", 28.0);
        j.own("Setup2", "Setup1", sized(40.0, 40.0, 10.0), 0.0);
        j.own("Setup3", "Setup2", base(), 0.0);
        j.copy("Setup4", datum, StockSource::Own);
        j.drill("Setup4", "Drill4", 10.0);
        let lines = j.lines();
        assert_eq!(lines.len(), held, "copy of {datum}: {lines:?}");
        assert!(lines.iter().all(|l| l.contains(COPY) && l.contains("20 mm")), "copy of {datum}: {lines:?}");
    }
}
