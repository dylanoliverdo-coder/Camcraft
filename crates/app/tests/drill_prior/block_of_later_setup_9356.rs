//! #9356: a block that only a pattern folder of a later setup shows. That setup carries the stock on, so the block stands from the
//! start of the program. It was read as air: a drill of the first setup went at rapid into it, and the program posted.
//! Provenance: our own synthetic fixtures, specced from the job of the issue.

use camcraft_app::commands::{CreateSetup, SetSetupStockSource};
use camcraft_app::setup_stock::{StockSource, effective, effective_stock_aabb, stored};

use super::*;

#[path = "own_stock_same_hold_9431.rs"]
mod own_stock_same_hold;

/// "Drill1" in Setup1, and "Slot2" in a folder of its own in the setup `last`, with 3 copies. The block is 100 x 40 x 30.
#[derive(Clone, Copy)]
struct Later {
    /// Setup2 takes the stock of Setup1, and Setup3 the one of Setup2.
    last: &'static str,
    /// The turn of the part from Setup1 to `last`, about X, Y and Z.
    turn: [f64; 3],
    /// `last` has a stock of its own.
    own: bool,
    /// The folder of "Slot2", in the frame of `last`.
    dir: [f64; 3],
    apart: f64,
    on: &'static [u32],
    /// The holes of the drill in no folder, at Z12. The first block ends at Y-20.
    y: f64,
}

/// Copy 3 has a block from about Y-60 to Y-20, as Setup1 sees it.
const JOB: Later = Later { last: "Setup2", turn: [0.0; 3], own: false, dir: [0.0, -1.0, 0.0], apart: 20.001, on: &[1, 3], y: -32.0 };

/// The turns, each with the way of the folder that is Y- in Setup1.
const TURNS: [(&str, [f64; 3], [f64; 3]); 5] = [
    ("not turned", [0.0; 3], [0.0, -1.0, 0.0]),
    ("turned over about X", [180.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
    ("turned over about Y", [0.0, 180.0, 0.0], [0.0, -1.0, 0.0]),
    ("a quarter turn about Z", [0.0, 0.0, 90.0], [1.0, 0.0, 0.0]),
    ("on its end", [0.0, 90.0, 0.0], [0.0, -1.0, 0.0]),
];

/// The folder goes along Z of Setup1.
const ON_ITS_SIDE: (&str, [f64; 3], [f64; 3]) = ("on its side", [90.0, 0.0, 0.0], [0.0, 1.0, 0.0]);

fn drill_tool(d: &mut Doc) {
    let tool = Tool { diameter: 6.0, flute_len: 8.0, shank_d: 6.0, shank_len: 4.0, holder_d: 14.0, holder_len: 25.0, ..catalog_tool("DR-0600") };
    let w = &d.world;
    d.history.execute(w, AddTool::new(w, "Drill", tool).expect("tool"));
}

fn drill_at(d: &mut Doc, y: f64) {
    let mut holes = drill(y, 12.0, 3.0);
    if let OpParams::Drill { top_z, .. } = &mut holes {
        *top_z = Height::fixed(12.0);
    }
    let w = &d.world;
    d.history.execute(w, CreateOperation::new(w, "Drill1", "Drill", SrcRef::Entity("part".into()), holes).expect("drill"));
}

impl Later {
    /// The setup `last`, with "Slot2".
    fn slot2(&self, d: &mut Doc) {
        let w = &d.world;
        if self.last == "Setup3" {
            d.history.execute(w, CreateSetup::new(w, Some("Setup3"), Some("Setup2")).expect("Setup3"));
        }
        if self.turn != [0.0; 3] {
            d.history.execute(w, AlignPartToSetup::angles(w, self.last, self.turn).expect("turn"));
        }
        let from = if self.own { StockSource::Own } else { StockSource::FromPrevious };
        if effective(&d.world, self.last) != Some(from) {
            d.history.execute(w, SetSetupStockSource::new(w, self.last, from).expect("stock"));
        }
        self.slot_in(d, self.last);
    }

    /// "Slot2" along the long side of the block, 20 wide and 4 deep, with its folder.
    fn slot_in(&self, d: &mut Doc, setup: &str) {
        d.activate(setup);
        let b = effective_stock_aabb(&d.world, Some(setup)).expect("the block");
        let (x, y, top) = (0.5 * (b.min.x + b.max.x), 0.5 * (b.min.y + b.max.y), b.max.z);
        let mut slot = super::super::super::super::declared_over_9073::channel();
        if let OpParams::Slot { a, b: to, width, clearance_z, top_z, bottom_z, .. } = &mut slot {
            let (dx, dy) = if b.max.x - b.min.x >= b.max.y - b.min.y { (0.5 * (b.max.x - b.min.x) - 5.0, 0.0) } else { (0.0, 0.5 * (b.max.y - b.min.y) - 5.0) };
            (*a, *to, *width) = (Point2::new(x - dx, y - dy), Point2::new(x + dx, y + dy), 20.0);
            (*clearance_z, *top_z, *bottom_z) = (Height::fixed(top + 25.0), Height::fixed(top), Height::fixed(top - 4.0));
        }
        let w = &d.world;
        d.history.execute(w, CreateOperation::new(w, "Slot2", "Mill", SrcRef::Stock, slot).expect("slot"));
        let kind = PatternKind::Linear { dir: self.dir, count: 3, spacing: self.apart };
        d.history.execute(w, CreatePatternFolder::new(w, &kind, Default::default(), &["Slot2".to_owned()]).expect("folder"));
        (1..=3).filter(|n| !self.on.contains(n)).for_each(|n| switch_of(d, "Slot2", n, false));
    }

    /// The document. "Drill1" was generated after the folder, and "Slot2" has no path.
    fn doc(self) -> Doc {
        let mut d = Doc::new(30.0, None);
        d.activate("Setup1");
        drill_tool(&mut d);
        drill_at(&mut d, self.y);
        self.slot2(&mut d);
        d.generate("Drill1");
        d
    }
}

fn is_hit(d: &Doc) -> bool {
    let path = model::toolpath_of(&d.world, &model::find_by_name(&d.world, "Drill1").expect("op")).expect("path");
    path.warnings.iter().any(|w| matches!(w, Warning::ShankHit { .. } | Warning::RapidInStock { .. }))
}

fn post(d: &Doc) -> Result<(), String> {
    posting::post_setup_unwritten(&d.world).map(|_| ()).map_err(|e| format!("{e:?}"))
}

/// The job of the issue. The path of the drill is current, and the post names it.
#[test]
fn a_hop_into_a_block_that_only_a_later_setup_shows_is_held() {
    for last in ["Setup2", "Setup3"] {
        let mut d = Later { last, ..JOB }.doc();
        assert!(is_hit(&d), "{last}");
        d.generate("Slot2");
        assert!(d.fresh("Drill1") && d.fresh("Slot2"), "{last}");
        let why = post(&d).expect_err(last);
        assert!(why.contains("Drill1") && (why.contains("shank/holder") || why.contains("travels through stock")), "{last}: {why}");
        // The control: only the first block, and the same program posts.
        let mut d = Later { last, on: &[1], ..JOB }.doc();
        assert!(!is_hit(&d), "{last}, only copy 1");
        d.generate("Slot2");
        post(&d).unwrap_or_else(|e| panic!("{last}, only copy 1: {e}"));
    }
}

/// The place goes back through each turn of the carry. The other way along the folder is the other side of the first block.
#[test]
fn a_block_of_a_later_setup_is_read_through_its_turns() {
    for last in ["Setup2", "Setup3"] {
        for (what, turn, dir) in TURNS {
            let job = Later { last, turn, dir, ..JOB };
            assert!(is_hit(&job.doc()), "{last}, {what}");
            assert!(!is_hit(&Later { dir: dir.map(|v| -v), ..job }.doc()), "{last}, {what}: the block is on the other side");
            assert!(!is_hit(&Later { on: &[1], ..job }.doc()), "{last}, {what}: only copy 1");
        }
    }
}

/// Setup2 is turned over and Setup3 is turned back. Setup3 has the hold of Setup1, and no stock source is picked for it: it takes what
/// Setup2 leaves. One step from Setup1 to Setup3 reads as a clip, and the stock goes there through the two turns.
#[test]
fn a_block_goes_back_through_two_turns() {
    for (dir, hit) in [([0.0, -1.0, 0.0], true), ([0.0, 1.0, 0.0], false)] {
        let mut d = Doc::new(30.0, None);
        d.activate("Setup1");
        drill_tool(&mut d);
        drill_at(&mut d, JOB.y);
        let w = &d.world;
        d.history.execute(w, AlignPartToSetup::angles(w, "Setup2", [180.0, 0.0, 0.0]).expect("over"));
        d.history.execute(w, CreateSetup::new(w, Some("Setup3"), Some("Setup2")).expect("Setup3"));
        d.history.execute(w, AlignPartToSetup::angles(w, "Setup3", [0.0; 3]).expect("back"));
        assert_eq!(stored(w, "Setup3"), None, "no source is picked");
        assert_eq!(effective(w, "Setup3"), Some(StockSource::FromPrevious));
        Later { dir, ..JOB }.slot_in(&mut d, "Setup3");
        d.generate("Drill1");
        assert_eq!(is_hit(&d), hit, "{dir:?}");
    }
}

/// Setup2 has a stock of its own, the same block in the same hold. The sim carries the stock from Setup1 into Setup3 in one step.
#[test]
fn a_setup_with_the_same_block_on_the_way_does_not_hide_the_block() {
    let mut d = Doc::new(30.0, None);
    d.activate("Setup1");
    drill_tool(&mut d);
    drill_at(&mut d, JOB.y);
    if effective(&d.world, "Setup2") != Some(StockSource::Own) {
        let w = &d.world;
        d.history.execute(w, SetSetupStockSource::new(w, "Setup2", StockSource::Own).expect("own stock"));
    }
    Later { last: "Setup3", ..JOB }.slot2(&mut d);
    assert_eq!(effective(&d.world, "Setup2"), Some(StockSource::Own));
    d.generate("Drill1");
    assert!(is_hit(&d));
}

/// In a different hold, so it is a new block. In the same hold nothing moves (#9431, `own_stock_same_hold`).
#[test]
fn a_later_setup_with_a_stock_of_its_own_shows_no_block() {
    for (what, turn, dir) in TURNS.into_iter().filter(|(_, turn, _)| *turn != [0.0; 3]) {
        let mut d = Later { turn, dir, own: true, on: &[1, 2], ..JOB }.doc();
        assert!(!is_hit(&d), "{what}");
        switch_of(&mut d, "Slot2", 3, true);
        assert!(d.fresh("Drill1"), "{what}: a block of another stock");
    }
}

/// A shift that is shorter than the block along each axis is on the first block. The last row goes 20 along Z of Setup1, of 30.
#[test]
fn a_later_setup_on_the_first_block_makes_no_operation_stale() {
    for (what, turn, dir) in TURNS.into_iter().chain([ON_ITS_SIDE]) {
        let mut d = Later { turn, dir, apart: 10.0, on: &[1], ..JOB }.doc();
        assert!(!is_hit(&d) && d.fresh("Drill1"), "{what}");
        [2, 3].into_iter().for_each(|n| switch_of(&mut d, "Slot2", n, true));
        assert!(d.fresh("Drill1"), "{what}: each copy is on the first block");
        d.generate("Drill1");
        assert!(!is_hit(&d), "{what}");
    }
}

/// In the last row copy 2 is 20 along Z of Setup1 and copy 3 is 40. The block is 30 high.
#[test]
fn a_copy_of_a_later_setup_that_is_switched_on_makes_the_drill_stale() {
    for (what, turn, dir) in TURNS.into_iter().chain([ON_ITS_SIDE]) {
        let mut d = Later { turn, dir, on: &[1, 2], ..JOB }.doc();
        assert!(d.fresh("Drill1") && !is_hit(&d), "{what}");
        switch_of(&mut d, "Slot2", 3, true);
        assert!(!d.fresh("Drill1"), "{what}: a block more stands there");
        assert!(post(&d).is_err(), "{what}: the old path is held");
        switch_of(&mut d, "Slot2", 3, false);
        assert!(d.fresh("Drill1"), "{what}: the block is gone again");
    }
}

/// #9402: two pitches in inches are the width of the block (40 mm) or its height (30 mm), rounded. So copy 3 has a block of its own, along
/// each of the two. The second pitch of a row is short by more than the rounding: one plate.
#[test]
fn a_rounded_pitch_of_a_later_setup_is_two_blocks_along_the_width_and_along_the_height() {
    for (rows, block, plate) in [(&TURNS[..], 0.787, 0.7865), (&[ON_ITS_SIDE][..], 0.5905, 0.59)] {
        for (what, turn, dir) in rows.iter().copied() {
            for (inches, two) in [(block, true), (plate, false)] {
                let mut d = Later { turn, dir, apart: inches * 25.4, on: &[1, 2], ..JOB }.doc();
                assert!(d.fresh("Drill1") && !is_hit(&d), "{what}, {inches} in");
                switch_of(&mut d, "Slot2", 3, true);
                assert_eq!(d.fresh("Drill1"), !two, "{what}, {inches} in: does copy 3 show a block");
                d.generate("Drill1");
                // A block along the height stands over the first one, and not beside it, where the drill hops.
                assert_eq!(is_hit(&d), two && turn != ON_ITS_SIDE.1, "{what}, {inches} in");
            }
        }
    }
}

/// Copy 2 of the drill stands on the two blocks, and the Face cut the first one only. This is the reader of the stock inside the edge.
#[test]
fn a_copy_inside_the_edge_reads_the_block_of_a_later_setup() {
    for (what, turn, dir) in TURNS {
        let mut d = Between { faced: true, ..Between::on("Setup1", &[1], &[1, 2]) }.run().0;
        let w = &d.world;
        let key = folder_of_member(w, "Slot").expect("a folder").0;
        d.history.execute(w, camcraft_app::commands::DeletePatternFolder::new(w, &key).expect("no folder"));
        Later { turn, dir, on: &[1], ..JOB }.slot2(&mut d);
        d.generate("Slot");
        d.generate("Drill1");
        let digest = |d: &Doc| camcraft_app::rest::prior_digest(&d.world, "Drill1", Some("Setup1")).expect("a Face is ahead");
        let before = digest(&d);
        switch_of(&mut d, "Slot2", 2, true);
        assert_eq!(digest(&d), before, "{what}: copy 2 is on the first block");
        switch_of(&mut d, "Slot2", 3, true);
        assert_ne!(digest(&d), before, "{what}: copy 3 has a block of its own");
        let why = GenerateOperation::new(&d.world, "Drill1").map(|_| ()).expect_err(what).to_string();
        assert!(why.contains("copy 2 of pattern folder") && why.contains("uncut stock"), "{what}: {why}");
    }
}
