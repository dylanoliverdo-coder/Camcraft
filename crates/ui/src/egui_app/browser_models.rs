//! Browser rows for persistent model groups and ordinary models (#4596), with
//! the fixtures and the profiles placed on a stock among them (flow slice 9).
//!
//! Provenance: CamCraft's own Browser ordering over app group definitions.

use camcraft_app::{fixture, model, model_group, setup, sketch};

use crate::state::{State, UiTarget};

use super::browser_tree::{Leaf, count, model_row_marks, push_row};
use super::icons::Icon;
use super::tree_rows;

pub(super) fn rows(
    state: &State,
    target: &UiTarget,
    rows: &mut Vec<tree_rows::Row>,
    leaves: &mut Vec<Leaf>,
) {
    let groups = model_group::groups(&state.world);
    let held = held_by_a_setup(state);
    let held = |name: &str| held.iter().any(|n| n == name);
    let ungrouped: Vec<_> = model::model_entities(&state.world)
        .into_iter()
        // docs/decisions/343 (owner, 22 Dec): a fixture stands under its setup's Fixtures row only;
        // one whose setup is gone has no such row and stands here.
        .filter(|(name, e)| if model::is_fixture(&state.world, e) { !held(name) } else { model_group::group_of_model(&state.world, name).is_none() })
        .collect();
    let profiles = profiles(state);
    if groups.is_empty() && ungrouped.is_empty() && profiles.is_empty() {
        push_row(
            rows,
            leaves,
            "(no models yet)".into(),
            String::new(),
            tree_rows::Kind::Section,
            None,
            false,
            true,
            1,
            Leaf::Section,
        );
    }
    for (key, def) in groups {
        let expanded = state.model_group_expanded(&key);
        let hidden = state.model_groups.hidden_model_groups.iter().any(|name| name == &key);
        let mut suffix = count(def.members.len(), "model");
        if hidden {
            if !suffix.is_empty() {
                suffix.push(' ');
            }
            suffix.push_str("(hidden)");
        }
        let selected = matches!(target, UiTarget::ModelGroup(name) if *name == key);
        push_row(
            rows,
            leaves,
            def.label,
            suffix,
            tree_rows::Kind::ModelGroup(expanded),
            Some(Icon::OpGroup),
            selected,
            hidden,
            1,
            Leaf::ModelGroup(key.clone()),
        );
        if expanded {
            for name in def.members {
                let Some(entity) = model::find_by_name(&state.world, &name).filter(|entity| {
                    model_group::groupable_model(&state.world, &name)
                        && !model::is_fixture(&state.world, entity)
                }) else {
                    continue;
                };
                let hidden = state.model_hidden_in_view(&name);
                let (suffix, kind, icon) = model_row_marks(false, hidden);
                let selected = matches!(target, UiTarget::Model(n) if *n == name)
                    || state.selection().is_selected(&state.world, &entity);
                push_row(
                    rows,
                    leaves,
                    name.clone(),
                    suffix,
                    kind,
                    Some(icon),
                    selected,
                    hidden,
                    2,
                    Leaf::Model(name),
                );
            }
        }
    }
    for (name, entity) in ungrouped {
        let selected = state.selection().is_selected(&state.world, &entity);
        let hidden = state.model_hidden_in_view(&name);
        let (suffix, kind, icon) = model_row_marks(model::is_fixture(&state.world, &entity), hidden);
        let selected = matches!(target, UiTarget::Model(n) if *n == name) || selected;
        push_row(
            rows,
            leaves,
            name.clone(),
            suffix,
            kind,
            Some(icon),
            selected,
            hidden,
            1,
            Leaf::Model(name),
        );
    }
    for (setup, name) in profiles {
        let hidden = state.hidden_models.contains(&name);
        let selected = model::find_by_name(&state.world, &name).is_some_and(|e| state.selection().is_selected(&state.world, &e));
        let suffix = if hidden { "Profile (hidden)" } else { "Profile" }.to_owned();
        push_row(rows, leaves, name.clone(), suffix, tree_rows::Kind::Model, Some(Icon::Contour), selected, hidden, 1, Leaf::Sketch(setup, name));
    }
}

/// The fixtures that have a row under a setup.
fn held_by_a_setup(state: &State) -> Vec<String> {
    let w = &state.world;
    let names = setup::names(w);
    let of = |ctx: Option<&str>| fixture::tagged(w, ctx).into_iter().map(|(name, _)| name);
    if names.is_empty() { of(None).collect() } else { names.iter().flat_map(|n| of(Some(n))).collect() }
}

/// The profiles placed on a stock, each with its setup (`""` - the implicit one).
fn profiles(state: &State) -> Vec<(String, String)> {
    let w = &state.world;
    let names = setup::names(w);
    let of = |ctx: Option<&str>| {
        let setup = ctx.unwrap_or_default().to_owned();
        sketch::placed_in(w, ctx).into_iter().map(move |name| (setup.clone(), name))
    };
    if names.is_empty() { of(None).collect() } else { names.iter().flat_map(|n| of(Some(n))).collect() }
}
