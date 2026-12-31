//! #9434: a pattern folder repeats the path at each copy. With less than the cutter between two copies, each copy cut the wall of
//! the next part, and the program posted. The post now holds it and names the copy that cuts and the part that is hit.
//!
//! Gate map (#9434): covers app::operation (copy_parts), app::posting (posting_pattern).
//! Provenance: our own synthetic jobs, from the sizes of the issue.

use camcraft_app::commands::SetPatternInstanceEnabled;
use camcraft_app::machining2d::{ContourFinish, Lead, Side};
use camcraft_app::operation::{FeatureSel, GeoSel};
use camcraft_app::schema::PatternOrder;

use super::pocket_support::height_field;
use super::*;

#[path = "rounded_pitch_9871.rs"]
mod rounded_pitch;

fn row(count: u32, spacing: f64) -> PatternKind {
    PatternKind::Linear { dir: [1.0, 0.0, 0.0], count, spacing }
}

/// One pass round the outside of the part, from `top` to `bottom`.
fn round(tool: &str, (top, bottom): (f64, f64), finish: Option<ContourFinish>) -> Op {
    let mut p = seed_params(OpType::Contour.ordinal());
    if let OpParams::Contour { stock_to_leave, clearance_z, retract_z, top_z, bottom_z, stepdown, side, lead, entry, finish: f, .. } = &mut p {
        (*stock_to_leave, *stepdown, *side, *lead, *entry, *f) = (0.0, 2.0, Side::Outside, Lead::None, Entry3D::Plunge, finish);
        (*clearance_z, *retract_z, *top_z, *bottom_z) = (Height::fixed(35.0), Height::fixed(top + 2.0), Height::fixed(top), Height::fixed(bottom));
    }
    op(tool, p)
}

/// The job in a folder of `kind`; it posts without the folder.
fn in_folder(b: Block, part: Mesh, o: &Op, kind: &PatternKind, order: PatternOrder) -> (World, History) {
    let (w, mut h) = world(b, part);
    add(&w, &mut h, OP, o).expect("the path");
    post(&w).expect("the job without a folder posts");
    folder(&w, &mut h, kind, &[OP]);
    change(&w, OP, |d| d.order_mode = order);
    generate(&w, &mut h, OP).expect("the path in the folder");
    (w, h)
}

/// The refusal has both copies, the folder and the depth of the cut: the least way out of the metal, which is no more than `deep`
/// (in solid metal that is the radius of the cutter).
fn held(w: &World, cuts: u32, hit: u32, deep: f64) {
    let why = post(w).expect_err("held");
    let line = format!("{OP} copy {cuts} (Pattern1): the tool goes ");
    let rest = why.split(&line).nth(1).unwrap_or_else(|| panic!("copy {cuts}: {why}"));
    assert!(rest.contains(&format!("mm or more into the part 'part' at copy {hit}")), "{why}");
    let said: f64 = rest.split(' ').next().and_then(|v| v.parse().ok()).expect("a depth");
    assert!(said <= deep + 0.011 && said > 0.7 * deep, "{said} of {deep}: {why}");
}

/// The refusal in one plate: copy 2 is in metal of the drawn part that is not there at copy 1.
fn held_in_plate(w: &World, what: &str) {
    let why = post(w).err().unwrap_or_else(|| panic!("{what}: posted"));
    assert!(why.contains(&format!("{OP} copy 2 (Pattern1): the tool cuts metal of the part 'part' at copy 1")), "{what}: {why}");
    assert!(why.contains("that is not there at copy 1 - make the spacing that of the model"), "{what}: {why}");
}

/// The plate of the smallest job: 80 x 40, with a boss of 20 x 20 x 2 in the middle.
fn bossed() -> Mesh {
    height_field(&[-40.0, -10.0, 10.0, 40.0], &[-20.0, -10.0, 10.0, 20.0], |i, j| if (i, j) == (1, 1) { 10.0 } else { 8.0 })
}

const WIDE: Block = Block { long: 80.0, at: 0.0, top: 10.0 };

#[test]
fn a_copy_nearer_than_the_cutter_is_held_and_one_cutter_of_gap_posts() {
    let o = round("EM-1000-4FL", (10.0, 8.0), None);
    for order in [PatternOrder::ByTool, PatternOrder::ByPart] {
        let (w, _) = in_folder(WIDE, bossed(), &o, &row(2, 26.0), order);
        // 4 mm into the wall, 2 mm under the top of the boss.
        held_in_plate(&w, "spacing 26");
        let (w, _) = in_folder(WIDE, bossed(), &o, &row(2, 30.0), order);
        post(&w).expect("the gap is the cutter");
    }
}

/// Outlines of 56 x 36 from one block, with a mill of 16.
fn outlines(spacing: f64, finish: Option<ContourFinish>, count: u32) -> (World, History) {
    let part = camcraft_app::geometry::cube(Point3::new(-28.0, -18.0, 0.0), Point3::new(28.0, 18.0, 6.0));
    let mut o = round("EM-1000-4FL", (6.0, 0.0), finish);
    o.tool = Tool { diameter: 16.0, shank_d: 16.0, holder_d: 40.0, ..o.tool };
    let long = 80.0 + spacing * f64::from(count - 1);
    in_folder(Block { long, at: 0.5 * (long - 80.0), top: 6.0 }, part, &o, &row(count, spacing), PatternOrder::ByTool)
}

#[test]
fn outlines_from_one_block_are_held_where_the_gap_is_less_than_the_cutter() {
    // A gap of 14: each copy cuts 2 mm off the part beside it, and each of the two is named.
    let (w, _) = outlines(70.0, None, 2);
    held(&w, 2, 1, 2.0);
    held(&w, 1, 2, 2.0);
    let (w, _) = outlines(72.0, None, 2);
    post(&w).expect("the gap is the cutter");
}

#[test]
fn a_roughing_pass_that_stands_off_by_the_finish_allowance_is_read_too() {
    let finish = Some(ContourFinish { allowance: 0.2, passes: 1, spring_passes: 0 });
    let (w, _) = outlines(72.0, finish, 2);
    held(&w, 2, 1, 0.2);
    let (w, _) = outlines(72.5, finish, 2);
    post(&w).expect("room for the roughing pass");
}

#[test]
fn a_copy_that_is_off_cuts_nothing_and_is_not_hit() {
    let (w, mut h) = outlines(70.0, None, 3);
    held(&w, 3, 2, 2.0);
    h.execute(&w, SetPatternInstanceEnabled::new(&w, "Pattern1", 2, false).expect("copy 2 off"));
    generate(&w, &mut h, OP).expect("again");
    post(&w).expect("copies 1 and 3 have 84 mm between them");
}

/// The slot runs out of the part on its right side only: copy 2 cuts nothing of the first part.
#[test]
fn the_first_copy_that_cuts_into_the_second_part_is_held() {
    let part = height_field(&[-20.0, 0.0, 20.0], &[-20.0, -6.0, 6.0, 20.0], |i, j| if (i, j) == (1, 1) { 16.0 } else { TOP });
    let mut o = mill(OpType::Slot, TOP, 16.0, false);
    if let OpParams::Slot { a, b, .. } = &mut o.p {
        (*a, *b) = (Point2::new(8.0, 0.0), Point2::new(24.0, 0.0));
    }
    let block = Block { long: 100.0, at: 22.0, top: TOP };
    let (w, _) = in_folder(block, part.clone(), &o, &row(2, 44.0), PatternOrder::ByTool);
    held(&w, 1, 2, 2.0);
    assert!(!post(&w).expect_err("held").contains("copy 2 (Pattern1): the tool goes"), "copy 2 cuts in its own part only");
    let (w, _) = in_folder(block, part, &o, &row(2, 50.0), PatternOrder::ByTool);
    post(&w).expect("the slot ends before the second part");
}

/// One plate with a row of rooms: the folder repeats a feature and not a part.
#[test]
fn a_row_of_rooms_in_one_plate_posts_where_the_model_has_each_room() {
    let plate = |rooms: &'static [usize]| {
        height_field(&[-20.0, -10.0, 10.0, 50.0, 70.0, 80.0], &[-20.0, -10.0, 10.0, 20.0], move |i, j| {
            if j == 1 && rooms.contains(&i) { 16.0 } else { TOP }
        })
    };
    let o = mill(OpType::Circular, TOP, 16.0, false);
    let (w, _) = in_folder(PLATE, plate(&[1, 3]), &o, &ROW, PatternOrder::ByTool);
    post(&w).expect("each room is in the model");
    // The model shows solid metal where copy 2 cuts.
    let (w, _) = in_folder(PLATE, plate(&[1]), &o, &ROW, PatternOrder::ByTool);
    held_in_plate(&w, "no second room");
}

/// A chamfer round the outside of the edge at Z10.
fn chamfer(wide: f64) -> Op {
    let mut p = seed_params(OpType::Chamfer2D.ordinal());
    if let OpParams::Chamfer2D { width, angle_deg, top_z, clearance_z, retract_z, side, .. } = &mut p {
        (*width, *angle_deg, *side) = (wide, 45.0, Side::Outside);
        (*top_z, *clearance_z, *retract_z) = (Height::fixed(10.0), Height::fixed(35.0), Some(Height::fixed(12.0)));
    }
    op("CM-0600-90", p)
}

/// The top face of the boss about X0.
fn first_boss(w: &World) -> SrcRef {
    let part = model::find_by_name(w, "part").expect("part");
    let f = model::features_of(w, &part).expect("features");
    let on = |v: u32| f.verts[v as usize];
    let mut tops = f.faces.iter().filter(|a| a.loops.iter().flat_map(|l| &l.verts).all(|v| (on(*v)[2] - 10.0).abs() < 1e-9 && on(*v)[0].abs() < 10.01));
    let id = tops.next().expect("the top of the first boss").id;
    SrcRef::Selection(vec![GeoSel { entity: "part".into(), feature: FeatureSel::Face(id) }])
}

/// A chamfer round the first boss of one plate: `count` bosses of 20 x 20 at `pitch`, and a folder with a spacing of its own.
fn bosses(count: u32, pitch: f64, wide: f64, spacing: f64) -> World {
    let end = pitch * f64::from(count - 1);
    let walls = (0..count).map(f64::from).flat_map(|k| [pitch * k - 10.0, pitch * k + 10.0]);
    let xs: Vec<f64> = std::iter::once(-20.0).chain(walls).chain([end + 20.0]).collect();
    let plate = height_field(&xs, &[-20.0, -10.0, 10.0, 20.0], |i, j| if i % 2 == 1 && j == 1 { 10.0 } else { 6.0 });
    let (w, mut h) = world(Block { long: end + 80.0, at: 0.5 * end, top: 10.0 }, plate);
    let o = Op { src: first_boss(&w), ..chamfer(wide) };
    add(&w, &mut h, OP, &o).expect("the path");
    post(&w).expect("the job without a folder posts");
    folder(&w, &mut h, &row(count, spacing), &[OP]);
    generate(&w, &mut h, OP).expect("the path in the folder");
    w
}

/// A chamfer goes into the model by design, at each boss. A copy beside its boss is held, also where it goes no deeper than copy 1.
#[test]
fn a_chamfer_beside_the_boss_of_its_copy_is_held() {
    for wide in [0.5, 1.0, 2.0] {
        for spacing in [35.0, 39.4, 39.8, 40.02, 40.05, 40.2, 40.6, 41.2, 42.0, 45.0, 50.0, 55.0] {
            held_in_plate(&bosses(2, 40.0, wide, spacing), &format!("width {wide}, spacing {spacing}"));
        }
    }
}

#[test]
fn a_chamfer_on_each_boss_posts_at_the_pitch_of_the_model() {
    for wide in [0.5, 1.0, 2.0] {
        for pitch in [33.3, 37.7, 40.0, 41.1, 47.123, 53.9] {
            post(&bosses(3, pitch, wide, pitch)).unwrap_or_else(|e| panic!("width {wide}, pitch {pitch}: {e}"));
        }
    }
}

/// The edges of all bosses in one path: a copy then also runs over the bosses after its own.
#[test]
fn a_path_round_all_bosses_posts_at_the_pitch_and_is_held_beside_it() {
    let plate = || height_field(&[-20.0, -10.0, 10.0, 30.0, 50.0, 60.0], &[-20.0, -10.0, 10.0, 20.0], |i, j| if i % 2 == 1 && j == 1 { 10.0 } else { 6.0 });
    let block = Block { long: 160.0, at: 40.0, top: 10.0 };
    let make = |spacing| in_folder(block, plate(), &chamfer(1.0), &row(2, spacing), PatternOrder::ByTool).0;
    post(&make(40.0)).expect("the pitch of the model");
    post(&make(40.2)).expect_err("0.2 mm beside it");
}

/// Each of 40 copies goes into the plate by design.
#[test]
fn a_row_of_40_chamfered_bosses_posts() {
    let w = bosses(40, 40.0, 1.0, 40.0);
    let start = std::time::Instant::now();
    post(&w).expect("each boss is in the model");
    println!("one post of 40 copies: {:?}", start.elapsed());
}

/// The second part is a body of its own. It is the part of copy 2 only if it stands exactly there; a different part is not to be cut.
#[test]
fn a_different_part_where_the_copy_lands_is_not_cut_and_an_equal_one_is_chamfered() {
    let body = |x: f64, y: f64| camcraft_app::geometry::cube(Point3::new(x - 10.0, -10.0, 0.0), Point3::new(x + 10.0, y, 10.0));
    let two = |x: f64, y: f64, wide: f64| {
        let (w, mut h) = world(Block { long: 120.0, at: 20.0, top: 10.0 }, body(0.0, 10.0));
        h.execute(&w, ImportModel::from_mesh("other", body(x, y)));
        add(&w, &mut h, OP, &chamfer(wide)).expect("the path");
        post(&w).expect("the job without a folder posts");
        folder(&w, &mut h, &row(2, 40.0), &[OP]);
        generate(&w, &mut h, OP).expect("the path in the folder");
        w
    };
    post(&two(40.0, 10.0, 1.0)).expect("the second part is the part of copy 2");
    // One mm narrower: less metal than at copy 1, but it is a different part.
    let why = post(&two(40.0, 9.0, 1.0)).expect_err("held");
    assert!(why.contains(&format!("{OP} copy 2 (Pattern1): the tool goes")) && why.contains("into the part 'other'"), "{why}");
    post(&two(39.8, 10.0, 1.0)).expect_err("0.2 mm beside the place of the copy");
    // The tip is in the metal with its middle too: that gives no depth, so none is said.
    let why = post(&two(39.0, 10.0, 2.0)).expect_err("held");
    assert!(why.contains(&format!("{OP} copy 2 (Pattern1): the tool goes into the part 'other'")), "{why}");
}
