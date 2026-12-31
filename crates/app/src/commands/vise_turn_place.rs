//! A vise that holds the part only turned (#7910): the
//! "Add built-in vise" dialog says how wide the stock is across the jaws,
//! how far the vise opens and how wide the stock is turned a quarter about
//! Z, and offers to turn the PART and place the vise in one undo step. The offer is
//! the step itself, tried out on a twin of the document (`rehearsal`): the dialog says
//! where that vise then stands, or why the step is refused.
//! When the stock fits neither way, the dialog names the smallest listed vise, of
//! the same kind if there is one, that can be placed as the stock stands: each one is tried as "Choose" and "Place"
//! put it there, with no turn of the part. That a vise holds the stock is said only where
//! the seat check has it so ([`tried`]).
//! Provenance: our own composition of this repo's turn in the vise
//! (`vise_refit`) and vise fit (`vise_fit`); turning a part to suit the vise is
//! public shop practice.

use flecs_ecs::prelude::World;

use super::rehearsal::Rehearsal;
use crate::seat_check::facts::{Seat, vise_facts};
use super::vise_refit::{Closed, TurnInVise};
use crate::commands::{BatchCommand, Command, CommandError, InsertVise, VisePlacement};
use crate::geometry::{Aabb, Point3};
use crate::schema::Location;
use crate::setup_turn::TurnPivot;
use crate::vise::{self, ViseParams, ViseStyle};

/// The three widths the dialog names (mm).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Widths {
    /// The stock across the jaws as it stands now.
    pub across: f64,
    /// How far the vise opens at most.
    pub opens: f64,
    /// The stock across the jaws once the part is turned 90 degrees.
    pub turned: f64,
}

/// What the dialog says when the vise cannot be fitted as the stock stands.
#[derive(Clone, Debug, PartialEq)]
pub enum TurnAdvice {
    /// The stock fits once the part turns 90 degrees about Z. The vise then stands at
    /// `at`, and `moved` are the other fixtures that the step moves. `holds`: the seat
    /// check has a good word on it.
    FitsTurned { widths: Widths, at: Location, moved: Vec<String>, holds: bool },
    /// It would fit then, and the step is refused, or no setup is there to turn it in.
    TurnRefused { widths: Widths, why: String },
    /// The stock is too wide both ways; `other` is the index into
    /// `vise::presets()` of the smallest listed vise of the same kind that
    /// holds it (either way), if one does.
    FitsNeither { widths: Widths, other: Option<Other> },
}

/// A listed vise that can be placed on the stock as it stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Other {
    /// The index into `vise::presets()`.
    pub size: usize,
    /// The seat check has a good word on its hold then.
    pub holds: bool,
}

/// Vise `params` fitted to the stock of `setup` at `turn_deg`, tried out as "Place" does it.
/// `Some(Some(seat))` is how it then holds the stock, by the seat check; `Some(None)`: the
/// check has nothing against it, and no good word.
///
/// # Errors
/// Why it would not stand right there.
pub fn tried(world: &World, params: &ViseParams, setup: Option<&str>, turn_deg: f64) -> Result<Option<Seat>, String> {
    let insert = InsertVise::new(world, params, setup, VisePlacement::FitStockTurned(turn_deg)).map_err(|e| e.to_string())?;
    let name = insert.name().to_owned();
    let mut r = Rehearsal::of(world, setup);
    r.run(insert);
    if let Some((_, why)) = r.wrong(std::slice::from_ref(&name)) {
        return Err(why);
    }
    Ok(sound(r.world(), setup, &name))
}

/// Up to so many moves of paths, and facets of a stock that is a model, a judged vise takes
/// less than a tenth of a second (measured: 65 ns for a move that a twin copies, 4 us for a
/// facet that the seat check reads).
const MOVES: usize = 100_000;
const FACETS: usize = 20_000;

/// Is [`tried`] or [`advice`] too slow here to run at each edit of a dialog?
#[must_use]
pub fn slow_to_judge(world: &World, setup: Option<&str>) -> bool {
    use flecs_ecs::core::EntityViewGet;
    // A document with one setup is judged without the moves (`twin::of_the_holds`).
    let many = crate::setup::names(world).len() > 1;
    let of = |e: &flecs_ecs::prelude::Entity| e.entity_view(world).try_get::<&crate::schema::Toolpath>(|t| t.path.moves.len()).unwrap_or(0);
    let moves: usize = if many { crate::model::named_entities(world).iter().map(|(_, e)| of(e)).sum() } else { 0 };
    let facets = crate::setup::stock_entity(world, setup).and_then(|e| crate::model::facets_of(world, &e)).map_or(0, |f| f.len());
    moves > MOVES || facets > FACETS
}

fn sound(world: &World, setup: Option<&str>, vise: &str) -> Option<Seat> {
    vise_facts(world, setup).iter().find(|f| f.vise == vise).and_then(|f| f.sound().cloned())
}

/// The stock box turned a quarter about its own centre (its sides swap).
fn quarter(stock: &Aabb) -> Aabb {
    let c = Point3::new(0.5 * (stock.min.x + stock.max.x), 0.5 * (stock.min.y + stock.max.y), 0.0);
    let (hx, hy) = (0.5 * (stock.max.x - stock.min.x), 0.5 * (stock.max.y - stock.min.y));
    Aabb { min: Point3::new(c.x - hy, c.y - hx, stock.min.z), max: Point3::new(c.x + hy, c.y + hx, stock.max.z) }
}

/// Does `params` hold `stock` turned `turn_deg` (the vise's own quarter)?
fn holds(params: &ViseParams, stock: &Aabb, turn_deg: f64) -> bool {
    vise::fit_to_stock_turned(params, stock, turn_deg).is_ok()
}

/// The advice for vise `params` placed at `turn_deg` in `setup`, `None` when
/// it fits as the stock stands, when there is no stock, or when the stock is
/// not too wide (another cause: the dialog shows the fit's own refusal).
#[must_use]
pub fn advice(world: &World, params: &ViseParams, setup: Option<&str>, turn_deg: f64) -> Option<TurnAdvice> {
    let stock = crate::held_stock::box_to_hold(world, setup, "the vise to").ok()?;
    if holds(params, &stock, turn_deg) {
        return None;
    }
    let q = vise::quarter_turn(turn_deg).ok()?;
    let (dx, dy) = (stock.max.x - stock.min.x, stock.max.y - stock.min.y);
    let (across, turned) = if q % 2 == 0 { (dy, dx) } else { (dx, dy) };
    let widths = Widths { across, opens: params.max_opening, turned };
    if !(across.is_finite() && turned.is_finite()) || across <= params.max_opening {
        return None;
    }
    let turned_box = quarter(&stock);
    if holds(params, &turned_box, turn_deg) {
        let Some(setup) = setup.filter(|s| crate::setup::exists(world, s)) else {
            return Some(TurnAdvice::TurnRefused { widths, why: "this project names no setup, and a part is turned in a setup".into() });
        };
        return Some(match TurnAndPlace::new(world, setup, params, turn_deg) {
            Ok(step) => TurnAdvice::FitsTurned { widths, at: step.at, moved: step.moved.iter().filter(|n| **n != step.vise).cloned().collect(), holds: step.holds },
            Err(CommandError::Invalid(why)) => TurnAdvice::TurnRefused { widths, why },
            Err(other) => TurnAdvice::TurnRefused { widths, why: other.to_string() },
        });
    }
    let kind = |p: &ViseParams| matches!(p.style, ViseStyle::SelfCentering(_));
    let mut all: Vec<(usize, ViseParams)> = vise::presets().map(|s| s.half_open()).enumerate().collect();
    // The kind that the user picked comes first, then the smallest. One that does not fit is
    // refused by its fit.
    all.sort_by(|a, b| (kind(&a.1) != kind(params)).cmp(&(kind(&b.1) != kind(params))).then(a.1.max_opening.total_cmp(&b.1.max_opening)));
    let other = all.iter().find_map(|(k, p)| tried(world, p, setup, turn_deg).ok().map(|seat| Other { size: *k, holds: seat.is_some() }));
    Some(TurnAdvice::FitsNeither { widths, other })
}

/// "Turn the part 90° and place": the part turns a quarter about Z at its centre,
/// with the stock that follows it and every built-in vise of the setup
/// ([`TurnInVise`]). Then a new vise is placed fitted on the turned stock: one undo
/// step.
pub struct TurnAndPlace {
    batch: BatchCommand,
    turned: Vec<Closed>,
    vise: String,
    at: Location,
    moved: Vec<String>,
    holds: bool,
}

impl TurnAndPlace {
    /// Vise `params` at `turn_deg`. Refused by name when the turn or the fit is, and
    /// when the new vise would not stand right among the fixtures of the setup.
    pub fn new(world: &World, setup: &str, params: &ViseParams, turn_deg: f64) -> Result<Self, CommandError> {
        let turn = TurnInVise::new(world, setup, [0.0, 0.0, 90.0], TurnPivot::PartCentre)?;
        let mut vises: Vec<String> = turn.refitted().iter().map(|c| c.vise.clone()).collect();
        let turned = turn.refitted().to_vec();
        let mut r = Rehearsal::of(world, Some(setup));
        r.run(turn);
        let insert = InsertVise::new(r.world(), params, Some(setup), VisePlacement::FitStockTurned(turn_deg))
            .map_err(|e| CommandError::Invalid(format!("the vise cannot be placed on the turned part: {e}")))?;
        let (vise, at) = (insert.name().to_owned(), insert.location());
        r.run(insert);
        vises.push(vise.clone());
        r.settle(&vises);
        if let Some((_, why)) = r.wrong(&vises) {
            return Err(CommandError::Invalid(format!("the vise cannot be placed on the turned part: {why}")));
        }
        let (moved, holds) = (r.moved(), sound(r.world(), Some(setup), &vise).is_some());
        Ok(Self { batch: BatchCommand::new("turn the part and place the vise", r.into_steps()), turned, vise, at, moved, holds })
    }

    /// The new vise.
    #[must_use]
    pub fn vise(&self) -> &str {
        &self.vise
    }

    /// The vises that closed on the turned stock before the new one came.
    #[must_use]
    pub fn turned(&self) -> &[Closed] {
        &self.turned
    }

    /// Each fixture that the step moves, changes or puts in.
    #[must_use]
    pub fn moved(&self) -> &[String] {
        &self.moved
    }
}

impl Command for TurnAndPlace {
    fn apply(&self, world: &World) {
        self.batch.apply(world);
    }

    fn invert(&self, world: &World) {
        self.batch.invert(world);
    }
}

/// Less than this is the rounding of a turn, or of a picked face of a mesh: the sine
/// of the angle. Over 300 mm it is 0.0003 mm.
const FLAT: f64 = 1e-6;
/// Less than this is no angle, degrees.
const NONE: f64 = 1e-9;

/// How the part of `setup` lies on the table: upside down or not, and turned
/// about Z in whole quarter turns as degrees (0, 90, 180 or 270); a part that
/// was flipped over X and not turned reads (true, 0). `None` for each other
/// tilt or angle, however small.
#[must_use]
pub fn part_lies(world: &World, setup: &str) -> Option<(bool, u16)> {
    use crate::geometry::{IDENTITY_Q, Point3, transform_point};
    let rot = crate::setup_align::stored(world, setup).map_or(IDENTITY_Q, |l| l.rot);
    let origin = Point3::new(0.0, 0.0, 0.0);
    let (side, up) = (transform_point(Point3::new(1.0, 0.0, 0.0), origin, rot), transform_point(Point3::new(0.0, 0.0, 1.0), origin, rot));
    // The cosine of a small tilt is one: the tilt is in the two others.
    if up.x.hypot(up.y) > FLAT || side.x.abs().min(side.y.abs()) > FLAT {
        return None;
    }
    let quarter = (side.y.atan2(side.x).to_degrees() / 90.0).round();
    Some((up.z < 0.0, (quarter.rem_euclid(4.0) as u16) * 90))
}

/// The turn of the part of `setup` as three angles, for a part that [`part_lies`] has
/// no words for: no angle that is not zero reads as zero.
#[must_use]
pub fn part_angles(world: &World, setup: &str) -> String {
    let rot = crate::setup_align::stored(world, setup).map_or(crate::geometry::IDENTITY_Q, |l| l.rot);
    let (x, y, z) = crate::geometry::quat_to_euler(rot);
    let words = [("X", x), ("Y", y), ("Z", z)].map(|(axis, v)| format!("{axis} {}\u{b0}", degrees(v.to_degrees())));
    format!("turned {}", words.join(", "))
}

/// `v` with three places, and with as many as it needs when it is small.
fn degrees(v: f64) -> String {
    if v.abs() <= NONE {
        return "0".into();
    }
    // The part of the angle that is no quarter turn says how many places are needed.
    let off = (v - (v / 90.0).round() * 90.0).abs();
    let places = if off <= NONE || off >= 1e-3 { 3 } else { 9 };
    let text = format!("{v:.places$}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

#[cfg(test)]
#[path = "vise_turn_place_tests.rs"]
mod tests;
