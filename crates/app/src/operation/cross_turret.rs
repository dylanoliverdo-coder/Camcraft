//! Refusal of radial (cross) holes on a machine with no turret (#6094); from
//! our own design notes on live tooling (cross holes need a turret station).

use crate::machine::Kind;
use crate::stock_sim::machine_kind_name;

/// #6094: cross holes are live tooling. A mill, and every kind with no
/// turret and no live tool, refuses them by name. A lathe and a mill-turn
/// still drill them. The machine name comes from the one table,
/// [`machine_kind_name`]; only the noun that a cutting table needs is added.
pub(super) fn cross_holes_need_a_turret(kind: Kind) -> Option<String> {
    let noun = match kind {
        Kind::Lathe | Kind::MillTurn => return None,
        Kind::Plasma => " table",
        Kind::Laser => " cutter",
        Kind::Mill | Kind::Waterjet | Kind::WireEdm | Kind::SinkerEdm => "",
    };
    Some(format!(
        "cross holes are live-tooling work - the mounted machine is a {}{noun} with no turret",
        machine_kind_name(kind)
    ))
}
