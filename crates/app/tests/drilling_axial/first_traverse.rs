//! #9950: the first traverse of a lathe axial drill goes directly to
//! `G00 X0. Z<R>` from wherever the tool stands, ignoring `clearance_z`.
//! The first-traverse law must judge that rapid at `R` against fixtures
//! at generation and live at posting across Fanuc Lathe, Haas Lathe and
//! Centroid CNC12 Lathe. R comes from the cycle record, also where the clearance
//! is not over it, and a mill-turn's on-centre drill answers as a lathe's.

use super::*;
use camcraft_app::commands::{MoveFixture, SelectPost, TagFixture};
use camcraft_app::schema::PostRef;
use camcraft_app::verify::Warning;

const LATHE_POSTS: [&str; 3] = ["Fanuc Lathe", "Haas Lathe", "Centroid CNC12 Lathe"];
const IDENTITY_Q: [f64; 4] = [0.0, 0.0, 0.0, 1.0];

fn box_mesh(min: Point3, max: Point3) -> Mesh {
    let p = [
        Point3::new(min.x, min.y, min.z),
        Point3::new(max.x, min.y, min.z),
        Point3::new(max.x, max.y, min.z),
        Point3::new(min.x, max.y, min.z),
        Point3::new(min.x, min.y, max.z),
        Point3::new(max.x, min.y, max.z),
        Point3::new(max.x, max.y, max.z),
        Point3::new(min.x, max.y, max.z),
    ];
    let tris = [
        [0, 2, 1], [0, 3, 2],
        [4, 5, 6], [4, 6, 7],
        [0, 1, 5], [0, 5, 4],
        [2, 3, 7], [2, 7, 6],
        [0, 4, 7], [0, 7, 3],
        [1, 2, 6], [1, 6, 5],
    ];
    Mesh::from_facets(tris.into_iter().map(|[a, b, c]| Triangle::new(p[a], p[b], p[c])).collect())
}

fn select_post(world: &World, h: &mut History, post_name: &str) {
    let want = PostRef::Named(post_name.into());
    // The post that the document has already is refused as a no-op.
    if posting::post_of(world) != want {
        h.execute(world, SelectPost::new(world, want.clone()).unwrap_or_else(|e| panic!("{post_name}: {e}")));
    }
    assert_eq!(posting::post_of(world), want, "{post_name} is the post of the document");
}

fn tag_fixture(world: &World, h: &mut History, name: &str, top_z: f64) {
    let e = model::spawn(world, name);
    // Stand far off the drill path at X 30..40 so only the unknown-start
    // first rapid sees the fixture top at `top_z`.
    let mesh = box_mesh(Point3::new(30.0, -5.0, 0.0), Point3::new(40.0, 5.0, top_z));
    model::set_facets(world, &e, mesh.facets.to_vec().into());
    model::set_rev(world, &e, 1);
    h.execute(world, TagFixture::new(world, name, None).expect("tag fixture"));
}

#[test]
fn an_axial_drill_first_traverse_under_a_fixture_refuses_to_post_for_fanuc_haas_and_centroid() {
    let (world, mut h) = lathe_world();
    // Fixture top at Z 25 lies below clearance_z (30) and above R (TOP = 20):
    // lathe posts write `G00 X0. Z20.` directly and ignore clearance_z.
    tag_fixture(&world, &mut h, "Clamp1", 25.0);
    create(&world, &mut h, "AX1", axial_params(vec![hole(0.0, 0.0, BORE)], None));
    let c = cache(&world, "AX1").expect("cached");
    assert!(
        c.warnings.iter().any(|w| matches!(
            w,
            Warning::FirstTraverseLow { at: 0, height_mm, top_mm, fixture: true, tilted: false, lathe: true }
                if (*height_mm - TOP).abs() < 1e-6 && (*top_mm - 25.0).abs() < 1e-6
        )),
        "expected FirstTraverseLow at R={TOP} under fixture Z25, got {:?}",
        c.warnings
    );

    for post_name in LATHE_POSTS {
        select_post(&world, &mut h, post_name);
        let nc = tmp_nc(&format!("9950-refuse-{}", post_name.replace(' ', "_")));
        let why = posting::post_setup(&world, &nc).expect_err(&format!("{post_name} must refuse to post"));
        let _ = std::fs::remove_file(&nc);
        assert!(why.contains("AX1") && why.contains("25.000") && why.contains("raise the R plane"), "{post_name}: {why}");
    }
}

#[test]
fn live_fixture_move_and_r_raise_update_verdict_across_all_three_lathe_posts() {
    let (world, mut h) = lathe_world();
    // Initial fixture top at Z 15 is under R (20): clear on all three posts.
    tag_fixture(&world, &mut h, "Clamp1", 15.0);
    create(&world, &mut h, "AX1", axial_params(vec![hole(0.0, 0.0, BORE)], None));
    for post_name in LATHE_POSTS {
        select_post(&world, &mut h, post_name);
        let nc = tmp_nc(&format!("9950-clear-{}", post_name.replace(' ', "_")));
        posting::post_setup(&world, &nc).unwrap_or_else(|e| panic!("{post_name} clear failed: {e}"));
        let text = std::fs::read_to_string(&nc).expect("read nc");
        let _ = std::fs::remove_file(&nc);
        assert!(text.contains("Z20"), "{post_name} wrote opening Z20:\n{text}");
    }

    // Raise Clamp1 to Z 25 (+10) without regenerating AX1: live check blocks post.
    let raised = Location { pos: Point3::new(0.0, 0.0, 10.0), rot: IDENTITY_Q };
    h.execute(&world, MoveFixture::new(&world, "Clamp1", raised).expect("raise clamp"));
    for post_name in LATHE_POSTS {
        select_post(&world, &mut h, post_name);
        let nc = tmp_nc(&format!("9950-live-block-{}", post_name.replace(' ', "_")));
        let why = posting::post_setup(&world, &nc).expect_err(&format!("{post_name} must refuse after live raise"));
        let _ = std::fs::remove_file(&nc);
        assert!(why.contains("AX1") && why.contains("25.000"), "{post_name}: {why}");
    }

    // Lower Clamp1 back to Z 15 without regenerating AX1: posts cleanly again.
    let lowered = Location { pos: Point3::new(0.0, 0.0, 0.0), rot: IDENTITY_Q };
    h.execute(&world, MoveFixture::new(&world, "Clamp1", lowered).expect("lower clamp"));
    for post_name in LATHE_POSTS {
        select_post(&world, &mut h, post_name);
        let nc = tmp_nc(&format!("9950-lowered-{}", post_name.replace(' ', "_")));
        posting::post_setup(&world, &nc).unwrap_or_else(|e| panic!("{post_name} lowered failed: {e}"));
        let _ = std::fs::remove_file(&nc);
    }

    // Raise R (top_z) above Z 25: clears all three posts even with raised fixture.
    let (world, mut h) = lathe_world();
    tag_fixture(&world, &mut h, "Clamp1", 25.0);
    let mut high_r = axial_params(vec![hole(0.0, 0.0, BORE)], None);
    if let OpParams::Drill { top_z, .. } = &mut high_r {
        *top_z = Height::fixed(26.0);
    }
    create(&world, &mut h, "AX2", high_r);
    for post_name in LATHE_POSTS {
        select_post(&world, &mut h, post_name);
        let nc = tmp_nc(&format!("9950-high-r-{}", post_name.replace(' ', "_")));
        posting::post_setup(&world, &nc).unwrap_or_else(|e| panic!("{post_name} high R failed: {e}"));
        let text = std::fs::read_to_string(&nc).expect("read nc");
        let _ = std::fs::remove_file(&nc);
        assert!(text.contains("Z26"), "{post_name} wrote raised Z26:\n{text}");
    }
}

fn post_as(world: &World, h: &mut History, post_name: &str, tag: &str) -> Result<String, String> {
    select_post(world, h, post_name);
    let nc = tmp_nc(&format!("9950-{tag}-{}", post_name.replace(' ', "_")));
    let posted = posting::post_setup(world, &nc).map(|_| std::fs::read_to_string(&nc).expect("read nc"));
    let _ = std::fs::remove_file(&nc);
    posted
}

/// The lathe law's verdicts of `name`: the height and the top.
fn to_r(world: &World, name: &str) -> Vec<(f64, f64)> {
    let c = cache(world, name).expect("cached");
    c.warnings
        .iter()
        .filter_map(|w| match *w {
            Warning::FirstTraverseLow { height_mm, top_mm, fixture: true, lathe: true, .. } => Some((height_mm, top_mm)),
            _ => None,
        })
        .collect()
}

/// With the clearance at R the path opens with a rapid of no length at R
/// (#9651). The law reads R, not the bottom of the hole: a clamp between the
/// two is no finding, and a clamp over R is one that names R.
#[test]
fn a_clearance_at_r_reads_the_r_plane_and_not_the_bottom_of_the_hole() {
    for cycle in [CycleChoice::Drill, CycleChoice::Peck] {
        for (clamp, held) in [(15.0, false), (25.0, true)] {
            let (world, mut h) = lathe_world();
            tag_fixture(&world, &mut h, "Clamp1", clamp);
            let mut params = axial_params(vec![hole(0.0, 0.0, BORE)], None);
            if let OpParams::Drill { clearance_z, cycle: c, peck, .. } = &mut params {
                *clearance_z = Height::fixed(TOP);
                *c = cycle;
                *peck = if cycle == CycleChoice::Peck { 2.0 } else { 0.0 };
            }
            create(&world, &mut h, "AX1", params);
            let first = cache(&world, "AX1").expect("cached").path.moves[0];
            assert!(
                first.kind == MoveKind::Rapid && (first.to.z - TOP).abs() < 1e-6,
                "the premise: the path opens with the rapid at R (#9651): {first:?}"
            );
            let want = if held { vec![(TOP, clamp)] } else { vec![] };
            assert_eq!(to_r(&world, "AX1"), want, "{cycle:?}, clamp top {clamp}");
            for post_name in LATHE_POSTS {
                let posted = post_as(&world, &mut h, post_name, "at-r");
                if held {
                    let why = posted.expect_err("the clamp stands over R");
                    assert!(why.contains("X0 Z20.000") && why.contains("Z25.000") && why.contains("raise the R plane"), "{post_name}: {why}");
                } else if let Err(why) = posted {
                    // Fanuc and Haas refuse a cycle as the first motion themselves.
                    assert!(post_name != "Centroid CNC12 Lathe" && !why.contains("the first rapid"), "{post_name} {cycle:?}: {why}");
                }
            }
        }
    }
}

/// A mill-turn drills on centre with the work turning, through a turning post
/// only, and that post writes the same first block. The mill's law reads the
/// clearance height, which is over the clamp here.
#[test]
fn an_on_centre_drill_on_a_mill_turn_answers_at_the_r_plane() {
    for (clamp, held) in [(15.0, false), (25.0, true)] {
        let (world, mut h) = lathe_world();
        h.execute(&world, LoadMachine::new(&world, "millturn.mch".into(), Some(machine("mill-turn"))).expect("mill-turn"));
        select_post(&world, &mut h, "Fanuc Lathe");
        tag_fixture(&world, &mut h, "Clamp1", clamp);
        create(&world, &mut h, "AX1", axial_params(vec![hole(0.0, 0.0, BORE)], None));
        let want = if held { vec![(TOP, clamp)] } else { vec![] };
        assert_eq!(to_r(&world, "AX1"), want, "clamp top {clamp}");
        match post_as(&world, &mut h, "Fanuc Lathe", "mill-turn") {
            Err(why) => assert!(held && why.contains("AX1") && why.contains("X0 Z20.000") && why.contains("raise the R plane"), "{why}"),
            Ok(text) => assert!(!held && text.contains("G00 X0. Z20."), "clamp top {clamp}:\n{text}"),
        }
        // The live read alone, without a new generation: the clamp moves 10 mm.
        let dz = if held { -10.0 } else { 10.0 };
        let moved = Location { pos: Point3::new(0.0, 0.0, dz), rot: IDENTITY_Q };
        h.execute(&world, MoveFixture::new(&world, "Clamp1", moved).expect("move clamp"));
        assert_eq!(post_as(&world, &mut h, "Fanuc Lathe", "mill-turn-live").is_ok(), held, "clamp moved by {dz}");
    }
}
