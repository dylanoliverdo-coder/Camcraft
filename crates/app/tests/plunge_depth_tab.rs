//! Issue #3679: the verifier names a feed plunge that reaches deeper
//! below the floor the levels above left under the full tool disc than
//! one stepdown. #3678 made the 2D Contour peck its tab window dives
//! below a ring's first level; #7117 rides over each tab between two cuts
//! just over the tab top, so the catalog case `2d/contour-tabs` (the reporter's
//! tabbed contour of #3453) comes down one stepdown after each later tab
//! of its last level and carries no finding (#3925). The law keeps its end-to-end pin on the same case
//! with its top lowered 4 mm under the stock top (carried stock): the
//! ring start dive to Z 2 bites 4 mm against the 2 mm stepdown and is
//! named, advisory by the #3525 pattern - nothing gouges and nothing
//! collides, the risk is the tool load, so the post is not held.
//!
//! Gate map (#3679, #3925, #3926): covers app::operation (generate, cutting_rows),
//! app::model, app::project, app::commands (EditOperationParams), sim::verify,
//! motion::machining2d (contour_peck, contour_tab_ride).
//! Provenance: clean-room test over the catalog case of #3453.

use camcraft_app::cl::{MoveKind, Toolpath};
use camcraft_app::commands::{EditOperationParams, GenerateOperation, History};
use camcraft_app::operation::{OpParams, OpStatus};
use camcraft_app::verify::Warning;
use camcraft_app::{model, operation, project, setup, world};
use camcraft_app::schema::Toolpath as CachedToolpath;

/// The operation's stepdown.
const STEP: f64 = 2.0;

fn repo(rel: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(rel)
}

/// Load the catalog case, let `edit` change the contour's params (if any),
/// regenerate and return its cached path.
fn tabbed_contour(edit: impl FnOnce(&mut OpParams)) -> CachedToolpath {
    let w = world::new_world();
    let proj = repo("examples/catalog/2d/contour-tabs/contour-tabs.camproj");
    let notes = project::load_noted(&w, &proj).unwrap_or_else(|e| panic!("load {}: {e}", proj.display()));
    assert!(notes.is_empty(), "load notes: {notes:?}");
    let ops = setup::operation_order(&w);
    assert_eq!(ops.len(), 1, "the case holds one contour: {ops:?}");
    let (op_name, entity) = ops.into_iter().next().expect("one op");
    let mut history = History::default();
    let mut params = model::operation_of(&w, &entity).expect("the op reads back").params;
    let before = params.clone();
    edit(&mut params);
    if params != before {
        let cmd = EditOperationParams::new(&w, &op_name, params).unwrap_or_else(|e| panic!("edit {op_name}: {e}"));
        history.execute(&w, cmd);
    }
    let cmd = GenerateOperation::new(&w, &op_name).unwrap_or_else(|e| panic!("generate {op_name}: {e}"));
    history.execute(&w, cmd);
    assert_eq!(operation::status_of(&w, &entity), OpStatus::Ok, "status after regenerate");
    model::toolpath_of(&w, &entity).expect("cached path")
}

fn plunge_findings(tp: &CachedToolpath) -> Vec<(usize, f64, f64)> {
    tp.warnings
        .iter()
        .filter_map(|warn| match warn {
            Warning::PlungeTooDeep { at, mm, limit_mm } => Some((*at, *mm, *limit_mm)),
            _ => None,
        })
        .collect()
}

/// The depths each XY column of feed plunges that reaches the last level
/// (Z 0) stops at, in path order, one entry per column.
fn last_level_columns(path: &Toolpath) -> Vec<((f64, f64), Vec<f64>)> {
    let mut cols: Vec<((f64, f64), Vec<f64>)> = Vec::new();
    for m in path.moves.iter().filter(|m| m.kind == MoveKind::Plunge && m.to.z < m.from.z) {
        let xy = (m.to.x, m.to.y);
        match cols.iter_mut().find(|(at, _)| *at == xy) {
            Some((_, depths)) => depths.push(m.to.z),
            None => cols.push((xy, vec![m.to.z])),
        }
    }
    cols.retain(|(_, depths)| depths.iter().any(|z| z.abs() < 1e-9));
    cols
}

#[test]
fn the_tabbed_contour_catalog_case_comes_down_one_stepdown_after_each_tab() {
    let tp = tabbed_contour(|_| {});

    // No dive goes more than one stepdown deep, so the law names none.
    let dives = plunge_findings(&tp);
    assert!(dives.is_empty(), "the tab window dives carry no finding: {:?}", tp.warnings);

    // Window 0 at the ring start dives once per level (Z 4, 2, 0). #7117:
    // the three later windows of the last level are reached over their
    // tabs just above the tab top (Z 2) and come down once, one stepdown
    // below that floor, to Z 0.
    let cols = last_level_columns(&tp.path);
    assert_eq!(cols.len(), 4, "four tab window dive columns reach the last level: {cols:?}");
    assert_eq!(cols[0].1, vec![4.0, 2.0, 0.0], "window 0 dives once per level: {cols:?}");
    assert_rides(&tp.path, &cols[1..]);
}

/// Each later window column stops once, on the last level, by a plunge
/// from the ride just over the tab top (Z 2, which the whole ring cut): one
/// stepdown below that floor, so the law names none.
fn assert_rides(path: &Toolpath, cols: &[((f64, f64), Vec<f64>)]) {
    for (xy, depths) in cols {
        assert_eq!(depths, &vec![0.0], "the window at {xy:?} comes down once, to the last level");
        let from = path.moves.iter().find(|m| m.kind == MoveKind::Plunge && (m.to.x, m.to.y) == *xy).map(|m| m.from.z);
        let ride = 2.0 + camcraft_app::machining2d::TAB_RIDE_LIFT;
        assert_eq!(from, Some(ride), "the window at {xy:?} comes down from over the tab top");
    }
}

#[test]
fn a_tabbed_contour_under_carried_stock_names_its_deep_dives() {
    // Top 4 mm under the stock top, levels Z 2 and Z 0. The ring start
    // dives to its first level (Z 2), which never pecks (#3678): it bites
    // 4 mm of the Z 6 stock against the 2 mm stepdown and is named. #7117:
    // each later window of the last level is reached over its tab just
    // above the tab top (Z 2), which the whole ring cut, and comes down one
    // stepdown below that floor to Z 0; it is not named.
    let tp = tabbed_contour(|p| match p {
        OpParams::Contour { top_z, .. } => top_z.offset = -4.0,
        other => panic!("the case holds a contour, not {other:?}"),
    });
    let cols = last_level_columns(&tp.path);
    assert_eq!(cols.len(), 4, "four tab window dive columns reach the last level: {cols:?}");
    assert_rides(&tp.path, &cols[1..]);
    let dives = plunge_findings(&tp);
    assert_eq!(dives.len(), 1, "only the ring start dive is named: {:?}", tp.warnings);
    for (at, mm, limit_mm) in &dives {
        let m = tp.path.moves.get(*at)
            .unwrap_or_else(|| panic!("finding at move {at} names no move of a {}-move path", tp.path.moves.len()));
        assert_eq!(m.kind, MoveKind::Plunge, "the finding at move {at} names a feed plunge");
        assert!((m.to.z - 2.0).abs() < 1e-9, "the dive at move {at} lands on Z 2, not Z {}", m.to.z);
        assert!((mm - 4.0).abs() < 1e-9, "the dive at move {at} reads 4 mm below the stock top, not {mm}");
        assert!((limit_mm - STEP).abs() < 1e-12, "the op's stepdown is 2 mm, not {limit_mm}");
        assert!(
            !Warning::PlungeTooDeep { at: *at, mm: *mm, limit_mm: *limit_mm }.blocks_post(),
            "a tool-load note does not hold the post"
        );
    }
}
