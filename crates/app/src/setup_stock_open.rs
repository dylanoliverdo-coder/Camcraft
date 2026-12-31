//! A stock from a model whose mesh is not closed (#9328, #9399).
//!
//! The simulation makes its columns from the facets of the stock. Where a part
//! of the top is missing, a column has no material, or it ends at a lower
//! facet. The raw block is in the bounds, so the first operation is judged on
//! it. After one cut the checks read the simulation, and a rapid through the
//! block under the gap has no finding.
//!
//! ## The laws here
//!
//! - **The post is held by name.** Nothing says what stands under the gap, so
//!   the stock is not repaired silently.
//! - **Each stock that the simulation goes through is read**: the block that it
//!   starts on, and each own stock that it enters or is clipped to. A document
//!   without setups has one stock, and it is read too.
//! - **A block that is only probed is read too.** The probe takes nothing from it,
//!   and `standing_way` reads what stands of it beside the stock of a later setup.
//! - **A model that a continued setup declares is read too** (#9399). The setup is
//!   judged against that block beside the carried stock, and a setup after it is
//!   compared with it (`setup_stock_between`). The two read its surfaces, and an
//!   open sheet with two sides shows none under its gap. An unedited copy
//!   declares nothing.
//! - **What a wire, a torch or a jet cuts is not read.** The simulation leaves it out.
//! - **Closed bodies are right in each place.** They can touch, share a face or
//!   overlap: the highest facet of a column is still the top of the stock.
//! - **A gap up to 0.001 mm is no gap**, as in `setup_stock_stated`.
//!
//! Provenance: our own design; plain re-clamp practice and textbook mesh
//! topology. No vendor material consulted.

use flecs_ecs::prelude::World;

use crate::geometry::{Point3, transform_point};
use crate::model;
use crate::pick::winding::open_at;
use crate::setup;
use crate::setup_stock::{self, StockSource};
use crate::setup_stock_between::passed;
use crate::setup_stock_copy::{program_setups, stands_on};
use crate::stock::StockShape;
use crate::stock_sim::{Cut, cut_of, route};

/// The widest gap that is closed, mm: as in `setup_stock_stated`.
pub(crate) const TOL: f64 = 1e-3;

/// One line for each stock of the program that is a model with an open mesh.
#[must_use]
pub(crate) fn program_problems(world: &World) -> Vec<String> {
    let mut at: Option<String> = None;
    let mut read: Vec<Option<String>> = Vec::new();
    let mut out = Vec::new();
    let cuts = program_setups(world);
    for (_, e) in setup::operation_order(world) {
        let Some(op) = model::operation_of(world, &e).filter(|op| !op.suppressed) else { continue };
        if cut_of(world, &op) == Cut::NotCounted {
            continue;
        }
        let user = setup::effective(world, op.setup.as_deref());
        // The next operation of the same setup enters nothing new.
        let enters = cuts.iter().find(|(name, _)| at != user && Some(name) == user.as_ref());
        let declared = enters.map(|(name, cuts)| declared_into(world, name, cuts)).unwrap_or_default();
        for name in stocks_into(world, at.as_deref(), user.as_deref()).into_iter().chain(declared) {
            if !read.contains(&name) {
                out.extend(problem(world, name.as_deref()));
                read.push(name);
            }
        }
        at = user;
    }
    out
}

/// The setups whose stock the simulation reads on the way from `at` into
/// `user`. `None` is the one stock of a document without setups.
fn stocks_into(world: &World, at: Option<&str>, user: Option<&str>) -> Vec<Option<String>> {
    let Some(name) = user else { return vec![None] };
    if at == user {
        return Vec::new();
    }
    let way = route::route(world, at, user).into_iter().flatten();
    let own = way.filter(|name| setup_stock::effective(world, name) == Some(StockSource::Own));
    std::iter::once(stands_on(world, name)).chain(own).map(Some).collect()
}

/// The setups that declare a stock beside the one that `user` takes from the
/// setup before it: `user`, and each setup that this stock passes.
fn declared_into(world: &World, user: &str, cuts: &[Vec<String>; 2]) -> Vec<Option<String>> {
    if setup_stock::effective(world, user) != Some(StockSource::FromPrevious) {
        return Vec::new();
    }
    let of = std::iter::once(user.to_owned()).chain(passed(world, user, cuts));
    of.filter(|name| setup_stock::has_declared_stock(world, Some(name))).map(Some).collect()
}

fn problem(world: &World, setup: Option<&str>) -> Option<String> {
    let e = setup::stock_entity(world, setup)?;
    let StockShape::FromModel { source } = model::stock_def_of(world, &e)? else { return None };
    let facets = model::facets_of(world, &e).unwrap_or_default();
    let gap = open_at(&facets, TOL)?;
    let place = model::transform_of(world, &e).unwrap_or_default();
    let Point3 { x, y, z } = transform_point(gap, place.pos, place.rot);
    let whose = setup.map_or_else(
        || "the stock".to_owned(),
        |name| match setup_stock::effective(world, name) {
            Some(StockSource::FromPrevious) => format!("the stock that setup '{name}' declares"),
            _ => format!("the stock of setup '{name}'"),
        },
    );
    Some(format!(
        "{whose} is a model whose mesh is not closed ('{source}', at X{x:.3} Y{y:.3} Z{z:.3}): a \
         facet is missing there, so the simulation can miss material and a move can go into the block: \
         repair the mesh and set the stock again, or set a box or a cylinder as the stock"
    ))
}
