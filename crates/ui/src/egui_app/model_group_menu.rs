//! Anchored model-group chooser and member checklist (#4596).
//!
//! Provenance: CamCraft's own Browser menus over persistent group commands.

use egui::text::{CCursor, CCursorRange};
use egui::{Key, Pos2, TextEdit, Ui};

use camcraft_app::{model, model_group};

use crate::state::{CommandKind, ModelGroupAction, ModelGroupPicker, State};

use super::browser_kit::Drawn;
use super::browser_tree::Leaf;
use super::theme::Tokens;
use solidcraft_ui_kit::{Item, Menu, MenuAnchor};

pub(crate) fn append_member(
    world: &flecs_ecs::prelude::World,
    group: &str,
    model: &str,
) -> Option<Vec<String>> {
    let mut members = model_group::group_members(world, group)?;
    if !members.iter().any(|member| member == model) {
        members.push(model.to_owned());
    }
    Some(members)
}

/// Draw a picker that was opened from a Browser row.
pub(super) fn tree_picker(
    ui: &mut Ui,
    state: &mut State,
    pal: &Tokens,
    drawn: &Drawn,
    leaves: &[Leaf],
) {
    let Some(draft) = state.model_groups.model_group_picker.clone() else {
        return;
    };
    let row = match &draft {
        ModelGroupPicker::ChooseGroup { row, .. } => Some(*row),
        ModelGroupPicker::Members { row, .. } => *row,
    };
    let Some(row) = row else {
        return;
    };
    let expected = match &draft {
        ModelGroupPicker::ChooseGroup { model, .. } => Leaf::Model(model.clone()),
        ModelGroupPicker::Members { group, .. } => Leaf::ModelGroup(group.clone()),
    };
    let row = if leaves.get(row) == Some(&expected) {
        row
    } else if let Some(row) = leaves.iter().position(|leaf| leaf == &expected) {
        row
    } else {
        state.model_groups.model_group_picker = None;
        return;
    };
    let Some(row) = drawn.anchor(row) else {
        return;
    };
    let (anchor, _) = pal.dropdown().tree_anchor(row, ui.ctx().content_rect(), 0, row.height());
    draw_picker(ui, state, draft, anchor);
}

/// Draw a member checklist opened by the Model Group page.
pub(super) fn page_picker(ui: &mut Ui, state: &mut State, _pal: &Tokens) {
    let Some(
        draft @ ModelGroupPicker::Members {
            row: None,
            anchor: Some(anchor),
            ..
        },
    ) = state.model_groups.model_group_picker.clone()
    else {
        return;
    };
    let content = ui.ctx().content_rect();
    let width = content.width().clamp(1.0, 300.0);
    let x_max = (content.right() - width).max(content.left());
    let y_max = (content.bottom() - 300.0).max(content.top());
    let anchor = Pos2::new(
        anchor[0].min(x_max).max(content.left()),
        anchor[1].max(content.top()).min(y_max),
    );
    draw_picker(ui, state, draft, anchor);
}

/// Edit the active group name in its Browser row, over the kit row's name
/// (#5952: the kit's `Rename::Host`). The group page does not own a second
/// editor, so Enter and Escape have one unambiguous target.
pub(super) fn tree_rename(
    ui: &mut Ui,
    state: &mut State,
    drawn: &Drawn,
    leaves: &[Leaf],
) -> Option<usize> {
    let (key, before) = state.model_groups.rename_model_group.clone()?;
    let Some(row) = leaves
        .iter()
        .position(|leaf| leaf == &Leaf::ModelGroup(key.clone()))
    else {
        state.model_groups.rename_model_group = None;
        state.model_groups.select_all_model_group_name = false;
        return None;
    };
    // Over the kit row's name (the kit's `Rename::Host`): where it draws it.
    let Some(row_rect) = drawn.label(row) else {
        return Some(row);
    };
    let mut draft = before.clone();
    let response = ui.put(
        row_rect,
        TextEdit::singleline(&mut draft)
            .desired_width(row_rect.width())
            .id(ui.make_persistent_id(("browser-model-group-rename", &key))),
    );
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Model group name")
    });
    response.request_focus();
    if state.model_groups.select_all_model_group_name && response.gained_focus() {
        let mut editor = TextEdit::load_state(ui.ctx(), response.id).unwrap_or_default();
        editor.cursor.set_char_range(Some(CCursorRange::two(
            CCursor::new(0),
            CCursor::new(draft.chars().count()),
        )));
        TextEdit::store_state(ui.ctx(), response.id, editor);
        ui.ctx().request_repaint();
        state.model_groups.select_all_model_group_name = false;
    }
    let enter = (response.has_focus() || response.lost_focus())
        && ui.input(|input| input.key_pressed(Key::Enter));
    let escape = (response.has_focus() || response.lost_focus())
        && ui.input(|input| input.key_pressed(Key::Escape));
    if enter {
        state
            .pending
            .push_back(CommandKind::ModelGroup(ModelGroupAction::Rename {
                key,
                label: draft,
            }));
        state.model_groups.rename_model_group = None;
        state.model_groups.select_all_model_group_name = false;
    } else if escape {
        state.model_groups.rename_model_group = None;
        state.model_groups.select_all_model_group_name = false;
    } else if draft != before {
        state.model_groups.rename_model_group = Some((key, draft));
    }
    Some(row)
}

/// The kit item id of the "New model group" row, of "Cancel" and "Apply
/// members"; a group row is `GROUP_ROW` + its key, a member row is
/// `MEMBER_ROW` + the model name.
const NEW_ROW: &str = "model-group-new";
const CANCEL_ROW: &str = "model-group-cancel";
const APPLY_ROW: &str = "model-group-apply";
const GROUP_ROW: &str = "model-group-pick:";
const MEMBER_ROW: &str = "model-group-member:";

/// The picker as kit menu rows (#6302): a heading, one row for each choice
/// or model, then the actions. A member row keeps the menu open, so the
/// checklist is edited before one Apply.
pub(super) fn picker_items(state: &State, draft: &ModelGroupPicker) -> Vec<Item> {
    let mut rows = Vec::new();
    match draft {
        ModelGroupPicker::ChooseGroup { model, .. } => {
            rows.push(Item::heading("Choose a model group"));
            let current = model_group::group_of_model(&state.world, model).map(|(key, _)| key);
            for (key, def) in model_group::groups(&state.world) {
                let is_current = Some(&key) == current.as_ref();
                let label = format!("{} ({})", def.label, def.members.len());
                let row = Item::action(&format!("{GROUP_ROW}{key}"), &label, "").checked(is_current);
                // A click on the group that holds the model changes nothing (see `draw_picker`).
                rows.push(row);
            }
            rows.push(Item::sep());
            rows.push(Item::action(NEW_ROW, "New model group\u{2026}", ""));
            rows.push(Item::action(CANCEL_ROW, "Cancel", ""));
        }
        ModelGroupPicker::Members { group, members, .. } => {
            let label = model_group::group_label(&state.world, group).unwrap_or_else(|| group.clone());
            rows.push(Item::heading(&format!("Members of {label}")));
            for (name, _) in model::model_entities(&state.world) {
                if !model_group::groupable_model(&state.world, &name) {
                    continue;
                }
                let checked = members.iter().any(|member| member == &name);
                rows.push(Item::action(&format!("{MEMBER_ROW}{name}"), &name, "").checked(checked).keep_open(true));
            }
            rows.push(Item::sep());
            rows.push(Item::action(APPLY_ROW, "Apply members", ""));
            rows.push(Item::action(CANCEL_ROW, "Cancel", ""));
        }
    }
    rows
}

fn draw_picker(ui: &mut Ui, state: &mut State, draft: ModelGroupPicker, anchor: Pos2) {
    let id = match &draft {
        ModelGroupPicker::ChooseGroup { model, .. } => ui.scope_id().with(("model-group-choice", model)),
        ModelGroupPicker::Members { group, .. } => ui.scope_id().with(("model-group-members", group)),
    };
    let row_anchored = match &draft {
        ModelGroupPicker::ChooseGroup { .. } => true,
        ModelGroupPicker::Members { row, .. } => row.is_some(),
    };
    let mut next = draft.clone();
    let mut apply = false;
    let mut cancel = false;
    let mut create = false;
    let mut chosen: Option<String> = None;
    let ctx = ui.ctx().clone();
    let rows = picker_items(state, &draft);
    let just_opened = !Menu::is_open(&ctx, id);
    // The kit menu takes Escape and the arrow keys while it is open and
    // reports a close for Escape, a press outside and a lost window focus.
    // Escape is Cancel (docs/ui/structure.md): the picker reads the close
    // report for Escape only. A press outside keeps the old rule below
    // (closes only a picker on a Browser row); a lost window focus closes
    // nothing (#6302).
    let escape = ui.input(|input| input.key_pressed(egui::Key::Escape));
    let out = Menu::popup(&ctx, id, MenuAnchor::Point(anchor), &rows, just_opened);
    if let Some(item) = &out.picked {
        let item_id = item.id.as_str();
        if item_id == CANCEL_ROW {
            cancel = true;
        } else if item_id == NEW_ROW {
            create = true;
        } else if item_id == APPLY_ROW {
            apply = true;
        } else if let Some(key) = item_id.strip_prefix(GROUP_ROW) {
            if let ModelGroupPicker::ChooseGroup { model, .. } = &draft
                && model_group::group_of_model(&state.world, model).map(|(held, _)| held).as_deref() != Some(key)
            {
                chosen = Some(key.to_owned());
            }
        } else if let Some(name) = item_id.strip_prefix(MEMBER_ROW)
            && let ModelGroupPicker::Members { members, .. } = &mut next
        {
            if members.iter().any(|member| member == name) {
                members.retain(|member| member != name);
            } else {
                members.push(name.to_owned());
            }
        }
    }
    if out.close && escape {
        cancel = true;
    }
    let panel = out.rect.unwrap_or(egui::Rect::NOTHING);

    if cancel {
        state.model_groups.model_group_picker = None;
    } else if create {
        if let ModelGroupPicker::ChooseGroup { model, .. } = draft {
            state.pending.push_back(CommandKind::ModelGroup(ModelGroupAction::Create {
                label: None,
                members: vec![model],
            }));
        }
        state.model_groups.model_group_picker = None;
    } else if let Some(key) = chosen {
        if let ModelGroupPicker::ChooseGroup { model, .. } = draft {
            let Some(members) = append_member(&state.world, &key, &model) else {
                state.model_groups.model_group_picker = None;
                return;
            };
            state
                .pending
                .push_back(CommandKind::ModelGroup(ModelGroupAction::SetMembers {
                    key,
                    members,
                }));
        }
        state.model_groups.model_group_picker = None;
    } else if apply {
        if let ModelGroupPicker::Members { group, members, .. } = next {
            state.pending.push_back(CommandKind::ModelGroup(ModelGroupAction::SetMembers {
                key: group,
                members,
            }));
        }
        state.model_groups.model_group_picker = None;
    } else {
        state.model_groups.model_group_picker = Some(next);
    }

    if row_anchored
        && state.model_groups.model_group_picker.is_some()
        && ui.input(|input| {
            input.pointer.button_pressed(egui::PointerButton::Primary)
                && input
                    .pointer
                    .hover_pos()
                    .is_none_or(|pos| !panel.contains(pos))
        })
    {
        state.model_groups.model_group_picker = None;
    }
}
