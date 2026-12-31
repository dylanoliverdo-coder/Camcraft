//! #9418: the stock that a Multi-Axis Contour leaves round when a leaned cut ends (`multiaxis::LeaveStock`): the raw stock, and
//! what the operations ahead are proved to have taken from it. Provenance: our own reading of the shop rule "never rapid into
//! uncut stock"; the proof is that of #9581; no vendor material consulted.

use crate::geo2d::Region;
use crate::geometry::{Point3, Triangle};
use crate::verify::VerifyContext;

use super::drill_prior::PriorCell;
use super::material::{GOUGE_TOL, Z_TOL};
use super::stock_top_law::{round_bar, round_solid, stock_solids};

/// The raw stock in the frame of the path.
pub(super) struct RawStock<'a> {
    cx: VerifyContext<'a>,
    /// The solid that holds the true circle of a declared round (#9289, #9335): the mesh stands inside it.
    round: Option<Vec<Triangle>>,
    solids: Vec<Triangle>,
}

impl<'a> RawStock<'a> {
    /// `facets` with their outline. `analytic`: a declared box or cylinder. `excess`: that of the model (#904).
    pub(super) fn of(facets: Option<&'a [Triangle]>, outline: Option<&'a Region>, analytic: bool, excess: f64) -> Self {
        let cx = VerifyContext {
            stock: outline,
            analytic_stock: analytic,
            round_bar: round_bar(analytic, facets),
            stock_facets: facets,
            model_excess: excess,
            gouge_tol: GOUGE_TOL,
            z_tol: Z_TOL,
            ..Default::default()
        };
        let round = round_solid(&cx, facets);
        let solids = stock_solids(facets, round.as_deref()).concat();
        Self { cx, round, solids }
    }

    /// The solids that hold the stock. Empty without one.
    pub(super) fn solids(&self) -> &[Triangle] {
        &self.solids
    }

    /// Whether the operations ahead are proved to leave no metal over a ball of radius `r` about `centre`.
    pub(super) fn cut_over(&self, centre: Point3, r: f64, prior: &mut PriorCell) -> bool {
        super::prior_reread::rise_is_open(centre, r, prior, &self.cx, self.round.as_deref())
    }
}
