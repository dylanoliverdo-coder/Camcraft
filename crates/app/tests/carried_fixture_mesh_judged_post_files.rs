//! #9065: the mesh-judged warning in the two posts that take it at their
//! own place - the post for each operation (`posting_per_op`) and the post
//! for each mount (`posting_mounts`). A fixture judged by its real faces
//! warns only in the files its own setup posts in: the per-operation file
//! of the setup's op and the mount file of the setup. The two lines that
//! read the warning are pinned here: an empty list at either one turns this
//! test red (#8467's review found no committed test did).
//! Provenance: our own design (issues #8432, #8467, #9065); no vendor text
//! or asset copied.
//!
//! Gate map (#9065): covers app::posting_per_op (post_per_op),
//! app::posting_mounts (post_mounts, split), app::posting_mesh_judged
//! (texts), app::fixture_carried (carried_fixture_verdicts),
//! app::model_fidelity (set), app::posting (verification_report,
//! PostWarningKind), app::commands (CreateSetup, SetStock,
//! SetSetupProbeWorkOffset, AlignPartToSetup, TagFixture, SetPostOptions,
//! RegenerateProgram).
//! Lane shape (M4.4): the tests here run in seconds once built.

use flecs_ecs::prelude::World;

use camcraft_app::commands::{
    AddTool, AlignPartToSetup, CreateOperation, CreateSetup, GenerateOperation, History,
    ImportModel, MarkOperationReviewed, RegenerateProgram, SetPostOptions, SetSetupProbeWorkOffset, SetStock,
    TagFixture,
};
use camcraft_app::fixture_carried::carried_fixture_verdicts;
use camcraft_app::geometry::{Mesh, Point3, Triangle, cube};
use camcraft_app::machining2d::{Lead, Side};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::posting::{self, PostWarningKind};
use camcraft_app::schema::{BetweenSetups, Location, PostOptions};
use camcraft_app::setup_align::AlignPreset;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use camcraft_app::{model, model_fidelity};

const TOOL: &str = "EM-0600-4FL";
const PROBE: &str = "PRB-0400";

fn contour() -> OpParams {
    OpParams::Contour {
        floor_stock: 0.0,
        tilt: None,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(20.0),
        retract_z: Height::fixed(15.0),
        top_z: Height::fixed(10.0),
        bottom_z: Height::fixed(4.0),
        stepdown: 2.0,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        side: Side::Auto,
        lead: Lead::None,
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry: camcraft_app::machining3d::Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: camcraft_app::links::Links::PLANAR,
        chain_overrides: Vec::new(),
        finish: None,
        finish_feed: None,
        picks: Default::default(),
    }
}

fn face(cut_z: f64) -> OpParams {
    OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        tilt: None,
        blend_turns: false,
        blend_radius: None,
        stepover: 4.0,
        clearance_z: Height::fixed(30.0),
        cut_z: Height::fixed(cut_z),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    }
}

fn mesh_of(boxes: &[(Point3, Point3)]) -> Mesh {
    let tris: Vec<Triangle> = boxes
        .iter()
        .flat_map(|(a, b)| cube(*a, *b).facets.iter().copied().collect::<Vec<_>>())
        .collect();
    Mesh::from_facets(tris)
}

/// One-piece soft jaws (80 x 80, Z -10..5) with a square nest pocket
/// 25.05 from the centre each way and its floor at Z 0: the part stands in
/// the nest with the recorded mesh error (0.1 mm), the accepted case.
fn soft_jaws_mesh() -> Mesh {
    let p = |x: f64, y: f64, z: f64| Point3::new(x, y, z);
    let half = 25.05;
    mesh_of(&[
        (p(-40.0, -40.0, -10.0), p(40.0, 40.0, 0.0)),
        (p(-40.0, -40.0, 0.0), p(-half, 40.0, 5.0)),
        (p(half, -40.0, 0.0), p(40.0, 40.0, 5.0)),
        (p(-half, -40.0, 0.0), p(half, -half, 5.0)),
        (p(-half, half, 0.0), p(half, 40.0, 5.0)),
    ])
}

/// The document of the #8467 review (#9065): Setup1 states the 56 x 56
/// x 10 stock; Setup2 carries it over, sets the "Probe work offset" and
/// contours the part's sides from Z 4 up, leaving the 56 x 56 brim at
/// Z 0..4; Setup3 is turned over on soft jaws whose mesh error is
/// recorded as 0.1 mm - the flip then stands the brim at Z 6..10, clear
/// of the nest walls - with an op of its own so the warning names the
/// setup's first op.
fn review_doc() -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(
        &world,
        ImportModel::from_mesh(
            "part",
            cube(Point3::new(-25.0, -25.0, 0.0), Point3::new(25.0, 25.0, 10.0)),
        ),
    );
    let at = Location {
        pos: Point3::new(0.0, 0.0, 0.0),
        ..Default::default()
    };
    let tool = catalog()
        .into_iter()
        .find(|(n, _)| *n == TOOL)
        .map(|(_, t)| t)
        .expect("tool");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("add tool"));
    let probe = catalog()
        .into_iter()
        .find(|(n, _)| *n == PROBE)
        .map(|(_, t)| t)
        .expect("probe tool");
    h.execute(&world, AddTool::new(&world, PROBE, probe).expect("add probe tool"));

    // Setup1: the stock of 10 mm, and no op of its own.
    h.execute(
        &world,
        CreateSetup::new(&world, None, None).expect("materialize Setup1"),
    );
    h.execute(
        &world,
        SetStock::new(
            &world,
            StockShape::Box {
                dx: 56.0,
                dy: 56.0,
                dz: 10.0,
            },
            at,
        )
        .expect("Setup1 stock"),
    );

    // Setup2: the stock carried from Setup1 (no stock of its own, or the
    // carried part would be replaced by a full box), the "Probe work
    // offset", and the contour that machines the hat.
    h.execute(
        &world,
        CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"),
    );
    h.execute(
        &world,
        SetSetupProbeWorkOffset::new(&world, Some("Setup2"), true)
            .expect("probe work offset"),
    );
    h.execute(
        &world,
        CreateOperation::new(
            &world,
            "Contour2",
            TOOL,
            SrcRef::Entity("part".into()),
            contour(),
        )
        .expect("create"),
    );
    h.execute(
        &world,
        GenerateOperation::new(&world, "Contour2").expect("generate"),
    );

    // Setup3: turned over, on soft jaws with the recorded mesh error, and
    // an op of its own.
    h.execute(
        &world,
        CreateSetup::new(&world, None, Some("Setup2")).expect("Setup3"),
    );
    h.execute(
        &world,
        AlignPartToSetup::preset(&world, "Setup3", AlignPreset::FlipX).expect("flip"),
    );
    h.execute(&world, ImportModel::from_mesh("Soft jaws", soft_jaws_mesh()));
    h.execute(
        &world,
        TagFixture::new(&world, "Soft jaws", Some("Setup3")).expect("tag jaws"),
    );
    // #10060: the jaws stand in the raw block that Contour2 cuts, so their tag asks one time.
    h.execute(
        &world,
        MarkOperationReviewed::new(&world, "Contour2").expect("review of the tag"),
    );
    let e = model::find_by_name(&world, "Soft jaws").expect("jaws");
    model_fidelity::set(&world, &e, Some(0.1));
    h.execute(
        &world,
        CreateOperation::new(&world, "Brim3", TOOL, SrcRef::Stock, face(10.0))
            .expect("create"),
    );
    h.execute(
        &world,
        GenerateOperation::new(&world, "Brim3").expect("generate"),
    );
    // The probe work offset of Setup2 owns an operation of its own
    // (ProbeWCS1): regenerate the program so that it carries a path too,
    // as the proven probe documents do.
    h.execute(&world, RegenerateProgram::new(&world));
    (world, h)
}

/// A fresh, empty folder for one post.
fn tmp(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("camcraft-9065-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    dir
}

fn has_mesh_warning(warnings: &[String]) -> bool {
    warnings
        .iter()
        .any(|w| w.contains("fixture 'Soft jaws'") && w.contains("0.100 mm"))
}

/// #9065: the review document posts through both posts, and the
/// mesh-judged warning sits only in the files its own setup posts in: the
/// per-operation file of Setup3's op, and the mount file of Setup3. The
/// test is red when one of the two lines (`posting_per_op`,
/// `posting_mounts`) gives an empty list in place of the warning texts.
#[test]
fn the_mesh_judged_warning_is_only_in_the_files_it_is_about() {
    let (world, mut h) = review_doc();

    // The document is the accepted one: no gate problem, one judged
    // fixture, and the warning names the fixture and its recorded error.
    let v = carried_fixture_verdicts(&world);
    assert!(v.problems.is_empty(), "the document posts: {:?}", v.problems);
    assert_eq!(v.mesh_judged.len(), 1, "one judged fixture: {:#?}", v.mesh_judged);
    let w = &v.mesh_judged[0];
    assert!(!w.op.is_empty(), "the warning names the first op of the setup: {}", w.op);
    assert!(
        w.text.contains("fixture 'Soft jaws'") && w.text.contains("0.100 mm"),
        "{}",
        w.text
    );

    // The post for each operation: Setup3's op file carries the warning,
    // the other op's file does not.
    let dir = tmp("per-op");
    let files = posting::post_per_op(&world, &dir, "job").expect("the per-op post");
    assert!(files.len() >= 2, "one file per operation: {}", files.len());
    let brim = files
        .iter()
        .find(|f| f.op == "Brim3")
        .unwrap_or_else(|| panic!("Setup3's op file: {:?}", files.iter().map(|f| &f.op).collect::<Vec<_>>()));
    let i = brim
        .posted
        .warnings
        .iter()
        .position(|x| x.contains("fixture 'Soft jaws'") && x.contains("0.100 mm"))
        .unwrap_or_else(|| {
            panic!(
                "Setup3's per-op file carries the mesh-judged warning: {:?}",
                brim.posted.warnings
            )
        });
    assert_eq!(
        brim.posted.warning_kind(i),
        Some(PostWarningKind::FixtureMeshError),
        "the warning keeps its kind in the per-op file"
    );
    for f in files.iter().filter(|f| f.op != "Brim3") {
        assert!(
            !has_mesh_warning(&f.posted.warnings),
            "{} is not about the fixture: {:?}",
            f.op,
            f.posted.warnings
        );
    }
    let _ = std::fs::remove_dir_all(&dir);

    // The post for each mount: one file per setup, so Setup3 has its own
    // mount file (with one mount the one-file post would not reach the
    // mounts' own line). Setup3's mount file carries the warning, the
    // other mounts' files do not.
    let next = PostOptions {
        between_setups: BetweenSetups::FilePerSetup,
        ..posting::post_options(&world)
    };
    h.execute(&world, SetPostOptions::new(&world, next).expect("one file per setup"));
    let dir = tmp("mounts");
    let mounts = posting::post_mounts(&world, &dir.join("prog.nc")).expect("the mount post");
    assert!(mounts.len() >= 2, "Setup3 has its own mount: {}", mounts.len());
    let own = |m: &posting::PostedMount| m.mount.setups == vec!["Setup3".to_owned()];
    let m3 = mounts
        .iter()
        .find(|m| own(m))
        .unwrap_or_else(|| {
            panic!(
                "Setup3's mount file: {:?}",
                mounts.iter().map(|m| m.mount.setups.clone()).collect::<Vec<_>>()
            )
        });
    assert!(
        has_mesh_warning(&m3.posted.warnings),
        "Setup3's mount file carries the mesh-judged warning: {:?}",
        m3.posted.warnings
    );
    for m in mounts.iter().filter(|m| !own(m)) {
        assert!(
            !has_mesh_warning(&m.posted.warnings),
            "{:?} is not about the fixture: {:?}",
            m.mount.setups,
            m.posted.warnings
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}