//! #4889: the V2 Bore against real jobs of the application: a vise, steel under
//! and beside the hole and over the way between two holes, deep holes, a hole on
//! the edge of the stock, several holes and picks, a typed Bottom, plain numbers,
//! an inch document, the settings that are refused, the staleness and the post.
//! Provenance: our own tests, specced from the jobs of the plan of the issue.

use super::*;
use camcraft_app::commands::{InsertVise, SetUnits, TagFixture, VisePlacement};
use camcraft_app::geometry::cube;
use camcraft_app::machining2d::PassStart;
use camcraft_app::machining3d::Entry3D;
use camcraft_app::operation::OpStatus;
use camcraft_app::operation::planner_choice::DEBUG_V2_PATHS;
use camcraft_app::{posting, project, units::Unit, vise};

const BOTH: [Edit; 2] = [|_| {}, helical];

/// The Bore of `f` on V2 with a tagged clamp from `lo` to `hi`.
fn with_clamp(f: &Fix, bx: [f64; 6]) -> (World, Planned) {
    let (world, mut h) = base(f);
    h.execute(&world, ImportModel::from_mesh("clamp", cube(Point3::new(bx[0], bx[1], bx[2]), Point3::new(bx[3], bx[4], bx[5]))));
    h.execute(&world, TagFixture::new(&world, "clamp", None).expect("tag"));
    add(&world, &mut h, f);
    let planned = generated(&world, &mut h, true);
    (world, planned)
}

fn beside(f: &Fix, bx: [f64; 6]) -> Vec<bore_measure::Hole> {
    holes_of(f).into_iter().map(|h| bore_measure::Hole { job: circular_measure::Job { jaws: vec![bx], ..h.job }, ..h }).collect()
}

/// A hole in the gap above the vise floor is planned: the closed mesh leaves that band clear (#9021). A through hole
/// into the floor stays refused, with the vise, its height and what to do. A hole that ends over the vise is planned.
#[test]
fn a_hole_in_a_vise_is_refused_with_the_vise_and_its_height() {
    for edit in BOTH {
        let run = |floor: f64| {
            let f = Fix { edit, ..Fix::one(EM10, 16.0, 40.0, floor) };
            let (world, mut h) = base(&f);
            let row = vise::size("100 mm").map(vise::ViseSize::half_open).expect("vise");
            h.execute(&world, InsertVise::new(&world, &row, None, VisePlacement::FitStock).expect("fits"));
            let top = camcraft_app::fixture::named_boxes_for(&world, None).iter().map(|(_, b)| b.max.z).fold(f64::NEG_INFINITY, f64::max);
            add(&world, &mut h, &f);
            let planned = generated(&world, &mut h, true);
            (world, planned, top)
        };
        let (_, planned, top) = run(0.0);
        let why = refusal(planned, "1: through the floor");
        let words = [V2_WORD, "fixture 'Vise 100 mm'", "read as one box", "move it, or lift the part over it"];
        assert!(words.iter().all(|w| why.contains(w)) && why.contains(&format!("up to Z{top:.3}")), "{why}");
        let (world, planned, top) = run(8.0);
        assert!(top > 8.0, "the jaws stand over Z8 ({top})");
        let gap = Fix { edit, ..Fix::one(EM10, 16.0, 40.0, 8.0) };
        clean("1: in the gap", (world, planned), &holes_of(&gap));
        let (world, planned, top) = run(35.0);
        assert!(top < 35.0, "the jaws end at {top}");
        let f = Fix { edit, ..Fix::one(EM10, 16.0, 40.0, 35.0) };
        clean("1: over the jaws", (world, planned), &holes_of(&f));
    }
}
const V2_WORD: &str = "V2 bore, the hole at (0.000, 0.000)";

/// #9021: a jaw 4 mm off the wall is clear of the band about the hole, but the wider holder meets it. The path is planned,
/// and the shared fixture law names the hit. A jaw that ends under the holder gives no hit.
#[test]
fn a_tall_jaw_that_the_holder_meets_is_named_on_the_path() {
    use camcraft_app::verify::{FixturePart, Warning};
    for edit in BOTH {
        let f = Fix { edit, ..Fix::one(EM10, 16.0, 20.0, 8.0) };
        let hits = |top: f64| -> Vec<FixturePart> {
            let (world, planned) = with_clamp(&f, [12.0, -20.0, -10.0, 32.0, 20.0, top]);
            path_of(planned, "a jaw beside the hole");
            let e = model::find_by_name(&world, OP).expect("op");
            let warnings = model::toolpath_of(&world, &e).expect("path").warnings.clone();
            warnings.iter().filter_map(|w| if let Warning::FixtureHit { fixture_part, .. } = w { Some(*fixture_part) } else { None }).collect()
        };
        assert_eq!(hits(65.0), Vec::new(), "the holder starts at Z70 when the tip is at Z8");
        let tall = hits(100.0);
        assert!(tall.contains(&FixturePart::Holder), "{tall:?}");
    }
}

/// Jobs 3 and 4: a parallel or a plate under the hole, and a parallel beside it.
#[test]
fn steel_under_the_hole_is_named_and_steel_beside_it_is_free() {
    for edit in BOTH {
        let f = Fix { edit, ..Fix::one(EM10, 16.0, 20.0, 0.0) };
        let why = refusal(with_clamp(&f, [-20.0, -20.0, -10.0, 20.0, 20.0, 0.0]).1, "3: under it");
        assert!(why.contains("fixture 'clamp', which stands under the hole up to Z0.000: lift the part, or set a smaller Break-through"), "{why}");
        refusal(with_clamp(&f, [7.9, -20.0, -10.0, 20.0, 20.0, 0.0]).1, "3: 0.1 in the hole");
        let far = [8.5, -20.0, -10.0, 20.0, 20.0, 0.0];
        clean("3: 0.5 beside the hole", with_clamp(&f, far), &beside(&f, far));
        let plate = [-20.0, -20.0, -10.0, 20.0, 20.0, -1.0];
        clean("4: a plate at the tip", with_clamp(&f, plate), &beside(&f, plate));
        refusal(with_clamp(&f, [-20.0, -20.0, -10.0, 20.0, 20.0, -0.99]).1, "4: 0.01 over the tip");
    }
}

/// The machine table is steel too: a block that lies on it takes no hole through, and a table under the tip is free.
#[test]
fn the_table_of_the_machine_is_read_under_the_hole() {
    use camcraft_app::machine::{self, AxisLimits, Machine};
    for edit in BOTH {
        let f = Fix { edit, ..Fix::one(EM10, 16.0, 20.0, 0.0) };
        let on = |z: f64| {
            let (world, mut h) = base(&f);
            let axis = |name: &str, lo: f64, hi: f64| AxisLimits { name: name.to_owned(), travel: Some((lo, hi)), ..Default::default() };
            let machine = Machine { axes: vec![axis("X", -200.0, 200.0), axis("Y", -200.0, 200.0), axis("Z", z, 300.0)], ..Default::default() };
            machine::set(&world, "table.mch", Some(&machine));
            add(&world, &mut h, &f);
            generated(&world, &mut h, true)
        };
        let why = refusal(on(0.0), "the table under the block");
        assert!(why.contains("Table") && why.contains("stands under the hole up to Z0.000"), "{why}");
        path_of(on(-1.0), "the table at the tip");
    }
}

/// Jobs 5 and 23: two holes with their own mouths and floors, in the order of the picks, and a clamp over the way.
#[test]
fn two_holes_are_cut_in_the_order_of_the_picks_and_the_way_between_them_is_read() {
    for edit in BOTH {
        let two = Fix { edit, holes: vec![hole(-30.0, 0.0, 16.0, 20.0, 8.0), hole(30.0, 0.0, 16.0, 14.0, 0.0)], ..Fix::one(EM10, 16.0, 20.0, 8.0) }.with(|f| f.stock = [120.0, 60.0, 20.0]);
        let holes = holes_of(&two);
        let (path, r) = clean("23: two holes", under(&two, true), &holes);
        assert_eq!(r.order, vec![0, 1]);
        assert!(path.notes.iter().any(|n| n.contains("the deepest to Z-1.000")), "the break-through is said: {:?}", path.notes);
        // The second hole is picked as the first one.
        let (world, mut h) = base(&two);
        let mut p = params(&world, &two);
        if let OpParams::Bore { picks, .. } = &mut p {
            picks.start.push(camcraft_app::path_picks::PathPick::xy(Point2::new(30.0, 0.0)));
        }
        h.execute(&world, CreateOperation::new(&world, OP, EM10, SrcRef::Entity(PART.into()), p).expect("create"));
        let picked = measure_bore(&path_of(generated(&world, &mut h, true), "23: picked").moves, &holes);
        assert_eq!(picked.order, vec![1, 0]);
        let why = refusal(with_clamp(&two, [-3.0, -20.0, 20.0, 3.0, 20.0, 61.0]).1, "5: a clamp over the way");
        assert!(why.contains("fixture 'clamp'") && why.contains("raise the clearance plane"), "{why}");
    }
}

/// Jobs 8 and 9: the whole tool in a deep hole.
#[test]
fn a_hole_that_is_too_deep_for_the_tool_is_refused_with_the_band_and_the_height() {
    let high: [Edit; 2] = [
        |p| if let OpParams::Bore { clearance_z, .. } = p { *clearance_z = Height::fixed(90.0) },
        |p| {
            helical(p);
            if let OpParams::Bore { clearance_z, .. } = p { *clearance_z = Height::fixed(90.0) }
        },
    ];
    for edit in high {
        let deep = |top: f64| Fix { edit, ..Fix::one(EM10, 16.0, top, 0.0) };
        let holes: Vec<_> = holes_of(&deep(60.0)).into_iter().map(|h| bore_measure::Hole { job: circular_measure::Job { clearance: 90.0, ..h.job }, ..h }).collect();
        clean("8: through 60", under(&deep(60.0), true), &holes);
        for top in [61.0, 62.0] {
            let why = refusal(under(&deep(top), true).1, "8: the holder");
            assert!(why.contains("the holder (Ø44.0)"), "{why}");
        }
        let why = refusal(under(&Fix { edit, ..Fix::one(EM6, 11.0, 24.0, 0.0) }, true).1, "9: the shank");
        assert!(why.contains("the shank (Ø8.0) is 1.000 mm too wide"), "{why}");
    }
}

/// Job 13: the axis of the hole is on the edge of the stock. The material is taken as solid, and the path is the same.
#[test]
fn a_hole_on_the_edge_of_the_stock_is_planned() {
    for edit in BOTH {
        let f = Fix { edit, holes: vec![hole(30.0, 0.0, 16.0, 20.0, 0.0)], ..Fix::one(EM10, 16.0, 20.0, 0.0) };
        let (path, r) = {
            let path = path_of(under(&f, true).1, "13");
            let r = measure_bore(&path.moves, &holes_of(&f));
            (path, r)
        };
        assert_eq!(r.problems(&holes_of(&f)), Vec::<String>::new(), "{}", r.line());
        let middle = path_of(under(&Fix { edit, ..Fix::one(EM10, 16.0, 20.0, 0.0) }, true).1, "in the middle");
        assert_eq!(path.moves.len(), middle.moves.len());
    }
}

/// Job 24: a typed Bottom is the floor of each hole, and the Break-through goes under it, as on the old planner. The path
/// says how deep it goes.
#[test]
fn a_typed_bottom_keeps_the_break_through_under_it() {
    let edits: [Edit; 2] = [
        |p| if let OpParams::Bore { bottom_z, .. } = p { *bottom_z = Some(Height::fixed(4.0)) },
        |p| {
            helical(p);
            if let OpParams::Bore { bottom_z, .. } = p { *bottom_z = Some(Height::fixed(4.0)) }
        },
    ];
    for edit in edits {
        let f = Fix { edit, ..Fix::one(EM10, 16.0, 20.0, 0.0) };
        let low = |v2: bool| {
            let path = path_of(under(&f, v2).1, "24");
            assert!(path.notes.iter().any(|n| n.contains("the deepest to Z3.000")), "{:?}", path.notes);
            path.moves.iter().map(|m| m.to.z).fold(f64::INFINITY, f64::min)
        };
        assert_eq!((low(false), low(true)), (3.0, 3.0));
    }
}

/// Jobs 27, 28 and 31: an inch document gives the same moves, plain numbers are planned, and a hole of 32 flats off the
/// grid is cut on its fitted circle.
#[test]
fn plain_numbers_an_inch_document_and_a_coarse_hole_are_planned() {
    for edit in BOTH {
        let f = Fix { edit, ..Fix::one(EM10, 20.0, 20.0, 8.0) }.with(|f| f.stock[2] = 22.0);
        let metric = path_of(under(&f, true).1, "metric");
        let (world, mut h) = base(&f);
        h.execute(&world, SetUnits::new(&world, Unit::Inches).expect("inch"));
        add(&world, &mut h, &f);
        assert_eq!(path_of(generated(&world, &mut h, true), "inch").moves, metric.moves);
        let (world, mut h) = base(&f);
        for (k, down) in [0.3, 0.7, 0.8, 1.1, 1.9, 2.1, 2.6, 3.1, 3.6, 4.9].into_iter().enumerate() {
            let mut p = params(&world, &f);
            if let OpParams::Bore { stepdown, .. } = &mut p {
                *stepdown = down;
            }
            let name = format!("N{k}");
            h.execute(&world, CreateOperation::new(&world, &name, EM10, SrcRef::Entity(PART.into()), p).expect("create"));
            set_planner_choice(&world, true);
            assert!(GenerateOperation::new(&world, &name).is_ok(), "stepdown {down}: {:?}", GenerateOperation::new(&world, &name).err().map(|e| e.to_string()));
        }
        let coarse = Fix { edit, holes: vec![hole(3.000_000_5, -2.000_000_5, 16.0, 20.0, 8.0)], sides: 32, ..Fix::one(EM10, 16.0, 20.0, 8.0) }.with(|f| f.stock = [80.0, 80.0, 20.0]);
        let said = |v2: bool| {
            let (world, planned) = under(&coarse, v2);
            (path_of(planned, "31"), warnings(&world))
        };
        let (path, new) = said(true);
        let r = measure_bore(&path.moves, &holes_of(&coarse));
        assert_eq!(r.problems(&holes_of(&coarse)), Vec::<String>::new(), "{}", r.line());
        let old = said(false).1;
        assert_eq!(new.is_empty(), old.is_empty(), "the shared laws read both paths alike: {new:?} and {old:?}");
    }
}

/// The settings that V2 refuses, through the application: named, with no path, and the old path stays current.
#[test]
fn each_setting_that_v2_bore_does_not_plan_is_refused_and_keeps_the_old_path() {
    let cases: [(&str, Edit); 5] = [
        ("Outside", |p| if let OpParams::Bore { pass_start, .. } = p { *pass_start = PassStart::Outside }),
        ("Ramp entry", |p| if let OpParams::Bore { entry, .. } = p { *entry = Entry3D::Ramp }),
        ("helix pitch", |p| if let OpParams::Bore { entry, links, .. } = p { (*entry, links.transition, links.helix_pitch) = (Entry3D::Helix, Some(Entry3D::Helix), 1.0) }),
        ("keep-down link", |p| if let OpParams::Bore { links, .. } = p { links.level = camcraft_app::links::Link::KeepDown }),
        ("cutter compensation", |p| if let OpParams::Bore { links, .. } = p { links.approach.compensation = camcraft_app::links::Compensation::Control }),
    ];
    for (words, edit) in cases {
        let f = Fix { edit, ..Fix::one(EM10, 20.0, 20.0, 8.0) };
        let why = refusal(under(&f, true).1, words);
        assert!(why.contains(words) && why.contains("V2 bore") && why.contains(&format!("turn {DEBUG_V2_PATHS} off")), "{why}");
        let (world, old) = under(&f, false);
        path_of(old, words);
        set_planner_choice(&world, true);
        assert_eq!(operation::status_of(&world, &model::find_by_name(&world, OP).expect("op")), OpStatus::Ok, "{words}: V2 cannot plan it, so the old path is current");
    }
}

/// A path of one planner is stale under the other, also in a file that is opened again; a V2 path is never posted.
#[test]
fn a_bore_of_one_planner_is_stale_under_the_other_and_a_v2_one_is_held_at_the_post() {
    for edit in BOTH {
        let f = Fix { edit, ..Fix::one(EM10, 20.0, 20.0, 8.0) };
        for start_v2 in [false, true] {
            let (world, planned) = under(&f, start_v2);
            path_of(planned, "stale");
            let dir = tempfile::tempdir().expect("temp dir");
            let file = dir.path().join("bore.camproj");
            project::save(&world, &file).expect("save");
            for open_v2 in [false, true] {
                let back = new_world();
                set_planner_choice(&back, open_v2);
                project::load(&back, &file).expect("load");
                let want = if open_v2 == start_v2 { OpStatus::Ok } else { OpStatus::Stale };
                assert_eq!(operation::status_of(&back, &model::find_by_name(&back, OP).expect("op")), want, "saved under {start_v2}, opened under {open_v2}");
                assert_eq!(cached(&back).map(|p| p.moves.len()), cached(&world).map(|p| p.moves.len()));
            }
            let out = dir.path().join("bore.nc");
            let posted = posting::post_setup(&world, &out).map(|_| ()).map_err(|e| e.to_string());
            if start_v2 {
                let why = posted.expect_err("a V2 path is held");
                assert!(why.contains("experimental") && why.contains(DEBUG_V2_PATHS) && !out.exists(), "{why}");
            } else {
                assert_eq!(posted, Ok(()), "the old path of the same job posts");
            }
        }
    }
}

/// Top of Part does nothing on either planner: V2 says so on the path.
#[test]
fn a_top_of_part_that_is_not_the_mouth_is_named() {
    let typed = |p: &mut OpParams| if let OpParams::Bore { top_z, .. } = p { *top_z = Height::fixed(15.0) };
    let f = Fix::one(EM10, 20.0, 20.0, 8.0);
    let (a, b) = (path_of(under(&f, true).1, "seeded"), path_of(under(&Fix { edit: typed, ..f }, true).1, "typed"));
    assert_eq!(a.moves, b.moves);
    let said = |p: &Toolpath| p.notes.iter().any(|n| n.contains("Top of Part (Z15.000) is not used"));
    assert!(!said(&a) && said(&b), "{:?}", b.notes);
}
