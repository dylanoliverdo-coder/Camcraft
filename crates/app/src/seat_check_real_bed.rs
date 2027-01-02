//! A fixture whose drawn shape stands in the bed of a built-in vise (#10164, `seat_check`), where
//! no size says so: a block or a pair with an imported shape, a step block, a soft jaw, and a
//! fixture from a file or a profile. On the machine it stands on the floor, higher than it is
//! drawn, and a program that clears the drawn one can cut into the real one.
//!
//! - **It only adds.** It comes after each other rule of the seat check, and it puts findings of
//!   its own behind theirs. It changes none, and it takes none away: also a hold that only the old
//!   sizes of an imported shape make (`bed`, `in_a_jaw`) stays.
//! - **The shape as it is drawn** ([`facets`]): the facets of the piece, never its sizes. A bar of a
//!   pair, a notch and a leg of a fixture are each read where they are, and no box stands for them.
//! - **A touch is not steel in steel**: a share of up to [`TOL`] on an axis of the vise is none.
//! - **The depth is a height**: from the lowest to the highest steel of the piece between the
//!   floor and the underside of the vise, where it is over the bed.
//! - **One fault, one time**: what `bed` says of a piece by its sizes is not said again.
//! - **A soft jaw is read as it is drawn.** On the machine it stands against the jaw that it is
//!   drawn in. Where that place is in the bed of a next vise, and the drawn one is not, nothing
//!   is said here.
//! - **A vise with an imported shape has no known bed**: a piece in the bed of its old sizes is held
//!   only where the two real shapes share steel. A piece in that steel away from the old bed, and
//!   a soft jaw, which belongs in such a vise, are said and not held.
//! - **Never silent**: where a mesh cannot tell, the post says that nothing checked the two.
//! - **Not read here**: a strap clamp, a plate, a rotary subplate, a chuck and a mod vise.
//!
//! Provenance: our own geometry over the bed of `seat_check_bed`.

use std::sync::Arc;

use flecs_ecs::prelude::{Entity, World};

use super::{Finding, Level, NOT_CHECKED, OFF_THE_STOCK, bed, finding, is_plain};
use crate::accessory::Accessory;
use crate::accessory::mesh::same_facets;
use crate::fixture_clash::{Solid, place};
use crate::geometry::Triangle;
use crate::held_stock::TOL;
use crate::schema::{FixtureDef, Location};
use crate::vise::ViseParams;
use crate::{fixture, model};

#[path = "seat_check_real_bed_facets.rs"]
mod facets;

use facets::{Read, read};

/// A piece that can stand in the bed: what it is called, its facets in its own frame, and where
/// it stands.
struct Piece {
    name: String,
    noun: &'static str,
    what: Option<Accessory>,
    facets: Arc<[Triangle]>,
    at: Location,
}

/// A vise, and where it stands.
struct Vise {
    name: String,
    p: ViseParams,
    at: Location,
    /// Its real steel in the setup, where a model was imported over it.
    steel: Option<Vec<Triangle>>,
}

/// What is known of a piece at a vise.
enum Says {
    /// So much of its height is in the bed, mm.
    Deep(f64),
    /// It is in the bed of the old sizes, and in the real steel of a vise with an imported shape.
    InSteel,
    /// The same away from the old bed, or a soft jaw: it is said, and not held.
    Drawn,
    /// It can be in the steel, and nothing tells.
    Unread,
}

/// What a fixture that is asked here is called; `None` for one that is not asked.
fn noun_of(def: &FixtureDef) -> Option<&'static str> {
    match def.accessory {
        Some(Accessory::Block { .. }) => Some("block"),
        Some(Accessory::Parallels { .. }) => Some("parallels"),
        Some(Accessory::StepBlock { .. }) => Some("step block"),
        Some(Accessory::SoftJaw { .. }) => Some("soft jaw"),
        _ => is_plain(def).then_some("fixture"),
    }
}

/// The real steel of the vise `e` in the setup, where its mesh is not the one of its sizes `p`.
fn imported(world: &World, e: &Entity, p: &ViseParams, at: Location) -> Option<Vec<Triangle>> {
    let drawn = model::facets_of(world, e).filter(|f| !f.is_empty())?;
    let made = p.mesh().is_ok_and(|made| same_facets(&made, &drawn));
    (!made).then(|| drawn.iter().map(|t| place(*t, at)).collect())
}

/// The vises and the pieces of setup `declared`.
fn drawn_in(world: &World, declared: Option<&str>) -> (Vec<Vise>, Vec<Piece>) {
    let (mut vises, mut pieces) = (Vec::new(), Vec::new());
    for (name, e) in fixture::tagged(world, declared) {
        let Some(def) = fixture::def_of(world, &e) else { continue };
        let at = model::transform_of(world, &e).unwrap_or_default();
        if let Some(p) = &def.vise {
            vises.push(Vise { name, p: p.clone(), at, steel: imported(world, &e, p, at) });
        } else if let Some(noun) = noun_of(&def)
            && let Some(facets) = model::facets_of(world, &e).filter(|f| !f.is_empty())
        {
            pieces.push(Piece { name, noun, what: def.accessory, facets, at });
        }
    }
    (vises, pieces)
}

/// Put a finding behind those of `out` for each piece of setup `declared` in the bed of a vise that
/// `bed` does not name there. `from` is the setup that leaves the stock.
pub(super) fn judge(world: &World, declared: Option<&str>, from: &str, out: &mut Vec<Finding>) {
    let setup = declared.unwrap_or_default();
    let (vises, pieces) = drawn_in(world, declared);
    for vise in &vises {
        for piece in &pieces {
            if piece.what.as_ref().is_some_and(|what| bed::is_in_the_bed(&vise.p, &vise.at, what, &piece.at)) {
                continue;
            }
            let Some(says) = asked(vise, piece) else { continue };
            // A hold of the vise that names the piece says more than a warning on the two.
            let named = out.iter().any(|f| bed::is_hold_on(f, &vise.name, setup) && f.what.contains(&format!("'{}'", piece.name)));
            if named && matches!(says, Says::Drawn | Says::Unread) {
                continue;
            }
            out.push(finding_of(vise, piece, &says, (setup, from)));
        }
    }
}

/// How `piece` stands to the bed of `vise`; `None` where the two are clear.
fn asked(vise: &Vise, piece: &Piece) -> Option<Says> {
    let read = read(&vise.p, &vise.at, &piece.facets, &piece.at);
    match (&vise.steel, read) {
        (Some(steel), read) => in_steel(steel, piece, matches!(read, Read::Deep(_))),
        (None, Read::Deep(deep)) => Some(Says::Deep(deep)),
        (None, Read::Open) => Some(Says::Unread),
        (None, Read::Clear) => None,
    }
}

/// Is `piece` in `steel`, the real shape of a vise? `None` where the two are clear. `in_the_bed`:
/// is it in the bed that the old sizes of the vise make?
fn in_steel(steel: &[Triangle], piece: &Piece, in_the_bed: bool) -> Option<Says> {
    let body: Vec<Triangle> = piece.facets.iter().map(|t| place(*t, piece.at)).collect();
    let (body, steel) = (Solid::new(&body), Solid::new(steel));
    if body.clash(&steel, TOL).is_some() {
        // A soft jaw stands against a jaw that nobody knows the place of.
        return Some(if in_the_bed && piece.noun != "soft jaw" { Says::InSteel } else { Says::Drawn });
    }
    body.unread(&steel, TOL).then_some(Says::Unread)
}

/// The finding on `piece` at `vise`: a hold is on the vise, and a warning is on the piece.
fn finding_of(vise: &Vise, piece: &Piece, says: &Says, (setup, from): (&str, &str)) -> Finding {
    let named = format!("the {} '{}' {}", piece.noun, piece.name, if piece.noun == "parallels" { "stand" } else { "stands" });
    let hold = |what: String, advice: String| {
        let mut f = finding(&vise.name, setup, from, Level::Hold, OFF_THE_STOCK, what);
        f.refusal = Some(advice);
        f
    };
    let warning = |what: String| finding(&piece.name, setup, from, Level::Unchecked, NOT_CHECKED, what);
    match says {
        Says::Deep(deep) => hold(format!("{named} {deep:.3} mm in the bed of the vise"), format!("lift the {} out of the bed of the vise", piece.noun)),
        Says::InSteel => hold(
            format!("{named} in the steel of the vise, which has an imported shape"),
            format!("move the {} out of the steel of the vise", piece.noun),
        ),
        Says::Drawn => {
            warning(format!("it is drawn in the steel of the vise '{}', which has an imported shape: compare the two with the machine", vise.name))
        }
        Says::Unread => {
            let shape = if vise.steel.is_some() { &vise.name } else { &piece.name };
            warning(format!("it stands at the vise '{}', and '{shape}' has an imported shape: nothing checked if the two are in each other", vise.name))
        }
    }
}
