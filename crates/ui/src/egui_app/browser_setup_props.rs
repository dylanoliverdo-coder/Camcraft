//! The short rows under each setup in the Browser (owner decision, 22 Dec:
//! see docs/decisions/343-setup-rows-and-fixtures-in-the-browser.md): Stock, Work zero, Tools and Fixtures. A
//! click opens the matching group of the setup's page (`setup_home`). Tools
//! lists the setup's tools (the document's while no operation uses one) and
//! Fixtures the setup's fixtures: a fixture stands here, never among the
//! Models. Amends slice 9's tree law.
//! Provenance: our own tree layout (flow v1 2.3, docs/decisions/343-setup-rows-and-fixtures-in-the-browser.md).

use camcraft_app::{fixture, setup};

use crate::state::{SetupPage, State, UiTarget};

use super::browser_tree::{Leaf, count, fixture_row_suffix, model_row_marks, push_row};
use super::icons::Icon;
use super::tree_rows::{self, Row};

/// Which group of the setup's page a property row opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Prop {
    Stock,
    WorkZero,
    Tools,
    Fixtures,
}

impl Prop {
    /// The row's words.
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Stock => "Stock",
            Self::WorkZero => "Work zero",
            Self::Tools => "Tools",
            Self::Fixtures => "Fixtures",
        }
    }

    /// The row's key part.
    pub(crate) const fn key(self) -> &'static str {
        match self {
            Self::Stock => "stock",
            Self::WorkZero => "wcs",
            Self::Tools => "tools",
            Self::Fixtures => "fixtures",
        }
    }

    /// Where a click goes: the group of the setup's page.
    pub(crate) fn target(self, setup: &str) -> UiTarget {
        match self {
            Self::Stock => UiTarget::Stock,
            Self::WorkZero => UiTarget::Wcs,
            Self::Tools => UiTarget::SetupNode(setup.to_owned(), SetupPage::Tools),
            Self::Fixtures => UiTarget::SetupNode(setup.to_owned(), SetupPage::Fixtures),
        }
    }
}

/// The work offset, or that nobody placed the zero: the row is short.
fn zero_words(state: &State, ctx: Option<&str>) -> String {
    if setup::wcs_entity(&state.world, ctx).is_none() { "not placed".to_owned() } else { setup::wcs_name(&state.world, ctx) }
}

/// The four rows of setup `name` (`""`: the implicit one) and their children.
pub(super) fn rows(state: &State, t: &UiTarget, name: &str, rows: &mut Vec<Row>, leaves: &mut Vec<Leaf>) {
    let w = &state.world;
    let ctx = (!name.is_empty()).then_some(name);
    let active = setup::active(w).unwrap_or_default() == name;
    let on = |p: Prop| match t {
        UiTarget::Stock => p == Prop::Stock && active && state.page_row_marked(Some(&setup::stock_entity_name(w, ctx))),
        UiTarget::Wcs => p == Prop::WorkZero && active && state.page_row_marked(Some(&setup::wcs_entity_name(w, ctx))),
        UiTarget::SetupNode(n, SetupPage::Tools) => p == Prop::Tools && n == name && state.page_row_marked(None),
        UiTarget::SetupNode(n, SetupPage::Fixtures) => p == Prop::Fixtures && n == name,
        _ => false,
    };
    let tools = tools(state, ctx);
    let fixtures = fixture::tagged(w, ctx);
    let facts = [
        (Prop::Stock, Icon::Stock, super::browser_stock_dims::stock_row_text(state, ctx)),
        (Prop::WorkZero, Icon::WorkOffset, zero_words(state, ctx)),
        (Prop::Tools, Icon::Tools, count(tools.len(), "tool")),
        (Prop::Fixtures, Icon::Fixture, count(fixtures.len(), "fixture")),
    ];
    for (p, icon, suffix) in facts {
        let leaf = Leaf::Prop(name.to_owned(), p);
        push_row(rows, leaves, p.label().to_owned(), suffix, tree_rows::Kind::Section, Some(icon), on(p), false, 1, leaf);
        match p {
            Prop::Tools => {
                for tool in &tools {
                    let selected = matches!(t, UiTarget::Tool(n) if n == tool);
                    push_row(rows, leaves, tool.clone(), String::new(), tree_rows::Kind::Section, Some(Icon::Tools), selected, false, 2, Leaf::Tool(name.to_owned(), tool.clone()));
                }
            }
            Prop::Fixtures => {
                for (fix, entity) in &fixtures {
                    let hidden = state.model_hidden_in_view(fix);
                    let (_, kind, icon) = model_row_marks(true, hidden);
                    let suffix = fixture_row_suffix(state.fixture_mesh_state(fix), None, hidden);
                    let selected = matches!(t, UiTarget::Model(n) if n == fix) || state.selection().is_selected(w, entity);
                    push_row(rows, leaves, fix.clone(), suffix, kind, Some(icon), selected, hidden, 2, Leaf::Model(fix.clone()));
                }
            }
            Prop::Stock | Prop::WorkZero => {}
        }
    }
}

/// The tools of the table on the page: the ones that the setup's operations use, or the
/// tools that no operation uses while it has none.
fn tools(state: &State, ctx: Option<&str>) -> Vec<String> {
    super::tool_list_page::table_rows(state, ctx).into_iter().map(|(t, _)| t).filter(|t| !t.is_empty()).collect()
}
