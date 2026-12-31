//! #9445: a later setup in the same hold declares a stock of another size than the block that stands. The second block was left out, or
//! read at the declared size, and a drill went at rapid into it.
//! Provenance: our own synthetic fixtures, specced from the job of the issue and the rows of its fix scope.

use camcraft_app::commands::{ImportModel, SetStock};
use camcraft_app::operation::Tilt;
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;

use super::*;

/// The block of Setup1 is 100 x 40 x 30, and copy 3 of a folder along Y- stands on a block from about Y-60 to Y-20.
#[derive(Clone, Copy)]
struct Row {
    /// The own stock of Setup3.
    size: [f64; 3],
    y: f64,
    hop: f64,
    /// That stock is a model of a box.
    model: bool,
}

/// The stock of Setup3 is the block of Setup1.
const SAME: Row = Row { size: [100.0, 40.0, 30.0], y: -50.0, hop: 12.0, model: false };

fn block(size: [f64; 3]) -> StockShape {
    StockShape::Box { dx: size[0], dy: size[1], dz: size[2] }
}

fn stock_of(d: &mut Doc, setup: &str, shape: StockShape) {
    d.activate(setup);
    let w = &d.world;
    d.history.execute(w, SetStock::new(w, shape, Location::default()).expect("stock"));
}

/// The active setup has a model of the box `size` as its own stock. It stands where [`block`] stands.
fn model_of(d: &mut Doc, setup: &str, size: [f64; 3]) {
    let [x, y, z] = [size[0] * 0.5, size[1] * 0.5, size[2]];
    let w = &d.world;
    d.history.execute(w, ImportModel::from_mesh("blank", camcraft_app::geometry::cube(Point3::new(-x, -y, 0.0), Point3::new(x, y, z))));
    stock_of(d, setup, StockShape::FromModel { source: "blank".into() });
}

fn holes(d: &mut Doc, setup: &str, name: &str, y: f64, hop: f64) {
    d.activate(setup);
    let mut holes = drill(y, hop, 3.0);
    if let OpParams::Drill { top_z, bottom_z, .. } = &mut holes {
        *top_z = Height::fixed(12.0);
        // Over a stock of Z20 the R plane is up there too, so only the hop decides. It is 1 mm or less under a hop over the block.
        if hop > 20.0 {
            let r = hop.min(30.0).max(hop - 1.0);
            (*top_z, *bottom_z) = (Height::fixed(r), Some(Height::fixed(r - 4.0)));
        }
    }
    let w = &d.world;
    d.history.execute(w, CreateOperation::new(w, name, "Drill", SrcRef::Entity("part".into()), holes).expect("drill"));
}

fn folder_of(d: &mut Doc, name: &str, dir: [f64; 3], spacing: f64, count: u32) {
    let w = &d.world;
    let kind = PatternKind::Linear { dir, count, spacing };
    d.history.execute(w, CreatePatternFolder::new(w, &kind, Default::default(), &[name.to_owned()]).expect("folder"));
}

impl Row {
    /// "Slot2" is in Setup1 with the copies `on`, 20.001 apart, and "Drill1" is in Setup3.
    fn doc(self, on: &'static [u32]) -> Doc {
        self.doc_with(on, JOB.apart)
    }

    /// [`Self::doc`] with another pitch.
    fn doc_with(self, on: &'static [u32], apart: f64) -> Doc {
        let mut d = with_setup3(Source::NotPicked);
        if self.model {
            model_of(&mut d, "Setup3", self.size);
        } else {
            stock_of(&mut d, "Setup3", block(self.size));
        }
        Later { on, apart, ..JOB }.slot_in(&mut d, "Setup1");
        holes(&mut d, "Setup3", "Drill1", self.y, self.hop);
        ["Slot2", "Drill1"].into_iter().for_each(|name| d.generate(name));
        d
    }
}

/// Is the hop a hit, and does the post hold it for that?
fn held(d: &Doc) -> bool {
    assert!(d.fresh("Drill1"));
    let hit = is_hit(d);
    match post(d) {
        Ok(()) => assert!(!hit, "a hit posts"),
        Err(why) => assert!(hit && why.contains("Drill1"), "{why}"),
    }
    hit
}

/// The rows of the issue (S1, S2), and a narrower (S4) and a lower one (S5).
#[test]
fn a_stock_of_another_size_does_not_hide_the_second_block() {
    let of = |size| Row { size, ..SAME };
    let rows = [
        ("the same", SAME),
        ("1 mm wider", of([100.0, 41.0, 30.0])),
        ("20 mm wider", of([100.0, 60.0, 30.0])),
        ("39 mm wider", of([100.0, 79.0, 30.0])),
        ("narrower", Row { y: -58.0, ..of([100.0, 20.0, 30.0]) }),
        ("lower", Row { hop: 22.0, ..of([100.0, 40.0, 20.0]) }),
        ("lower, with a low hop", of([100.0, 40.0, 20.0])),
    ];
    for (what, row) in rows {
        assert!(held(&row.doc(&[1, 3])), "{what}");
    }
}

/// Over the block that stands, and beside it, the hop is clear.
#[test]
fn a_hop_that_clears_the_standing_block_posts() {
    for size in [[100.0, 60.0, 30.0], [100.0, 40.0, 20.0], [100.0, 20.0, 30.0]] {
        assert!(!held(&Row { size, hop: 31.0, ..SAME }.doc(&[1, 3])), "{size:?}: over it");
        assert!(!held(&Row { size, y: -80.0, ..SAME }.doc(&[1, 3])), "{size:?}: past it");
    }
}

/// "Drill1" in a folder of its own, with no other folder (S3). An operation in Setup1 is ahead of it.
#[test]
fn a_copy_of_the_drill_itself_shows_the_block() {
    for (dy, dz, hop) in [(40.0, 30.0, 12.0), (60.0, 30.0, 12.0), (40.0, 20.0, 22.0)] {
        let mut d = with_setup3(Source::NotPicked);
        stock_of(&mut d, "Setup3", block([100.0, dy, dz]));
        holes(&mut d, "Setup1", "Ahead", 0.0, 31.0);
        holes(&mut d, "Setup3", "Drill1", -50.0, hop);
        folder_of(&mut d, "Drill1", [0.0, -1.0, 0.0], 40.002, 2);
        ["Ahead", "Drill1"].into_iter().for_each(|name| d.generate(name));
        assert!(held(&d), "{dy} x {dz}");
    }
}

/// #9402: a pitch in inches is the width of the block that stands (40 mm), rounded, and the own stock is wider. Copy 3 of another folder
/// has a block of its own, and so has copy 2 of the drill itself. The second pitch of a row is short by more than the rounding: one plate.
#[test]
fn a_rounded_pitch_is_two_of_the_blocks_that_stand() {
    for (inches, two) in [(0.787, true), (0.7865, false)] {
        let d = Row { size: [100.0, 60.0, 30.0], ..SAME }.doc_with(&[1, 3], inches * 25.4);
        assert_eq!(held(&d), two, "copy 3 of another folder, {inches} in");
    }
    for (inches, two) in [(1.5748, true), (1.57, false)] {
        let mut d = with_setup3(Source::NotPicked);
        stock_of(&mut d, "Setup3", block([100.0, 60.0, 30.0]));
        holes(&mut d, "Setup1", "Ahead", 0.0, 31.0);
        holes(&mut d, "Setup3", "Drill1", -50.0, 12.0);
        folder_of(&mut d, "Drill1", [0.0, -1.0, 0.0], inches * 25.4, 2);
        ["Ahead", "Drill1"].into_iter().for_each(|name| d.generate(name));
        assert_eq!(held(&d), two, "copy 2 of the drill, {inches} in");
    }
}

/// The folder goes along X, and the stock is declared longer (S6).
#[test]
fn a_longer_stock_does_not_hide_the_block_beside_it() {
    for dx in [100.0, 150.0] {
        let mut d = with_setup3(Source::NotPicked);
        stock_of(&mut d, "Setup3", block([dx, 40.0, 30.0]));
        holes(&mut d, "Setup1", "Ahead", 0.0, 31.0);
        folder_of(&mut d, "Ahead", [1.0, 0.0, 0.0], 100.002, 2);
        d.activate("Setup3");
        let mut two = drill(0.0, 12.0, 3.0);
        if let OpParams::Drill { top_z, holes, .. } = &mut two {
            *top_z = Height::fixed(12.0);
            holes.iter_mut().zip([85.0, 115.0]).for_each(|(hole, x)| hole.xy = Point2::new(x, 0.0));
        }
        let w = &d.world;
        d.history.execute(w, CreateOperation::new(w, "Drill1", "Drill", SrcRef::Entity("part".into()), two).expect("drill"));
        ["Ahead", "Drill1"].into_iter().for_each(|name| d.generate(name));
        assert!(held(&d), "{dx}");
    }
}

/// Copies 1 and 2 are on the first block by each of the sizes (S8).
#[test]
fn copies_on_the_first_block_change_nothing_with_another_size() {
    for size in [[100.0, 60.0, 30.0], [100.0, 40.0, 20.0], [100.0, 30.0, 30.0]] {
        let mut d = Row { size, hop: 31.0, ..SAME }.doc(&[1]);
        assert!(!held(&d), "{size:?}: only copy 1");
        switch_of(&mut d, "Slot2", 2, true);
        assert!(d.fresh("Drill1"), "{size:?}: copy 2 is on the first block");
        d.generate("Slot2");
        d.generate("Drill1");
        assert!(!held(&d), "{size:?}: copies 1 and 2");
        switch_of(&mut d, "Slot2", 3, true);
        assert!(!d.fresh("Drill1"), "{size:?}: copy 3 has a block of its own");
    }
}

/// The program starts in Setup3 (S9), or Setup3 is in a different hold (S10): its own stock is the block that stands.
#[test]
fn a_setup_whose_own_stock_is_the_block_is_read_as_before() {
    for turned in [false, true] {
        let mut d = with_setup3(Source::NotPicked);
        if turned {
            let w = &d.world;
            d.history.execute(w, AlignPartToSetup::angles(w, "Setup3", [180.0, 0.0, 0.0]).expect("over"));
            if effective(w, "Setup3") != Some(StockSource::Own) {
                d.history.execute(w, SetSetupStockSource::new(w, "Setup3", StockSource::Own).expect("own stock"));
            }
            holes(&mut d, "Setup1", "Ahead", 0.0, 31.0);
            d.generate("Ahead");
        }
        stock_of(&mut d, "Setup3", block([100.0, 60.0, 30.0]));
        JOB.slot_in(&mut d, "Setup3");
        holes(&mut d, "Setup3", "Drill1", -50.0, 12.0);
        d.generate("Slot2");
        d.generate("Drill1");
        assert!(!is_hit(&d), "turned: {turned}");
    }
}

/// Another block in Setup1 is another verdict in Setup3 (S11).
#[test]
fn an_edit_of_the_standing_block_makes_the_drill_out_of_date() {
    let mut d = Row { size: [100.0, 60.0, 30.0], ..SAME }.doc(&[1, 3]);
    assert!(held(&d));
    stock_of(&mut d, "Setup1", block([100.0, 60.0, 30.0]));
    assert!(!d.fresh("Drill1"));
    ["Slot2", "Drill1"].into_iter().for_each(|name| d.generate(name));
    assert!(!is_hit(&d), "the two blocks are one of 60 mm");
}

/// The same places, and only the top of the block in Setup1 is another one: the hop at Z31 is then in the second block.
#[test]
fn a_higher_standing_block_makes_the_drill_out_of_date() {
    let mut d = Row { size: [100.0, 40.0, 20.0], hop: 31.0, ..SAME }.doc(&[1, 3]);
    assert!(!held(&d));
    stock_of(&mut d, "Setup1", block([100.0, 40.0, 40.0]));
    assert!(!d.fresh("Drill1"));
    d.generate("Drill1");
    assert!(is_hit(&d));
}

/// Setup4 takes what Setup3 leaves, so the clip is one setup further back. A round bar is no box: no shift is proved by it.
#[test]
fn the_block_is_found_through_a_carry_and_for_a_bar() {
    let mut d = with_setup3(Source::NotPicked);
    stock_of(&mut d, "Setup3", block([100.0, 60.0, 30.0]));
    let w = &d.world;
    d.history.execute(w, CreateSetup::new(w, Some("Setup4"), Some("Setup3")).expect("Setup4"));
    if effective(w, "Setup4") != Some(StockSource::FromPrevious) {
        d.history.execute(w, SetSetupStockSource::new(w, "Setup4", StockSource::FromPrevious).expect("carried"));
    }
    JOB.slot_in(&mut d, "Setup1");
    holes(&mut d, "Setup3", "Ahead", 0.0, 31.0);
    holes(&mut d, "Setup4", "Drill1", -50.0, 12.0);
    ["Slot2", "Ahead", "Drill1"].into_iter().for_each(|name| d.generate(name));
    assert!(held(&d), "through Setup4");

    let mut d = with_setup3(Source::NotPicked);
    stock_of(&mut d, "Setup1", StockShape::Cylinder { diameter: 40.0, height: 30.0 });
    stock_of(&mut d, "Setup3", block([60.0, 60.0, 30.0]));
    holes(&mut d, "Setup1", "Ahead", 0.0, 31.0);
    folder_of(&mut d, "Ahead", [0.0, -1.0, 0.0], 40.002, 2);
    holes(&mut d, "Setup3", "Drill1", -40.0, 12.0);
    ["Ahead", "Drill1"].into_iter().for_each(|name| d.generate(name));
    assert!(held(&d), "a bar");
}

/// A Face at the first place only, and then a drill with a copy on the second block (S7). The plan of that copy has its whole block: it
/// read air over the part that the declared stock put on the first one.
#[test]
fn the_plan_of_a_copy_has_its_whole_block() {
    for dy in [40.0, 60.0] {
        let mut d = with_setup3(Source::NotPicked);
        stock_of(&mut d, "Setup3", block([100.0, dy, 30.0]));
        holes(&mut d, "Setup1", "Ahead", 0.0, 31.0);
        d.activate("Setup3");
        let mut face = seed_params(OpType::Face.ordinal());
        if let OpParams::Face { clearance_z, cut_z, top_z, stepdown, stepover, .. } = &mut face {
            (*clearance_z, *cut_z, *top_z) = (Height::fixed(55.0), Height::fixed(10.0), Some(Height::fixed(30.0)));
            (*stepdown, *stepover) = (Some(4.0), 2.4);
        }
        let w = &d.world;
        d.history.execute(w, CreateOperation::new(w, "Face", "Mill", SrcRef::Stock, face).expect("face"));
        holes(&mut d, "Setup3", "Drill1", -10.0, 12.0);
        folder_of(&mut d, "Drill1", [0.0, -1.0, 0.0], 40.002, 2);
        ["Ahead", "Face"].into_iter().for_each(|name| d.generate(name));
        let why = GenerateOperation::new(&d.world, "Drill1").err().map(|e| format!("{e:?}"));
        assert!(why.as_ref().is_some_and(|why| why.contains("below the stock top")), "{dy}: {why:?}");
    }
}

/// The own stock is narrower than the step to copy 2, and the block that stands is not: there is one block, and no more of it at copy 2.
#[test]
fn a_copy_on_the_standing_block_shows_no_more_of_it() {
    let row = Row { size: [100.0, 20.0, 20.0], y: -37.0, hop: 22.0, ..SAME };
    assert!(!held(&row.doc(&[1, 2])), "nothing stands at Y-37");
    assert!(held(&Row { y: -50.0, ..row }.doc(&[1, 3])), "copy 3 has a block of its own");
}

/// The own stock is a model that is all inside the block of Setup1. A clip to it leaves the model, but nothing clips the second block.
#[test]
fn a_model_inside_the_block_does_not_hide_the_second_block() {
    for (size, y, hop) in [([100.0, 40.0, 20.0], -50.0, 22.0), ([100.0, 40.0, 25.0], -50.0, 27.0), ([100.0, 20.0, 26.0], -58.0, 12.0)] {
        let row = Row { size, y, hop, model: true };
        assert!(held(&row.doc(&[1, 3])), "{size:?}: in the second block");
        // A model has a mesh allowance, so a feed from exactly the top of the block is in reach of it.
        assert!(!held(&Row { hop: 31.2, ..row }.doc(&[1, 3])), "{size:?}: over it");
        assert!(!held(&Row { y: -80.0, ..row }.doc(&[1, 3])), "{size:?}: past it");
        assert!(!held(&row.doc(&[1])), "{size:?}: no second block");
    }
}

/// A contour in Setup3, round a coupon in the second block, goes straight down from Z30 to Z27 with a tool that does not cut at its
/// centre (#9347, #9367). Its rapids are over the block, so only that feed can hold it.
#[test]
fn a_plunge_into_the_standing_block_is_held_with_another_size() {
    for (size, model) in [([100.0, 40.0, 30.0], false), ([100.0, 60.0, 30.0], false), ([100.0, 40.0, 20.0], false), ([100.0, 20.0, 30.0], false), ([100.0, 40.0, 20.0], true)] {
        for (on, stands) in [(&[1, 3][..], true), (&[1], false)] {
            let mut d = with_setup3(Source::NotPicked);
            if model {
                model_of(&mut d, "Setup3", size);
            } else {
                stock_of(&mut d, "Setup3", block(size));
            }
            Later { on, ..JOB }.slot_in(&mut d, "Setup1");
            d.activate("Setup3");
            let w = &d.world;
            let mill = Tool { center_cutting: false, flute_len: 20.0, shank_d: 6.0, holder_d: 20.0, ..catalog_tool("EM-0600-4FL") };
            d.history.execute(w, AddTool::new(w, "Flat", mill).expect("tool"));
            // The seed contour goes down 7.058 under the middle of the coupon: at Y-54.
            let part = camcraft_app::geometry::cube(Point3::new(-10.0, -51.942, 24.0), Point3::new(10.0, -41.942, 30.0));
            d.history.execute(w, ImportModel::from_mesh("coupon", part));
            let mut p = seed_params(OpType::Contour.ordinal());
            if let OpParams::Contour { top_z, bottom_z, retract_z, clearance_z, stepdown, entry, .. } = &mut p {
                (*top_z, *bottom_z, *stepdown) = (Height::fixed(30.0), Height::fixed(27.0), 3.0);
                (*retract_z, *clearance_z) = (Height::fixed(40.0), Height::fixed(55.0));
                *entry = camcraft_app::machining3d::Entry3D::Plunge;
            }
            d.history.execute(w, CreateOperation::new(w, "Drill1", "Flat", SrcRef::Entity("coupon".into()), p).expect("contour"));
            ["Slot2", "Drill1"].into_iter().for_each(|name| d.generate(name));
            let path = model::toolpath_of(&d.world, &model::find_by_name(&d.world, "Drill1").expect("op")).expect("path");
            assert_eq!(path.warnings.iter().any(|w| matches!(w, Warning::CenterCutPlunge { .. })), stands, "{size:?}, model {model}, copies {on:?}: {:?}", path.warnings);
            assert_eq!(post(&d).is_err(), stands, "{size:?}, model {model}, copies {on:?}");
        }
    }
}

/// The tool looks along Y, so the second block is over the first one along it, from 20 to 60. The own stock is 10 mm lower: only the
/// holder of the disc is in the block that stands.
#[test]
fn a_tilted_tool_reads_the_standing_block_in_its_plane() {
    let lean = Tilt { basis_version: 1, a_deg: 90.0, b_deg: 0.0, origin: [0.0; 3] };
    for (on, hop, hit) in [(&[1, 3][..], 25.0, true), (&[1, 3], 65.0, false), (&[1], 25.0, false)] {
        let mut d = with_setup3(Source::NotPicked);
        stock_of(&mut d, "Setup3", block([100.0, 40.0, 20.0]));
        Later { on, ..JOB }.slot_in(&mut d, "Setup1");
        d.activate("Setup3");
        let mut disc = super::super::super::super::super::super::declared_over_9073::disc_at(0.0, lean.frame().expect("frame").to_local(Point3::new(0.0, 0.0, 38.0)).y);
        if let OpParams::Circular { tilt, clearance_z, retract_z, top_z, bottom_z, .. } = &mut disc {
            (*tilt, *clearance_z, *retract_z) = (Some(lean), Height::fixed(80.0), Some(Height::fixed(hop)));
            (*top_z, *bottom_z) = (Height::fixed(hop - 1.0), Height::fixed(hop - 4.0));
        }
        let w = &d.world;
        d.history.execute(w, CreateOperation::new(w, "Drill1", "Short", SrcRef::Entity("part".into()), disc).expect("disc"));
        ["Slot2", "Drill1"].into_iter().for_each(|name| d.generate(name));
        assert_eq!(is_hit(&d), hit, "copies {on:?}, hop {hop}");
    }
}

/// #9342: a feed of the holder at a copy, into the block that stands. The own stock is lower or narrower, so the holder is clear of that
/// one. Only copy 2 is on, and its block is at the place where the path was planned: no law of the first place has read it.
#[test]
fn a_feed_at_a_copy_reads_the_standing_block() {
    let feed_to = |size, to: f64, ahead: bool| {
        let mut d = with_setup3(Source::NotPicked);
        stock_of(&mut d, "Setup3", block(size));
        if ahead {
            holes(&mut d, "Setup1", "Ahead", 0.0, 31.0);
        }
        d.activate("Setup3");
        let mut run = super::super::super::super::super::super::declared_over_9073::channel();
        if let OpParams::Slot { a, b, width, top_z, bottom_z, .. } = &mut run {
            (*a, *b, *width) = (Point2::new(0.0, 45.0), Point2::new(0.0, to), 6.0);
            (*top_z, *bottom_z) = (Height::fixed(11.0), Height::fixed(8.0));
        }
        let w = &d.world;
        d.history.execute(w, CreateOperation::new(w, "Drill1", "Short", SrcRef::Entity("part".into()), run).expect("run"));
        folder_of(&mut d, "Drill1", [0.0, -1.0, 0.0], 80.0, 2);
        switch_of(&mut d, "Drill1", 1, false);
        ["Ahead", "Drill1"].into_iter().skip(usize::from(!ahead)).for_each(|name| d.generate(name));
        let id = model::find_by_name(&d.world, "Drill1").expect("op");
        let tp = model::toolpath_of(&d.world, &id).expect("path");
        let fed = tp.warnings.iter().any(|w| matches!(w, Warning::ShankHit { at, .. } if tp.path.moves[*at].kind != MoveKind::Rapid));
        assert_eq!(fed, !tp.warnings.is_empty(), "{:?}", tp.warnings);
        match post(&d) {
            Ok(()) => assert!(!fed, "a hit posts"),
            Err(why) => assert!(fed && why.contains("copy 2 of the pattern folder: the shank or the holder"), "{why}"),
        }
        fed
    };
    for size in [[100.0, 40.0, 20.0], [100.0, 20.0, 30.0]] {
        assert!(feed_to(size, 27.0, true), "{size:?}: 3 mm in the block that stands");
        assert!(!feed_to(size, 31.0, true), "{size:?}: 1 mm in front of it");
        assert!(!feed_to(size, 27.0, false), "{size:?}: no operation ahead, so only the own stock stands");
    }
}
