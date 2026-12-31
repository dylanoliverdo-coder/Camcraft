//! What CamCraft placed: a built-in vise that it put on the stock, and the parallels that
//! a step of it made for a vise.
//!
//! - **Whose a thing is, is written on the thing itself** ([`Fit`]), by the step that
//!   makes it. Parallels have the mark of the vise that they were made for, by its number
//!   ([`Fit::Vise`]) and not by its name. No step writes the mark on a thing that stood
//!   there before, whatever its place and its sizes are.
//! - **The mark goes with the entity only**: the project file has it, and an undo that
//!   brings the entity back brings its mark back. A copy, a new thing with the old name,
//!   a fixture of the library or of a file has none.
//! - **The numbers only take away.** A marked pair is CamCraft's ([`owns`]) while it stands
//!   as it was written down, and a vise follows a changed stock (`commands::vise_follow`)
//!   while the vise, the steel between its jaws and the stock are the ones of its record.
//! - **A command of the user that names a thing takes its mark away in the same step**
//!   ([`Marks::ended_by`]): a place, a mount on a plate, a size, an import, a mark as a
//!   fixture, also when no number changes by it. Only an undo brings the mark back.
//! - **An import over a vise or over parallels makes it steel of the user** ([`built_in`]):
//!   its sizes are read as facts nowhere here, and no step moves it.
//! - **Each input of a placement is in it**: the place and the very mesh of the vise and
//!   of each thing between its jaws, and the surface of the stock. Not in it: names, sizes
//!   (the mesh is made from them, and [`built_in`] asks for that), the setup, and the
//!   words of the user on a seat.
//! - An older build ignores the mark, and a project from before has none.
//!
//! Provenance: our own design; the sum is FNV-1a (Fowler, Noll, Vo; public domain).

use flecs_ecs::core::EntityViewGet;
use flecs_ecs::prelude::{Entity, World};
use serde::{Deserialize, Serialize};

use crate::accessory::Accessory;
use crate::fixture_clash::{PENETRATION_MM, Solid, place};
use crate::geometry::{Point3, Triangle, cube};
use crate::held_stock::{self, Plan, TOL};
use crate::schema::{FixtureDef, Location};
use crate::vise::ViseParams;
use crate::{fixture, model, setup, vise_grip};

/// Less than this is the rounding of a sum, in a place (mm) and in a turn.
const DUST: f64 = 1e-9;

/// The mark of CamCraft on a fixture. See the module. In the file no key of it is `vise`:
/// that is the key of the sizes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Fit {
    /// A built-in vise: its number in the document, and how it stood when CamCraft put it
    /// on the stock. No `placed`: the user placed it, or changed something since.
    #[serde(rename = "number")]
    Vise {
        id: u64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        placed: Option<Stood>,
    },
    /// Parallels that a step made for the vise with this number, and how they stood.
    #[serde(rename = "made")]
    Steel { made_for: u64, stood: Vec<f64> },
}

/// A vise on the stock, in numbers.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stood {
    #[serde(rename = "own")]
    vise: Vec<f64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    steel: Vec<Vec<f64>>,
    stock: [f64; 2],
}

impl Stood {
    /// The vise `name` as it stands now. `None`: it has no sizes, something between its jaws
    /// is not built in ([`built_in`]), it is tilted, or its stock is not known. An import
    /// over the vise ends its mark, and no step places it then.
    fn now(world: &World, name: &str) -> Option<Self> {
        let e = model::find_by_name(world, name)?;
        let def = fixture::def_of(world, &e)?;
        let at = model::transform_of(world, &e).unwrap_or_default();
        if def.vise.is_none() || Plan::of(&at).is_none() {
            return None;
        }
        let within = between(world, name);
        if !within.iter().all(|(_, e)| built_in(world, e)) {
            return None;
        }
        let mut steel: Vec<Vec<f64>> = within.into_iter().map(|(_, e)| numbers(world, &e)).collect::<Option<_>>()?;
        steel.sort_by(|a, b| a.iter().zip(b).map(|(a, b)| a.total_cmp(b)).find(|o| o.is_ne()).unwrap_or(std::cmp::Ordering::Equal));
        Some(Self { vise: numbers(world, &e)?, steel, stock: stock_print(world, def.setup.as_deref())? })
    }

    /// The same numbers, but for the rounding of a sum: a place form that is applied
    /// with the numbers that stand there moves nothing. The sums are whole numbers.
    fn same(&self, o: &Self) -> bool {
        same(&self.vise, &o.vise) && same(&self.stock, &o.stock) && self.steel.len() == o.steel.len() && self.steel.iter().zip(&o.steel).all(|(a, b)| same(a, b))
    }
}

impl Fit {
    /// Does vise `name` still stand as CamCraft placed it?
    #[must_use]
    pub fn stands(world: &World, name: &str) -> bool {
        let Some(Self::Vise { placed: Some(said), .. }) = mark_of(world, name) else { return false };
        Stood::now(world, name).is_some_and(|now| said.same(&now))
    }
}

fn same(a: &[f64], b: &[f64]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a - b).abs() <= DUST)
}

fn mark_of(world: &World, name: &str) -> Option<Fit> {
    model::find_by_name(world, name).and_then(|e| fixture::def_of(world, &e)).and_then(|d| d.fitted)
}

/// The marks of the document, by the name of the fixture.
fn marks(world: &World) -> Vec<(String, Fit)> {
    model::named_entities(world).into_iter().filter_map(|(n, e)| fixture::def_of(world, &e)?.fitted.map(|f| (n, f))).collect()
}

/// The number of vise `name`: its own, or one that no mark of the document has.
fn number_of(world: &World, name: &str) -> u64 {
    if let Some(Fit::Vise { id, .. }) = mark_of(world, name) {
        return id;
    }
    let used = marks(world).into_iter().map(|(_, f)| match f {
        Fit::Vise { id, .. } => id,
        Fit::Steel { made_for, .. } => made_for,
    });
    used.max().unwrap_or(0).saturating_add(1)
}

/// Did a step of CamCraft make `steel` for vise `vise`, and does it stand as it was
/// written down?
#[must_use]
pub fn owns(world: &World, vise: &str, steel: &str) -> bool {
    let Some(Fit::Vise { id, .. }) = mark_of(world, vise) else { return false };
    let Some(Fit::Steel { made_for, stood }) = mark_of(world, steel) else { return false };
    let now = model::find_by_name(world, steel).filter(|e| built_in(world, e)).and_then(|e| numbers(world, &e));
    // Two vises with one number are not of our making: nobody knows whose the steel is.
    let alone = || marks(world).iter().filter(|(_, f)| matches!(f, Fit::Vise { id: other, .. } if *other == id)).count() == 1;
    made_for == id && now.is_some_and(|now| same(&stood, &now)) && alone()
}

/// Marks that a step writes or takes away: the fixture, its mark before, and after.
#[derive(Clone, Debug, Default)]
pub struct Marks(Vec<(String, Option<Fit>, Option<Fit>)>);

impl Marks {
    /// What ends when the user places, changes or deletes fixture `name`: its own mark, but
    /// for the number of a vise, and the placement of each vise that has it as steel.
    #[must_use]
    pub fn ended_by(world: &World, name: &str) -> Self {
        let mut out = Vec::new();
        let steel = model::find_by_name(world, name).and_then(|e| numbers(world, &e));
        for (n, f) in marks(world) {
            let after = match &f {
                Fit::Steel { .. } if n == name => None,
                Fit::Vise { id, placed: Some(p) } if n == name || steel.as_ref().is_some_and(|s| p.steel.iter().any(|o| same(o, s))) => Some(Fit::Vise { id: *id, placed: None }),
                _ => continue,
            };
            out.push((n, Some(f), after));
        }
        Self(out)
    }

    /// Vise `vise`, as `world` has it, is placed by CamCraft (`whole`), or only has a number
    /// for the steel that is made for it. Nothing for another fixture. A vise with an
    /// imported shape is not a vise that CamCraft built: it is not placed.
    pub(crate) fn of_vise(world: &World, vise: &str, whole: bool) -> Self {
        let is_vise = model::find_by_name(world, vise).and_then(|e| fixture::def_of(world, &e)).is_some_and(|d| d.vise.is_some());
        if !is_vise {
            return Self::default();
        }
        let placed = if whole { Stood::now(world, vise) } else { None };
        Self(vec![(vise.to_owned(), mark_of(world, vise), Some(Fit::Vise { id: number_of(world, vise), placed }))])
    }

    /// `steel`, which this very step made or which was CamCraft's before it, stands as in
    /// `world` for vise `vise`.
    pub(crate) fn of_steel(world: &World, vise: &str, steel: &str) -> Self {
        let Some(stood) = model::find_by_name(world, steel).and_then(|e| numbers(world, &e)) else { return Self::default() };
        Self(vec![(steel.to_owned(), mark_of(world, steel), Some(Fit::Steel { made_for: number_of(world, vise), stood }))])
    }

    pub(crate) fn and(mut self, more: Self) -> Self {
        self.0.extend(more.0);
        self
    }

    /// The mark that `name` gets.
    pub(crate) fn mark(&self, name: &str) -> Option<Fit> {
        self.0.iter().rev().find(|(n, ..)| n == name).and_then(|(_, _, f)| f.clone())
    }

    /// Forward writes the marks, back puts there what was there before.
    pub fn write(&self, world: &World, forward: bool) {
        let put = |(name, was, now): &(String, Option<Fit>, Option<Fit>)| {
            if let Some(e) = model::find_by_name(world, name) {
                e.entity_view(world).try_get::<&mut FixtureDef>(|d| d.fitted.clone_from(if forward { now } else { was }));
            }
        };
        if forward { self.0.iter().for_each(put) } else { self.0.iter().rev().for_each(put) }
    }
}

/// The place of a fixture, and the sum of its mesh.
fn numbers(world: &World, e: &Entity) -> Option<Vec<f64>> {
    let at = model::transform_of(world, e).unwrap_or_default();
    let mut sum = Sum::default();
    sum.facets(&model::facets_of(world, e)?);
    let mut out = vec![at.pos.x, at.pos.y, at.pos.z];
    out.extend(at.rot);
    out.extend(sum.halves());
    Some(out)
}

/// Two numbers that change with the shape or the place of the stock that `declared`
/// holds: its own surface, or the material that the setups before it leave.
#[must_use]
pub fn stock_print(world: &World, declared: Option<&str>) -> Option<[f64; 2]> {
    let mut sum = Sum::default();
    if held_stock::taken(world, declared).is_none() {
        // The mesh is hashed one time for each revision of it (`stock_print`).
        let print = crate::stock_print::print_of(world, &setup::stock_entity(world, declared)?)?;
        sum.bytes(crate::stock_print::to_text(&print).as_bytes());
        return Some(sum.halves());
    }
    let held = held_stock::rough(world, declared).ok()??;
    let all = held.whole().ok()?;
    sum.points([all.min, all.max]);
    for column in held.columns() {
        sum.bytes(&column.len().to_le_bytes());
        column.iter().for_each(|(lo, hi)| [lo, hi].iter().for_each(|v| sum.bytes(&v.to_bits().to_le_bytes())));
    }
    Some(sum.halves())
}

struct Sum(u64);

impl Default for Sum {
    fn default() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }
}

impl Sum {
    fn bytes(&mut self, all: &[u8]) {
        for b in all {
            self.0 = (self.0 ^ u64::from(*b)).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }

    fn points(&mut self, all: impl IntoIterator<Item = Point3>) {
        for p in all {
            [p.x, p.y, p.z].iter().for_each(|v| self.bytes(&v.to_bits().to_le_bytes()));
        }
    }

    fn facets(&mut self, all: &[Triangle]) {
        self.points(all.iter().flat_map(|t| [t.a, t.b, t.c]));
    }

    /// The sum as two numbers that a file holds exactly.
    fn halves(&self) -> [f64; 2] {
        [f64::from((self.0 >> 32) as u32), f64::from(self.0 as u32)]
    }
}

/// Is `e` a built-in vise or accessory, with the very mesh that its sizes make? An import
/// over it puts another shape in its place and leaves the sizes: they say nothing of that
/// shape, and a change of them would take it away. Whoever reads the sizes as facts, or
/// moves the thing as CamCraft's, asks this first.
#[must_use]
pub fn built_in(world: &World, e: &Entity) -> bool {
    let Some(def) = fixture::def_of(world, e) else { return false };
    let own = match (&def.vise, &def.accessory) {
        (Some(p), _) => p.mesh(),
        (None, Some(a)) => a.mesh(),
        _ => return false,
    };
    own.ok().zip(model::facets_of(world, e)).is_some_and(|(own, now)| own[..] == now[..])
}

/// Is `e` a vise or an accessory by its sizes, and another shape by its mesh?
#[must_use]
pub fn reshaped(world: &World, e: &Entity) -> bool {
    fixture::def_of(world, e).is_some_and(|d| d.vise.is_some() || d.accessory.is_some()) && !built_in(world, e)
}

/// Why no step takes an imported shape along, with the way out.
#[must_use]
pub fn not_built(name: &str) -> String {
    format!("'{name}' has an imported shape, and its sizes say nothing of it: place it by hand, or delete it and add a new one")
}

/// The fixtures of the setup that reach into the room between the jaws of the upright
/// built-in vise `name`, whatever they are.
#[must_use]
pub fn between(world: &World, name: &str) -> Vec<(String, Entity)> {
    let Some(e) = model::find_by_name(world, name) else { return Vec::new() };
    let Some(FixtureDef { vise: Some(p), setup, .. }) = fixture::def_of(world, &e) else { return Vec::new() };
    let at = model::transform_of(world, &e).unwrap_or_default();
    let Some(plan) = Plan::of(&at) else { return Vec::new() };
    let room = room(&p, &at);
    let walls = Solid::new(&room);
    let others = fixture::tagged(world, setup.as_deref()).into_iter().filter(|(n, _)| n != name);
    others
        .filter(|(_, o)| {
            let Some(steel) = model::world_facets(world, o) else { return false };
            let solid = Solid::new(&steel);
            // A pair that stands along the jaws fills their gap wall to wall: its own box
            // says it, to the last contact.
            let bars = matches!(fixture::def_of(world, o).and_then(|d| d.accessory), Some(Accessory::Parallels { .. }));
            if bars { in_box(&p, &at, &plan, &steel) } else { solid.unread(&walls, PENETRATION_MM) || solid.clash(&walls, PENETRATION_MM).is_some() }
        })
        .collect()
}

/// The room between the jaws: from the vise floor to the jaw tops.
fn spans(p: &ViseParams, at: &Location) -> [(f64, f64); 3] {
    let wide = p.width.max(p.jaw_width);
    [vise_grip::around(0.0, wide), vise_grip::jaws(p), (at.pos.z - p.seat_height(), at.pos.z + vise_grip::jaw_reach(p))]
}

fn room(p: &ViseParams, at: &Location) -> Vec<Triangle> {
    let [x, y, z] = spans(p, at);
    let up = |z: f64| z - at.pos.z;
    cube(Point3::new(x.0, y.0, up(z.0)), Point3::new(x.1, y.1, up(z.1))).facets.iter().map(|t| place(*t, *at)).collect()
}

fn in_box(p: &ViseParams, at: &Location, plan: &Plan, steel: &[Triangle]) -> bool {
    let mut out = [(f64::INFINITY, f64::NEG_INFINITY); 3];
    for q in steel.iter().flat_map(|t| [t.a, t.b, t.c]) {
        let (along, across) = plan.local(q.x, q.y);
        for (o, v) in out.iter_mut().zip([along, across, q.z]) {
            *o = (o.0.min(v), o.1.max(v));
        }
    }
    out.iter().zip(spans(p, at)).all(|(a, b)| a.1.min(b.1) - a.0.max(b.0) > TOL)
}
