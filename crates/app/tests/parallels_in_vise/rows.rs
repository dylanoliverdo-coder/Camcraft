//! The rows of #9447 and #9461: a pair saved at the old place holds by name,
//! a new fit gives no finding, and the seat step moves the pair out of the
//! jaw. Provenance: our own fixtures over plain vise practice.

use super::*;

use camcraft_app::commands::{AccessoryPlacement, DeleteFixture, History, InsertAccessory, InsertVise, MoveFixture, SeatFixture, SetStock};
use camcraft_app::geometry::{Point3, quat_rotate_point};
use camcraft_app::stock::StockShape;
use camcraft_app::vise;
use camcraft_app::world::new_world;
use camcraft_app::{fixture, model, project};

/// #9447, the job of the issue: a pair saved at the old place and opened
/// from the saved text. `shift` 0.0 is the old place exactly (the middle of
/// the pair on the jaw face); +0.001 puts the middle one micron inside the
/// jaws (row R2 of the fix scope). It gives the job and the pair's name.
fn saved_pair_at_old_place(shift: f64) -> (Job, String) {
    let mut j = job(CENTRED, (60.0, 44.0), (0.0, 0.0), VisePlacement::FitStock);
    let right = j.fitted(5.0);
    let (old, def) = (old_place(&j), fixture::def_of(&j.world, &model::find_by_name(&j.world, &right).expect("pair")).expect("fixture"));
    let sizes = def.accessory.expect("parallels");
    j.h.execute(&j.world, DeleteFixture::new(&j.world, &right).expect("delete"));
    let at = Location { pos: Point3::new(old.pos.x, old.pos.y + shift, old.pos.z), rot: old.rot };
    let cmd = InsertAccessory::new(&j.world, &sizes, None, AccessoryPlacement::At(at)).expect("as it was saved");
    let pair = cmd.name().to_owned();
    j.h.execute(&j.world, cmd);
    let saved = project::save_text(&j.world).expect("save");
    let world = new_world();
    project::open(&world, &saved).expect("open");
    let j = Job { world, h: History::default(), vise: j.vise, top: j.top };
    let got = j.pose(&pair).pos;
    assert!((got.y - (old.pos.y + shift)).abs() < 1e-9, "the open keeps the saved place: {got:?}");
    (j, pair)
}

/// Row R1: the job of the issue holds, and the text names the pair.
#[test]
fn r1_a_saved_pair_at_the_jaw_face_holds_and_names_the_pair() {
    let (mut j, pair) = saved_pair_at_old_place(0.0);
    let why = j.through_hole((0.0, 0.0), 15.5).expect_err("R1: the post went through with the pair at the old place");
    assert!(why.contains("in a jaw") && why.contains(&pair), "R1: {why}");
}

/// Row R2: the pair whose middle reads as inside by a rounding holds too.
#[test]
fn r2_a_pair_one_micron_inside_is_held() {
    let (mut j, pair) = saved_pair_at_old_place(0.001);
    let why = j.through_hole((0.0, 0.0), 15.5).expect_err("R2: the post went through with the middle one micron inside the jaws");
    assert!(why.contains("in a jaw") && why.contains(&pair), "R2: {why}");
}

/// A self-centring vise at a free angle, its floor as deep as the fit gave
/// it, and the pair saved at the old place (row R4).
fn turned_job(turn: f64, mid: (f64, f64), shift: f64) -> Job {
    let mut seed = job(CENTRED, (60.0, 44.0), (0.0, 0.0), VisePlacement::FitStock);
    let fitted = seed.fitted(5.0);
    let deep = seed.pose(&seed.vise).pos.z;
    let def = fixture::def_of(&seed.world, &model::find_by_name(&seed.world, &fitted).expect("pair")).expect("fixture").accessory.expect("parallels");
    let world = new_world();
    let mut h = History::default();
    let stock = Location { pos: Point3::new(mid.0, mid.1, 0.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 44.0, dz: TALL }, stock).expect("stock"));
    let p = vise::size(CENTRED).expect(CENTRED).half_open().with_opening(44.0);
    let a = 0.5 * turn.to_radians();
    let rot = [0.0, 0.0, a.sin(), a.cos()];
    let cmd = InsertVise::new(&world, &p, None, VisePlacement::At(Location { pos: Point3::new(mid.0, mid.1, deep), rot })).expect("vise");
    let vise = cmd.name().to_owned();
    h.execute(&world, cmd);
    let d = quat_rotate_point(rot, Point3::new(0.0, -22.0 + shift, 0.0));
    let at = Location { pos: Point3::new(mid.0 + d.x, mid.1 + d.y, deep), rot };
    let cmd = InsertAccessory::new(&world, &def, None, AccessoryPlacement::At(at)).expect("as it was saved");
    h.execute(&world, cmd);
    Job { world, h, vise, top: TALL }
}

/// Row R4: the job of the issue in a vise at a free angle holds at every
/// place it was tried.
#[test]
fn r4_a_saved_pair_in_a_jaw_holds_at_a_free_angle() {
    for (turn, mid) in [(30.0, (0.0, 0.0)), (30.0, (10.0, -5.0)), (120.0, (0.0, 0.0)), (205.0, (-6.0, 8.0))] {
        let mut j = turned_job(turn, mid, 0.0);
        let why = j
            .through_hole(mid, 15.5)
            .err()
            .unwrap_or_else(|| panic!("R4, turned {turn}, at {mid:?}: the post went through with the pair in a jaw"));
        assert!(why.contains("in a jaw"), "R4, turned {turn}, at {mid:?}: {why}");
    }
}

/// Row R5: a new fit gives no finding, at each quarter turn and in both vise
/// styles.
#[test]
fn r5_a_new_fit_gives_no_finding() {
    for (size, turn) in [FIXED, CENTRED].into_iter().flat_map(|s| TURNS.map(|t| (s, t))) {
        let mut j = job(size, (60.0, 44.0), (0.0, 0.0), VisePlacement::FitStockTurned(turn));
        j.fitted(5.0);
        let found = seat_check::findings(&j.world);
        assert!(found.is_empty(), "R5, {size}, turned {turn}: {:?}", found.iter().map(|f| &f.what).collect::<Vec<_>>());
    }
}

/// Row R6: a pair 10 mm narrower than the opening, in the middle, is normal
/// shop practice and gives no finding.
#[test]
fn r6_a_narrow_pair_in_the_middle_gives_no_finding() {
    let mut j = job(CENTRED, (60.0, 44.0), (0.0, 0.0), VisePlacement::FitStock);
    // The same fit as #9429, by hand: the vise drops so the stock stands
    // ABOVE mm over the jaws, and a pair of that height fills the gap under
    // the stock. Here the pair is 10 mm narrower than the opening: its outer
    // faces stand 5 mm clear of each jaw face.
    let height = j.params().jaw_height + ABOVE - TALL;
    assert!(height > 0.0, "the fit needs a positive pair height");
    let v = j.pose(&j.vise);
    let down = Location { pos: Point3::new(v.pos.x, v.pos.y, v.pos.z - height), rot: v.rot };
    j.h.execute(&j.world, MoveFixture::locating(&j.world, &j.vise, down).expect("the drop"));
    let par = Accessory::default_of("parallels")
        .expect("kind")
        .with_dim("height", height)
        .expect("dim")
        .with_dim("thickness", 5.0)
        .expect("dim")
        .with_dim("spacing", 24.0)
        .expect("dim")
        .with_dim("length", 60.0)
        .expect("dim");
    let v = j.pose(&j.vise);
    let cmd = InsertAccessory::new(&j.world, &par, None, AccessoryPlacement::At(v)).expect("in the middle");
    j.h.execute(&j.world, cmd);
    let found = seat_check::findings(&j.world);
    assert!(found.is_empty(), "R6: {:?}", found.iter().map(|f| &f.what).collect::<Vec<_>>());
    j.through_hole((0.0, 0.0), 0.0).expect("R6: the post went through");
}

/// Row R7: a pair on the table beside a vise gives no new finding.
#[test]
fn r7_a_pair_on_the_table_beside_a_vise_gives_no_new_finding() {
    // A working setup: the stock in the vise with its own pair fitted (#9429),
    // and nothing found in it. The second pair stands on the table beside the
    // vise, past the span of the vise and the stock along the jaws.
    let mut j = job(CENTRED, (60.0, 44.0), (0.0, 0.0), VisePlacement::FitStock);
    j.fitted(5.0);
    let texts = |j: &Job| {
        let mut v: Vec<String> = seat_check::findings(&j.world).into_iter().map(|f| f.text()).collect();
        v.sort();
        v
    };
    let before = texts(&j);
    let (v, p) = (j.pose(&j.vise), j.params());
    let off = 0.5 * (p.width + 60.0) + 5.0;
    let d = quat_rotate_point(v.rot, Point3::new(off, 0.0, 0.0));
    let at = Location { pos: Point3::new(v.pos.x + d.x, v.pos.y + d.y, v.pos.z), rot: v.rot };
    // The 60 mm length is what the offset above clears: the pair stands past
    // 0.5 * (vise width + length), so the checks do not read it as in the vise.
    let par = Accessory::default_of("parallels")
        .expect("kind")
        .with_dim("length", 60.0)
        .expect("dim");
    let cmd = InsertAccessory::new(&j.world, &par, None, AccessoryPlacement::At(at)).expect("beside the vise");
    j.h.execute(&j.world, cmd);
    let after = texts(&j);
    assert_eq!(before, after, "R7: the pair beside the vise is a new finding");
    j.through_hole((0.0, 0.0), 0.0).expect("R7: the post went through");
}

/// Row R8: the seat step moves the pair out of the jaw, leaves no finding,
/// and one undo step takes it back.
#[test]
fn r8_the_seat_step_moves_the_pair_out_of_the_jaw() {
    for shift in [0.0, 0.001] {
        let (mut j, pair) = saved_pair_at_old_place(shift);
        let holds = jaw_holds(&j.world);
        assert_eq!(holds.len(), 1, "R8, shift {shift}: {holds:?}");
        let vise = j.vise.clone();
        j.h.execute(&j.world, SeatFixture::new(&j.world, &vise).expect("the finding seats"));
        let found = seat_check::findings(&j.world);
        assert!(found.is_empty(), "R8, shift {shift}: after the seat {:?}", found.iter().map(|f| &f.what).collect::<Vec<_>>());
        let (v, at) = (j.pose(&vise), j.pose(&pair));
        assert!((at.pos.x - v.pos.x).abs() < 1e-6 && (at.pos.y - v.pos.y).abs() < 1e-6, "R8, shift {shift}: the pair stands in the middle: {at:?}");
        assert!(j.h.undo(&j.world), "R8, shift {shift}: one undo step");
        assert_eq!(jaw_holds(&j.world).len(), 1, "R8, shift {shift}: the hold is back after the undo");
    }
}