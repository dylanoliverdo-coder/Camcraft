//! The ribbon's button row through the SolidCraft kit's ribbon row
//! (`solidcraft_ui_kit::ribbon::show`, MIT OR Apache-2.0, #5889 P1): one
//! workflow tab's groups in, the kit's fit law (narrow, hand buttons to the
//! group menu, collapse, then "»"), and its actions mapped to our commands;
//! our own design notes. Until the 64-grid icons land (#5889 P2-P4) the
//! button glyphs are the bundled PNGs, painted at the kit's icon place.

use egui::{Rect, Ui, Vec2};
use solidcraft_ui_kit::ribbon as kit;

use camcraft_app::operation;

use crate::ribbon_tabs::WorkTab;
use crate::state::State;

use crate::egui_app::icons::IconSet;
use crate::egui_app::painted::UV_FULL;
use crate::egui_app::theme::Tokens;

use super::cmd::{Cmd, Group, access_name, text_of, tip_of};
use super::gates::{enabled, follow_gate, icon_of, toggled};
use super::ribbon_ids::{cmd_of, id_of};
use super::ribbon_layout::Cell;
use super::run::{run_cmd, toggle_pin};

/// A button of the compact (icon-only) row: the kit sizes no button without
/// its label, so the host gives one width (decision 5889: 40, down to 36).
pub(in crate::egui_app) const COMPACT: kit::ButtonSize = kit::ButtonSize { width: 40.0, min_width: 36.0 };
/// The kit's icon side, and its centre below a labelled button's top.
pub(in crate::egui_app) const ICON_PX: f32 = 26.0;
const ICON_TOP: f32 = 16.0;
/// The » button's room at the row's right end (`kit::show`'s 38 + 2).
const MORE_W: f32 = 40.0;

/// The commands that announce on or off (AccessKit `selected`): effects
/// the user switches, not doors.
fn checkable(c: Cmd) -> bool {
    matches!(c, Cmd::Paths | Cmd::Simulate | Cmd::Deviate)
}

/// Which group menu is open: a section's (the document door state,
/// `State::ribbon_more`) or a fixed group's, by its title (view state in
/// egui's memory, `open_fixed`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::egui_app) enum MenuKey {
    Section(operation::Section),
    Fixed(&'static str),
}

/// One group as the row placed it.
#[derive(Clone, Debug)]
#[cfg_attr(not(test), allow(dead_code))]
pub(in crate::egui_app) struct GroupDrawn {
    pub title: &'static str,
    pub key: MenuKey,
    pub cmds: Vec<Cmd>,
    /// The group and its label (its menu button); `None` in the » menu.
    pub rect: Option<Rect>,
    pub label: Option<Rect>,
    /// Buttons drawn.
    pub shown: usize,
}

/// The row drawn this frame: the buttons (`cells`), every command's anchor
/// for a door list (its button, else its group's label, else the »
/// button), the groups, and the right end of what it drew.
#[derive(Clone, Debug)]
#[cfg_attr(not(test), allow(dead_code))]
pub(in crate::egui_app) struct RowDrawn {
    pub cells: Vec<Cell>,
    pub anchors: Vec<Cell>,
    pub groups: Vec<GroupDrawn>,
    pub labels: bool,
    pub right: f32,
    pub more: bool,
}

impl RowDrawn {
    /// The open group menu's key and its drawn label, if one is open.
    pub(in crate::egui_app) fn group_of(&self, key: MenuKey) -> Option<&GroupDrawn> {
        self.groups.iter().find(|g| g.key == key && g.label.is_some())
    }
}

/// The fixed group whose menu is open (view state; one at a time).
pub(in crate::egui_app) fn open_fixed(ui: &Ui, base: egui::Id) -> Option<&'static str> {
    ui.data(|d| d.get_temp::<&'static str>(base.with("fixed-menu")))
}

pub(in crate::egui_app) fn set_open_fixed(ui: &Ui, base: egui::Id, title: Option<&'static str>) {
    ui.data_mut(|d| {
        if let Some(t) = title {
            d.insert_temp(base.with("fixed-menu"), t);
        } else {
            d.remove::<&'static str>(base.with("fixed-menu"));
        }
    });
}

fn key_of(g: &Group) -> MenuKey {
    g.section.map_or(MenuKey::Fixed(g.title), MenuKey::Section)
}

pub(in crate::egui_app) const KIT_HANDLES: kit::Handles<'static> = kit::Handles {
    button: &["camcraft:ribbon:"],
    button_rect: "camcraft:ribbon:rect:",
    split: "camcraft:ribbon:split:",
    cell: &["camcraft:ribbon:cell:"],
    collapsed: "camcraft:ribbon:collapsed:",
    section: "camcraft:ribbon:section:",
    section_target: "camcraft:ribbon:section_target:",
    group: "camcraft:ribbon:group:",
    running: "camcraft:ribbon:running:",
    reveal: "camcraft:ribbon:reveal",
    more: "camcraft:ribbon:more",
    more_row: "camcraft:ribbon:more:",
    collapsed_count: "camcraft:ribbon:collapsed_count",
    more_count: "camcraft:ribbon:more_count",
    trimmed_count: "camcraft:ribbon:trimmed_count",
    drag: "camcraft:ribbon:drag",
    drag_remove: "camcraft:ribbon:drag_remove",
};

/// The AccessKit name of a group's label (its menu button; the app bar
/// has the "<name> menu" buttons).
pub(in crate::egui_app) fn group_name(title: &str) -> String {
    format!("{title} group")
}

/// Draw `plan` (the active tab's groups) in `rect` with the kit row, run
/// what was chosen, and report where everything went.
#[allow(clippy::too_many_arguments)]
pub(in crate::egui_app) fn row(
    ui: &mut Ui,
    state: &mut State,
    pal: &Tokens,
    icons: Option<&IconSet>,
    base: egui::Id,
    rect: Rect,
    plan: &[Group],
    tab: WorkTab,
    labels: bool,
) -> RowDrawn {
    let kt = solidcraft_theme::Tokens::get();
    let open_fixed_title = open_fixed(ui, base);
    // Fixed commands borrow the table's strings. Only registry commands
    // need dynamic ids and captions. The accessible name can borrow either.
    use std::borrow::Cow;
    let labels_for = |c: &Cmd| match super::table::row_of(*c) {
        Some(row) => (Cow::Borrowed(row.id), Cow::Borrowed(row.label)),
        None => (Cow::Owned(id_of(*c)), Cow::Owned(text_of(*c))),
    };
    let strings: Vec<Vec<_>> = plan.iter().map(|g| g.cells.iter().map(labels_for).collect()).collect();
    let painter = ui.painter().clone();
    let groups: Vec<kit::Group<'_>> = plan
        .iter()
        .enumerate()
        .map(|(gi, g)| {
            let cells = &strings[gi];
            let buttons = g
                .cells
                .iter()
                .enumerate()
                .map(|(i, c)| {
                    let (id, text) = &cells[i];
                    let size = if !labels {
                        COMPACT
                    } else if matches!(c, Cmd::RegenerateStale | Cmd::RegenerateAll) {
                        // Leave the first word whole above "stale" or "all".
                        let width = kit::BUTTON_MAX_WIDTH + kit::BUTTON_LABEL_PADDING;
                        kit::ButtonSize { width, min_width: width }
                    } else {
                        let w = kit::button_width(&painter, text);
                        kit::ButtonSize { width: w, min_width: kit::BUTTON_MIN_WIDTH.min(w) }
                    };
                    kit::Button {
                        id,
                        run: id,
                        label: text,
                        name: access_name(*c).unwrap_or(text),
                        // The PNG bridge paints the glyph (#5889 P1).
                        icon: "",
                        size,
                        enabled: enabled(*c, state),
                        planned: false,
                        pressed: !checkable(*c) && toggled(*c, state),
                        exit: false,
                        split: None,
                        app_paints: checkable(*c),
                        covers: &[],
                    }
                })
                .collect();
            let open = match key_of(g) {
                MenuKey::Section(s) => state.ribbon_more == Some(s),
                MenuKey::Fixed(t) => open_fixed_title == Some(t),
            };
            kit::Group {
                key: g.title,
                name: g.title,
                label: g.title,
                tip: g.title,
                buttons,
                cells: Vec::new(),
                commands: cells.iter().map(|(id, _)| id.as_ref()).collect(),
                icon: None,
                enabled: true,
                open,
                running: None,
                more: Vec::new(),
            }
        })
        .collect();
    let row = kit::Row {
        groups,
        labels,
        small_icons: false,
        accent: super::mode_tabs::accent_of(tab, &kt),
        exit: false,
        reveal: None,
        more_tip: "More groups",
        handles: KIT_HANDLES,
    };
    // Build the kit's fallback actions only when the overflow menu opens.
    let out = kit::show(ui, &row, rect, &mut |gi| {
        let group = row.groups.get(gi)?;
        Some(group.buttons.iter().map(|b| {
            let mut item = solidcraft_ui_kit::Item::action(b.id, b.label, "");
            item.enabled = b.enabled;
            item.aliases.push(format!("{}{}", KIT_HANDLES.more_row, b.id));
            item.params = Some(serde_json::json!({"ribbon_fallback": true}));
            item
        }).collect())
    });
    drop(row);
    let more_rect = Rect::from_min_size(egui::Pos2::new(rect.right() - MORE_W, rect.top()), Vec2::new(MORE_W, rect.height()));
    let mut drawn = RowDrawn {
        cells: Vec::new(),
        anchors: Vec::new(),
        groups: Vec::new(),
        labels,
        right: rect.left(),
        more: false,
    };
    let mut deferred = Vec::new();
    for b in out.buttons {
        let Some(c) = plan.get(b.group).and_then(|g| g.cells.get(b.index)).copied() else {
            diag_warn!("ribbon: the kit drew a button the plan does not hold");
            continue;
        };
        let en = enabled(c, state);
        paint_glyph(ui, pal, icons, c, b.whole, labels, en);
        // A dark Create button that is clicked answers (gate_note): the
        // kit runs nothing for a disabled button.
        if b.response.clicked() && !en && matches!(c, Cmd::Create(_)) {
            follow_gate(c, state);
        }
        let tip = match c {
            Cmd::RegenerateStale | Cmd::RegenerateAll => Cow::Borrowed(super::cmd::regeneration_tip(c, state)),
            _ => Cow::Owned(tip_of(c, state)),
        };
        ui.ctx().accesskit_node_builder(b.response.id, |n| n.set_description(tip.as_ref()));
        if let Some(d) = b.deferred {
            let name = access_name(c).map_or_else(|| text_of(c), str::to_owned);
            deferred.push((
                d,
                kit::DeferredLook {
                    id: id_of(c),
                    selected: toggled(c, state),
                    kept: false,
                    running: false,
                    focus_ring: true,
                    label: labels.then(|| text_of(c)),
                    enabled: en,
                    name,
                    checkable: true,
                    accent: super::mode_tabs::accent_of(tab, &kt),
                },
            ));
        }
        // The kit gates the action but keeps the response hoverable.
        b.response.on_hover_ui(|ui| { ui.label(tip.as_ref()); });
        drawn.cells.push(Cell { cmd: c, rect: b.whole });
    }
    kit::paint_deferred(ui, deferred, "camcraft:ribbon");
    for (gi, g) in plan.iter().enumerate() {
        let placed = out.groups.iter().find(|o| o.group == gi);
        if let Some(o) = placed {
            let name = group_name(g.title);
            o.label_response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
            drawn.right = drawn.right.max(o.rect.right());
        } else {
            drawn.more = true;
        }
        drawn.groups.push(GroupDrawn {
            title: g.title,
            key: key_of(g),
            cmds: g.cells.clone(),
            rect: placed.map(|o| o.rect),
            label: placed.map(|o| o.label),
            shown: placed.map_or(0, |o| o.buttons),
        });
    }
    if drawn.more {
        drawn.right = rect.right();
    }
    for g in &drawn.groups {
        for c in &g.cmds {
            // A door's list opens under the card, clear of the group labels.
            let at = drawn
                .cells
                .iter()
                .find(|cell| cell.cmd == *c)
                .map(|cell| Rect::from_min_max(cell.rect.min, egui::Pos2::new(cell.rect.right(), rect.bottom())));
            let rect = at.or(g.label).unwrap_or(more_rect);
            drawn.anchors.push(Cell { cmd: *c, rect });
        }
    }
    act(ui, state, base, plan, &drawn, out.actions);
    drawn
}

/// Run what the row reports: a command, a pin, a group menu.
fn act(ui: &Ui, state: &mut State, base: egui::Id, plan: &[Group], drawn: &RowDrawn, actions: Vec<kit::Action>) {
    for a in actions {
        match a {
            kit::Action::Run { id, .. } => match cmd_of(plan, &id) {
                Some(c) if enabled(c, state) => {
                    set_open_fixed(ui, base, None);
                    run_cmd(c, state);
                }
                Some(c) => follow_gate(c, state),
                None => diag_warn!("ribbon: no command has the id {id}"),
            },
            // The pin gesture lives at the button (M6.2): a right-click.
            kit::Action::Menu { id, .. } => {
                if let Some(Cmd::Create(i)) = cmd_of(plan, &id) {
                    toggle_pin(state, i);
                }
            }
            kit::Action::Section { group } | kit::Action::Open { group } => match drawn.groups.get(group).map(|g| g.key) {
                Some(MenuKey::Section(s)) => {
                    set_open_fixed(ui, base, None);
                    run_cmd(Cmd::More(s), state);
                }
                Some(MenuKey::Fixed(t)) => {
                    let open = open_fixed(ui, base) == Some(t);
                    set_open_fixed(ui, base, (!open).then_some(t));
                    if !open {
                        super::mode_tabs::close_doors(state);
                    }
                }
                None => diag_warn!("ribbon: the kit named group {group}, which the plan does not hold"),
            },
            // Pins stay a document command with the right-click (#5889 Q8).
            kit::Action::Drop { .. } => {}
        }
    }
}

/// The bundled PNG glyph at the kit's icon place (#5889 P1 bridge): 26
/// points, 16 below a labelled button's top, centred in a compact one.
fn paint_glyph(ui: &Ui, pal: &Tokens, icons: Option<&IconSet>, c: Cmd, whole: Rect, labels: bool, en: bool) {
    let Some(tex) = icon_of(c).and_then(|i| icons.and_then(|s| s.texture(i))) else {
        return;
    };
    let y = if labels { whole.top() + ICON_TOP } else { whole.center().y };
    let r = Rect::from_center_size(egui::Pos2::new(whole.center().x, y), Vec2::splat(ICON_PX));
    let ink = if en { pal.ribbon_ink } else { pal.ribbon_ink.gamma_multiply(0.35) };
    ui.painter().image(tex.id(), r, UV_FULL, ink);
}
