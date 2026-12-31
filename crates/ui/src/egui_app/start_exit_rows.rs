//! The start and exit rows of every kind that takes a start or an exit
//! pick (#1448, #3325, #3326, #3328; ops proposal O12): a start or an exit
//! is optional and has a visible default. With no pick the row reads
//! `Start  Automatic · <what the planner does>  [Pick]`; with a pick it has
//! its X and Y rows and [Automatic], which clears the pick. Draws into the
//! draft params; the page's Apply / Generate commits them through
//! `EditOperationParams`, so undo puts the old point back. The generator
//! owns the law: a point it cannot hold is refused by name.
//!
//! Provenance: our own UI over the general machining practice of a
//! chosen entry and exit position; no vendor material or text.

use egui::{Align, Layout, RichText, Ui};

use camcraft_app::geo2d::Point2;
use camcraft_app::operation::{OpParams, OpType, PickCapability};
use camcraft_app::path_picks::{PathPick, PathPicks, PickRole};
use camcraft_app::units::{self, Unit};

use crate::start_exit_pick::{StartExitAct, StartExitRole, act_id, armed_id};

use super::fields::num;
use super::layout::{GROUP_GAP, consequence, list_row, note, prop_row, small_button};
use super::pick_button::collect_button;

/// The two row titles, as the structural tests find them (ops proposal
/// 3.3: one word for each).
pub(super) const START_GROUP: &str = "Start";
pub(super) const EXIT_GROUP: &str = "Exit";
/// The one word for "the app decides", and the button that goes back to it.
pub(super) const AUTOMATIC: &str = "Automatic";
/// The heading of the Face's start and exit rows, apart from its picks.
pub(super) const ENDS_HEADING: &str = "Where the cut starts and ends";
/// The button that seeds a point to type.
pub(super) const TYPE: &str = "Type X Y";

/// The words of one start or exit row.
pub(super) struct Words<'a> {
    pub role: StartExitRole,
    pub x: &'a str,
    pub y: &'a str,
    /// What the planner does with no pick, after "Automatic · ".
    pub auto: &'a str,
    /// What a pick does, under its X and Y rows.
    pub says: &'a str,
    /// The hover of the viewport Pick button; `None`: typed only.
    pub pick: Option<&'a str>,
    /// `auto` is a place that the user can find: the row says it.
    pub seen: bool,
}

pub(super) const fn start<'a>(auto: &'a str, says: &'a str, pick: Option<&'a str>) -> Words<'a> {
    Words { role: StartExitRole::Start, x: "Start X", y: "Start Y", auto, says, pick, seen: false }
}

pub(super) const fn exit<'a>(auto: &'a str, says: &'a str, pick: Option<&'a str>) -> Words<'a> {
    Words { role: StartExitRole::Exit, x: "Exit X", y: "Exit Y", auto, says, pick, seen: false }
}

const VIEW_PICK: &str = "click a face, edge or corner in the viewport to place the point";

/// Both rows, for a kind whose pick is one of two ends (the Slot, #3325).
pub(super) fn end_groups(ui: &mut Ui, u: Unit, picks: &mut PathPicks) {
    let s = start("the planner chooses the end", "the pass starts at the slot end nearest this point; a point far from the slot or between its ends is refused by name", Some(VIEW_PICK));
    let e = exit("the row count decides where the pass stops", "the pass stops at the slot end nearest this point; an exit that the start makes impossible is refused by name", Some(VIEW_PICK));
    point_rows(ui, u, &s, &mut picks.start, Point2::default());
    point_rows(ui, u, &e, &mut picks.exit, Point2::default());
}

/// Both rows for the Trochoidal Slot; Type seeds the authored ends.
pub(super) fn trochoidal_end_groups(ui: &mut Ui, u: Unit, a: Point2, b: Point2, picks: &mut PathPicks) {
    let s = start("the planner chooses the entry end", "the bore starts at the slot end nearest this point; a point out of reach or equally distant from both ends is refused by name", Some(VIEW_PICK));
    let e = exit("the end opposite the entry", "the last loop ends at the slot end nearest this point; the exit must be opposite the entry bore, picks at the same end are refused by name", Some(VIEW_PICK));
    point_rows(ui, u, &s, &mut picks.start, a);
    point_rows(ui, u, &e, &mut picks.exit, b);
}

/// Both rows, for the closed 2D contour's lead group.
pub(super) fn start_exit_groups(ui: &mut Ui, u: Unit, picks: &mut PathPicks) {
    let s = start("the contour's own first point", "the nearest closed contour starts its cut where this point meets its wall; where the lead-in cannot fit, the operation is refused by name", Some(VIEW_PICK));
    let e = exit("one full lap, back to the start", "the nearest closed contour is cut all the way round, then on to where this point meets its wall; where the lead-out cannot fit, the operation is refused by name", Some(VIEW_PICK));
    point_rows(ui, u, &s, &mut picks.start, Point2::default());
    point_rows(ui, u, &e, &mut picks.exit, Point2::default());
}

/// The wire's threading point, on Geometry.
pub(super) fn wire_start_group(ui: &mut Ui, u: Unit, picks: &mut PathPicks) {
    let s = Words { x: "Start hole X", y: "Start hole Y", ..start("none: a closed cut needs a start hole, an open run is threaded outside the stock", "the wire is threaded at this start hole", None) };
    point_rows(ui, u, &s, &mut picks.start, Point2::default());
}

/// A saved wire exit stays visible and editable beside the threading point.
pub(super) fn wire_exit_group(ui: &mut Ui, u: Unit, picks: &mut PathPicks) {
    let e = exit("the cut leaves where its pass ends", "an open run ends nearest this point; a closed profile completes its lap before leaving at this point", None);
    point_rows(ui, u, &e, &mut picks.exit, Point2::default());
}

/// #3328: the first hole and the last hole of a Drill, a Bore or a Thread
/// (`PickCapability::HoleOrder`), in model X and Y. Type seeds the first
/// (or the last) hole of the list, a point that the generator takes. Other
/// kinds draw nothing here.
pub(super) fn hole_order_groups(ui: &mut Ui, u: Unit, params: &mut OpParams) {
    if params.kind().info().pick() != PickCapability::HoleOrder {
        return;
    }
    let (first, last) = match params {
        OpParams::Drill { holes, .. } | OpParams::Bore { holes, .. } | OpParams::Thread { holes, .. } => {
            (holes.first().map(|h| h.xy), holes.last().map(|h| h.xy))
        }
        _ => (None, None),
    };
    let Some(picks) = params.path_picks_mut() else {
        return;
    };
    let help = "click a hole of the operation in the viewport";
    let s = Words { x: "First hole X", y: "First hole Y", ..start("the holes in the order of the list", "the hole under this point is cut first; the other holes keep the list order from there. A point that is on no hole is refused by name", Some(help)) };
    let e = Words { x: "Last hole X", y: "Last hole Y", ..exit("the last hole of the list", "the hole under this point is cut last. A point that is on no hole is refused by name", Some(help)) };
    point_rows(ui, u, &s, &mut picks.start, first.unwrap_or_default());
    point_rows(ui, u, &e, &mut picks.exit, last.unwrap_or_default());
}

/// #3326, #8123: the Face's Start and Exit rows, in model X and Y. The
/// automatic corners (main's #8123) name the side the raster takes, and
/// "Type X Y" seeds that corner, so the path stays until the point moves.
pub(super) fn raster_groups(ui: &mut Ui, u: Unit, picks: &mut PathPicks, auto: (Point2, Point2), auto_words: (&str, &str)) {
    // F6: under the selection on the same group, the rows have their own
    // heading so the two read as two things.
    ui.separator();
    list_row(ui, RichText::new(ENDS_HEADING).strong());
    let help = "click the part or the stock in the viewport; the raster snaps to the corner of the face nearest the click";
    let s = Words { seen: true, ..start(auto_words.0, "the raster starts at the corner of the face nearest this point; the first row and the step direction follow from that corner", Some(help)) };
    let e = Words { seen: true, ..exit(auto_words.1, "the last row ends on the side nearest this point; a side that the row count cannot reach from the start corner is refused by name", Some(help)) };
    point_rows(ui, u, &s, &mut picks.start, auto.0);
    point_rows(ui, u, &e, &mut picks.exit, auto.1);
}

/// #3325: the start and exit rows that seat a closed loop in model X/Y.
pub(super) fn closed_loop_groups(ui: &mut Ui, u: Unit, params: &mut OpParams) {
    let picks = match params {
        OpParams::Trace { picks, .. } | OpParams::Engrave { picks, .. } => &mut picks.path,
        OpParams::Chamfer2D { picks, .. } => picks,
        _ => return,
    };
    let s = start("the loops in drawn order", "the loop nearest this point is cut first, from where the point meets its line; a point far from every loop is refused by name", None);
    let e = exit("where the drawn order ends", "the loop nearest this point is cut last, and its pass starts and stops where the point meets its line; a start and an exit at two places of one loop are refused by name", None);
    point_rows(ui, u, &s, &mut picks.start, Point2::default());
    point_rows(ui, u, &e, &mut picks.exit, Point2::default());
}

/// One start or exit typed from the origin (2D Offset, 2D Adaptive).
pub(super) fn typed_group(ui: &mut Ui, u: Unit, words: &Words<'_>, list: &mut Vec<PathPick>) {
    point_rows(ui, u, words, list, Point2::default());
}

/// The title row: the word on the left, the buttons on the right. One row
/// high: `with_layout` alone would take the whole space below.
fn head(ui: &mut Ui, title: &str, buttons: impl FnOnce(&mut Ui)) {
    // F1: wide hole rows above widen the ui past the pane; the buttons
    // stay inside what the pane shows.
    let seen = (ui.clip_rect().right() - ui.cursor().left()).max(0.0);
    let row = egui::vec2(ui.available_width().min(seen), ui.spacing().interact_size.y);
    ui.allocate_ui_with_layout(row, Layout::right_to_left(Align::Center), |ui| {
        buttons(ui);
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| list_row(ui, RichText::new(title).strong()));
    });
}

/// One start or exit (O12): automatic with no pick, the picked X and Y
/// otherwise. [Automatic] clears the pick; Type seeds `seed`; the viewport
/// Pick button arms the pick (`op_page` reads the act after the groups).
fn point_rows(ui: &mut Ui, u: Unit, w: &Words<'_>, list: &mut Vec<PathPick>, seed: Point2) {
    let picked = !list.is_empty();
    let armed: Option<StartExitRole> = ui.ctx().data(|d| d.get_temp(armed_id())).flatten();
    let is_armed = armed == Some(w.role);
    let (mut arm, mut typed, mut auto) = (false, false, false);
    let title = if w.role == StartExitRole::Start { START_GROUP } else { EXIT_GROUP };
    head(ui, title, |ui| {
        if picked {
            auto = small_button(ui, AUTOMATIC).on_hover_text(format!("clear the {}: the planner decides", w.role.label())).clicked();
        } else {
            typed = small_button(ui, TYPE).on_hover_text("type the point in model X and Y").clicked();
        }
        if let Some(help) = w.pick {
            let label = if is_armed { "Stop picking" } else if w.role == StartExitRole::Start { "Pick start" } else { "Pick exit" };
            arm = collect_button(ui, crate::pick_collectors::Collector::StartExit, is_armed, label).on_hover_text(help).clicked();
        }
    });
    match list.first_mut() {
        None => {
            // F2: the planner's words describe a way, not a point the page
            // can show, so the row says "Automatic" plainly; the way is the hover.
            let which = if w.role == StartExitRole::Start { "start" } else { "exit" };
            if w.seen {
                note(ui, format!("{AUTOMATIC}{AUTO_DOT}{}", w.auto));
            } else {
                note(ui, format!("{AUTOMATIC}{AUTO_DOT}{OWN} {which}")).on_hover_text(w.auto);
            }
        }
        Some(p) => {
            let was = p.xy;
            prop_row(ui, w.x, |ui| num(ui, u, &mut p.xy.x));
            prop_row(ui, w.y, |ui| num(ui, u, &mut p.xy.y));
            // The Z belongs to the point that was picked: a typed X or Y is
            // another point, and it has no Z.
            if p.xy != was {
                p.z = None;
            }
            if let Some(z) = p.z {
                note(ui, format!("picked at Z {}", units::len(z, u, 3)));
            }
            consequence(ui, w.says);
        }
    }
    ui.add_space(GROUP_GAP);
    if typed {
        list.push(PathPick::xy(seed));
    }
    let act = if typed {
        // The pick of this row ends: a click in the view would move the point.
        Some(StartExitAct::ClearIf(w.role))
    } else if auto {
        list.clear();
        Some(StartExitAct::ClearIf(w.role))
    } else if arm {
        Some(StartExitAct::Toggle(w.role))
    } else {
        None
    };
    if let Some(act) = act {
        ui.ctx().data_mut(|d| d.insert_temp(act_id(), Some(act)));
    }
    if auto || arm || typed {
        ui.ctx().request_repaint();
    }
}

/// The words between "Automatic" and what the planner does.
pub(super) const AUTO_DOT: &str = ": ";
/// What an automatic or a not-taken row says: no point is claimed.
pub(super) const OWN: &str = "this operation picks its own";

/// #3324: the Start and Exit rows of a kind that does not take that pick.
/// Each says so by name, with the registry's reason (`KindInfo::pick`), so
/// no page hides that the planner chooses alone.
pub(super) fn not_taken_groups(ui: &mut Ui, kind: OpType) {
    let cap = kind.info().pick();
    for (role, title) in [(PickRole::Start, START_GROUP), (PickRole::Exit, EXIT_GROUP)] {
        if cap.takes(role) {
            continue;
        }
        let which = if role == PickRole::Start { "start" } else { "exit" };
        // F2: a reason that names a tracker slice is no words for the shop.
        let why = match cap {
            PickCapability::NotTaken(why) if why == camcraft_app::operation::PICK_OWED => format!("{OWN} {which}"),
            PickCapability::NotTaken(why) => why.to_owned(),
            _ => "this kind takes a start point only".to_owned(),
        };
        head(ui, title, |_| {});
        note(ui, format!("{NOT_TAKEN}{why}"));
        ui.add_space(GROUP_GAP);
    }
}

/// The lead words of a not-taken row's line, as the tests find it.
pub(super) const NOT_TAKEN: &str = "Not taken - ";

#[cfg(test)]
#[path = "start_exit_tests.rs"]
mod tests;
