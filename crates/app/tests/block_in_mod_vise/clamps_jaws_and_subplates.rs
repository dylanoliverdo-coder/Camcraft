//! #10134: a strap clamp, a soft jaw and a rotary subplate in a jaw of a mod
//! vise, on the job of the file above. Each is read by its own steel: the strap,
//! the heel and the round stud, the jaw less its nest, the plate less its bores.
//! Provenance: our own fixtures over plain vise practice.

use super::*;

use camcraft_app::accessory::jaw::JawSpec;
use camcraft_app::accessory::mesh::cuboid;
use camcraft_app::accessory::nest::{Nest, NestShape};
use camcraft_app::commands::UpdateModel;
use camcraft_app::geometry::Mesh;
use camcraft_app::schema::FixtureDef;
use camcraft_app::{fixture, model};
use flecs_ecs::core::EntityViewGet;

/// The end of the two jaws, along them.
const END: f64 = 63.5;

/// The clamp of the issue: strap 60 x 20 x 10, heel 15, `height` under the strap.
fn clamp(height: f64) -> Accessory {
    Accessory::StrapClamp {
        strap_length: 60.0,
        strap_width: 20.0,
        strap_thickness: 10.0,
        stud_diameter: 12.7,
        stud_height: 10.0,
        stud_offset: 25.0,
        heel_length: 15.0,
        clamp_height: height,
    }
}

/// The subplate of the issue, 60 x 20 x 15, or longer. Its frame is on the first bore.
fn subplate(length: f64) -> Accessory {
    Accessory::RotarySubplate {
        length,
        width: 20.0,
        thickness: 15.0,
        bore_spacing: 40.0,
        bore_x: 10.0,
        bore_y: 10.0,
        bore_diameter: 6.0,
    }
}

/// A soft jaw of 100 x 40 x 60 with a nest `depth` deep.
fn nested(shape: NestShape, depth: f64) -> Accessory {
    let spec = JawSpec { nest: Some(Nest { shape, depth, clearance: 0.0 }), ..JawSpec::default() };
    Accessory::SoftJaw { width: 100.0, height: 40.0, thickness: 60.0, spec }
}

/// Where the soft jaw of [`nested`] stands: X40 to X140, Y-60 to Y0. The end of
/// the fixed jaw is in its corner, 23.5 along it and 30 into it.
const NESTED: (f64, f64) = (90.0, -60.0);

/// A nest over that corner, to `x` along the soft jaw and `y` into it.
fn corner(x: f64, y: f64) -> NestShape {
    NestShape::Outline { loops: vec![vec![[-60.0, -5.0], [x, -5.0], [x, y], [-60.0, y]]] }
}

fn put(j: &mut Job, what: &Accessory, (x, y): (f64, f64)) -> String {
    let at = j.spot(x, y, 0.0, 0.0);
    j.stand(what, at)
}

/// A row of the issue: `what` at `at` is held with the figure `deep`, the shortest
/// way out. After a move by it along `way` the job posts.
fn row(what: &Accessory, at: (f64, f64), deep: f64, way: (f64, f64)) {
    let mut j = plain();
    let (name, jaw) = (put(&mut j, what, at), j.fixed.clone());
    j.held("the row", &name, &jaw, &format!("{deep:.3} mm"));
    assert!(j.holds()[0].what.starts_with("it stands ") && j.holds()[0].what.contains("move it clear of the jaw"), "{:?}", j.holds());
    let mut j = plain();
    put(&mut j, what, (at.0 + deep * way.0, at.1 + deep * way.1));
    j.posts("after the move");
}

#[test]
fn a_soft_jaw_in_a_mod_vise_jaw_holds_the_post() {
    row(&Accessory::soft_jaw(50.0, 20.0, 20.0), (60.0, -50.0), 20.0, (0.0, 1.0));
}

#[test]
fn a_strap_clamp_in_a_mod_vise_jaw_holds_the_post() {
    row(&clamp(15.0), (32.0, -45.0), 25.0, (0.0, 1.0));
}

/// It comes out past the end of the jaw first.
#[test]
fn a_rotary_subplate_in_a_mod_vise_jaw_holds_the_post() {
    row(&subplate(60.0), (50.0, -45.0), 23.5, (1.0, 0.0));
}

/// Each of the three at the face of a jaw, and 0.5 mm in it.
#[test]
fn a_touch_of_a_jaw_posts_and_half_a_millimetre_is_held() {
    // The frame of each, so that its low side is at the face of the fixed jaw.
    for (case, what, at) in [
        ("soft jaw", Accessory::soft_jaw(50.0, 20.0, 20.0), (60.0, -30.0)),
        ("strap clamp", clamp(15.0), (32.0, -20.0)),
        ("subplate", subplate(60.0), (50.0, -20.0)),
    ] {
        let mut j = plain();
        put(&mut j, &what, at);
        j.posts(case);
        let mut j = plain();
        let (name, jaw) = (put(&mut j, &what, (at.0, at.1 - 0.5)), j.fixed.clone());
        j.held(case, &name, &jaw, "0.500 mm");
    }
}

#[test]
fn the_moving_jaw_is_read_too() {
    for (case, what, at) in [
        ("soft jaw", Accessory::soft_jaw(50.0, 20.0, 20.0), (60.0, 20.0)),
        ("strap clamp", clamp(15.0), (32.0, 30.0)),
        ("subplate", subplate(60.0), (50.0, 30.0)),
    ] {
        let mut j = plain();
        let (name, jaw) = (put(&mut j, &what, at), j.moving.clone());
        j.held(case, &name, &jaw, "10.000 mm");
    }
}

/// The strap lies on the jaw. Its stud and its heel stand beside the end of it.
#[test]
fn a_strap_over_the_top_of_the_jaw_posts() {
    let mut j = plain();
    put(&mut j, &clamp(BODY), (50.0, -45.0));
    j.posts("on the jaw");
    // 1 mm lower the strap is in the body.
    let mut j = plain();
    let (name, jaw) = (put(&mut j, &clamp(BODY - 1.0), (50.0, -45.0)), j.fixed.clone());
    j.held("1 mm in it", &name, &jaw, "1.000 mm");
}

/// The stud is round. The box round it, and the 16 flats that it is drawn with,
/// are in the jaw where the steel is clear.
#[test]
fn the_stud_is_read_as_a_round_bar() {
    let r = 6.35;
    // The strap is over the jaw, so only the stud can be in it.
    let at = |x: f64, y: f64| (x - 25.0, y);
    // At the corner of the jaw, on the line through it at 45 degrees.
    let off = |gap: f64| (r + gap) * std::f64::consts::FRAC_1_SQRT_2;
    for (case, spot, held) in [
        ("0.05 clear of the corner", at(END + off(0.05), -30.0 + off(0.05)), false),
        ("0.05 in the corner", at(END + off(-0.05), -30.0 + off(-0.05)), true),
        ("at the face", at(57.0, -30.0 + r), false),
        ("0.05 in the face", at(57.0, -30.0 + r - 0.05), true),
    ] {
        let mut j = plain();
        // Low, so that the face cut goes over all of it.
        let low = clamp(BODY + 1.0).with_dim("strap_thickness", 5.0).and_then(|c| c.with_dim("stud_height", 2.0)).expect("sizes");
        let name = put(&mut j, &low, spot);
        if held {
            let holds = j.holds();
            assert!(holds.len() == 1 && holds[0].fixture == name && holds[0].what.contains(&j.fixed), "{case}: {holds:?}");
            assert!(j.post("Face1", "EM-0600-4FL", face(TALL - 1.0)).is_err(), "{case}");
        } else {
            j.posts(case);
        }
    }
}

/// The jaw stands in the room of a nest that is cut through.
#[test]
fn a_nest_that_is_cut_through_has_room_for_the_jaw() {
    let bore = |r: f64| NestShape::Circle { diameter: 2.0 * r, centre: [-50.0, 0.0] };
    // The corner of the jaw is this far from the middle of the bore.
    let far = 23.5_f64.hypot(30.0);
    for (case, what) in [("outline", nested(corner(-26.5, 30.0), 40.0)), ("bore", nested(bore(far + 0.05), 40.0))] {
        let mut j = plain();
        put(&mut j, &what, NESTED);
        j.posts(case);
    }
    for (case, what, deep) in [
        // The wall is 1 mm in the end of the jaw.
        ("wall", nested(corner(-27.5, 30.0), 40.0), "1.000 mm"),
        // The nest has a floor, and the floor is in the jaw.
        ("floor", nested(corner(-26.5, 30.0), 10.0), "23.500 mm"),
        ("no nest", Accessory::soft_jaw(100.0, 40.0, 60.0), "23.500 mm"),
    ] {
        let mut j = plain();
        let (name, jaw) = (put(&mut j, &what, NESTED), j.fixed.clone());
        j.held(case, &name, &jaw, deep);
    }
    let mut j = plain();
    let name = put(&mut j, &nested(bore(far - 1.0), 40.0), NESTED);
    let holds = j.holds();
    assert!(holds.len() == 1 && holds[0].fixture == name && holds[0].kind == "fixture_in_a_jaw", "{holds:?}");
}

/// Long steel in the fixed jaws of two vises side by side: one move clears both.
#[test]
fn a_long_soft_jaw_or_subplate_in_two_jaws_is_told_to_move() {
    for (what, at) in [(Accessory::soft_jaw(150.0, 20.0, 20.0), (110.0, -40.0)), (subplate(150.0), (45.0, -30.0))] {
        for (out, held) in [(0.0, true), (10.0, false)] {
            let mut j = plain();
            let second = pairs_and_steps::second_fixed_jaw(&mut j);
            let name = put(&mut j, &what, (at.0, at.1 + out));
            if !held {
                j.posts("10 mm out of the two jaws");
                continue;
            }
            let holds = j.holds();
            assert_eq!(holds.len(), 2, "{what:?}: {holds:?}");
            for jaw in [&j.fixed, &second] {
                let one = holds.iter().find(|f| f.what.contains(&format!("'{jaw}'"))).expect("a hold for each jaw");
                assert!(one.fixture == name && one.what.contains("10.000 mm"), "{one:?}");
                assert!(one.what.contains("in 2 jaws at one time") && one.what.contains("move it clear of each jaw, or "), "{one:?}");
            }
        }
    }
}

#[test]
fn a_turned_vise_and_a_taken_over_stock_read_the_three() {
    let rows = || {
        [
            (Accessory::soft_jaw(50.0, 20.0, 20.0), (60.0, -40.0)),
            (clamp(15.0), (32.0, -30.0)),
            (subplate(60.0), (50.0, -30.0)),
        ]
    };
    for (what, at) in rows() {
        let mut j = job(true, false, pair());
        let (name, jaw) = (put(&mut j, &what, at), j.fixed.clone());
        j.held("turned", &name, &jaw, "10.000 mm");
    }
    for (what, at) in rows() {
        let mut j = job(false, true, pair());
        let (name, jaw) = (put(&mut j, &what, at), j.fixed.clone());
        let holds = j.holds();
        assert!(holds.len() == 1 && holds[0].fixture == name && holds[0].setup == "Setup2", "{holds:?}");
        assert!(holds[0].what.contains(&jaw) && holds[0].what.contains("10.000 mm"), "{holds:?}");
        assert!(j.post("Face2", "EM-0600-4FL", face(TALL - 1.0)).is_err(), "{what:?}");
    }
}

/// A shape that is imported over one of the three has the answer of a block: its
/// sizes hold nothing, and the post says that nothing checked it.
#[test]
fn a_shape_imported_over_one_of_the_three_is_said_and_not_held() {
    let rows = [
        (Accessory::soft_jaw(50.0, 20.0, 20.0), (60.0, -50.0)),
        (clamp(15.0), (32.0, -45.0)),
        (subplate(60.0), (50.0, -45.0)),
    ];
    for (what, at) in rows {
        // In the frame of the steel: a body in the fixed jaw, and one clear of it.
        for (low, said) in [(0.0, true), (30.0, false)] {
            let mut j = plain();
            let (name, jaw) = (put(&mut j, &what, at), j.fixed.clone());
            let shape = Mesh::from_facets(cuboid(Point3::new(0.0, low, 0.0), Point3::new(20.0, low + 10.0, 20.0)));
            j.h.execute(&j.world, UpdateModel::new(&j.world, &name, shape).expect("steel"));
            let all: Vec<Finding> = seat_check::findings(&j.world).into_iter().filter(|f| f.what.contains(&jaw)).collect();
            assert!(j.holds().is_empty(), "{:?}", j.holds());
            if said {
                assert!(all.len() == 1 && all[0].level == Level::Unchecked && all[0].what.contains("imported shape"), "{all:?}");
            } else {
                assert!(all.is_empty(), "{all:?}");
            }
        }
    }
}

/// A nest that cannot be read holds the post where the soft jaw is at a jaw, and
/// the text names the way round: clear of the jaw it posts. No command makes such
/// a jaw, so the test writes the record.
#[test]
fn a_nest_that_cannot_be_read_holds_at_the_jaw_only() {
    for (y, held) in [(-50.0, true), (-30.0, false)] {
        let mut j = plain();
        let (name, jaw) = (put(&mut j, &Accessory::soft_jaw(50.0, 20.0, 20.0), (60.0, y)), j.fixed.clone());
        let e = model::find_by_name(&j.world, &name).expect("the soft jaw");
        let mut def = fixture::def_of(&j.world, &e).expect("a fixture");
        // It misses the jaw, so no pocket can be cut.
        let miss = NestShape::Circle { diameter: 5.0, centre: [500.0, 500.0] };
        let spec = JawSpec { nest: Some(Nest { shape: miss, depth: 5.0, clearance: 0.0 }), ..JawSpec::default() };
        def.accessory = Some(Accessory::SoftJaw { width: 50.0, height: 20.0, thickness: 20.0, spec });
        e.entity_view(&j.world).get::<&mut FixtureDef>(|d| *d = def.clone());
        if held {
            j.held("no shape", &name, &jaw, "cannot be read");
            assert!(j.holds()[0].what.contains("move it clear of the jaw"), "{:?}", j.holds());
        } else {
            assert!(j.holds().is_empty(), "{:?}", j.holds());
            let program = j.post("Face1", "EM-0600-4FL", face(TALL - 1.0));
            assert!(program.is_ok(), "{program:?}");
        }
    }
}
