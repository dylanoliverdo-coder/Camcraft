//! Pattern-copy expansion of a stock simulation plan (#9266).
//!
//! [`super::plan_ops`] reads each operation's cached moves once at its own
//! place. When operations belong to active pattern folders, this module
//! expands them at their posted copy shifts through
//! [`camcraft_cl::transform::translate`] so setup probes and standing-stock
//! simulations see cuts at copy 2+, including folders whose copy 1 is off.
//!
//! Provenance: our own design; transforms reuse `camcraft_cl::transform`.

use std::collections::{HashMap, HashSet};

use crate::cl::Toolpath;
use crate::cl::transform::translate;
use flecs_ecs::prelude::{Entity, World};

use super::{plan_ops, Planned};

/// Same work caps as `rest::copies` so pattern grids cannot blow up the sim.
pub(crate) const MOST_PLACED_COPIES: usize = 256;
pub(crate) const MOST_PLACED_MOVES: usize = 1_000_000;

/// Whether `name` is in a pattern folder whose folder entity is not suppressed.
pub(crate) fn active_folder_of(world: &World, name: &str) -> Option<(String, crate::schema::PatternDef)> {
    let (folder, def) = crate::pattern_folder::folder_of_member(world, name)?;
    if def.suppressed {
        return None;
    }
    let active = crate::model::find_by_name(world, &folder)
        .is_some_and(|fe| !crate::active_program::is_suppressed(world, &fe));
    active.then_some((folder, def))
}

/// Plan `ops` with active pattern-folder copies expanded at their posted shifts.
pub(crate) fn plan_placed_ops(world: &World, ops: &[(String, Entity)]) -> Result<Vec<Planned>, String> {
    let mut base_by_name: HashMap<String, Vec<Planned>> = HashMap::new();
    let mut active_empty = HashSet::new();
    for (name, e) in ops {
        if let Some((_, def)) = active_folder_of(world, name) {
            if let Some(why) = crate::pattern_folder::member_problem(world, name, e) {
                return Err(why);
            }
            if crate::pattern_folder::enabled_offsets(&def).is_empty() {
                active_empty.insert(name.clone());
                continue;
            }
        }
        if !base_by_name.contains_key(name) {
            base_by_name.insert(name.clone(), plan_ops(world, &[(name.clone(), *e)])?);
        }
    }

    let mut out = Vec::new();
    let mut copies_by_name: HashMap<String, usize> = HashMap::new();
    let mut folder_moves: usize = 0;

    for (name, _, shifts) in crate::posting::pattern::placed_sections(world, ops) {
        if active_empty.contains(&name) {
            continue;
        }
        let Some(base) = base_by_name.get(&name) else {
            continue;
        };
        let is_folder = shifts.len() > 1 || shifts.iter().any(|s| *s != [0.0; 3]);
        let count = copies_by_name.entry(name.clone()).or_insert(0);
        *count += shifts.len();
        if *count > MOST_PLACED_COPIES {
            return Err(format!("pattern folder for '{name}' exceeds {MOST_PLACED_COPIES} copies"));
        }
        for shift in shifts {
            for p in base {
                if is_folder {
                    let n = p.moves.len() + p.undercut.as_ref().map_or(0, |u| u.moves.len());
                    folder_moves = folder_moves.saturating_add(n);
                    if folder_moves > MOST_PLACED_MOVES {
                        return Err(format!("pattern copies for '{name}' exceed {MOST_PLACED_MOVES} moves"));
                    }
                }
                out.push(if shift == [0.0; 3] { p.clone() } else { shift_planned(p, shift)? });
            }
        }
    }
    Ok(out)
}

fn shift_planned(p: &Planned, shift: [f64; 3]) -> Result<Planned, String> {
    let mut copy = p.clone();
    let tp = Toolpath { moves: p.moves.clone(), breaks: p.breaks.clone(), ..Toolpath::default() };
    let moved = translate(&tp, shift).map_err(|e| format!("'{}': {e}", p.name))?;
    copy.moves = moved.moves;
    copy.breaks = moved.breaks;
    if let Some(ref mut u) = copy.undercut {
        let utp = Toolpath { moves: u.moves.clone(), ..Toolpath::default() };
        u.moves = translate(&utp, shift).map_err(|e| format!("'{}': {e}", p.name))?.moves;
    }
    for zone in &mut copy.corner_reliefs {
        zone.corner.x += shift[0];
        zone.corner.y += shift[1];
        zone.start.x += shift[0];
        zone.start.y += shift[1];
        zone.end.x += shift[0];
        zone.end.y += shift[1];
        zone.z_bottom += shift[2];
        zone.z_top += shift[2];
    }
    for (bore, exit_z) in &mut copy.insert_bores {
        bore.x += shift[0];
        bore.y += shift[1];
        bore.top += shift[2];
        bore.floor += shift[2];
        if let Some(z) = exit_z {
            *z += shift[2];
        }
    }
    for bore in &mut copy.tap_bores {
        bore.x += shift[0];
        bore.y += shift[1];
        bore.tip += shift[2];
        bore.wall = bore.wall.raised(shift[2]);
    }
    Ok(copy)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cl::{Move, MoveKind};
    use crate::geometry::Point3;

    fn sample_planned(name: &str, moves: Vec<Move>) -> Planned {
        Planned {
            name: name.to_owned(),
            moves,
            radius: 5.0,
            ball: false,
            cone: None,
            corner: None,
            setup: None,
            rotary: None,
            lathe: None,
            breaks: Vec::new(),
            walled: false,
            auto_edges: false,
            mark: None,
            electrode: None,
            drill: false,
            undercut: None,
            corner_reliefs: Vec::new(),
            insert_bores: Vec::new(),
            tap_bores: Vec::new(),
        }
    }

    #[test]
    fn shift_planned_propagates_translate_refusals() {
        let mut mv = Move::new(MoveKind::Feed, Point3::new(0.0, 0.0, 5.0), Point3::new(0.0, 0.0, 0.0), Some(300.0));
        mv.rotary = Some(45.0);
        let p = sample_planned("RotaryOp", vec![mv]);
        let err = shift_planned(&p, [1.0, 0.0, 0.0]).err().expect("C-axis move must refuse translate");
        assert!(err.contains("RotaryOp") && err.contains("C angle"), "{err}");

        // Non-finite shift also refuses cleanly through translate.
        let p2 = sample_planned(
            "OkOp",
            vec![Move::new(MoveKind::Feed, Point3::new(0.0, 0.0, 5.0), Point3::new(0.0, 0.0, 0.0), Some(300.0))],
        );
        let err2 = shift_planned(&p2, [f64::NAN, 0.0, 0.0]).err().expect("NaN shift must refuse");
        assert!(err2.contains("OkOp"), "{err2}");
    }

    #[test]
    fn a_pattern_copy_moves_its_tap_drill_credit() {
        let wall = camcraft_sim::stock_sim::ThreadWall { r: 3.3235, fit: 0.02, pitch: 1.25, thread: [6.0, 9.0], major: 4.0 };
        let bore = camcraft_sim::stock_sim::TapBore { x: 1.0, y: 2.0, wall, drill: 3.4, reach: 3.2675, cot: 0.6, tip: 4.0 };
        let mut p = sample_planned("Drill1", Vec::new());
        p.tap_bores.push(bore);
        let copy = shift_planned(&p, [10.0, 20.0, -5.0]).expect("a plain shift");
        assert_eq!(copy.tap_bores, vec![camcraft_sim::stock_sim::TapBore { x: 11.0, y: 22.0, tip: -1.0, wall: camcraft_sim::stock_sim::ThreadWall { thread: [1.0, 4.0], ..wall }, ..bore }]);
    }

    #[test]
    fn move_cap_refuses_excessive_pattern_expansion() {
        let world = crate::world::new_world();
        let mut h = crate::commands::History::default();
        crate::commands::CreateSetup::new(&world, None, None)
            .map(|c| h.execute(&world, c))
            .expect("setup");
        h.execute(
            &world,
            crate::commands::SetStock::new(&world, crate::stock::StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default())
                .expect("stock"),
        );
        let probe = crate::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0400-2FL").map(|(_, t)| t).expect("catalog");
        h.execute(&world, crate::commands::AddTool::new(&world, "EM-0400-2FL", probe).expect("tool"));
        let params = crate::operation::OpParams::Face {
            floor_stock: 0.0, holes: Default::default(), blend_turns: false, blend_radius: None, tilt: None, stepover: 3.0,
            clearance_z: crate::operation::Height::fixed(25.0), cut_z: crate::operation::Height::fixed(19.0), top_z: None, stepdown: None,
            feed: 1200.0, plunge_feed: 300.0, climb: true, picks: Default::default(),
        };
        let op = crate::commands::CreateOperation::new(&world, "Face1", "EM-0400-2FL", crate::operation::SrcRef::Stock, params).expect("op");
        h.execute(&world, op);
        let e = crate::model::find_by_name(&world, "Face1").expect("Face1");
        let huge = vec![Move::new(MoveKind::Feed, Point3::new(0.0, 0.0, 19.0), Point3::new(1.0, 0.0, 19.0), Some(300.0)); 10_000];
        e.entity_view(&world).set(crate::schema::Toolpath::new(Toolpath::new(huge), Vec::new()));
        let kind = crate::schema::PatternKind::Linear { dir: [1.0, 0.0, 0.0], count: 101, spacing: 1.0 };
        let folder = crate::commands::CreatePatternFolder::new(&world, &kind, crate::schema::PatternOrder::ByTool, &["Face1".to_owned()]).expect("folder");
        h.execute(&world, folder);
        let err = plan_placed_ops(&world, &[("Face1".to_owned(), e)]).err().expect("over 1M moves must refuse");
        assert!(err.contains("Face1") && err.contains("1000000"), "{err}");
    }
}
