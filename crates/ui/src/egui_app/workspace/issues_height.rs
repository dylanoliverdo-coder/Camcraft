//! The Issues card opens at the height of its rows (flow walk 3, stumble:
//! on a failure it opened at about a third of the window with empty space
//! under the rows). An automatic open (the card asked for by a failure, or
//! a click on the pill) sizes the card to its header, its tab row and its
//! open rows - at least one, at most three, never under the card's least
//! height, and never so high that the 3D view keeps less than
//! `VIEW_MIN_HEIGHT` - while a height that the user dragged is kept.
//! Provenance: our own design notes, flow v1/v2; no HSMWorks material.

use solidcraft_panel_layout::{Mutation, Zone};

use super::engine::{Engine, ISSUES_HEIGHT, MIN_HEIGHT};
use super::view_min::VIEW_MIN_HEIGHT;
use super::{issues_fold, places};
use crate::egui_app::shell::Tab;

/// As the card draws (measured on the card's layout test): one row with its
/// fix button is 49 pt, and the header, the tab row and the margins above
/// and below the rows are 53 pt. The old fixed 172 pt held only two and a
/// half rows.
const ROW_HEIGHT: f32 = 49.0;
const MOST_ROWS: usize = 3;
const CHROME: f32 = 53.0;

/// The height of a card with `rows` open rows.
pub(super) fn wanted(rows: usize) -> f32 {
    (CHROME + rows.clamp(1, MOST_ROWS) as f32 * ROW_HEIGHT).max(MIN_HEIGHT)
}

/// Whether `height` is one that this module (or the first open) gave the
/// card; any other height is the user's, and stays.
fn is_ours(height: f32) -> bool {
    (1..=MOST_ROWS).any(|n| (height - wanted(n)).abs() < 0.5) || (height - ISSUES_HEIGHT).abs() < 0.5
}

/// Show the Issues card for an automatic open, at the height of its `rows`
/// and at most what leaves the view `VIEW_MIN_HEIGHT` of `room` (the view's
/// height while the card is folded). A card that was already open, or whose
/// height the user set, is not resized.
pub(super) fn show_fitted(engine: &mut Engine, rows: usize, room: f32) -> Result<(), String> {
    let was_pilled = issues_fold::is_pilled(engine);
    places::show(engine, &Tab::Issues)?;
    if !was_pilled {
        return Ok(());
    }
    let Some(card) = places::section_of(engine.layout(), &Tab::Issues).filter(|s| s.location.zone() == Zone::Bottom) else { return Ok(()) };
    let most = if room.is_finite() { (room - VIEW_MIN_HEIGHT).max(MIN_HEIGHT) } else { f32::MAX };
    let want = wanted(rows).min(most);
    if !is_ours(card.size.height) || (card.size.height - want).abs() < 0.5 {
        return Ok(());
    }
    let step = Mutation::SetBottomHeight { section: card.id.clone(), height: want };
    engine.apply(vec![step])
}

/// The view's height as the last frame laid it out; infinite before one.
pub(super) fn view_height(state: &crate::state::State) -> f32 {
    let ([_, y0], [_, y1]) = state.viewport_rect;
    if y1 > y0 { y1 - y0 } else { f32::INFINITY }
}

impl super::Workspace {
    /// The card asked for by a failure: show it at the height of its rows.
    pub(super) fn show_issues_fitted(&mut self, state: &crate::state::State) {
        let Some(engine) = self.engine.as_mut() else { return };
        // Flow slice 24: the live jobs stand over the issue rows.
        let rows = crate::egui_app::issues_card::rows::collect(state).len() + crate::egui_app::issues_card::live_jobs(state);
        let result = show_fitted(engine, rows, view_height(state));
        self.note(result);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn height(engine: &Engine) -> f32 {
        places::section_of(engine.layout(), &Tab::Issues).map(|s| s.size.height).expect("the card is open")
    }

    fn fresh() -> Engine {
        Engine::new(places::default_layout().expect("layout")).expect("engine")
    }

    #[test]
    fn the_card_opens_at_the_height_of_its_rows() {
        let heights: Vec<f32> = [1, 2, 3, 9].iter().map(|n| {
            let mut e = fresh();
            show_fitted(&mut e, *n, f32::INFINITY).expect("show");
            height(&e)
        }).collect();
        assert!(heights[0] < heights[2], "one row is lower than three: {heights:?}");
        assert!(heights.windows(2).all(|w| w[0] <= w[1]), "never lower with more rows: {heights:?}");
        assert_eq!(heights[2], heights[3], "no more than three rows");
        assert!(heights.iter().all(|h| *h >= MIN_HEIGHT && *h <= wanted(3)), "{heights:?}");
        assert_eq!(wanted(0), wanted(1), "at least one row");
    }

    #[test]
    fn a_height_the_user_dragged_is_kept() {
        let mut e = fresh();
        show_fitted(&mut e, 1, f32::INFINITY).expect("show");
        let id = places::section_of(e.layout(), &Tab::Issues).map(|s| s.id.clone()).expect("card");
        e.apply(vec![Mutation::SetBottomHeight { section: id.clone(), height: 143.0 }]).expect("drag");
        e.apply(vec![Mutation::Collapse { section: id, collapsed: true }]).expect("fold");
        show_fitted(&mut e, 3, f32::INFINITY).expect("show again");
        assert_eq!(height(&e), 143.0, "the user's height stands");
    }

    #[test]
    fn a_small_window_leaves_the_view_its_least_height() {
        let mut e = fresh();
        show_fitted(&mut e, 3, VIEW_MIN_HEIGHT + 130.0).expect("show");
        assert_eq!(height(&e), 130.0, "the view keeps {VIEW_MIN_HEIGHT} pt");
    }

    #[test]
    fn an_open_card_is_not_resized_by_a_second_ask() {
        let mut e = fresh();
        show_fitted(&mut e, 3, f32::INFINITY).expect("show");
        let before = height(&e);
        show_fitted(&mut e, 1, f32::INFINITY).expect("ask again while open");
        assert_eq!(height(&e), before);
    }
}
