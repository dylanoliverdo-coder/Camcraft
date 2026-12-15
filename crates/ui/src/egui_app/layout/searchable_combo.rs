//! The form seam's searchable combo (#5392): a combo whose open list starts
//! with a text field that filters the entries (case-insensitive substring),
//! arrow keys move, Enter picks and Escape closes without a pick.
//! Provenance: our own widget over egui's `ComboBox` and `TextEdit`; the
//! kit has no searchable dropdown. The kit look comes from the theme that the
//! shell publishes once (#5342), so no scope wraps the combo.

use egui::{Key, Response, TextEdit, Ui};

/// One entry of a searchable list.
pub(crate) struct SearchItem {
    pub label: String,
    pub selected: bool,
    pub enabled: bool,
    /// A separator line above the entry while the filter is empty.
    pub sep_before: bool,
    /// Hover text of the entry.
    pub hover: Option<String>,
}

impl SearchItem {
    pub fn new(label: impl Into<String>, selected: bool) -> Self {
        Self { label: label.into(), selected, enabled: true, sep_before: false, hover: None }
    }
}

#[derive(Clone, Default)]
struct Open {
    last_pass: u64,
    filter: String,
    cursor: usize,
    /// An arrow key moved the cursor (shows the highlight with no filter).
    moved: bool,
}

/// Indices of `items` whose label holds `filter`, ignoring case.
pub(crate) fn matching(items: &[SearchItem], filter: &str) -> Vec<usize> {
    let f = filter.trim().to_lowercase();
    items.iter().enumerate().filter(|(_, it)| f.is_empty() || it.label.to_lowercase().contains(&f)).map(|(i, _)| i).collect()
}

/// The combo: `shown` is the closed text. Gives the combo's response and
/// the index of the entry picked in this frame, if any. The caller names
/// the response (`name_by_row` / `named`, #1119).
pub(crate) fn searchable_combo(ui: &mut Ui, id: &str, shown: &str, width: f32, items: &[SearchItem]) -> (Response, Option<usize>) {
    let mut pick = None;
    let state_id = ui.make_persistent_id(("searchable_combo", id));
    let r = egui::ComboBox::from_id_salt(id).width(width).truncate().selected_text(shown).show_ui(ui, |ui| {
        let pass = ui.ctx().cumulative_pass_nr();
        let mut st: Open = ui.data_mut(|d| d.get_temp(state_id)).unwrap_or_default();
        let fresh = st.last_pass + 1 < pass;
        if fresh {
            st = Open::default();
            // Enter at once keeps the current value (review NIT).
            st.cursor = items.iter().position(|it| it.selected).unwrap_or(0);
        }
        st.last_pass = pass;
        let edit = ui.add(TextEdit::singleline(&mut st.filter).hint_text("Type to search").desired_width(f32::INFINITY));
        if fresh {
            edit.request_focus();
        }
        if edit.changed() {
            st.cursor = 0;
            st.moved = false;
        }
        let shown_ix = matching(items, &st.filter);
        if st.cursor >= shown_ix.len() {
            st.cursor = shown_ix.len().saturating_sub(1);
        }
        let (down, up, enter) = ui.input_mut(|i| {
            (i.consume_key(egui::Modifiers::NONE, Key::ArrowDown), i.consume_key(egui::Modifiers::NONE, Key::ArrowUp), i.consume_key(egui::Modifiers::NONE, Key::Enter))
        });
        if down && st.cursor + 1 < shown_ix.len() {
            st.cursor += 1;
        }
        if up {
            st.cursor = st.cursor.saturating_sub(1);
        }
        st.moved |= down || up;
        if enter && let Some(&i) = shown_ix.get(st.cursor) && items[i].enabled {
            pick = Some(i);
        }
        for (row, &i) in shown_ix.iter().enumerate() {
            let it = &items[i];
            if it.sep_before && st.filter.is_empty() {
                ui.separator();
            }
            let mut r = ui.add_enabled(it.enabled, egui::Button::selectable(it.selected || (row == st.cursor && (!st.filter.is_empty() || st.moved)), &it.label));
            if let Some(h) = &it.hover {
                r = r.on_hover_text(h);
            }
            if row == st.cursor && (down || up) {
                r.scroll_to_me(None);
            }
            if r.clicked() {
                pick = Some(i);
            }
        }
        if shown_ix.is_empty() {
            ui.weak("No match");
        }
        ui.data_mut(|d| d.insert_temp(state_id, st));
        if pick.is_some() {
            ui.close();
        }
    });
    (r.response, pick)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::egui_app::test_harness::Harness;
    use egui::accesskit::Role;
    use egui_kittest::kittest::{NodeT, Queryable};

    const NAMES: [&str; 4] = ["Alpha mill", "Beta drill", "Gamma Mill", "Delta"];

    fn build() -> Harness<'static, usize> {
        Harness::builder().build_ui_state(
            |ui, sel: &mut usize| {
                let items: Vec<SearchItem> = NAMES.iter().enumerate().map(|(i, n)| SearchItem::new(*n, i == *sel)).collect();
                let (r, p) = searchable_combo(ui, "t", NAMES[*sel], 160.0, &items);
                crate::egui_app::fields::named(r, "Machine library");
                if let Some(p) = p {
                    *sel = p;
                }
            },
            0usize,
        )
    }

    fn open(h: &mut Harness<'static, usize>) {
        h.get_by_role_and_label(Role::ComboBox, "Machine library").click();
        h.run_steps(3);
    }

    #[test]
    fn matching_is_case_insensitive_substring_and_empty_shows_all() {
        let items: Vec<SearchItem> = NAMES.iter().map(|n| SearchItem::new(*n, false)).collect();
        assert_eq!(matching(&items, ""), vec![0, 1, 2, 3]);
        assert_eq!(matching(&items, "MILL"), vec![0, 2]);
        assert!(matching(&items, "zzz").is_empty());
    }

    #[test]
    fn searchable_combo_keeps_its_accessible_name_and_value() {
        let mut h = build();
        h.run();
        let n = h.get_by_role_and_label(Role::ComboBox, "Machine library");
        assert_eq!(n.accesskit_node().value().as_deref(), Some("Alpha mill"));
    }

    #[test]
    fn searchable_combo_typing_filters_and_enter_selects() {
        let mut h = build();
        h.run();
        open(&mut h);
        h.event(egui::Event::Text("d".into()));
        h.run_steps(2);
        assert!(h.query_by_label("Beta drill").is_some() && h.query_by_label("Gamma Mill").is_none());
        h.key_press(Key::Enter);
        h.run_steps(3);
        assert_eq!(*h.state(), 1, "the first match is picked");
    }

    #[test]
    fn searchable_combo_arrow_down_moves_before_enter() {
        let mut h = build();
        h.run();
        open(&mut h);
        h.key_press(Key::ArrowDown);
        h.run_steps(2);
        h.key_press(Key::Enter);
        h.run_steps(3);
        assert_eq!(*h.state(), 1);
    }

    #[test]
    fn searchable_combo_enter_at_once_keeps_the_selected_entry() {
        let mut h = build();
        *h.state_mut() = 2;
        h.run();
        open(&mut h);
        h.key_press(Key::Enter);
        h.run_steps(3);
        assert_eq!(*h.state(), 2);
    }

    #[test]
    fn searchable_combo_escape_keeps_the_old_value() {
        let mut h = build();
        h.run();
        open(&mut h);
        h.key_press(Key::ArrowDown);
        h.run_steps(2);
        h.key_press(Key::Escape);
        h.run_steps(3);
        assert_eq!(*h.state(), 0);
    }

    #[test]
    fn searchable_combo_empty_filter_lists_every_entry() {
        let mut h = build();
        h.run();
        open(&mut h);
        for n in ["Beta drill", "Gamma Mill", "Delta"] {
            assert!(h.query_by_label(n).is_some(), "{n}");
        }
    }
}
