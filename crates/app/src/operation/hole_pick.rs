//! One picked hole in or out of a Drill, Bore or Thread hole list
//! (#6098): a pick on a hole's round wall or on its round edge resolves
//! to the hole that recognition finds in the operation's own source, and
//! its position, axis and diameter come from that recognised hole, never
//! from the click. Recognition reads Z-axis holes (and, for an external
//! thread, upright bosses) only, so a list entry always has the list's
//! own axis. A pick on no recognised hole, or on the walls of two holes
//! at once, is refused by name. The caller commits the new list as one
//! undoable `EditOperationParams`, as Detect holes does.
//!
//! Provenance: our own pick rule over this crate's mesh hole recogniser
//! (`drilling::recognize`); a point-on-cylinder test by plain circle
//! geometry. No vendor material.

use flecs_ecs::prelude::World;

use crate::drilling::Hole;
use crate::model;

use super::{OpParams, SrcRef};

/// What a hole pick does to the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HolePickAction {
    /// Add the picked hole; a hole already in the list is refused.
    Add,
    /// Remove the picked hole; a hole not in the list is refused.
    Remove,
    /// Remove the picked hole when it is in the list, else add it.
    Toggle,
}

/// One hole pick: where it landed and what it does.
#[derive(Clone, Copy, Debug)]
pub struct HolePick<'a> {
    /// The model the pick is on, when the caller knows it.
    pub picked: Option<&'a str>,
    /// The picked point, in the operation's setup frame.
    pub at: [f64; 3],
    pub action: HolePickAction,
}

/// The list after one hole pick, and what the pick did.
#[derive(Clone, Debug)]
pub struct PickedHole {
    /// The operation's params with the new hole list.
    pub params: OpParams,
    /// The hole that was added or removed.
    pub hole: Hole,
    /// `true` when the hole went in, `false` when it came out.
    pub added: bool,
    /// Its 1-based place in the list (after an add, before a removal).
    pub number: usize,
    /// A sentence for each note the kind's own rule gives the new hole
    /// (a Drill's hole wider than its drill, #2496).
    pub notes: Vec<String>,
}

/// The distance off a hole's wall that a pick still lands on it, mm: a
/// fixed part, and a share of the radius for the chord sag of a meshed
/// cylinder (a 16-sided wall sags 2 % of its radius between corners).
const WALL_ABS: f64 = 0.05;
const WALL_REL: f64 = 0.05;

/// Two holes are the same hole when centre and radius agree to this, mm:
/// the B-rep refinement's own match limit (#6594 S2), so a refined hole and
/// its mesh fit are never two holes.
const SAME: f64 = super::BREP_HOLE_MATCH_MM;

fn wall_tol(radius: f64) -> f64 {
    WALL_ABS + WALL_REL * radius
}

/// Is `at` on the round wall of `h`, or on its round edge at the mouth or
/// the floor? A point inside the circle (a floor or a flat face) is not.
#[must_use]
pub fn on_hole_wall(h: &Hole, at: [f64; 3]) -> bool {
    let [x, y, z] = at;
    if !(x.is_finite() && y.is_finite() && z.is_finite()) || !h.is_usable() {
        return false;
    }
    let tol = wall_tol(h.radius);
    let d = (x - h.xy.x).hypot(y - h.xy.y);
    (d - h.radius).abs() <= tol && z >= h.floor_z - tol && z <= h.entry_z + tol
}

fn same_hole(a: &Hole, b: &Hole) -> bool {
    (a.xy.x - b.xy.x).abs() <= SAME && (a.xy.y - b.xy.y).abs() <= SAME && (a.radius - b.radius).abs() <= SAME
}

/// The one hole of `holes` whose wall `at` is on: `Ok(None)` when it is on
/// none, refused when it is on the walls of two or more.
fn the_one(holes: &[Hole], at: [f64; 3], what: &str) -> Result<Option<usize>, String> {
    let hits: Vec<usize> = (0..holes.len()).filter(|&i| holes.get(i).is_some_and(|h| on_hole_wall(h, at))).collect();
    match hits.as_slice() {
        [] => Ok(None),
        [one] => Ok(Some(*one)),
        many => Err(format!(
            "that pick is on the walls of {} {what} at once - pick a place on one wall only",
            many.len()
        )),
    }
}

/// Is the picked entity part of the operation's source? A pick on any
/// other model (a fixture, a second part) is refused by name.
fn source_problem(world: &World, setup: Option<&str>, src: &SrcRef, picked: &str) -> Option<String> {
    let names: Vec<String> = match src {
        SrcRef::Stock => vec![crate::setup::stock_entity_name(world, setup)],
        SrcRef::Entity(n) => vec![n.clone()],
        SrcRef::Selection(items) => items.iter().map(|g| g.entity.clone()).collect(),
    };
    let picked_e = model::find_by_name(world, picked);
    let hit = names.iter().any(|n| n == picked || (picked_e.is_some() && model::find_by_name(world, n) == picked_e));
    (!hit).then(|| format!("'{picked}' is not the source of this operation ({}) - pick a hole of its source", names.join(", ")))
}

/// The refusal of a pick that a frame cannot hold: the viewport draws and
/// picks in the active setup's frame, and the hole list is stated in the
/// operation's setup frame. When the two frames differ, a picked point
/// would land in the wrong place, so the pick is refused by name.
#[must_use]
pub fn hole_pick_frame_problem(world: &World, op_setup: Option<&str>) -> Option<String> {
    let active = crate::setup::active(world);
    let (view, own) = (crate::setup_align::alignment(world, active.as_deref()), crate::setup_align::alignment(world, op_setup));
    (view != own).then(|| "the part is aligned differently in the active setup - activate this operation's setup to pick its holes".to_owned())
}

/// Add or remove the hole under `pick.at` (a point in the operation's
/// setup frame, on a hole's wall or its round edge) in the hole list of
/// `params` (#6098). A pick on no recognised hole of the source is refused by name; a
/// Bore keeps only a hole its tool's ring can make (#1556).
pub fn pick_hole(
    world: &World,
    name: &str,
    params: &OpParams,
    setup: Option<&str>,
    src: &SrcRef,
    pick: HolePick<'_>,
) -> Result<PickedHole, String> {
    let HolePick { picked, at, action } = pick;
    let label = params.kind().info().label;
    let (list, external) = match params {
        OpParams::Drill { holes, .. } | OpParams::Bore { holes, .. } => (holes, false),
        OpParams::Thread { holes, external, .. } => (holes, *external),
        _ => return Err(format!("'{name}' is a {label} operation - only Drill, Bore and Thread keep a hole list")),
    };
    let (what, one) = if external { ("bosses", "boss") } else { ("holes", "hole") };
    if !at.iter().all(|v| v.is_finite()) {
        return Err(format!("{label}: that pick has no finite position"));
    }
    if let Some(why) = picked.and_then(|p| source_problem(world, setup, src, p)) {
        return Err(format!("{label}: {why}"));
    }
    if let Some(i) = the_one(list, at, what).map_err(|e| format!("{label}: {e}"))? {
        if action == HolePickAction::Add {
            return Err(format!("{label}: that {} is already in the list as number {}", one, i + 1));
        }
        return remove(params, list, i, label);
    }
    if action == HolePickAction::Remove {
        return Err(format!("{label}: that pick is on no {} of the list of '{name}' - nothing to remove", one));
    }
    let found = if external { super::bosses_of(world, setup, src) } else { super::holes_of(world, setup, src) }
        .map_err(|e| format!("{label}: {e}"))?;
    let shape = if external { "upright round boss" } else { "round Z-axis hole" };
    let Some(i) = the_one(&found, at, what).map_err(|e| format!("{label}: {e}"))? else {
        return Err(format!(
            "{label}: that pick is on no {shape} of the source - pick the round wall or the round edge of one; a flat face, a cross hole or a wall that is not round is not taken"
        ));
    };
    let Some(hole) = found.get(i).copied() else {
        return Err(format!("{label}: the picked {shape} is gone"));
    };
    if let Some(j) = list.iter().position(|h| same_hole(h, &hole)) {
        return Err(format!("{label}: that {} is already in the list as number {}", one, j + 1));
    }
    add(world, name, params, hole, label)
}

fn remove(params: &OpParams, list: &[Hole], i: usize, label: &str) -> Result<PickedHole, String> {
    let Some(hole) = list.get(i).copied() else {
        return Err(format!("{label}: the picked hole is gone"));
    };
    let mut next = params.clone();
    if let Some(holes) = holes_mut(&mut next) {
        holes.remove(i);
    }
    // A start or exit point keeps its hole, or the removal is refused.
    super::hole_pick_order::picks_follow(params, &next, Some(i), label)?;
    Ok(PickedHole { params: next, hole, added: false, number: i + 1, notes: Vec::new() })
}

fn add(world: &World, name: &str, params: &OpParams, hole: Hole, label: &str) -> Result<PickedHole, String> {
    // The kind's own rules read the new hole alone, so no hole already in
    // the list is dropped or noted again by this pick.
    let mut alone = params.clone();
    if let Some(holes) = holes_mut(&mut alone) {
        *holes = vec![hole];
    }
    let skipped = super::bore_reach::skip_unborable(world, name, &mut alone)?;
    if !skipped.is_empty() {
        return Err(format!("{label}: {}", skipped.join("; ")));
    }
    let notes = super::drill_size::detect_notes(world, name, &alone);
    let mut next = params.clone();
    let mut number = 0;
    if let Some(holes) = holes_mut(&mut next) {
        holes.push(hole);
        number = holes.len();
    }
    // A new hole nearer a start or exit point would take that point over.
    super::hole_pick_order::picks_follow(params, &next, None, label)?;
    Ok(PickedHole { params: next, hole, added: true, number, notes })
}

fn holes_mut(params: &mut OpParams) -> Option<&mut Vec<Hole>> {
    match params {
        OpParams::Drill { holes, .. } | OpParams::Bore { holes, .. } | OpParams::Thread { holes, .. } => Some(holes),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geo2d::Point2;

    fn hole(x: f64, y: f64, r: f64) -> Hole {
        Hole { xy: Point2::new(x, y), radius: r, entry_z: 0.0, floor_z: -10.0, through: false, stepped: false }
    }

    #[test]
    fn a_wall_or_rim_point_is_on_the_hole_and_a_floor_or_far_point_is_not() {
        let h = hole(10.0, 5.0, 3.0);
        assert!(on_hole_wall(&h, [13.0, 5.0, -4.0]), "the wall");
        assert!(on_hole_wall(&h, [10.0, 8.0, 0.0]), "the rim at the mouth");
        assert!(on_hole_wall(&h, [10.0 + 3.0 * 0.981, 5.0, -2.0]), "a chord of a 16-sided wall");
        assert!(!on_hole_wall(&h, [10.0, 5.0, -10.0]), "the floor centre");
        assert!(!on_hole_wall(&h, [11.0, 5.0, -10.0]), "inside the circle on the floor");
        assert!(!on_hole_wall(&h, [13.0, 5.0, 2.0]), "above the mouth");
        assert!(!on_hole_wall(&h, [20.0, 5.0, -4.0]), "far off");
        assert!(!on_hole_wall(&h, [f64::NAN, 5.0, -4.0]), "not finite");
    }

    #[test]
    fn a_pick_on_two_walls_is_refused_by_name() {
        let holes = [hole(0.0, 0.0, 3.0), hole(6.0, 0.0, 3.0)];
        let err = the_one(&holes, [3.0, 0.0, -1.0], "holes").expect_err("two walls touch there");
        assert!(err.contains("walls of 2 holes"), "{err}");
        assert_eq!(the_one(&holes, [-3.0, 0.0, -1.0], "holes"), Ok(Some(0)));
        assert_eq!(the_one(&holes, [3.0, 5.0, -1.0], "holes"), Ok(None));
    }
}
