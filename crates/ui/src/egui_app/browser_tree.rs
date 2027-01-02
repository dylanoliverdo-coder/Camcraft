//! The browser tree's rows (#343, split from `panes`; flow slice 9): each
//! setup is a node with its machine and its post under its name, and its
//! operations are its direct children, in machining order. The radio (the
//! active setup) shows when there is a choice. A document that names no setup
//! has one node "Setup" for its implicit one. The machine, the stock, the work
//! zero, the tools and the workholding of a setup are the groups of its page
//! (`setup_home`); since the owner's test of 22 Dec (see docs/decisions/343-setup-rows-and-fixtures-in-the-browser.md) each also has a short row under the setup that opens its group, the
//! tools and the fixtures as children (`browser_setup_props`). Models follow,
//! with the placed profiles among them; a fixture is never among them.
//! Rows are pure data (`tree_rows::Row` plus a parallel `Leaf`), so the
//! tree's shape is testable without a harness; the kit's Browser draws
//! them (`browser_kit`) and the click law is `browser_pane`.
//! Provenance: our own tree layout (issue #343, the maintainer's node
//! list; flow design v1, 2.3); no HSMWorks material consulted.

use camcraft_app::model;
use camcraft_app::tools::ToolKind;
use camcraft_app::{setup, setup_mount};

use crate::state::{SetupPage, State, UiTarget};

use super::icons::Icon;
use super::op_icons::op_icon;
use super::tree_rows;
pub(crate) use super::tree_state::row_state;
use super::tree_state::{RowState, Tone};

/// The tree's collapsible top-level sections (a setup folds by its name).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BrowserSection {
    Models,
}

impl BrowserSection {
    /// The section's fold key in the Browser's `FoldMemory` (#5952).
    pub(crate) const fn key(self) -> &'static str {
        match self {
            Self::Models => "section:models",
        }
    }
}

/// What a browser row's click means. Parallel to the painted Row list.
/// Setup-scoped rows carry their setup's name (`""` - the implicit setup
/// of a document without setups).
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Leaf {
    Section,
    Parent(BrowserSection),
    /// A setup node: the radio activates it, the row opens its page.
    Setup(String),
    Model(String),
    ModelGroup(String),
    /// A DXF profile placed on a setup's stock (#1863): its setup, its name.
    Sketch(String, String),
    Op(String),
    /// A Pause / Home entry of the operation list (#155).
    Entry(String),
    /// A setup's Stock, Work zero, Tools or Fixtures row (docs/decisions/343).
    Prop(String, super::browser_setup_props::Prop),
    /// A tool under a setup's Tools row (its setup, its name): opens it in the
    /// tool library.
    Tool(String, String),
}

/// Append one tree row and its parallel leaf. `icon` is the bundled glyph
/// for the row's subject, `None` for headers (and the setup radio).
#[allow(clippy::too_many_arguments)]
pub(super) fn push_row(
    rows: &mut Vec<tree_rows::Row>,
    leaves: &mut Vec<Leaf>,
    label: String,
    suffix: String,
    kind: tree_rows::Kind,
    icon: Option<Icon>,
    selected: bool,
    hidden: bool,
    depth: usize,
    leaf: Leaf,
) {
    rows.push(tree_rows::Row { label, suffix, subtitle: String::new(), kind, icon, state: None, live: None, mark: None, selected, hidden, depth });
    leaves.push(leaf);
}

/// What a Models row says about its model (M3.2 B): the fixture marker
/// rides the suffix column ahead of the hidden marker, and the kind/icon
/// pair picks the vise glyph for steel the program must dodge.
pub(crate) fn model_row_marks(is_fixture: bool, hidden: bool) -> (String, tree_rows::Kind, Icon) {
    let mut suffix = String::new();
    if is_fixture {
        suffix.push_str(" (fixture)");
    }
    if hidden {
        suffix.push_str(" (hidden)");
    }
    (
        suffix,
        if is_fixture { tree_rows::Kind::Fixture } else { tree_rows::Kind::Model },
        if is_fixture { Icon::Fixture } else { Icon::Model },
    )
}

/// A fixture row's suffix (#339 slice 4): the marker, how the gate judges the
/// steel - `mesh`, or `box only` (its reason is in the Issues card) - the
/// setup that it holds the part in when there are more, then the hidden marker.
pub(crate) fn fixture_row_suffix(mesh: Option<camcraft_app::fixture_view::MeshState>, setup: Option<&str>, hidden: bool) -> String {
    let words = [
        Some("(fixture)".to_owned()),
        mesh.map(|m| m.label()),
        setup.map(str::to_owned),
        hidden.then(|| "(hidden)".to_owned()),
    ];
    words.into_iter().flatten().filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
}

pub(crate) fn kind_name(k: ToolKind) -> &'static str {
    match k {
        ToolKind::EndMill => "end mill",
        ToolKind::BallNose => "ball nose",
        ToolKind::BullNose => "bull nose",
        ToolKind::Drill => "drill",
        ToolKind::Tap => "tap",
        ToolKind::Bore => "boring bar",
        ToolKind::Turning => "turning insert",
        ToolKind::Groove => "grooving blade",
        ToolKind::Thread => "threading insert",
        ToolKind::Form => "form gauge",
        ToolKind::Taper => "chamfer mill",
        ToolKind::Probe => "touch probe",
        ToolKind::Torch => "plasma torch",
        ToolKind::Waterjet => "waterjet nozzle",
        ToolKind::Laser => "laser head",
        ToolKind::Electrode => "sinker electrode",
        ToolKind::ThreadMill => "thread mill",
        ToolKind::ThreadMillSingle => "single-form thread mill",
        ToolKind::Wire => "EDM wire",
        ToolKind::TSlot => "T-slot cutter",
        ToolKind::Keyseat => "keyseat cutter",
        ToolKind::Dovetail => "dovetail cutter",
        ToolKind::Lollipop => "lollipop cutter",
        ToolKind::FormMill => "form mill",
        ToolKind::Reamer => "reamer",
        ToolKind::Counterbore => "counterbore",
        ToolKind::SpotDrill => "spot drill",
        ToolKind::CenterDrill => "center drill",
    }
}

/// The whole tree: one node for each setup (or for the implicit one) with its
/// operations, then Models. An empty list shows a faint placeholder row.
pub(crate) fn browser_rows(state: &State) -> (Vec<tree_rows::Row>, Vec<Leaf>) {
    let _frame = (camcraft_app::looked_up::frame(), camcraft_app::open_feeds::OneLook::new()); // it reads each operation some times
    let mut rows = Vec::new();
    let mut leaves = Vec::new();
    let t = state.pane_target();

    let names = setup::names(&state.world);
    if names.is_empty() {
        setup_rows(state, &t, "", None, &mut rows, &mut leaves);
    }
    let active = setup::active(&state.world);
    for name in &names {
        let is_active = active.as_ref() == Some(name);
        // The radio shows when there is a choice.
        let radio = (names.len() > 1 || !is_active).then_some(is_active);
        setup_rows(state, &t, name, radio, &mut rows, &mut leaves);
    }

    let models_open = state.section_open(BrowserSection::Models);
    push_row(&mut rows, &mut leaves, "MODELS".into(), String::new(), tree_rows::Kind::Parent(models_open), None, false, false, 0, Leaf::Parent(BrowserSection::Models));
    if models_open {
        super::browser_models::rows(state, &t, &mut rows, &mut leaves);
    }

    // #7697: no section per tool here. The document's tools are the tool
    // library window's (`tool_library_dialog`): it opens, edits and deletes
    // every one of them, so a 15-tool project cannot eat the Browser, and
    // the Tools cell and the Library menu's "Tools…" stay its doors.
    super::browser_live::mark_live(state, &mut rows, &leaves);
    mark_held(state, &mut rows, &leaves);
    (rows, leaves)
}

/// The warning mark on an operation whose cut the stock simulation refuses:
/// its path is current, so its own state word is a quiet one.
fn mark_held(state: &State, rows: &mut [tree_rows::Row], leaves: &[Leaf]) {
    let Some(held) = super::issues_card::sim_rows::held_operation(state) else { return };
    for (row, leaf) in rows.iter_mut().zip(leaves) {
        if matches!(leaf, Leaf::Op(name) if *name == held)
            && let Some(st) = &mut row.state
            && st.tone == Tone::Quiet
        {
            st.tone = Tone::Warn;
            st.glyph = None; // the kit's warning mark says it
            row.suffix = format!("{}  see Issues", row.suffix).trim_start().to_owned();
        }
    }
}

/// One setup's node and its operations (`name` `""` - the implicit setup).
fn setup_rows(state: &State, t: &UiTarget, name: &str, radio: Option<bool>, rows: &mut Vec<tree_rows::Row>, leaves: &mut Vec<Leaf>) {
    let w = &state.world;
    let ctx = (!name.is_empty()).then_some(name);
    let open = state.setup_open(name);
    // The page of the active setup is also the page for no selection. A row under the
    // setup that is marked is the one mark; the setup has it while it is folded.
    let active = radio != Some(false);
    // The rows are folded: this one has the mark of the thing inside, and names it.
    let inside = (!open).then(|| state.picked_inside(ctx)).flatten();
    let selected = inside.is_some() || match t {
        UiTarget::SetupNode(n, SetupPage::Tools | SetupPage::Fixtures) => n == name && !open,
        UiTarget::SetupNode(n, _) => n == name && state.page_row_marked(None),
        UiTarget::None => active && state.page_row_marked(None),
        UiTarget::Stock => active && !open && state.page_row_marked(Some(&setup::stock_entity_name(w, ctx))),
        UiTarget::Wcs => active && !open && state.page_row_marked(Some(&setup::wcs_entity_name(w, ctx))),
        _ => false,
    };
    let label = if name.is_empty() { "Setup" } else { name };
    let hidden = ctx.is_some_and(|n| !state.setup_displayed(n));
    let ops = setup_ops(state, ctx);
    let mount = setup_mount::machine_of(w, ctx);
    let post = super::panes::status_chips::setup_post_words(w, ctx);
    push_row(rows, leaves, label.to_owned(), facts(state, ctx, &ops), tree_rows::Kind::Setup { radio, open }, Some(Icon::Setup), selected, hidden, 0, Leaf::Setup(name.to_owned()));
    if let Some(row) = rows.last_mut() {
        row.subtitle = match inside {
            Some(what) => format!("{what} is marked"),
            None => format!("{} \u{b7} {post}", setup_mount::machine_label(&mount)),
        };
        // revD (#5498): a setup without a machine has a warning mark.
        if machine_missing(&mount) {
            row.state = Some(RowState {
                word: "no machine",
                tone: Tone::Warn,
                glyph: None,
                hover: "No machine - see Issues".to_owned(), // #6300: the reason is an Issues row (setup_rows)
            });
        }
    }
    if !open {
        return;
    }
    // Owner, 22 Dec (docs/decisions/343): Stock, Work zero, Tools, Fixtures.
    super::browser_setup_props::rows(state, t, name, rows, leaves);
    if ops.is_empty() {
        push_row(rows, leaves, "(no operations yet)".into(), String::new(), tree_rows::Kind::Section, None, false, true, 1, Leaf::Section);
    }
    for (key, entity) in &ops {
        if camcraft_app::program_entry::is_entry(w, entity) {
            super::tree_entry::entry_row(state, key, entity, 1, rows, leaves);
        } else {
            op_row(state, t, key, entity, 1, rows, leaves);
        }
    }
}

/// The facts of a setup, one line each, for the tooltip of its node: what the
/// rows under it said before its page had them.
fn facts(state: &State, ctx: Option<&str>, ops: &[(String, camcraft_app::world::Entity)]) -> String {
    let w = &state.world;
    let mut lines = vec![
        format!("Stock: {}", super::browser_stock_dims::stock_row_text(state, ctx)),
        format!("Work zero: {}", setup::wcs_name(w, ctx)),
    ];
    for (n, word) in [(distinct_tools(state, ops), "tool"), (camcraft_app::fixture::tagged(w, ctx).len(), "fixture")] {
        lines.extend(Some(count(n, word)).filter(|line| !line.is_empty()));
    }
    if let Some(from) = ctx.and_then(|n| setup::def_of(w, n)).map(|d| d.datum_from).filter(|f| !f.is_empty()) {
        lines.push(format!("Work zero carried from {from}"));
    }
    for (own, line) in [
        (super::setup_home::checklist::default_machine(state, ctx), "The machine is your default one"),
        (setup_mount::own_machine(w, ctx).is_some(), "This setup has its own machine"),
        (setup_mount::own_post(w, ctx).is_some(), "This setup has its own post"),
    ] {
        if own {
            lines.push(line.to_owned());
        }
    }
    lines.join("\n")
}

/// True when the setup has no machine at all (the label would say "no machine").
pub(crate) fn machine_missing(m: &(String, Option<camcraft_app::machine::Machine>)) -> bool {
    m.1.is_none() && m.0.is_empty()
}

/// "1 word" / "N words", empty for none (the browser suffixes, #2340's status count).
pub(super) fn count(n: usize, word: &str) -> String {
    match n {
        0 => String::new(),
        1 => format!("1 {word}"),
        n => format!("{n} {word}s"),
    }
}

/// The setup's operations in program order (`None` - every operation),
/// its Pause / Home entries among them (#155).
fn setup_ops(state: &State, ctx: Option<&str>) -> Vec<(String, flecs_ecs::prelude::Entity)> {
    let w = &state.world;
    camcraft_app::program_entry::sequence(w)
        .into_iter()
        .filter(|(_, e)| {
            ctx.is_none_or(|s| {
                setup::belongs(w, camcraft_app::program_entry::declared_setup(w, e).as_deref(), s)
            })
        })
        .collect()
}

fn distinct_tools(state: &State, ops: &[(String, flecs_ecs::prelude::Entity)]) -> usize {
    let mut seen: Vec<String> = Vec::new();
    for (_, e) in ops {
        if let Some(op) = model::operation_of(&state.world, e)
            && !seen.contains(&op.tool)
        {
            seen.push(op.tool);
        }
    }
    seen.len()
}

/// One operation row: warnings and flow marks in the suffix, the state word
/// and glyph in the fixed column, the kind and a refusal reason on hover.
fn op_row(
    state: &State,
    t: &UiTarget,
    name: &str,
    entity: &flecs_ecs::prelude::Entity,
    depth: usize,
    rows: &mut Vec<tree_rows::Row>,
    leaves: &mut Vec<Leaf>,
) {
    let w = &state.world;
    let (kind, icon) = model::operation_of(w, entity)
        .map(|op| {
            let k = op.params.kind();
            (k.to_string(), op_icon(k))
        })
        .unwrap_or_else(|| (String::new(), Icon::Generate));
    // The one operation state (#5488): the same count and word as the band.
    let op_state = crate::operation_state::OperationState::read(state, entity);
    let warn_text = match op_state.warning_count_text() {
        t if t.is_empty() => t,
        t => format!("  {t}"),
    };
    // #110: a stop / home after the operation says so on the row; that it is
    // suppressed is its state word.
    let flow = model::operation_of(w, entity).map_or_else(String::new, |op| {
        let mut s = String::new();
        if !op.after.is_default() {
            s.push_str("  then ");
            s.push_str(op.after.label());
        }
        s
    });
    let review = if camcraft_app::commands::turn_places::review_notes(w, entity).is_empty() { "" } else { "  needs review" };
    // #8179: the V2 planner made this path - the one test of the post hold.
    let v2_path = camcraft_app::operation::planner_choice::is_v2_path(w, entity);
    let v2 = if v2_path { EXPERIMENTAL_SUFFIX } else { "" };
    // The kind word left the row (#5498): it rides the hover text, the icon
    // says it too. The state is the fixed column, not part of the suffix.
    // #6108: a current op's estimated time; a state row shows it on its tooltip (row_tip).
    let est = crate::operation_state::estimate_text(w, entity, op_state.word).map_or_else(String::new, |t| format!("  {t}"));
    let suffix = format!("{v2}{review}{warn_text}{flow}{est}").trim_start().to_owned();
    let mut state_col = row_state(op_state.word, &kind);
    // #661 section 7: warnings or a review ask mark a quiet row too.
    if state_col.tone == Tone::Quiet && (op_state.warnings > 0 || !review.is_empty()) {
        state_col.tone = Tone::Warn;
        state_col.glyph = None; // the kit's warning mark says it
    }
    let hidden = state.hidden_paths.iter().any(|p| p == name);
    // Also while a page of the setup is open from the ribbon or from Issues: the
    // marked row is the one that Delete acts on.
    let selected = matches!(t, UiTarget::Operation(n) if n == name) || state.selection().is_selected(w, entity);
    let label = model::operation_label(w, name, entity);
    push_row(rows, leaves, label, suffix, tree_rows::Kind::Op, Some(icon), selected, hidden, depth, Leaf::Op(name.to_owned()));
    if let Some(row) = rows.last_mut() {
        row.state = Some(state_col);
        // #8179: the mark stands on the row, also where a refused row has no word.
        row.mark = v2_path.then_some(V2_ROW_MARK);
    }
}

/// The suffix of an operation whose path the V2 planner made (#8179): the
/// row's tooltip reads it.
pub(crate) const EXPERIMENTAL_SUFFIX: &str = "  experimental";

/// The short mark in the place of the state word of such a row (#8179):
/// at the Browser's width "experimental" would be cut to "exp...".
pub(crate) const V2_ROW_MARK: &str = "V2";
