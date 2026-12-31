//! The Face start and exit groups on Geometry (#3326, #8123).
//! Off shows the automatic corner. Switching on seeds that corner, so
//! the path stays until the user moves the point.
//! Provenance: our own page over the Face raster; no vendor material.

use egui::Ui;

use camcraft_app::geo2d::Point2;
use camcraft_app::path_picks::PathPicks;
use camcraft_app::units::Unit;


/// The automatic Face raster's two corners, and the footprint box they
/// sit on, so the page can name the low or high side.
pub(super) struct FaceAuto {
    pub lo: Point2,
    pub hi: Point2,
    pub start: Point2,
    pub exit: Point2,
}

fn x_side(x: f64, lo: f64, hi: f64) -> &'static str {
    if (x - lo).abs() <= (x - hi).abs() {
        "low"
    } else {
        "high"
    }
}

/// The corner of the footprint box that `p` is at, in words.
fn corner(p: Point2, a: &FaceAuto) -> String {
    format!("the {} X, {} Y corner", x_side(p.x, a.lo.x, a.hi.x), x_side(p.y, a.lo.y, a.hi.y))
}

/// #3326, #8123: the Face's Start and Exit rows (the UI flow's one-row
/// design, `start_exit_rows::raster_groups`), seeded and named by the
/// automatic corners.
pub(super) fn raster_groups(ui: &mut Ui, u: Unit, picks: &mut PathPicks, auto: Option<FaceAuto>) {
    let (seeds, words) = match auto {
        Some(a) => (
            (a.start, a.exit),
            // Rows along X or along Y: each end names the corner it is at.
            (corner(a.start, &a), corner(a.exit, &a)),
        ),
        None => ((Point2::default(), Point2::default()), ("the low Y edge is cut first".to_owned(), "the raster ends on the high Y edge".to_owned())),
    };
    super::start_exit_rows::raster_groups(ui, u, picks, seeds, (&words.0, &words.1));
}
