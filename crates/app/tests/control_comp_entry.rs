//! Control-side and wear cutter compensation at the entry (M13.11
//! follow-ups, split out of `control_comp.rs`): a Ramp or Helix entry
//! (#3888) and a Linear lead-in or lead-out (#3891) under control or wear
//! are refused at generation by name and post nothing compensated, while
//! computer keeps them; and the pre-G41 stands of the Perpendicular lead
//! hold the finished wall clear under an oversized register and positive
//! wear (#3891). The fixture is `control_comp_support`.
//!
//! Gate map (M4.4): covers app::commands, motion::links, motion::machining2d,
//! app::model, app::operation, post::post, app::posting, app::project.

mod control_comp_support;

use flecs_ecs::prelude::World;

use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::geometry::{cube, Point3};
use camcraft_app::links::Compensation;
use camcraft_app::machining2d::{Lead, Side};
use camcraft_app::model;
use camcraft_app::operation::{OpParams, SrcRef};
use camcraft_app::post::engine;
use camcraft_app::posting;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;

use control_comp_support::{contour_params, post_text, stream, world_with_entry};

/// #3888: the box contour of `world_with` on `side` with `entry`, three
/// levels deep, generated; `Err` carries the generation's refusal.
fn ramped_world(comp: Compensation, side: Side, entry: camcraft_app::machining3d::Entry3D) -> (World, Result<(), String>) {
    let world = camcraft_app::world::new_world();
    let mut history = History::default();
    let cmd = SetStock::new(&world, StockShape::Box { dx: 100.0, dy: 100.0, dz: 5.0 }, Default::default());
    history.execute(&world, cmd.expect("box stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").map(|(_, t)| t).expect("catalog");
    history.execute(&world, AddTool::new(&world, "EM-0600-4FL", tool).expect("tool"));
    history.execute(&world, ImportModel::from_mesh("part", cube(Point3::ZERO, Point3::new(40.0, 40.0, 5.0))));
    let mut params = contour_params(comp);
    if let OpParams::Contour { side: s, entry: e, links, .. } = &mut params {
        *s = side;
        *e = entry;
        links.approach.ramp_angle = 5.0;
    }
    let cmd = CreateOperation::new(&world, "Contour1", "EM-0600-4FL", SrcRef::Entity("part".into()), params);
    history.execute(&world, cmd.expect("create contour"));
    match GenerateOperation::new(&world, "Contour1") {
        Ok(cmd) => {
            history.execute(&world, cmd);
            (world, Ok(()))
        }
        Err(e) => (world, Err(format!("{e:?}"))),
    }
}

#[test]
fn a_ramp_or_helix_before_g41_under_control_or_wear_is_refused_and_posts_nothing() {
    use camcraft_app::machining3d::Entry3D;
    // #3888: the ramp ran on the ring under G40, before the lead-in that
    // engages G41/G42 - a register over the nominal radius, or a positive
    // wear value, cut the wall. The generation now refuses it by name, and
    // the post gate writes no compensated program. The door reads only the
    // parameters, before any geometry: the motion pin
    // `a_ramp_or_helix_under_control_or_wear_is_refused_by_name_on_both_sides`
    // holds the bore side (Side::Inside), which a whole-model source refuses.
    for comp in [Compensation::Control, Compensation::Wear] {
        for side in [Side::Outside, Side::Auto] {
            for (entry, name) in [(Entry3D::Ramp, "Ramp"), (Entry3D::Helix, "Helix")] {
                let (world, made) = ramped_world(comp, side, entry);
                let why = made.expect_err("a ramp before G41/G42 must refuse");
                let want = format!("{} compensation does not ride a {name} entry", comp.label());
                assert!(why.contains(&want), "{comp:?} {side:?} {name}: {why}");
                let e = model::find_by_name(&world, "Contour1").expect("op");
                assert!(model::toolpath_of(&world, &e).is_none(), "no path under a refused generation");
                let mut path = std::env::temp_dir();
                path.push(format!("camcraft_3888_{}_{comp:?}_{side:?}_{name}.nc", std::process::id()));
                if let Ok(posted) = posting::post_setup(&world, &path) {
                    assert!(
                        !posted.program.contains("G41") && !posted.program.contains("G42"),
                        "no compensated program from a refused op: {}",
                        posted.program
                    );
                }
                let _ = std::fs::remove_file(&path);
            }
        }
    }
}

#[test]
fn a_wall_side_ramp_in_computer_posts_its_ramp_without_comp_words() {
    use camcraft_app::machining3d::Entry3D;
    // #3888 leaves computer compensation as it was: the ramp stands, no span.
    let (world, made) = ramped_world(Compensation::Computer, Side::Outside, Entry3D::Ramp);
    made.expect("computer ramp generates");
    let e = model::find_by_name(&world, "Contour1").expect("op");
    let cache = model::toolpath_of(&world, &e).expect("cache");
    assert!(cache.path.comps.is_empty());
    let ramps = cache.path.moves.iter().filter(|m| {
        m.kind == camcraft_app::cl::MoveKind::Feed && m.to.z < m.from.z && (m.to.x != m.from.x || m.to.y != m.from.y)
    });
    assert!(ramps.count() >= 2, "the zig-zag ramp stands: {:?}", cache.path.notes);
    let out = engine::run(&post_text("fanuc"), &posting::machine_value(&world), &stream(&world)).unwrap();
    assert!(!out.program.contains("G41") && !out.program.contains("G42"), "{}", out.program);
}

/// #3891: a Contour under control or wear with a Linear lead-in or
/// lead-out, generated; `Err` carries the generation's refusal.
fn linear_world(comp: Compensation, lead: Lead, lead_out: Option<Lead>) -> (World, Result<(), String>) {
    let world = camcraft_app::world::new_world();
    let mut history = History::default();
    let cmd = SetStock::new(&world, StockShape::Box { dx: 100.0, dy: 100.0, dz: 5.0 }, Default::default());
    history.execute(&world, cmd.expect("box stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").map(|(_, t)| t).expect("catalog");
    history.execute(&world, AddTool::new(&world, "EM-0600-4FL", tool).expect("tool"));
    history.execute(&world, ImportModel::from_mesh("part", cube(Point3::ZERO, Point3::new(10.0, 10.0, 5.0))));
    let mut params = contour_params(comp);
    if let OpParams::Contour { lead: l, links, .. } = &mut params {
        *l = lead;
        links.approach.lead_out = lead_out;
    }
    let cmd = CreateOperation::new(&world, "Contour1", "EM-0600-4FL", SrcRef::Entity("part".into()), params);
    history.execute(&world, cmd.expect("create contour"));
    match GenerateOperation::new(&world, "Contour1") {
        Ok(cmd) => {
            history.execute(&world, cmd);
            (world, Ok(()))
        }
        Err(e) => (world, Err(format!("{e:?}"))),
    }
}

#[test]
fn a_linear_lead_in_or_out_under_control_or_wear_is_refused_and_posts_nothing() {
    // #3891: a Linear lead's start (and the mirrored lead-out's end)
    // ride the ring's own offset line, so the Plunge's dive there - and
    // the Arc entry's chord, tangent to the lead - post under G40 one
    // nominal radius off the finished wall: a register over the nominal
    // radius, or a positive wear value, cut the wall before G41/G42
    // engages. The generation refuses the shape by name, and the post
    // gate writes no compensated program. The bore side is held by the
    // motion pin `a_linear_lead_under_control_or_wear_is_refused_by_name_on_both_sides`.
    for comp in [Compensation::Control, Compensation::Wear] {
        for (lead, lead_out, end) in [
            (Lead::Linear { length: 6.0 }, Some(Lead::Perpendicular { length: 6.0 }), "lead-in"),
            (Lead::Perpendicular { length: 6.0 }, Some(Lead::Linear { length: 6.0 }), "lead-out"),
        ] {
            let (world, made) = linear_world(comp, lead, lead_out);
            let why = made.expect_err("a Linear lead under compensation must refuse");
            let want = format!("{} compensation does not ride a Linear {end}", comp.label());
            assert!(why.contains(&want), "{comp:?} {end}: {why}");
            assert!(why.contains("pick the Perpendicular"), "{comp:?} {end}: {why}");
            let e = model::find_by_name(&world, "Contour1").expect("op");
            assert!(model::toolpath_of(&world, &e).is_none(), "no path under a refused generation");
            let mut path = std::env::temp_dir();
            path.push(format!("camcraft_3891_linear_{}_{}_{comp:?}_{end}.nc", std::process::id(), lead_out.is_some()));
            if let Ok(posted) = posting::post_setup(&world, &path) {
                assert!(
                    !posted.program.contains("G41") && !posted.program.contains("G42"),
                    "no compensated program from a refused op: {}",
                    posted.program
                );
            }
            let _ = std::fs::remove_file(&path);
        }
        // Computer takes both Linear ends: the option narrows only the
        // compensated modes.
        let (world, made) = linear_world(
            Compensation::Computer,
            Lead::Linear { length: 6.0 },
            Some(Lead::Linear { length: 6.0 }),
        );
        made.expect("computer takes the Linear lead");
        let e = model::find_by_name(&world, "Contour1").expect("op");
        let cache = model::toolpath_of(&world, &e).expect("cache");
        assert!(cache.path.comps.is_empty(), "computer records no span");
    }
}

/// #3891: the XY clearance of one position from the finished wall - the
/// part's 10 x 10 box (the fixture cuts it with no stock to leave).
fn wall_clear(x: f64, y: f64) -> f64 {
    let ox = (0.0 - x).max(x - 10.0);
    let oy = (0.0 - y).max(y - 10.0);
    ox.max(0.0).hypot(oy.max(0.0))
}

/// #3891: every position the machine stands at while G40 is active,
/// read from a Fanuc program's absolute X/Y words: the stands between
/// the cancels and the engages (each G41 line contributes the stand
/// before it - the dive point - and each G40 line's end is itself a
/// nominal stand). The G91 tail is not read.
fn under_g40_stands(program: &str) -> Vec<(f64, f64)> {
    let mut out = Vec::new();
    let (mut x, mut y) = (0.0f64, 0.0f64);
    let mut have = [false; 2];
    let mut comp = false;
    'lines: for raw in program.lines() {
        let line = match raw.find('(') {
            Some(i) => &raw[..i],
            None => raw,
        };
        for w in line.split_whitespace() {
            match w {
                "G91" => break 'lines,
                "G40" => comp = false,
                "G41" | "G42" => {
                    if have[0] && have[1] {
                        out.push((x, y));
                    }
                    comp = true;
                }
                _ => {}
            }
            if let Some(v) = w.strip_prefix('X')
                && let Ok(v) = v.parse::<f64>()
            {
                x = v;
                have[0] = true;
            }
            if let Some(v) = w.strip_prefix('Y')
                && let Ok(v) = v.parse::<f64>()
            {
                y = v;
                have[1] = true;
            }
        }
        if !comp && have[0] && have[1] {
            out.push((x, y));
        }
    }
    out
}

#[test]
fn the_entry_descents_before_g41_hold_the_wall_clear_under_an_oversized_register_and_positive_wear() {
    use camcraft_app::machining3d::Entry3D;
    // #3891: the pre-engage moves post at the nominal centre under G40.
    // An oversized register - 5.0 mm on the Ø6 tool, 2 mm over its
    // nominal radius 3 - and a positive wear value - 1.0 mm, the
    // effective radius 4.0 - must not touch the finished wall there.
    // The Perpendicular lead holds the dive point (and the Arc entry's
    // chord, which lands on it) its 6 mm length beyond the nominal
    // radius: 9 mm off the part, the closest stand before G41.
    for comp in [Compensation::Control, Compensation::Wear] {
        let reach = match comp {
            Compensation::Control => 5.0,
            _ => 3.0 + 1.0,
        };
        for entry in [Entry3D::Plunge, Entry3D::Arc] {
            let (world, _) = world_with_entry(comp, entry);
            let out = engine::run(&post_text("fanuc"), &posting::machine_value(&world), &stream(&world)).unwrap();
            assert!(out.warnings.is_empty(), "{comp:?} {entry:?}: {:?}", out.warnings);
            assert!(out.program.contains("G41"), "{comp:?} {entry:?}: a compensated program: {}", out.program);
            let stands = under_g40_stands(&out.program);
            assert!(stands.len() >= 2, "{comp:?} {entry:?}: the program states its stands: {}", out.program);
            let gaps: Vec<f64> = stands.iter().map(|&(x, y)| wall_clear(x, y)).collect();
            let worst = gaps.iter().copied().fold(f64::INFINITY, f64::min);
            assert!(
                (worst - 9.0).abs() <= 0.01,
                "{comp:?} {entry:?}: the closest pre-G41 stand is {worst:.3} mm off the wall, \
                 not the radius 3 plus the lead 6: {}",
                out.program
            );
            assert!(
                worst > reach,
                "{comp:?} {entry:?}: the register {reach} mm reaches within {worst:.3} mm of the wall: {}",
                out.program
            );
        }
    }
}
