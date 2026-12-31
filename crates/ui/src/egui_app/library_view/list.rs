//! Flow v2 slice 31: the grouped list of a library page, shared by each
//! library window (machines first, workholding next). A row is one Tab stop
//! and the whole row is the click target: a click selects it, a double
//! click asks for the page's primary action, and the star cell toggles the
//! row's favourite mark without selecting it. Enter on the selected row is
//! the double click. The caller owns its rows and
//! applies the [`Hit`] after the table is drawn; nothing here queues a
//! command.
//! Provenance: our own glue over the SolidCraft kit's `Table` and icon
//! painter (flow v2 design 2.1 and 6.1); no HSMWorks material involved.

use egui::{Align, Layout, Rect, Sense, Ui, Vec2};
use solidcraft_ui_kit::icons::paint_ink;
use solidcraft_ui_kit::{Table, Text, text};

use super::Browse;

/// The star's side. The cell is wider, so the hit target is easy to reach.
const SIDE: f32 = 16.0;
/// A star that is off stands back until the pointer is over it.
const OFF_OPACITY: f32 = 0.45;
/// A refused row stands back.
const REFUSED_OPACITY: f32 = 0.55;
/// The note stands back behind the name, this far from it.
const NOTE_OPACITY: f32 = 0.7;
const NOTE_GAP: f32 = 12.0;
/// The words of a star (the cell's hover and the detail card's button).
pub(crate) const ADD: &str = "Add to favourites";
pub(crate) const REMOVE: &str = "Remove from favourites";

/// What a library row tells the shared list.
pub(crate) trait ListRow {
    /// Its index into the page's catalogue: an action reads the entry that
    /// the row shows.
    fn index(&self) -> usize;
    /// Its accessible name.
    fn key(&self) -> &str;
    /// The words of column `column`.
    fn cell(&self, column: usize) -> &str;
    /// Its id in the favourites.
    fn id(&self) -> &str;
    fn favorite(&self) -> bool;
    /// Whether the entry does not load or does not pass validation.
    fn refused(&self) -> bool;
    /// The hover words of the name cell (where the entry comes from).
    fn hover(&self) -> &str;
    /// A word behind the name that tells the entry from
    /// another one of the same name; empty: none.
    fn note(&self) -> &str {
        ""
    }
    /// The entry's glyph, drawn before its name (a tool's kind).
    fn glyph(&self, _ui: &mut Ui) {}
}

/// The special columns of a page: which cell is the star, the name and the
/// state word. A refused row dims each cell but its state.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Marks {
    pub star: usize,
    pub name: usize,
    pub state: usize,
}

/// One group of rows, under its own group row.
pub(crate) struct ListGroup<'a, R> {
    /// Its place in the page's group list (what [`Browse`] keeps open).
    pub slot: usize,
    pub label: &'a str,
    pub rows: &'a [R],
}

/// What the user did to a row this frame.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Hit {
    /// The row that was clicked: the new selection.
    pub chose: Option<usize>,
    /// The row that was double clicked: the page's primary action.
    pub assign: Option<usize>,
    /// The id of a star that was clicked: it is not a pick of its row.
    pub star: Option<String>,
}

/// The rows of `groups` in `table`, each group under its group row; a closed
/// group shows only that row. `selected` is the selected index; `reveal`
/// scrolls its row into view once.
pub(crate) fn rows<'a, R: ListRow + 'a>(
    ui: &mut Ui,
    table: &mut Table<'_>,
    groups: impl IntoIterator<Item = ListGroup<'a, R>>,
    (browse, first): (&mut Browse, usize),
    (shown, marks): (&[usize], Marks),
    (selected, reveal): (Option<usize>, Option<usize>),
) -> Hit {
    let mut hit = Hit::default();
    for g in groups {
        let mut open = browse.is_open(g.slot, first);
        if table.group(ui, g.label, g.label, g.rows.len(), &mut open).changed() {
            browse.set_open(g.slot, open);
        }
        if !open {
            continue;
        }
        for r in g.rows {
            // Two entries can state one name: the index keeps their ids apart.
            let response = ui.push_id(r.index(), |ui| row(ui, table, r, (shown, marks), selected == Some(r.index()), &mut hit)).inner;
            if reveal == Some(r.index()) {
                ui.scroll_to_rect(response.rect, Some(Align::Center));
            } else if response.gained_focus() {
                // A row that Tab reaches below the fold comes into view.
                ui.scroll_to_rect(response.rect, None);
            }
        }
    }
    hit
}

/// One row. The kit's `Text::Cell` would be one more Tab stop for each cell,
/// so a cell is the kit's inline text, and the row alone takes the pointer
/// and the keyboard.
fn row<R: ListRow>(ui: &mut Ui, table: &mut Table<'_>, r: &R, (shown, marks): (&[usize], Marks), selected: bool, hit: &mut Hit) -> egui::Response {
    let response = table.row(ui, r.key(), selected, |row| {
        for &column in shown {
            if column == marks.star {
                if row.cell(|ui| star_cell(ui, r.index(), r.favorite())) {
                    hit.star = Some(r.id().to_owned());
                }
                continue;
            }
            row.cell(|ui| {
                ui.style_mut().interaction.selectable_labels = false;
                if r.refused() && column != marks.state {
                    ui.multiply_opacity(REFUSED_OPACITY);
                }
                if column == marks.name {
                    name_cell(ui, r, column);
                } else {
                    text(ui, r.cell(column), Text::Inline);
                }
            });
        }
    });
    if response.clicked() {
        hit.chose = Some(r.index());
    }
    // Enter on the row that is selected already is the primary action, as a
    // double click is; on another row it selects (egui's own click).
    let enter = selected && response.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    if response.double_clicked() || enter {
        hit.assign = Some(r.index());
    }
    response
}

/// The name cell: the glyph and the name, and the entry's note behind it. The
/// note keeps its room, so a long name is cut, never the note.
fn name_cell<R: ListRow>(ui: &mut Ui, r: &R, column: usize) {
    let name = |ui: &mut Ui| {
        r.glyph(ui);
        text(ui, r.cell(column), Text::Inline).on_hover_text(r.hover());
    };
    if r.note().is_empty() {
        return name(ui);
    }
    let font = egui::TextStyle::Body.resolve(ui.style());
    let note = ui.painter().layout_no_wrap(r.note().to_owned(), font, egui::Color32::PLACEHOLDER).size().x;
    let cell = ui.available_rect_before_wrap();
    let room = cell.with_max_x((cell.right() - note - NOTE_GAP).max(cell.left()));
    let mut left = ui.new_child(egui::UiBuilder::new().max_rect(room).layout(Layout::left_to_right(Align::Center)));
    left.set_clip_rect(ui.clip_rect().intersect(room));
    name(&mut left);
    ui.advance_cursor_after_rect(left.min_rect().intersect(room));
    ui.add_space(NOTE_GAP - ui.spacing().item_spacing.x);
    ui.multiply_opacity(NOTE_OPACITY);
    text(ui, r.note(), Text::Inline);
}

/// The star cell of row `index`. Returns whether it was clicked. The cell
/// takes the pointer but not the keyboard: the row is the one Tab stop, and
/// the detail card's button is the keyboard's way to star an entry.
pub(crate) fn star_cell(ui: &mut Ui, index: usize, favorite: bool) -> bool {
    let rect = Rect::from_center_size(ui.max_rect().center(), Vec2::splat(SIDE));
    let response = ui.interact(rect.expand(4.0), ui.scope_id().with(("star", index)), Sense::CLICK);
    let hot = response.hovered() || favorite;
    // The ink is the theme's own text colour: the kit's palette pick left the star
    // pale on a light row (seen in the light picture of the selected row).
    let ink = if favorite { ui.visuals().strong_text_color() } else { ui.visuals().text_color() };
    let ink = if hot { ink } else { ink.gamma_multiply(OFF_OPACITY) };
    paint_ink(ui.painter(), rect, if favorite { "star_filled" } else { "star" }, ink);
    response.on_hover_text(if favorite { REMOVE } else { ADD }).clicked()
}
