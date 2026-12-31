//! Implements the seed of the entry stage (#4895 step a2, design `docs/design/path-kernel-k0-rev3.md` 3.3): the entry point S, picked or computed as the centre of the largest inscribed circle (Preparata and Shamos, Computational Geometry, 1985, the largest empty circle; the branch and bound over square cells of the pole of inaccessibility, Garcia-Castellanos and Lombardo, Scottish Geographical Journal 123, 2007), and its check.
//!
//! - A pick is allowed (the refusal of #3327 changes) and checked. A pick
//!   that fails is refused by name. It is never moved to a better point.
//! - With no pick, S is the point of the clearing region with the largest
//!   room for the helix disc. The status line names it as the computed
//!   entry. The final rule of the computed S is its own issue (Q9,
//!   `docs/decisions/4895-controls-pick-the-seed.md`).
//! - The check, in this order: the helix with the tool on it keeps the full
//!   tool radius from each keep-out area ([`SEED_KEEP_OUT`]); S is inside
//!   the clearing region ([`SEED_OUTSIDE`]); the helix disc of radius r0
//!   about S is inside the clearing region ([`SEED_NO_ROOM`]).

use super::room::planar;
use super::EntryChoice;
use crate::region::{KernelRegion, PlanarRegion};
use crate::verdict::{Note, Refusal, Stage};
use crate::{KERNEL_TOL, Point2, Region};

/// Refusal reason: S is not inside the clearing region.
pub const SEED_OUTSIDE: &str = "the entry point is not inside the clearing region (the area of the tool centre on this level)";
/// Refusal reason: the helix disc about S does not fit in the clearing region.
pub const SEED_NO_ROOM: &str = "the helix disc about the entry point does not fit in the clearing region: a wall is nearer than the helix radius";
/// Refusal reason: the helix about S, with the tool on it, crosses a keep-out area.
pub const SEED_KEEP_OUT: &str = "the helix about the entry point, with the tool on it, comes nearer to a keep-out area than the tool radius";
/// Refusal reason: the search of a computed S reaches its work limit before
/// it proves a fitting point or that none fits.
pub const SEED_TOO_LARGE: &str = "the search of the computed entry point reaches its work limit before it proves a point with room for the helix disc or that no point has room";
/// Refusal reason: a pick with a coordinate that is not a finite number in
/// the range of the region geometry.
pub const BAD_PICK: &str = "a picked entry point needs finite coordinates within the range of the region geometry (below 1e12 mm)";

/// The largest coordinate (mm, either sign) of a pick: the coordinate range
/// of the region geometry (`camcraft-geometry`, `COORD_LIMIT`).
pub const MAX_PICK_COORD: f64 = 1.0e12;
/// The radius tolerance (mm) of the computed S: its room is within this of
/// the largest room of the clearing region (or within the relative
/// tolerance of the span of the region, the larger one).
pub const SEED_TOL: f64 = 0.01;
/// The radius tolerance relative to the span of the clearing region.
pub const SEED_REL_TOL: f64 = 1.0e-6;
/// The most edges of the clearing region and the keep-out that the search
/// of a computed S takes.
pub const MAX_SEED_EDGES: usize = 20_000;
/// The work limit of the search: cells times edges.
pub const MAX_SEED_WORK: u64 = 200_000_000;

/// The entry point S that passed the check.
#[derive(Clone, Debug, PartialEq)]
pub struct Seed {
    at: Point2,
    picked: bool,
    r0: f64,
    clearance: f64,
    tolerance: f64,
    note: Note,
}

impl Seed {
    /// The entry point: the pick itself, never moved, or the computed one.
    #[must_use]
    pub fn at(&self) -> Point2 {
        self.at
    }
    /// True when the user picked S.
    #[must_use]
    pub fn picked(&self) -> bool {
        self.picked
    }
    /// The radius r0 of the helix disc (the helix radius).
    #[must_use]
    pub fn helix_radius(&self) -> f64 {
        self.r0
    }
    /// The largest radius of a helix disc about S that the check passes:
    /// the distance to the nearest wall of the clearing region, or the gap
    /// to the keep-out less the tool radius, the smaller one.
    #[must_use]
    pub fn clearance(&self) -> f64 {
        self.clearance
    }
    /// For a computed S, how much larger the room of any point of the
    /// clearing region can be at most (proved by the search): at most
    /// [`SEED_TOL`] (or the relative tolerance) when the search finished, the
    /// gap that it proved when it reached its work limit after it found a
    /// fitting point. 0 for a pick.
    #[must_use]
    pub fn tolerance(&self) -> f64 {
        self.tolerance
    }
    /// The line for the status line: the picked or the computed entry.
    #[must_use]
    pub fn note(&self) -> &Note {
        &self.note
    }
}

/// A refused S: the named refusal (with the place found), the entry point
/// that was checked, the smallest distance found and how far the point must
/// move at least (none when no move can fix it or the number is not finite).
#[derive(Clone, Debug, PartialEq)]
pub struct SeedRefusal(Box<Found>);

#[derive(Clone, Debug, PartialEq)]
struct Found {
    refusal: Refusal,
    point: Option<Point2>,
    distance: Option<f64>,
    move_by: Option<f64>,
}

impl SeedRefusal {
    fn new(refusal: Refusal) -> Self {
        Self(Box::new(Found { refusal, point: None, distance: None, move_by: None }))
    }
    fn found(refusal: Refusal, point: Point2, distance: f64, move_by: Option<f64>) -> Self {
        let distance = distance.is_finite().then_some(distance);
        let move_by = move_by.filter(|m| m.is_finite()).map(|m| m.max(0.0));
        Self(Box::new(Found { refusal, point: Some(point), distance, move_by }))
    }
    #[must_use]
    pub fn refusal(&self) -> &Refusal {
        &self.0.refusal
    }
    #[must_use]
    pub fn reason(&self) -> &'static str {
        self.0.refusal.reason()
    }
    /// The entry point that was checked (the pick, or the best computed
    /// point); the place of the refusal is the nearest wall or keep-out
    /// point.
    #[must_use]
    pub fn point(&self) -> Option<Point2> {
        self.0.point
    }
    /// The smallest distance found: from S to the nearest wall
    /// ([`SEED_NO_ROOM`], [`SEED_OUTSIDE`]) or to the keep-out ([`SEED_KEEP_OUT`]).
    #[must_use]
    pub fn smallest_distance(&self) -> Option<f64> {
        self.0.distance
    }
    /// How far S must move at least (mm) for the check to pass there.
    #[must_use]
    pub fn move_by(&self) -> Option<f64> {
        self.0.move_by
    }
    /// The fix text with its numbers, for the status line. A number that is
    /// not finite is left out.
    #[must_use]
    pub fn text(&self) -> String {
        let xy = |p: Point2| format!("X{:.4} Y{:.4}", p.x, p.y);
        let mut t = self.reason().to_string();
        if let Some(p) = self.0.point {
            t += &format!("; entry point {}", xy(p));
        }
        if let Some(p) = self.0.refusal.place() {
            t += &format!("; nearest at {}", xy(p));
        }
        if let Some(d) = self.0.distance {
            t += &format!("; smallest distance {d:.4}");
        }
        if let Some(m) = self.0.move_by {
            t += &format!("; move the entry point at least {m:.4}");
        }
        t
    }
}

impl From<SeedRefusal> for Refusal {
    fn from(s: SeedRefusal) -> Self {
        s.0.refusal
    }
}

/// The seed of the entry stage: the picked S of `choice` after its check,
/// or the computed S. r0 is the helix radius of the choice (default half
/// the tool radius, as the helix entry).
pub fn seed(r: &KernelRegion, choice: &EntryChoice) -> Result<Seed, SeedRefusal> {
    let p = planar(r).map_err(SeedRefusal::new)?;
    let r0 = choice.material().helix_radius().unwrap_or(0.5 * p.tool().radius());
    match choice.pick() {
        Some(at) => check(p, at, r0, None),
        None => {
            let (at, tolerance) = computed(p, r0)?;
            check(p, at, r0, Some(tolerance))
        }
    }
}

/// The check of S (3.3), one for a pick and a computed S (`tolerance` is
/// `Some` for a computed one). The order names the cause that the user can
/// fix: the keep-out first (a pick inside it is outside the region too).
fn check(p: &PlanarRegion, at: Point2, r0: f64, tolerance: Option<f64>) -> Result<Seed, SeedRefusal> {
    let r = p.tool().radius();
    let (mut gap, near_keep) = nearest(p.keep_out(), at);
    if p.keep_out().contains(at) {
        gap = 0.0;
    }
    if gap < r0 + r {
        let why = Refusal::new(Stage::Entry, SEED_KEEP_OUT).at(near_keep.unwrap_or(at)).fix("move the entry point away from the keep-out area, or type a smaller helix diameter");
        return Err(SeedRefusal::found(why, at, gap, Some(r0 + r - gap)));
    }
    let (wall, near_wall) = nearest(p.center(), at);
    if !p.center().contains(at) {
        let why = Refusal::new(Stage::Entry, SEED_OUTSIDE).at(near_wall.unwrap_or(at)).fix("pick the entry point inside the area of the tool centre, with room for the helix disc");
        return Err(SeedRefusal::found(why, at, wall, Some(wall + r0)));
    }
    if wall < r0 {
        let why = Refusal::new(Stage::Entry, SEED_NO_ROOM).at(near_wall.unwrap_or(at)).fix("move the entry point away from the wall, or type a smaller helix diameter");
        let move_by = tolerance.is_none().then_some(r0 - wall);
        return Err(SeedRefusal::found(why, at, wall, move_by));
    }
    let clearance = wall.min(gap - r);
    let text = match tolerance {
        None => format!("entry point picked at X{:.4} Y{:.4} (room {clearance:.4} for the helix radius {r0:.4})", at.x, at.y),
        Some(t) => format!(
            "entry point computed at X{:.4} Y{:.4}: the centre of the largest inscribed circle of the clearing region within {t:.4} (room {clearance:.4} for the helix radius {r0:.4})",
            at.x, at.y
        ),
    };
    let note = Note::new(Stage::Entry, text).map_err(SeedRefusal::new)?;
    Ok(Seed { at, picked: tolerance.is_none(), r0, clearance, tolerance: tolerance.unwrap_or(0.0), note })
}

/// The distance from `at` to the edges of `area` and the nearest point of
/// them: infinite with no edge. A point inside the area is not 0 here: the
/// caller tests the inside.
fn nearest(area: &Region, at: Point2) -> (f64, Option<Point2>) {
    let mut best = (f64::INFINITY, None);
    for l in area.loops() {
        let pts = l.points();
        for (i, &a) in pts.iter().enumerate() {
            let b = pts[(i + 1) % pts.len()];
            let q = foot(at, a, b);
            let d = (q.x - at.x).hypot(q.y - at.y);
            if d < best.0 {
                best = (d, Some(q));
            }
        }
    }
    best
}

/// The point of the segment `a`-`b` nearest to `p`.
fn foot(p: Point2, a: Point2, b: Point2) -> Point2 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0.0 { (((p.x - a.x) * dx + (p.y - a.y) * dy) / len2).clamp(0.0, 1.0) } else { 0.0 };
    Point2::new(a.x + t * dx, a.y + t * dy)
}

/// The signed room of a helix disc about `at`: the signed distance to the
/// walls of the clearing region (negative outside it), or the signed gap to
/// the keep-out (negative inside it) less the tool radius, the smaller one.
/// It changes by at most the length of a move (1-Lipschitz), so a cell of
/// half side `h` about `at` holds no room above `room(at) + h * sqrt(2)`.
fn room(p: &PlanarRegion, at: Point2) -> f64 {
    let wall = nearest(p.center(), at).0;
    let wall = if p.center().contains(at) { wall } else { -wall };
    let keep = nearest(p.keep_out(), at).0;
    let keep = if p.keep_out().contains(at) { -keep } else { keep };
    wall.min(keep - p.tool().radius())
}

/// One square cell of the search: its centre, half side, room at the centre
/// and the bound of the room in the cell.
#[derive(Clone, Copy)]
struct Cell {
    c: Point2,
    h: f64,
    room: f64,
    bound: f64,
}

impl Cell {
    fn new(p: &PlanarRegion, c: Point2, h: f64) -> Self {
        let room = room(p, c);
        Self { c, h, room, bound: room + h * std::f64::consts::SQRT_2 }
    }
}

impl PartialEq for Cell {
    fn eq(&self, o: &Self) -> bool {
        self.cmp(o) == std::cmp::Ordering::Equal
    }
}
impl Eq for Cell {}
impl PartialOrd for Cell {
    fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Cell {
    /// The larger bound first; then the lower X, the lower Y (a total, pure order).
    fn cmp(&self, o: &Self) -> std::cmp::Ordering {
        self.bound.total_cmp(&o.bound).then(o.c.x.total_cmp(&self.c.x)).then(o.c.y.total_cmp(&self.c.y))
    }
}

/// The computed S and the gap that the search proved: a branch and bound
/// over square cells of the box of the clearing region (each piece is in
/// the box). A cell is split while it can hold a room above the best one
/// by more than the tolerance, or can hold a fitting point while none is
/// found. The search refuses by name when it cannot prove a fitting point
/// or that none fits within its work limit ([`SEED_TOO_LARGE`]); with a
/// fitting point found, it gives the gap that it proved.
fn computed(p: &PlanarRegion, r0: f64) -> Result<(Point2, f64), SeedRefusal> {
    let edges: usize = p.center().loops().iter().chain(p.keep_out().loops()).map(|l| l.points().len()).sum();
    let too_large = || SeedRefusal::new(Refusal::new(Stage::Entry, SEED_TOO_LARGE).fix("pick the entry point"));
    if edges > MAX_SEED_EDGES {
        return Err(too_large());
    }
    let no_room = |at: Option<Point2>, best: f64| {
        let why = Refusal::new(Stage::Entry, SEED_NO_ROOM).fix("type a smaller helix diameter, or pre-drill a hole");
        match at {
            Some(at) => SeedRefusal::found(why.at(at), at, best.max(0.0), None),
            None => SeedRefusal::new(why),
        }
    };
    let Some((lo, hi)) = p.center().bounds() else { return Err(no_room(None, 0.0)) };
    let (w, ht) = (hi.x - lo.x, hi.y - lo.y);
    let side = w.min(ht);
    if !(w.is_finite() && ht.is_finite() && side > KERNEL_TOL) {
        return Err(no_room(None, 0.0));
    }
    let tol = SEED_TOL.max(SEED_REL_TOL * w.max(ht));
    // The cells: squares of the short side of the box, over the box.
    let (nx, ny) = ((w / side).ceil(), (ht / side).ceil());
    let cost = (edges.max(1) as u64).saturating_mul(2);
    let first = nx * ny;
    if !(first.is_finite() && first * cost as f64 <= MAX_SEED_WORK as f64) {
        return Err(too_large());
    }
    let mut work: u64 = 0;
    let mut heap = std::collections::BinaryHeap::new();
    let h0 = 0.5 * side;
    // The first best: the centre of the box, then each better cell centre.
    let mut best = Cell::new(p, Point2::new(lo.x + 0.5 * w, lo.y + 0.5 * ht), h0);
    // `nx`, `ny` are whole numbers with `nx * ny * cost <= MAX_SEED_WORK`: the casts are exact.
    for i in 0..nx as u64 {
        for j in 0..ny as u64 {
            let c = Point2::new(lo.x + (2 * i + 1) as f64 * h0, lo.y + (2 * j + 1) as f64 * h0);
            let cell = Cell::new(p, c, h0);
            if cell.room > best.room {
                best = cell;
            }
            heap.push(cell);
            work = work.saturating_add(cost);
        }
    }
    let settled = |bound: f64, best: f64| bound <= best + tol && (best >= r0 || bound < r0);
    while let Some(cell) = heap.pop() {
        if settled(cell.bound, best.room) {
            // Each other cell has a bound no larger: the search is done.
            heap.clear();
            break;
        }
        if work.saturating_add(4 * cost) > MAX_SEED_WORK {
            heap.push(cell);
            break;
        }
        let h = 0.5 * cell.h;
        for (dx, dy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            let child = Cell::new(p, Point2::new(cell.c.x + dx * h, cell.c.y + dy * h), h);
            work = work.saturating_add(cost);
            if child.room > best.room {
                best = child;
            }
            if !settled(child.bound, best.room) {
                heap.push(child);
            }
        }
    }
    // Finished: each discarded cell had a bound within `tol` of the best.
    // At the work limit: the largest open bound gives the gap proved.
    let open = heap.peek().map_or(best.room, |c| c.bound);
    if best.room >= r0 {
        return Ok((best.c, (open - best.room).max(tol)));
    }
    if heap.is_empty() || open < r0 {
        let inside = (best.room > 0.0).then_some(best.c);
        return Err(no_room(inside, best.room));
    }
    Err(too_large())
}
