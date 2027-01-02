//! The path kernel works in CamCraft only (`camcraft_pathkernel::host`): a
//! program that is not CamCraft gets no region and no plan, and CamCraft
//! gets them when it selects the V2 planner.
//!
//! Gate map: covers app::operation (planner_choice), pathkernel::host.
//!
//! A target of its own: the flag belongs to the process, and each other
//! test that starts the V2 planner sets it. Only one test here touches it.

use camcraft_app::operation::planner_choice::Planner;
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop as Ring, Point2, Region};
use camcraft_motion::links::Links;
use camcraft_motion::machining2d::{CornerRelief, PocketParams, PocketStrategy, pocket_v2};
use camcraft_motion::pathkernel::entry::ExactHelix;
use camcraft_motion::pathkernel::region::EMPTY_CENTER;
use camcraft_motion::pathkernel::{
    Bounds, Chain, ChainRegion, MaterialSide, PlanarRegion, PlannerEngine, Selection, ToolShape, WorkPlane, host, plan::Plan, region as area,
};

const REFUSED: Option<&str> = Some("Error 0; no_usecase - contact maintainer");

/// What each door of the kernel says: a region of chains, a region of an
/// area by its parts (an empty one, so that an open door names that), an
/// area of a picked square, an exact helix (the Helical bore), and a plan.
fn doors() -> [Option<&'static str>; 5] {
    let at = |x: f64, y: f64| Point2::new(x, y);
    let plane = || WorkPlane::planar([0.0; 3], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]).expect("a plane");
    let tool = || ToolShape::disc(3.0, 0.0, true, 10.0).expect("a tool");
    let line = Selection::new(vec![Chain::open(vec![at(0.0, 0.0), at(10.0, 0.0)]).expect("a line")]).expect("a selection");
    let square = Selection::face(vec![at(0.0, 0.0), at(40.0, 0.0), at(40.0, 40.0), at(0.0, 40.0)], Vec::new()).expect("a square");
    let bounds = Bounds::new(None, Region::default(), 0.0, -5.0).expect("the bounds");
    let none = Region::default;
    [
        ChainRegion::new(plane(), &line, none(), tool()).err().map(|r| r.reason()),
        PlanarRegion::new(plane(), none(), MaterialSide::Inside, Vec::new(), Vec::new(), none(), none(), tool()).err().map(|r| r.reason()),
        area(&square, MaterialSide::Inside, &bounds, plane(), tool(), 0.0).err().map(|r| r.reason()),
        ExactHelix::new(at(0.0, 0.0), 3.0, 3.0, 0.0, 2.0, -5.0, true).err().map(|r| r.reason()),
        Plan::new(Vec::new()).err().map(|r| r.reason()),
    ]
}

/// A V2 pocket with an island: its moves come from no part of the kernel.
fn pocket_with_an_island() -> Result<usize, String> {
    let ring = |r: f64| Ring::new((0..128).map(|i| f64::from(i) * std::f64::consts::TAU / 128.0).map(|a| Point2::new(r * a.cos(), r * a.sin())).collect()).expect("a ring");
    let walls = Region::new(vec![ring(20.0), ring(6.0)]).expect("the walls");
    let p = PocketParams {
        tool_diameter: 6.0,
        stepover: 2.0,
        stock_to_leave: 0.0,
        clearance_z: 5.0,
        top_z: 0.0,
        bottom_z: -2.0,
        stepdown: 2.0,
        feed: 600.0,
        plunge_feed: 200.0,
        climb: true,
        strategy: PocketStrategy::Waterline,
        retract_z: None,
        entry: Entry3D::Helix,
        helix_radius: 1.5,
        optimal_load: 0.1,
        blend_turns: false,
        blend_radius: None,
        links: Links::PLANAR,
    };
    pocket_v2(&p, &walls, &CornerRelief::default()).map(|path| path.moves.len()).map_err(|e| e.to_string())
}

#[test]
fn a_different_program_gets_no_path() {
    if host::FOR_TESTS {
        println!("skipped: built together with the tests of the kernel, which open it");
        return;
    }
    assert_eq!(doors(), [REFUSED; 5]);
    let refused = pocket_with_an_island().expect_err("no path");
    assert!(refused.contains("Error 0; no_usecase - contact maintainer"), "{refused}");
    // The old planner does not open the kernel.
    assert_eq!(Planner { env: None, v2: false }.engine(), PlannerEngine::Old);
    assert_eq!(doors(), [REFUSED; 5]);
    // CamCraft selects the V2 planner.
    assert_eq!(Planner { env: None, v2: true }.engine(), PlannerEngine::New);
    assert_eq!(doors(), [None, Some(EMPTY_CENTER), None, None, None]);
    let moves = pocket_with_an_island().expect("a path in CamCraft");
    assert!(moves > 100, "{moves} moves");
}

/// The entries of a `Cargo.toml` that turn on the feature `tests` of the
/// kernel outside `[dev-dependencies]`: with one of them each program that
/// is built from the crate has an open kernel. An entry goes on until its
/// brackets close; a table of one dependency is one entry.
fn opens_the_kernel(manifest: &str) -> Vec<String> {
    let own = manifest.contains("name = \"camcraft-pathkernel\"");
    let (mut section, mut entries, mut open) = (String::new(), Vec::<(String, String)>::new(), false);
    for line in manifest.replace('\'', "\"").lines().map(|l| l.split('#').next().unwrap_or("").trim().to_string()) {
        let one_table = section.contains("dependencies.");
        if !open && line.starts_with('[') {
            section = line;
            entries.push((section.clone(), String::new()));
            continue;
        }
        match entries.last_mut() {
            Some((s, e)) if *s == section && (open || one_table) => e.push_str(&line),
            _ => entries.push((section.clone(), line)),
        }
        let text = &entries.last().expect("an entry").1;
        open = text.matches(['[', '{']).count() > text.matches([']', '}']).count();
    }
    let opens = |(section, entry): &(String, String)| {
        let names = section.contains("camcraft-pathkernel") || entry.contains("camcraft-pathkernel") || (own && section == "[features]" && entry.starts_with("default"));
        names && (entry.contains("\"tests\"") || entry.contains("camcraft-pathkernel/tests")) && !section.contains("dev-dependencies")
    };
    entries.iter().filter(|e| opens(e)).map(|(s, e)| format!("{s} {e}")).collect()
}

#[test]
fn no_shipped_crate_opens_the_kernel_by_its_feature() {
    let kernel = "camcraft-pathkernel = { workspace = true, features = [\"tests\"] }\n";
    for bad in [
        format!("[dependencies]\n{kernel}"),
        format!("[target.'cfg(unix)'.dependencies]\n{kernel}"),
        format!("[dependencies]\n{}", kernel.replace("[\"tests\"]", "[\n    \"tests\",\n]")),
        format!("[dependencies]\n{}", kernel.replace('"', "'")),
        "[dependencies.camcraft-pathkernel]\nfeatures = [\"tests\"]\n".to_string(),
        "[dependencies.pk]\npackage = \"camcraft-pathkernel\"\nfeatures = [\"tests\"]\n".to_string(),
        "[features]\ndefault = [\"camcraft-pathkernel/tests\"]\n".to_string(),
        "[package]\nname = \"camcraft-pathkernel\"\n[features]\ndefault = [\"tests\"]\ntests = []\n".to_string(),
    ] {
        assert_eq!(opens_the_kernel(&bad).len(), 1, "{bad}");
    }
    let good = format!("[package]\nname = \"camcraft-pathkernel\"\n[features]\ntests = []\n[dependencies]\nserde = \"1\"\n[dev-dependencies]\n{kernel}");
    assert!(opens_the_kernel(&good).is_empty(), "{:?}", opens_the_kernel(&good));
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = vec![root.join("Cargo.toml"), root.join("xtask/Cargo.toml")];
    files.extend(std::fs::read_dir(root.join("crates")).expect("the crates").map(|e| e.expect("a crate").path().join("Cargo.toml")).filter(|p| p.is_file()));
    assert!(files.len() > 10, "the manifests of the workspace: {files:?}");
    for f in files {
        let text = std::fs::read_to_string(&f).expect("a manifest");
        assert!(opens_the_kernel(&text).is_empty(), "{}: {:?}", f.display(), opens_the_kernel(&text));
    }
}

/// Each `pub fn .._v2` of `camcraft-motion` that gives a path asks first
/// whether the program is CamCraft: the route behind it can make moves
/// without a part of the kernel.
#[test]
fn each_v2_planner_asks_first() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../motion/src/machining2d");
    let mut seen = Vec::new();
    for file in std::fs::read_dir(dir).expect("the planners").map(|e| e.expect("a file").path()).filter(|p| p.extension().is_some_and(|x| x == "rs")) {
        let text = std::fs::read_to_string(&file).expect("a planner");
        for part in text.split("\npub fn ").skip(1) {
            let (name, body) = (part.split('(').next().unwrap_or(""), part.split_once(" {\n"));
            let Some((head, body)) = body else { continue };
            if name.ends_with("_v2") && head.contains("-> Result<Toolpath") {
                assert!(body.trim_start().starts_with("crate::machining2d::v2_shared::camcraft_only("), "{name} in {}", file.display());
                seen.push(name.to_string());
            }
        }
    }
    seen.sort();
    assert_eq!(seen, ["adaptive_v2", "bore_v2", "circular_v2", "contour_v2", "face_v2", "offset_v2", "pocket_v2", "trochoid_v2"]);
}
