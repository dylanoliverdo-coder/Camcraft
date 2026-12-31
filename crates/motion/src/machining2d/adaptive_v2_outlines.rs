//! The outlines that the V2 2D Adaptive plans one after the other (#7800),
//! each moved in by the stock to leave (#7801), and the place of an outline
//! in a refusal. Provenance: our own design records
//! `docs/decisions/7800-v2-adaptive-outlines.md` and
//! `docs/decisions/7801-v2-adaptive-stock.md`.

use super::{GenError, geometry, refuse};
use crate::geo2d::Region;
use camcraft_pathkernel::recipe_spiral::RecipeRefusal;
use camcraft_pathkernel::region::EMPTY_CENTER;

/// The outlines of `walls`, each as its own area, in the order of the
/// loops (#7800), moved in by `leave`, the stock to leave (#7801): the recipe
/// keeps the tool disc off the walls that it gets, so the stock stays on the
/// true walls. Refused when a loop is a hole: the spiral of one outline
/// cannot reach the stock behind an island from its entry point (the
/// boundary field refuses such an area), and the next strategy is not
/// planned yet.
pub(super) fn outlines(walls: &Region, leave: f64) -> Result<Vec<Region>, GenError> {
    if walls.loops().iter().any(|l| l.area() <= 0.0) {
        return Err(refuse("does not plan islands yet"));
    }
    let of = walls.loops().len();
    if of == 0 {
        return Err(GenError::Empty("the pocket has no outline".into()));
    }
    walls.loops().iter().enumerate().map(|(k, l)| moved_in(geometry(Region::new(vec![l.clone()]))?, leave, k, of)).collect()
}

/// Outline `k` of `of` moved in by `leave`. A move that drops the outline or
/// splits it is refused by name. A dead-end arm that the move closes leaves
/// one outline and is not named: the tool cannot cut it and leave the stock.
fn moved_in(outline: Region, leave: f64, k: usize, of: usize) -> Result<Region, GenError> {
    if leave <= 0.0 {
        return Ok(outline);
    }
    let left = geometry(outline.offset(-leave))?;
    let place = if of > 1 { format!(" (outline {} of {of})", k + 1) } else { String::new() };
    match left.loops().len() {
        0 => Err(refuse(&format!("leaves no room to cut: the stock to leave fills the pocket{place}"))),
        1 => Ok(left),
        _ => Err(refuse(&format!("does not plan a pocket that the stock to leave splits{place}: lower the stock to leave"))),
    }
}

/// The text of a refusal of the recipe. Where the tool does not fit in an
/// outline that `leave` moved in, a lower stock to leave is a remedy too.
pub(super) fn told(e: &RecipeRefusal, leave: f64) -> String {
    let fits_less = leave > 0.0 && e.reason() == EMPTY_CENTER;
    match e.text().strip_suffix(')') {
        Some(fix) if fits_less => format!("{fix}, or lower the stock to leave)"),
        _ => e.text().to_string(),
    }
}

/// The place of a refusal in a job of `of` outlines: empty for one outline,
/// so that its text does not change.
pub(super) fn outline_of(k: usize, of: usize) -> String {
    if of > 1 { format!(", in outline {} of {of}", k + 1) } else { String::new() }
}
