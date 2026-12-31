//! #9342: the shank and the holder on a feed at a copy of a pattern folder. The first place is off the block, so the path is clear there.
//! At a copy the same feed can take the holder into stock, and that holds the post.
//! Provenance: our own synthetic fixtures; the rows are those of the issue thread.

use camcraft_app::commands::{CreatePatternFolder, SetPatternInstanceEnabled};
use camcraft_app::pattern_folder::folder_of_member;
use camcraft_app::schema::{PatternKind, PatternOrder};

use super::*;

const BACK: [f64; 3] = [0.0, -1.0, 0.0];

/// The block of 100 x 40 x 30, its front at Y20 and its top at Z30, in Setup1 or carried into Setup2.
fn block_in(setup: &str) -> Doc {
    let mut d = Doc::new(30.0, None);
    d.activate(setup);
    let w = &d.world;
    let plain = Tool { flute_len: 4.0, shank_d: 6.0, shank_len: 60.0, ..catalog_tool("EM-0600-4FL") };
    d.history.execute(w, AddTool::new(w, "Plain", plain).expect("tool"));
    d
}

fn slot((ax, ay): (f64, f64), (bx, by): (f64, f64), width: f64, (top, bottom): (f64, f64)) -> OpParams {
    let mut p = super::super::declared_over_9073::channel();
    if let OpParams::Slot { a, b, width: w, top_z, bottom_z, .. } = &mut p {
        (*a, *b, *w) = (Point2::new(ax, ay), Point2::new(bx, by), width);
        (*top_z, *bottom_z) = (Height::fixed(top), Height::fixed(bottom));
    }
    p
}

/// One feed along Y at Z8 from Y `from` to Y `to`. The holder of "Short" is 20 wide and starts at Z20, so it is 10 mm ahead of the axis.
fn run(from: f64, to: f64) -> OpParams {
    let mut p = slot((0.0, from), (0.0, to), 6.0, (11.0, 8.0));
    if let OpParams::Slot { stepdown, .. } = &mut p {
        *stepdown = 4.0;
    }
    p
}

/// A cut from Z30 to Z10 along X, `width` wide about Y `y`.
fn room(y: f64, width: f64) -> OpParams {
    slot((-45.0, y), (45.0, y), width, (30.0, 10.0))
}

fn put_in_folder(d: &mut Doc, members: &[&str], (count, spacing): (u32, f64), order: PatternOrder, off: &[u32]) {
    let w = &d.world;
    let names: Vec<String> = members.iter().map(|m| (*m).to_owned()).collect();
    d.history.execute(w, CreatePatternFolder::new(w, &PatternKind::Linear { dir: BACK, count, spacing }, order, &names).expect("folder"));
    let key = folder_of_member(w, members[0]).expect("a folder").0;
    for n in off {
        d.history.execute(w, SetPatternInstanceEnabled::new(w, &key, *n, false).expect("copy"));
    }
    members.iter().for_each(|m| d.generate(m));
}

/// `None`: "Op" has no finding and the program posts. Else each finding is the shank or the holder on a feed, and this is the refusal.
fn held(d: &Doc) -> Option<String> {
    let tp = model::toolpath_of(&d.world, &model::find_by_name(&d.world, "Op").expect("op")).expect("path");
    let posted = posting::post_setup_unwritten(&d.world).map(|_| ()).map_err(|e| format!("{e:?}"));
    if tp.warnings.is_empty() {
        assert_eq!(posted, Ok(()));
        return None;
    }
    let feed = |w: &Warning| matches!(w, Warning::ShankHit { at, .. } if tp.path.moves[*at].kind != MoveKind::Rapid);
    // The note that the cut is deeper than the flutes (#9285) comes first and explains such a finding. It never stands alone.
    let explained = usize::from(matches!(tp.warnings[0], Warning::FluteShort { .. }));
    let found = &tp.warnings[explained..];
    assert!(!found.is_empty() && found.iter().all(feed), "{:?}", tp.warnings);
    Some(posted.expect_err("a named holder holds the post"))
}

fn names_copy(d: &Doc, n: u32, what: &str) {
    let refusal = held(d).unwrap_or_else(|| panic!("{what}: posts"));
    assert!(refusal.contains(&format!("copy {n} of the pattern folder: the shank or the holder")), "{what}: {refusal}");
}

/// The source of a path with a low rapid: on the Stock it has no outline, and each such rapid is named for its cutter.
fn part() -> SrcRef {
    SrcRef::Entity("part".into())
}

fn alone(setup: &str, tool: &str, op: OpParams) -> Doc {
    let mut d = block_in(setup);
    d.add("Op", tool, if tool == "Short" { part() } else { SrcRef::Stock }, op);
    d
}

fn job(setup: &str, tool: &str, op: OpParams, by: (u32, f64), off: &[u32]) -> Doc {
    let mut d = alone(setup, tool, op);
    put_in_folder(&mut d, &["Op"], by, PatternOrder::ByTool, off);
    d
}

/// Copy 2 feeds from Y45 to Y27: the holder ends 3 mm in the block and the cutter stays 4 mm in front of it.
#[test]
fn a_holder_that_feeds_into_the_block_at_a_copy_is_held() {
    for setup in ["Setup1", "Setup2"] {
        assert!(held(&alone(setup, "Short", run(45.0, 27.0))).is_some(), "{setup}: in no folder");
        names_copy(&job(setup, "Short", run(105.0, 87.0), (2, 60.0), &[]), 2, setup);
        names_copy(&job(setup, "Short", run(105.0, 87.0), (2, 60.0), &[1]), 2, "only copy 2 on");
        names_copy(&job(setup, "Short", run(105.0, 87.0), (3, 30.0), &[]), 3, "copy 3 is the first one in the block");
        assert_eq!(held(&job(setup, "Short", run(105.0, 87.0), (2, 60.0), &[2])), None, "{setup}: only copy 1 on");
        assert_eq!(held(&job(setup, "Short", run(105.0, 91.0), (2, 60.0), &[])), None, "{setup}: 1 mm in front of the block");
    }
}

/// "Op" is in no folder. Copy 2 of the slot ahead stands on a block of its own, from Y-120 to Y-80. The feed ends with the holder 3 mm in it.
#[test]
fn a_feed_in_no_folder_into_a_block_that_another_folder_shows_is_held() {
    for setup in ["Setup1", "Setup2"] {
        let at = |to: f64, off: &[u32]| {
            let mut d = block_in(setup);
            d.add("Other", "Mill", SrcRef::Stock, room(0.0, 14.0));
            put_in_folder(&mut d, &["Other"], (2, 100.0), PatternOrder::ByTool, off);
            d.add("Op", "Short", part(), run(-50.0, to));
            held(&d)
        };
        let refusal = at(-73.0, &[]).unwrap_or_else(|| panic!("{setup}: posts"));
        assert!(refusal.contains("a copy of another pattern folder shows a block here: the shank or the holder"), "{setup}: {refusal}");
        assert_eq!(at(-69.0, &[]), None, "{setup}: 1 mm in front of that block");
        assert_eq!(at(-73.0, &[2]), None, "{setup}: that block is not there");
    }
}

/// The disc of the issue: arcs, and the last circle of a pass starts and ends at one point.
#[test]
fn a_holder_on_an_arc_at_a_copy_is_held() {
    // The path has a radius of 3, so the holder ends 13 mm from the middle.
    let at = |y: f64| held(&job("Setup1", "Short", disc_at(0.0, y + 60.0), (2, 60.0), &[]));
    assert_eq!(at(34.0), None, "1 mm in front of the block");
    let mut d = block_in("Setup1");
    d.add("Op", "Short", part(), disc_at(0.0, 92.0));
    put_in_folder(&mut d, &["Op"], (2, 60.0), PatternOrder::ByTool, &[]);
    let tp = model::toolpath_of(&d.world, &model::find_by_name(&d.world, "Op").expect("op")).expect("path");
    let feeds = tp.warnings.iter().filter(|w| matches!(w, Warning::ShankHit { at, .. } if tp.path.moves[*at].kind != MoveKind::Rapid)).count();
    assert!(feeds > 0 && posting::post_setup_unwritten(&d.world).is_err(), "1 mm in the block: {:?}", tp.warnings);
}

/// The block is turned by 45 degrees in Setup2. At copy 2 the holder is 0.3 mm in it on the arc, and each rapid is clear.
#[test]
fn a_holder_in_a_turned_block_at_a_copy_is_held() {
    let at = |spacing: f64| {
        let mut d = block_in("Setup1");
        d.activate("Setup2");
        let w = &d.world;
        d.history.execute(w, AlignPartToSetup::angles(w, "Setup2", [0.0, 0.0, 45.0]).expect("turned"));
        d.add("Op", "Short", SrcRef::Entity("part".into()), disc_at(0.0, 70.0));
        put_in_folder(&mut d, &["Op"], (2, spacing), PatternOrder::ByTool, &[]);
        held(&d)
    };
    assert!(at(25.0).is_some_and(|e| e.contains("copy 2 of the pattern folder")), "0.3 mm in the block");
    assert_eq!(at(22.0), None, "clear of it");
}

/// A shank as wide as the cutter: law (c4). The flutes are 4 long.
#[test]
fn a_plain_shank_under_the_top_at_a_copy_is_held() {
    for setup in ["Setup1", "Setup2"] {
        for round in [true, false] {
            let op = |y: f64, deep: f64| {
                let mut p = if round { disc_at(0.0, y) } else { slot((-10.0, y), (10.0, y), 8.0, (30.0, 30.0 - deep)) };
                if let OpParams::Circular { top_z, bottom_z, retract_z, stepdown, .. } = &mut p {
                    (*top_z, *bottom_z, *retract_z, *stepdown) = (Height::fixed(30.0), Height::fixed(30.0 - deep), Some(Height::fixed(40.0)), deep);
                }
                if let OpParams::Slot { stepdown, retract_z, .. } = &mut p {
                    (*stepdown, *retract_z) = (deep, Some(Height::fixed(40.0)));
                }
                p
            };
            let what = format!("{setup}, round {round}");
            assert!(held(&alone(setup, "Plain", op(5.0, 8.0))).is_some(), "{what}: in no folder");
            names_copy(&job(setup, "Plain", op(80.0, 8.0), (2, 75.0), &[]), 2, &what);
            assert_eq!(held(&job(setup, "Plain", op(80.0, 8.0), (2, 10.0), &[])), None, "{what}: copy 2 is off the block");
            assert_eq!(held(&job(setup, "Plain", op(80.0, 3.0), (2, 75.0), &[])), None, "{what}: less deep than the flutes");
        }
    }
}

/// The room for the holder is cut ahead at copy 2: by itself, or in the folder. At the place of copy 1 only, it is no room.
#[test]
fn a_copy_where_the_room_is_cut_ahead_posts() {
    for (y, stands) in [(20.0, false), (80.0, true)] {
        let mut d = block_in("Setup1");
        d.add("Room", "Mill", SrcRef::Stock, room(y, 26.0));
        d.add("Op", "Short", part(), run(105.0, 87.0));
        put_in_folder(&mut d, &["Op"], (2, 60.0), PatternOrder::ByTool, &[]);
        // The folder shows a block more, so the path of the room is out of date too (#9280).
        ["Room", "Op"].into_iter().for_each(|name| d.generate(name));
        assert_eq!(held(&d).is_some(), stands, "the room at Y{y}");
    }
    for order in [PatternOrder::ByTool, PatternOrder::ByPart] {
        let mut d = block_in("Setup1");
        d.add("Room", "Mill", SrcRef::Stock, room(80.0, 26.0));
        d.add("Op", "Short", part(), run(105.0, 87.0));
        put_in_folder(&mut d, &["Room", "Op"], (2, 60.0), order, &[]);
        assert_eq!(held(&d), None, "in one folder, {order:?}");
    }
}

/// The path cuts the room for its holder itself: 54 wide over the whole block, in levels of 4, down to Z8.
#[test]
fn a_path_that_cuts_its_own_room_at_a_copy_posts() {
    let own = slot((-60.0, 80.0), (60.0, 80.0), 54.0, (30.0, 8.0));
    for by in [(2, 80.0), (2, 200.0)] {
        assert_eq!(held(&job("Setup1", "Short", own.clone(), by, &[])), None, "{by:?}");
    }
}

/// Two blocks with a gap of 10. The path goes along the gap, with its holder 5 mm over the edge of each block. By part, copy 1 runs
/// before the edge of the second block is cut. By tool, that edge is cut, but what the folder cuts at a neighbour copy counts as
/// standing: a limit on the safe side.
#[test]
fn a_neighbour_block_that_is_not_cut_yet_is_named_at_copy_1() {
    for order in [PatternOrder::ByPart, PatternOrder::ByTool] {
        let mut d = block_in("Setup1");
        for (name, y) in [("Front", 19.0), ("Back", -19.0)] {
            d.add(name, "Mill", SrcRef::Stock, slot((-60.0, y), (60.0, y), 14.0, (30.0, 10.0)));
        }
        d.add("Op", "Short", part(), slot((-70.0, -25.0), (0.0, -25.0), 6.0, (11.0, 8.0)));
        put_in_folder(&mut d, &["Front", "Back", "Op"], (2, 50.0), order, &[]);
        names_copy(&d, 1, &format!("the edge of block 2, {order:?}"));
    }
}

/// An operation with an index of A0 B0 is upright, and the post writes it at each copy.
#[test]
fn a_feed_with_an_index_of_zero_degrees_is_read_too() {
    let mut p = run(105.0, 87.0);
    if let OpParams::Slot { tilt, .. } = &mut p {
        *tilt = Some(Tilt { basis_version: 1, a_deg: 0.0, b_deg: 0.0, origin: [0.0; 3] });
    }
    names_copy(&job("Setup1", "Short", p, (2, 60.0), &[]), 2, "A0 B0");
}

/// Copies 2 and 3 have the same block round them, so a scan of the one can answer for the other. The room is cut at copy 2 only.
#[test]
fn a_copy_with_the_same_neighbours_but_no_room_is_held() {
    for (rooms, first) in [(&[][..], Some(2)), (&[20.0], Some(3)), (&[20.0, -80.0], None)] {
        let mut d = block_in("Setup1");
        let names = ["Room1", "Room2"];
        names.iter().zip(rooms).for_each(|(name, y)| d.add(name, "Mill", SrcRef::Stock, room(*y, 26.0)));
        d.add("Op", "Short", part(), run(145.0, 127.0));
        put_in_folder(&mut d, &["Op"], (3, 100.0), PatternOrder::ByTool, &[]);
        names[..rooms.len()].iter().chain(&["Op"]).for_each(|name| d.generate(name));
        match first {
            Some(n) => names_copy(&d, n, &format!("rooms {rooms:?}")),
            None => assert_eq!(held(&d), None, "a room at each"),
        }
    }
}

/// More than 256 copies are not read one by one: a holder under the top proves nothing, and one over it is clear.
#[test]
fn more_than_256_copies_hold_only_a_stack_under_the_top() {
    // From the top of the block, 16 deep: each rapid is over it, so the feeds alone are in question.
    let mut high = slot((0.0, 105.0), (0.0, 91.0), 6.0, (30.0, 14.0));
    if let OpParams::Slot { stepdown, .. } = &mut high {
        *stepdown = 16.0;
    }
    let at = |tool: &str| held(&job("Setup1", tool, high.clone(), (257, 0.01), &[]));
    assert!(at("Short").expect("held").contains("cannot be read"));
    assert_eq!(at("Mill"), None, "its flutes are 30 long");
}
