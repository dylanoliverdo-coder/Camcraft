//! #3331: real documents, generated moves and Fanuc posts for the final turning picks.
//! Provenance: the turning suites' original parting, crown and piloted-bore fixtures.

use camcraft_app::cl::{Move, MoveKind};
use camcraft_app::commands::{CreateOperation, EditOperationParams, GenerateOperation, History, SelectPost};
use camcraft_app::geometry::Point3;
use camcraft_app::operation::{OpParams, OpStatus, OpType, SrcRef};
use camcraft_app::path_picks::{PathPick, PickRole};
use camcraft_app::schema::PostRef;
use flecs_ecs::prelude::World;

use crate::common::bore::{bore_params, bore_world, cache, pilot, pilot_of, rho, set_orientation, status};
use crate::turning_blade::{blade_world, part_params};
use crate::turning_form::{form_params, form_world};

const KINDS: [OpType; 3] = [OpType::Part, OpType::FormTurning, OpType::BoringTurning];

fn fixture(ty: OpType) -> (World, History, OpParams, &'static str) {
    match ty {
        OpType::Part => {
            let (w, h) = blade_world();
            (w, h, part_params(-10.0), "GT-0300")
        }
        OpType::FormTurning => {
            let (w, mut h) = form_world();
            h.execute(
                &w,
                SelectPost::new(&w, PostRef::Named("Fanuc Lathe".into())).expect("lathe post"),
            );
            (w, h, form_params(), "FG-0600-04")
        }
        OpType::BoringTurning => {
            let (w, mut h) = bore_world();
            pilot(&w, &mut h);
            // #8351: these picks are written for the bar that rides away
            // from the chuck (orientation 4): in down the axis to the
            // window's bottom, out at its top.
            set_orientation(&w, &mut h, "BR-1000", 4);
            (w, h, bore_params(), "BR-1000")
        }
        _ => unreachable!(),
    }
}

fn create(w: &World, h: &mut History, params: OpParams, tool: &str) {
    h.execute(
        w,
        CreateOperation::new(w, "Op", tool, SrcRef::Entity("bar".into()), params).expect("create operation"),
    );
}

fn generate(w: &World, h: &mut History) -> Vec<Move> {
    h.execute(w, GenerateOperation::new(w, "Op").expect("generate operation"));
    let cached = cache(w, "Op").expect("cached path");
    assert_eq!(status(w, "Op"), OpStatus::Ok, "{:?}", cached.warnings);
    assert!(cached.path.is_chained());
    cached.path.moves
}

fn pick(z: f64, x: f64) -> PathPick {
    PathPick {
        xy: camcraft_app::geo2d::Point2::new(x, 0.0),
        z: Some(z),
    }
}

fn endpoints(ty: OpType, path: &[Move]) -> (PathPick, PathPick) {
    let mut feeds = path.iter().filter(|m| m.kind == MoveKind::Feed);
    let first = feeds.next().expect("first feed");
    let last = feeds.next_back().unwrap_or(first);
    let (r0, r1) = match ty {
        OpType::BoringTurning => (5.0, 5.1), // r5.6 pilot, r0.4 nose
        _ => (13.25, 14.5),
    };
    (pick(first.to.z, r0), pick(last.to.z, r1))
}

fn matches(q: Point3, p: PathPick) -> bool {
    (rho(q) - p.xy.x).abs() < 1e-8 && (q.z - p.z.unwrap()).abs() < 1e-8
}

fn edit(w: &World, h: &mut History, p: &OpParams, start: Option<PathPick>, exit: Option<PathPick>) {
    let mut p = p.clone();
    let picks = p.path_picks_mut().expect("turning picks");
    picks.start = start.into_iter().collect();
    picks.exit = exit.into_iter().collect();
    h.execute(w, EditOperationParams::new(w, "Op", p).expect("edit picks"));
}

#[test]
fn final_turning_picks_hold_exact_feed_endpoints_and_undo_restores_the_path() {
    for ty in KINDS {
        let (w, mut h, p, tool) = fixture(ty);
        create(&w, &mut h, p.clone(), tool);
        let plain = generate(&w, &mut h);
        let (start, exit) = endpoints(ty, &plain);
        edit(&w, &mut h, &p, Some(start), Some(exit));
        let path = generate(&w, &mut h);
        let first = path.iter().position(|m| m.kind == MoveKind::Feed).unwrap();
        let last = path.iter().rposition(|m| m.kind == MoveKind::Feed).unwrap();
        assert!(
            matches(path[first].from, start) && matches(path[last].to, exit),
            "{ty:?}"
        );
        assert_eq!(path[first - 1].kind, MoveKind::Rapid);
        assert_eq!(path[last + 1].kind, MoveKind::Rapid);
        let native: Vec<_> = plain.iter().filter(|m| m.kind == MoveKind::Feed).collect();
        let picked: Vec<_> = path.iter().filter(|m| m.kind == MoveKind::Feed).collect();
        assert_eq!(
            picked.len(),
            native.len() + 1,
            "{ty:?}: all original passes and the exit"
        );
        for (a, b) in picked.iter().zip(native) {
            assert_eq!((a.to, a.feed), (b.to, b.feed), "{ty:?}: native depths and feeds");
        }
        if ty == OpType::BoringTurning {
            assert_eq!(path.first(), plain.first(), "centred axial entry");
            assert_eq!(path.last(), plain.last(), "centred axial retract");
        }
        assert!(h.undo(&w) && h.undo(&w), "undo the generate and the edit");
        let op = camcraft_app::model::find_by_name(&w, "Op").unwrap();
        let restored = camcraft_app::model::operation_of(&w, &op).unwrap();
        assert_eq!(
            camcraft_app::operation::generate(&w, &restored, "Op").unwrap().0.moves,
            plain
        );
        assert!(h.redo(&w) && h.redo(&w), "redo the edit and generate");
        assert_eq!(cache(&w, "Op").unwrap().path.moves, path);
    }
}

fn refusal(w: &World, label: &str, role: PickRole, reason: &str) {
    let why = GenerateOperation::new(w, "Op")
        .err()
        .expect("unsafe pick must fail generation")
        .to_string();
    assert!(
        why.contains(label) && why.contains(&format!("{} point", role.word())) && why.contains(reason),
        "{why}"
    );
}

#[test]
fn final_turning_picks_refuse_an_axial_shift_or_wrong_radius_by_kind_and_role() {
    for ty in KINDS {
        let (w, mut h, p, tool) = fixture(ty);
        create(&w, &mut h, p.clone(), tool);
        let (a, b) = endpoints(ty, &generate(&w, &mut h));
        for (role, endpoint) in [(PickRole::Start, a), (PickRole::Exit, b)] {
            let z = endpoint.z.unwrap();
            let wrong_r = if ty == OpType::BoringTurning { 4.0 } else { 3.0 };
            let mut off_plane = endpoint;
            off_plane.xy.y = 0.2;
            for (bad, reason) in [
                if ty == OpType::BoringTurning {
                    (pick(z + 0.2, endpoint.xy.x), "align")
                } else {
                    // Point in air beyond the free face, transfer through the bar.
                    (pick(70.0, 3.0), "stock")
                },
                (
                    pick(z, wrong_r),
                    if ty == OpType::BoringTurning {
                        "centred"
                    } else {
                        "stock"
                    },
                ),
                (pick(z, -endpoint.xy.x), "approach side"),
                (off_plane, "lathe (Z, X) plane"),
            ] {
                edit(
                    &w,
                    &mut h,
                    &p,
                    (role == PickRole::Start).then_some(bad),
                    (role == PickRole::Exit).then_some(bad),
                );
                refusal(&w, ty.info().label, role, reason);
            }
            let dir = tempfile::tempdir().unwrap();
            let nc = dir.path().join("unsafe.nc");
            assert!(
                camcraft_app::posting::post_setup(&w, &nc).is_err(),
                "{ty:?}: the old path cannot post for a bad pick"
            );
            assert!(!nc.exists());
        }
    }
}

#[test]
fn boring_start_pick_needs_a_real_pilot_for_the_whole_bar() {
    for (drill, hint) in [("DR-0400-L", 2.05), ("DR-1100-L", 5.65)] {
        let (w, mut h) = bore_world();
        pilot_of(&w, &mut h, drill, hint);
        set_orientation(&w, &mut h, "BR-1000", 4); // #8351: the walk away from the chuck
        let mut p = bore_params();
        // In the smaller pilot the entire centred bar cannot enter. In the
        // larger one its centred entry clears, but the nose at r5.5 reaches
        // r5.9 and the radial rapid would begin cutting the wall early.
        let r = if drill == "DR-0400-L" { 5.0 } else { 5.5 };
        p.path_picks_mut().unwrap().start = vec![pick(-10.0, r)];
        create(&w, &mut h, p, "BR-1000");
        refusal(&w, "Boring", PickRole::Start, "stock");
    }
}

#[test]
fn boring_exit_cannot_feed_the_head_through_material_above_the_last_station() {
    let (w, mut h) = bore_world();
    let mut drill = crate::common::bore::catalog_tool("DR-0400");
    drill.diameter = 10.7;
    drill.shank_d = 10.7;
    drill.flute_len = 70.0;
    h.execute(
        &w,
        camcraft_app::commands::AddTool::new(&w, "pilot-10.7", drill).unwrap(),
    );
    pilot_of(&w, &mut h, "pilot-10.7", 5.4);
    set_orientation(&w, &mut h, "BR-1000", 4); // #8351: the walk away from the chuck
    let p = bore_params();
    create(&w, &mut h, p.clone(), "BR-1000");
    // The r5.2 centred assembly fits the r5.35 pilot, but the head at
    // the r5.6 wall nose reaches beyond the pilot above the cut's top.
    // Both exits require a safe radial withdrawal from this wall.
    for exit in [pick(40.0, 5.0), pick(52.0, 4.8)] {
        edit(&w, &mut h, &p, None, Some(exit));
        refusal(&w, "Boring", PickRole::Exit, "stock");
    }
}

#[test]
fn part_picks_keep_the_flank_and_back_stock_on_either_piece() {
    for kept in [
        camcraft_app::turning::PartKept::CutOff,
        camcraft_app::turning::PartKept::Chuck,
    ] {
        let (w, mut h, mut p, tool) = fixture(OpType::Part);
        let OpParams::Part { kerf, .. } = &mut p else {
            unreachable!()
        };
        kerf.kept = kept;
        kerf.back_stock = 0.5;
        create(&w, &mut h, p.clone(), tool);
        let (start, exit) = endpoints(OpType::Part, &generate(&w, &mut h));
        let z = match kept {
            camcraft_app::turning::PartKept::CutOff => -12.0,
            camcraft_app::turning::PartKept::Chuck => -8.0,
        };
        assert!((start.z.unwrap() - z).abs() < 1e-8);
        edit(&w, &mut h, &p, Some(start), Some(exit));
        let path = generate(&w, &mut h);
        assert!(
            path.iter().any(|m| m.kind == MoveKind::Feed && rho(m.to) < 1e-8),
            "the blade still severs the bar"
        );
        assert!(
            path.iter()
                .filter(|m| m.kind == MoveKind::Feed)
                .all(|m| (m.to.z - z).abs() < 1e-8)
        );
    }
}

#[test]
fn blade_and_crown_flank_hits_block_generation_and_live_posting() {
    use camcraft_app::commands::{ImportModel, SetFixtureFixed, TagFixture};
    for ty in [OpType::Part, OpType::FormTurning] {
        let (w, mut h, p, tool) = fixture(ty);
        create(&w, &mut h, p.clone(), tool);
        let plain = generate(&w, &mut h);
        let first = plain.iter().find(|m| m.kind == MoveKind::Feed).unwrap();
        // The actual radial direction of this kerf, as emitted by its kernel.
        let r = rho(first.from);
        let centre = Point3::new(39.0 * first.from.x / r, 39.0 * first.from.y / r, first.from.z - 1.0);
        let d = Point3::new(0.15, 0.15, 0.1);
        let dir = tempfile::tempdir().unwrap();
        let bad = pick(first.to.z, 40.0);
        edit(&w, &mut h, &p, Some(bad), None);
        generate(&w, &mut h);
        camcraft_app::posting::post_setup(&w, &dir.path().join("clear.nc")).unwrap();
        let high = Point3::new(centre.x + d.x, centre.y + d.y, centre.z + d.z);
        let cube = camcraft_app::geometry::cube(centre - d, high);
        h.execute(&w, ImportModel::from_mesh("stop", cube));
        h.execute(&w, TagFixture::new(&w, "stop", None).unwrap());
        h.execute(&w, SetFixtureFixed::new(&w, "stop", true).unwrap());
        let live = dir.path().join("new-fixture.nc");
        let why = camcraft_app::posting::post_setup(&w, &live).unwrap_err();
        assert!(
            why.contains(ty.info().label) && why.contains("start point") && why.contains("stop"),
            "{why}"
        );
        assert!(!live.exists());
        edit(&w, &mut h, &p, None, None);
        generate(&w, &mut h);
        camcraft_app::posting::post_setup(&w, &dir.path().join("automatic.nc"))
            .expect("the automatic kerf clears the fixture");
        for role in [PickRole::Start, PickRole::Exit] {
            edit(
                &w,
                &mut h,
                &p,
                (role == PickRole::Start).then_some(bad),
                (role == PickRole::Exit).then_some(bad),
            );
            refusal(&w, ty.info().label, role, "fixture");
        }
    }
}

#[test]
fn exterior_picks_change_station_in_air_and_keep_the_native_kerf_or_valley() {
    for ty in [OpType::Part, OpType::FormTurning] {
        let (w, mut h, p, tool) = fixture(ty);
        create(&w, &mut h, p.clone(), tool);
        let (native_start, native_exit) = endpoints(ty, &generate(&w, &mut h));
        let start = pick(native_start.z.unwrap() + 2.25, native_start.xy.x);
        let exit = pick(native_exit.z.unwrap() - 1.75, native_exit.xy.x);
        edit(&w, &mut h, &p, Some(start), Some(exit));
        let path = generate(&w, &mut h);
        for rapid in path.iter().filter(|m| m.kind == MoveKind::Rapid) {
            assert!(
                (rho(rapid.to) - rho(rapid.from)).abs() < 1e-8 || (rapid.to.z - rapid.from.z).abs() < 1e-8,
                "{ty:?}: each rapid moves on one axis"
            );
        }
        let mut feeds = path.iter().filter(|m| m.kind == MoveKind::Feed);
        let first = feeds.next().unwrap();
        let last = feeds.next_back().unwrap();
        assert!(
            matches(first.from, start) && matches(first.to, native_start),
            "{ty:?}: start transfers in air"
        );
        assert!(
            matches(last.from, native_exit) && matches(last.to, exit),
            "{ty:?}: exit transfers in air"
        );
        assert!(
            feeds.all(|m| (m.from.z - m.to.z).abs() < 1e-8),
            "{ty:?}: radial cuts only"
        );
    }
}

#[test]
fn boring_picks_split_the_centred_approach_and_retract_at_the_requested_z() {
    let (w, mut h, p, tool) = fixture(OpType::BoringTurning);
    create(&w, &mut h, p.clone(), tool);
    let plain = generate(&w, &mut h);
    let centre = rho(plain.first().unwrap().from);
    let (start, exit) = (pick(20.0, centre), pick(52.0, centre));
    edit(&w, &mut h, &p, Some(start), Some(exit));
    let path = generate(&w, &mut h);
    let mut feeds = path.iter().filter(|m| m.kind == MoveKind::Feed);
    let approach = feeds.next().unwrap();
    let retract = feeds.next_back().unwrap();
    assert!(matches(approach.from, start) && matches(approach.to, pick(-10.0, centre)));
    assert!(matches(retract.to, exit) && matches(retract.from, pick(40.0, centre)));
    assert!(
        feeds.eq(plain.iter().filter(|m| m.kind == MoveKind::Feed)),
        "the ride and radial plunge stay intact"
    );
}

#[test]
fn the_centred_boring_air_feed_cannot_cut_ahead_of_a_shallow_pilot() {
    let (w, mut h, mut p, tool) = fixture(OpType::BoringTurning);
    let e = camcraft_app::model::find_by_name(&w, "AX0").unwrap();
    let mut drill = camcraft_app::model::operation_of(&w, &e).unwrap().params;
    let OpParams::Drill { holes, .. } = &mut drill else {
        unreachable!()
    };
    holes[0].floor_z = 5.0;
    h.execute(&w, EditOperationParams::new(&w, "AX0", drill).unwrap());
    h.execute(&w, GenerateOperation::new(&w, "AX0").unwrap());
    assert_eq!(status(&w, "AX0"), OpStatus::Ok);
    p.path_picks_mut().unwrap().start = vec![pick(20.0, 4.8)];
    create(&w, &mut h, p, tool);
    // The rapid from home to the pick clears. Only the subsequent feed
    // toward the bottom of the ride reaches the solid below the pilot.
    refusal(&w, "Boring", PickRole::Start, "stock");
}

#[path = "final_picks_post.rs"]
mod post;
