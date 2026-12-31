//! #8351: the taper's #159-class verdict with an insert that cuts away
//! from the chuck (orientation 1): the ride ends at Z 40 and its radial
//! retract out through the Ø20 bar's ring is the rapid named. The default
//! insert's twin is the parent's own test.
//!
//! Gate map (M4.4): covers app::operation (turning rapids).
//! Lane shape: seconds.

use super::{cache, contour_world, create_on, rho, tp_params};

#[test]
fn a_taper_with_orientation_1_names_its_retract_through_the_ring() {
    let (world, mut history) = contour_world();
    crate::common::bore::set_orientation(&world, &mut history, "TN-1600-0R8", 1);
    create_on(&world, &mut history, "TP0", "TN-1600-0R8", "taper", tp_params(20.0, 16.0));
    let c = cache(&world, "TP0").expect("cached");
    let last = c.warnings.iter().find_map(|w| match w {
        camcraft_app::verify::Warning::RapidInStock { at } => Some(*at),
        _ => None,
    });
    let m = last.and_then(|at| c.path.moves.get(at)).expect("the retract through the ring is named");
    assert!(m.kind == camcraft_app::cl::MoveKind::Rapid && rho(m.from) < 9.0 && rho(m.to) > 10.0, "the radial retract: {m:?}");
}
