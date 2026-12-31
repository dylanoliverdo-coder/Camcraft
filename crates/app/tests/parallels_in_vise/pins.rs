//! The pins of #9461: the seat leaves a pair that stands right where it
//! stands, it refuses two pairs that would stand in one place, the word that
//! the part hangs never covers a pair in a jaw, and a pair wider than the
//! opening the seat closes to is made to fit it. The rework of #9461 adds
//! the soft-jaw case and the seat that refuses a pair moving onto a pair that
//! stands right, or onto a block.
//! Provenance: our own fixtures over plain vise practice.

use super::*;

use camcraft_app::accessory::jaw::JawSpec;
use camcraft_app::commands::{AccessoryPlacement, ConfirmHang, InsertAccessory, MoveFixture, SeatFixture, VisePlacement};
use camcraft_app::geometry::{Point3, quat_from_axis_angle};

/// The vise drops so the stock stands 2 mm over the pair that fills the gap
/// under it: a hold with a seat that must run, and jaws that touch the stock.
fn vise_two_mm_low(j: &mut Job, h: f64) {
    let v = j.pose(&j.vise);
    let down = Location { pos: Point3::new(v.pos.x, v.pos.y, v.pos.z - h - 2.0), rot: v.rot };
    j.h.execute(&j.world, MoveFixture::locating(&j.world, &j.vise, down).expect("the drop"));
}

/// One pair of that height, standing at `dy` across the jaws of the vise.
fn pair_at(j: &mut Job, dy: f64, thickness: f64, spacing: f64, height: f64) -> String {
    let par = Accessory::default_of("parallels")
        .expect("kind")
        .with_dim("height", height)
        .expect("dim")
        .with_dim("thickness", thickness)
        .expect("dim")
        .with_dim("spacing", spacing)
        .expect("dim")
        .with_dim("length", 60.0)
        .expect("dim");
    let v = j.pose(&j.vise);
    let at = Location { pos: Point3::new(v.pos.x, v.pos.y + dy, v.pos.z), rot: v.rot };
    let cmd = InsertAccessory::new(&j.world, &par, None, AccessoryPlacement::At(at)).expect("pair");
    let name = cmd.name().to_owned();
    j.h.execute(&j.world, cmd);
    name
}

/// The holds of one vise, in words.
fn holds(world: &World) -> Vec<String> {
    seat_check::findings(world)
        .into_iter()
        .filter(|f| f.level == Level::Hold)
        .map(|f| f.what)
        .collect()
}

/// Rows 1 and 2 of the change request (the BLOCKER): two pairs that stand
/// right each keep their place when the seat runs, the seat ends the hold on
/// both of them, and the drill still refuses at the pair.
#[test]
fn the_seat_leaves_two_correct_pairs_where_they_stand() {
    for off in [-18.5, 18.5] {
        let mut j = job(CENTRED, (60.0, 44.0), (0.0, 0.0), VisePlacement::FitStock);
        let h = j.params().jaw_height + ABOVE - TALL;
        vise_two_mm_low(&mut j, h);
        let first = pair_at(&mut j, -11.0, 4.0, 10.0, h);
        let second = pair_at(&mut j, 11.0, 4.0, 10.0, h);
        assert!(jaw_holds(&j.world).is_empty(), "rows 1 and 2, off {off}: a pair stands in a jaw already");
        let vise = j.vise.clone();
        j.h.execute(&j.world, SeatFixture::new(&j.world, &vise).expect("the two pairs seat"));
        let found = seat_check::findings(&j.world);
        assert!(found.is_empty(), "rows 1 and 2, off {off}: after the seat {:?}", found.iter().map(|f| &f.what).collect::<Vec<_>>());
        for (name, dy) in [(&first, -11.0), (&second, 11.0)] {
            let (v, at) = (j.pose(&vise), j.pose(name));
            assert!((at.pos.y - v.pos.y - dy).abs() < 1e-6, "rows 1 and 2, off {off}: {name} moved: {at:?}");
        }
        let why = j.through_hole((0.0, 0.0), off).expect_err("rows 1 and 2: the post went through with a pair at the hole");
        assert!(why.contains("strikes a fixture") && why.contains("Parallels"), "rows 1 and 2, off {off}: {why}");
    }
}

/// Row 3: one pair that stands right keeps its place.
#[test]
fn the_seat_leaves_one_correct_pair_where_it_stands() {
    let mut j = job(CENTRED, (60.0, 44.0), (0.0, 0.0), VisePlacement::FitStock);
    let h = j.params().jaw_height + ABOVE - TALL;
    vise_two_mm_low(&mut j, h);
    let pair = pair_at(&mut j, -10.0, 5.0, 10.0, h);
    assert!(jaw_holds(&j.world).is_empty(), "row 3: a pair stands in a jaw already");
    let vise = j.vise.clone();
    j.h.execute(&j.world, SeatFixture::new(&j.world, &vise).expect("the pair seats"));
    let found = seat_check::findings(&j.world);
    assert!(found.is_empty(), "row 3: after the seat {:?}", found.iter().map(|f| &f.what).collect::<Vec<_>>());
    let (v, at) = (j.pose(&vise), j.pose(&pair));
    assert!((at.pos.y - v.pos.y + 10.0).abs() < 1e-6, "row 3: the pair moved: {at:?}");
    let why = j.through_hole((0.0, 0.0), -17.5).expect_err("row 3: the post went through with a pair at the hole");
    assert!(why.contains("strikes a fixture") && why.contains("Parallels"), "row 3: {why}");
}

/// The row of the second review: two pairs that each stand 1 mm in a jaw
/// would both go to the middle, so the seat refuses by name and the post
/// stays held.
#[test]
fn the_seat_refuses_two_pairs_that_would_stand_in_one_place() {
    let mut j = job(CENTRED, (60.0, 44.0), (0.0, 0.0), VisePlacement::FitStock);
    let h = j.params().jaw_height + ABOVE - TALL;
    vise_two_mm_low(&mut j, h);
    let first = pair_at(&mut j, -14.0, 4.0, 10.0, h);
    let second = pair_at(&mut j, 14.0, 4.0, 10.0, h);
    let holds = holds(&j.world);
    assert_eq!(holds.len(), 1, "the refusal row: {holds:?}");
    assert!(
        holds[0].contains("in a jaw") && holds[0].contains(&first) && holds[0].contains(&second),
        "the refusal row: {}",
        holds[0]
    );
    let vise = j.vise.clone();
    let why = SeatFixture::new(&j.world, &vise)
        .err()
        .expect("the refusal row: the seat went through with two pairs in one place")
        .to_string();
    assert!(why.contains("one place"), "the refusal row: {why}");
    let post = j.through_hole((0.0, 0.0), 0.0).expect_err("the refusal row: the post went through with two pairs in a jaw");
    assert!(post.contains("in a jaw"), "the refusal row: {post}");
}

/// The first missing pin: the word that the part hangs never covers a pair
/// that stands in a jaw, whatever the gap under the part is.
#[test]
fn the_hang_word_does_not_cover_a_pair_in_a_jaw() {
    let mut j = job(CENTRED, (60.0, 44.0), (0.0, 0.0), VisePlacement::FitStock);
    let h = j.params().jaw_height + ABOVE - TALL;
    vise_two_mm_low(&mut j, h);
    // One bar deep in the jaw steel, one under the stock: the pair is held,
    // and the 2 mm gap under the stock is no word for it.
    let pair = pair_at(&mut j, -19.999, 4.0, 40.0, h);
    let holds = holds(&j.world);
    assert_eq!(holds.len(), 1, "the hang pin: {holds:?}");
    assert!(holds[0].contains("in a jaw") && holds[0].contains(&pair), "the hang pin: {}", holds[0]);
    assert!(
        seat_check::findings(&j.world).iter().all(|f| f.hang.is_none()),
        "the hang pin: a hang word stands on a pair in a jaw"
    );
    let vise = j.vise.clone();
    let why = ConfirmHang::new(&j.world, &vise)
        .err()
        .expect("the hang pin: the word covered a pair in a jaw")
        .to_string();
    assert!(why.contains("gap"), "the hang pin: {why}");
    let post = j.through_hole((0.0, 0.0), 0.0).expect_err("the hang pin: the post went through with a pair in a jaw");
    assert!(post.contains("in a jaw"), "the hang pin: {post}");
}

/// The second missing pin: a pair that is wider than the opening the seat
/// closes to is made to fit it, and the seat ends the hold.
#[test]
fn a_pair_wider_than_the_new_opening_is_made_to_fit() {
    let mut j = job(
        CENTRED,
        (60.0, 44.0),
        (0.0, 0.0),
        VisePlacement::At(Location { pos: Point3::new(0.0, 0.0, 0.0), ..Default::default() }),
    );
    // The vise stands wide: the jaws are 8 mm off the stock on each side.
    let h = j.params().jaw_height + ABOVE - TALL;
    let v = j.pose(&j.vise);
    let down = Location { pos: Point3::new(v.pos.x, v.pos.y, v.pos.z - h), rot: v.rot };
    j.h.execute(&j.world, MoveFixture::locating(&j.world, &j.vise, down).expect("the drop"));
    let pair = pair_at(&mut j, 0.0, 5.0, 40.0, h);
    let holds = holds(&j.world);
    assert_eq!(holds.len(), 1, "the wide pin: {holds:?}");
    assert!(holds[0].contains("off the stock"), "the wide pin: {}", holds[0]);
    let vise = j.vise.clone();
    j.h.execute(&j.world, SeatFixture::new(&j.world, &vise).expect("the wide pin: the pair does not seat"));
    let found = seat_check::findings(&j.world);
    assert!(found.is_empty(), "the wide pin: after the seat {:?}", found.iter().map(|f| &f.what).collect::<Vec<_>>());
    assert!((j.pose(&pair).pos.y - v.pos.y).abs() < 1e-6, "the wide pin: the pair left its middle");
}

/// The soft-jaw job of the rework: a self-centering vise with an 84 mm
/// opening, two soft jaws whose faces stand at ±22 (their steel between the
/// faces and the vise jaws at ±42), the 60 x 44 x 15 stock standing at z 10
/// on the table, and a pair of parallels at `dy`. It gives the job and the
/// pair's name.
fn soft_jaw_job(dy: f64) -> (Job, String) {
    let world = new_world();
    let mut h = History::default();
    let z = 10.0;
    let stock = Location { pos: Point3::new(0.0, 0.0, z), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 44.0, dz: 15.0 }, stock).expect("stock"));
    let p = vise::size(CENTRED).expect(CENTRED).half_open().with_opening(84.0);
    let cmd = InsertVise::new(&world, &p, None, VisePlacement::At(Location::default())).expect("vise");
    let vise = cmd.name().to_owned();
    h.execute(&world, cmd);
    // Each soft jaw stands with its frame at its clamping face and its body
    // behind it: the faces at ±22, the steel between the faces and the jaws.
    for (y, rot) in [(22.0, [0.0, 0.0, 0.0, 1.0]), (-22.0, quat_from_axis_angle(2, std::f64::consts::PI))] {
        let jaw = Accessory::SoftJaw { width: 100.0, height: 25.0, thickness: 20.0, spec: JawSpec::default() };
        let at = Location { pos: Point3::new(0.0, y, 0.0), rot };
        let cmd = InsertAccessory::new(&world, &jaw, None, AccessoryPlacement::At(at)).expect("soft jaw");
        h.execute(&world, cmd);
    }
    let par = Accessory::default_of("parallels")
        .expect("kind")
        .with_dim("height", 10.0)
        .expect("dim")
        .with_dim("thickness", 5.0)
        .expect("dim")
        .with_dim("spacing", 34.0)
        .expect("dim")
        .with_dim("length", 60.0)
        .expect("dim");
    let at = Location { pos: Point3::new(0.0, dy, 0.0), ..Default::default() };
    let cmd = InsertAccessory::new(&world, &par, None, AccessoryPlacement::At(at)).expect("pair");
    let name = cmd.name().to_owned();
    h.execute(&world, cmd);
    (Job { world, h, vise, top: z + TALL }, name)
}

/// The soft-jaw case of the rework: a pair whose middle stands past a vise
/// jaw face, behind soft jaws. The main branch refused it; the widened read
/// of #9447 let it post. The soft judge holds it and names the pair (#9461).
#[test]
fn a_pair_past_the_soft_jaws_is_held_and_named() {
    for dy in [-45.0, -63.999] {
        let (mut j, pair) = soft_jaw_job(dy);
        let holds = holds(&j.world);
        assert_eq!(holds.len(), 1, "the soft-jaw pin, dy {dy}: {holds:?}");
        // The nearer face is that of the soft jaw, and the text names it (#9470).
        assert!(holds[0].contains("in the soft jaw") && holds[0].contains(&pair), "the soft-jaw pin, dy {dy}: {}", holds[0]);
        let why = j.through_hole((0.0, 0.0), 15.5).expect_err("the soft-jaw pin: the post went through with the pair in a jaw");
        assert!(why.contains("in the soft jaw"), "the soft-jaw pin, dy {dy}: {why}");
    }
    // The same pair in the middle of the soft jaws carries the part: no finding.
    let (j, _) = soft_jaw_job(0.0);
    let found = seat_check::findings(&j.world);
    assert!(found.is_empty(), "the soft-jaw pin, dy 0: {:?}", found.iter().map(|f| &f.what).collect::<Vec<_>>());
}

/// The seat case of the rework: a pair that stands right and a pair that
/// stands in a jaw. The seat moves the pair out of the jaw onto the pair that
/// stands right: the two would stand in one place, so the seat refuses by
/// name and the post stays held (#9461).
#[test]
fn the_seat_refuses_a_pair_that_would_move_onto_a_pair_that_stands_right() {
    let mut j = job(CENTRED, (60.0, 44.0), (0.0, 0.0), VisePlacement::FitStock);
    let h = j.params().jaw_height + ABOVE - TALL;
    vise_two_mm_low(&mut j, h);
    pair_at(&mut j, 0.0, 4.0, 10.0, h);
    let mover = pair_at(&mut j, -18.0, 4.0, 10.0, h);
    let holds = holds(&j.world);
    assert_eq!(holds.len(), 1, "the onto pin: {holds:?}");
    assert!(holds[0].contains("in a jaw") && holds[0].contains(&mover), "the onto pin: {}", holds[0]);
    let vise = j.vise.clone();
    let why = SeatFixture::new(&j.world, &vise)
        .err()
        .expect("the onto pin: the seat went through with a pair moving onto a pair that stands right")
        .to_string();
    assert!(why.contains("one place"), "the onto pin: {why}");
    let post = j.through_hole((0.0, 0.0), 0.0).expect_err("the onto pin: the post went through with a pair in a jaw");
    assert!(post.contains("in a jaw"), "the onto pin: {post}");
}

/// The same case with a block under the stock: the refusal names the block as
/// a block, and names both pieces (#9461, the note on the word).
#[test]
fn the_seat_refuses_a_pair_that_would_move_onto_a_block() {
    let mut j = job(CENTRED, (60.0, 44.0), (0.0, 0.0), VisePlacement::FitStock);
    let h = j.params().jaw_height + ABOVE - TALL;
    vise_two_mm_low(&mut j, h);
    let v = j.pose(&j.vise);
    let blk = Accessory::Block { length: 60.0, width: 16.0, height: h };
    let cmd = InsertAccessory::new(&j.world, &blk, None, AccessoryPlacement::At(v)).expect("block");
    let block = cmd.name().to_owned();
    j.h.execute(&j.world, cmd);
    let mover = pair_at(&mut j, -18.0, 4.0, 10.0, h);
    let vise = j.vise.clone();
    let why = SeatFixture::new(&j.world, &vise)
        .err()
        .expect("the block pin: the seat went through with a pair moving onto a block")
        .to_string();
    assert!(
        why.contains("one place") && why.contains("block") && why.contains(&block) && why.contains(&mover),
        "the block pin: {why}"
    );
}