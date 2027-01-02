//! The workholding of a setup that starts from its own stock (#8378, `seat_check`).
//! A fit reads that stock one time. When the stock then changes, the fixture stays
//! where it was, and on the machine the part lies down on it: the jaws stand higher
//! on the part, or nearer to it, than the fixture checks read.
//!
//! - **The same rule as for a stock that is taken over**, and the same answers:
//!   seat it again, or say that the part hangs.
//! - **A hold is a measured distance.** What cannot be judged is said only.
//! - **No distance over [`TOL`] is silent.** The faces are those of the stock's own
//!   surface. Where only the grid is known (an open model in pieces),
//!   a distance under one cell is said with its number.
//! - **A stock that nothing holds** holds the post at each fixture that lost it
//!   ([`beside`]).
//! - **Not judged here**: an imported or drawn fixture, whose seat nobody knows,
//!   and a gap between two fixtures (#8329). They give no new words.
//! - **A document that declares no setup** has one stock and one set of fixtures:
//!   its setup name is empty.
//!
//! Provenance: our own design over `held_stock` and the rules of `seat_check`.

use flecs_ecs::prelude::World;

use super::grip::GRIP_SMALL;
use super::{Finding, NOT_CHECKED, NOT_KNOWN, Scene, Steel, beside, carriers, finding, has_seat, inside, is_plain, judged, mod_jaw, steel_of};
use crate::held_stock::{self, TOL};
use crate::seat_check::Level;

/// Judge setup `declared` against its own stock; `None`: no setup is declared.
pub(super) fn of_setup(world: &World, declared: Option<&str>, out: &mut Vec<Finding>) {
    let tagged = steel_of(world, declared);
    if tagged.iter().all(|s| is_plain(&s.def)) {
        return;
    }
    let setup = declared.unwrap_or_default().to_owned();
    // It needs no stock, so no answer about the stock leaves it out. It comes after the seats:
    // `SeatFixture` takes the first hold of a fixture, and this one has no seat.
    let in_jaws = mod_jaw::judge(&tagged, &setup, &setup);
    of_the_stock(world, declared, tagged, setup, out);
    out.extend(in_jaws);
}

/// What the stock of setup `declared` says of its workholding `tagged`.
fn of_the_stock(world: &World, declared: Option<&str>, tagged: Vec<Steel>, setup: String, out: &mut Vec<Finding>) {
    let read = held_stock::own(world, declared).and_then(|h| match h {
        Some(h) => h.whole().map(|all| Some((h, all))),
        None => Ok(None),
    });
    let (held, all) = match read {
        Ok(Some(ok)) => ok,
        Ok(None) => return,
        Err(why) => {
            for s in tagged.iter().filter(|s| has_seat(&s.def)) {
                let what = format!("its seat cannot be judged: {why}");
                out.push(finding(&s.name, &setup, &setup, Level::Unchecked, NOT_KNOWN, what));
            }
            return;
        }
    };
    let mut scene = Scene { world, held, all, tagged, setup, word: None };
    let mut found = Vec::new();
    let holders = judged::steel(&scene, &mut found);
    inside::steel_inside(world, &scene, &mut found);
    beside::judge(&scene, &holders, &mut found);
    if scene.held.tol > TOL {
        let read = format!("the side faces of the stock are read to {:.3} mm only", scene.held.cell());
        scene.held.tol = TOL;
        let mut within = Vec::new();
        judged::steel(&scene, &mut within);
        // A small grip is one more word on the same steel, and no answer to its gap (#9489).
        within.retain(|f| f.level == Level::Hold && !found.iter().any(|o| o.fixture == f.fixture && o.kind != GRIP_SMALL));
        found.extend(within.iter().map(|f| scene.unchecked(&f.fixture, format!("{read}. Measured: {}", f.what))));
    }
    // Not the words on fixtures under each other (#8329), or on a bar that can roll.
    found.retain(|f| f.level != Level::Unchecked || ([NOT_CHECKED, GRIP_SMALL, carriers::LOWER].contains(&f.kind) && !f.by_eye()));
    out.extend(found);
}
