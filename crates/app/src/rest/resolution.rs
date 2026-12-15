//! Resolve a finish pocket's carried rest mask at the scale of its passes.
//! This is only an input to auto_cell. No simulation atom is resized.

pub(super) fn grid_hint(min_radius: f64, stepdown: f64, leave: f64) -> f64 {
    // auto_cell aims for eight cells per radius. Request four per layer
    // so a layer-sized strip is wider than the two-cell residue filter.
    // The simulator still enforces its span and memory floors. This is
    // no proof of coverage on steep slopes: keep the residual check.
    if leave == 0. && stepdown.is_finite() && stepdown > 0. && min_radius.is_finite() {
        min_radius.min(2. * stepdown)
    } else {
        min_radius
    }
}

#[cfg(test)]
mod tests {
    use super::grid_hint;
    use crate::stock_sim::auto_cell;

    #[test]
    fn fine_layers_do_not_vanish_in_the_two_cell_opening() {
        // Each descent by 0.2 on this 2:3 slope exposes 0.3 more wall.
        // At a 0.2 cell the two-cell noise filter drops that real strip.
        let pitch = |r| auto_cell(r, 40., 60.);
        let step = 0.2;
        let strip = step * 1.5;
        assert!(2. * pitch(1.6) > strip);
        assert!(2. * pitch(grid_hint(1.6, step, 0.)) < strip);
    }

    #[test]
    fn roughing_and_invalid_or_finer_inputs_keep_their_own_grid() {
        for (r, step, leave) in [
            (2., 1., 0.), (2., 0.1, 0.1), (0.1, 0.2, 0.),
            (2., 0., 0.), (2., f64::NAN, 0.), (2., 0.1, f64::NAN),
        ] {
            assert_eq!(grid_hint(r, step, leave), r);
        }
    }
}
