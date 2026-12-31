//! The checklist of a setup (flow slice 8): for each group of the Setup home
//! its mark and one line of facts. A mark only reads the document. It lets
//! nothing through: the generators and the post keep their own gates, and a
//! tick says that a fact is set, not that a check passed.
//! Provenance: our own page design; no vendor material.

use camcraft_app::machine::Kind;
use camcraft_app::stock::StockShape;
use camcraft_app::{fixture, model, posting, setup, setup_mount, setup_stock, stock_fit, stock_proposal, tool_numbers, units};

use crate::state::State;

use super::super::browser_tree::count;
use super::super::issues_card::{gap_rows, one_piece_rows, rows::{Fix, IssueRow, Level}, seat_rows, setup_refusals, stock_corner_row, stock_reasons};
use super::super::op_page::groups::Check;
use super::super::tool_list_page;

/// The mounted machine is the user's default one, which the window mounted
/// without a question.
pub(in crate::egui_app) fn default_machine(state: &State, ctx: Option<&str>) -> bool {
    let mounted = setup_mount::machine_of(&state.world, ctx).0;
    state.session_prefs.library.default_machine.as_deref() == Some(mounted.as_str())
}

/// The machine; "default" while it is the user's default machine, which the
/// window mounted without a question. The word stands first: the line is cut
/// at its end, and it must not read as a choice.
pub(in crate::egui_app) fn machine(state: &State, ctx: Option<&str>) -> (Check, String) {
    let w = &state.world;
    let mount = setup_mount::machine_of(w, ctx);
    if mount.1.is_none() && mount.0.is_empty() {
        return (Check::Open, "Choose a machine".to_owned());
    }
    let misfit = post_misfit(state, ctx).is_some() || !machine_issues(state, ctx).is_empty();
    let name = setup_mount::machine_label(&mount);
    let summary = if default_machine(state, ctx) { format!("default \u{b7} {name}") } else { name };
    (if misfit { Check::Issue } else { Check::Set }, summary)
}

/// The Issues rows about the machine of the setup: the trunnion mount and the figures of
/// the index swing.
pub(super) fn machine_issues(state: &State, ctx: Option<&str>) -> Vec<IssueRow> {
    let mut rows = Vec::new();
    setup_refusals::collect(state, &mut rows);
    rows.retain(|r| matches!(&r.fix, Fix::ChooseMachine(n) if n == ctx.unwrap_or_default()));
    rows
}

/// A post that is not the one that the machine names.
pub(super) fn post_misfit(state: &State, ctx: Option<&str>) -> Option<String> {
    let w = &state.world;
    posting::post_mismatch_warning(&setup_mount::machine_of(w, ctx).1, Some(&setup_mount::post_of(w, ctx)), "")
}

/// The stock that the setup takes from the one before cannot be carried.
pub(super) fn carry_refused(state: &State, name: &str) -> bool {
    stock_reasons::refusals(state).iter().any(|r| r.stops(name))
}

/// A stock that somebody stated does not hold the model.
pub(super) fn beside_the_model(state: &State, ctx: Option<&str>) -> bool {
    stock_reasons::outside(state).iter().any(|n| n == ctx.unwrap_or_default())
}

/// The size of the stock and what it stands on. No tick while its piece has two materials (#9632).
pub(in crate::egui_app) fn stock(state: &State, ctx: Option<&str>) -> (Check, String) {
    let (mark, size) = size_of_stock(state, ctx);
    (if one_piece_rows::note(state, ctx).is_some() { Check::Issue } else { mark }, size)
}

fn size_of_stock(state: &State, ctx: Option<&str>) -> (Check, String) {
    let (w, u) = (&state.world, state.units());
    let taken = ctx.and_then(|n| setup_stock::previous(w, n)).filter(|_| {
        ctx.is_some_and(|n| setup_stock::effective(w, n) == Some(setup_stock::StockSource::FromPrevious))
    });
    if let Some(prev) = taken {
        let refused = carry_refused(state, ctx.unwrap_or_default());
        return (if refused { Check::Issue } else { Check::Set }, format!("As {prev} leaves it"));
    }
    let Some(shape) = setup::stock_entity(w, ctx).and_then(|e| model::stock_def_of(w, &e)) else {
        return (Check::Open, "Not set".to_owned());
    };
    // Up to two decimals: the line is short, the result line has them all.
    let len = |v: f64| {
        let s = units::len(v, u, 2);
        if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_owned() } else { s }
    };
    let size = match &shape {
        StockShape::Box { dx, dy, dz } => format!("{} \u{d7} {} \u{d7} {}", len(*dx), len(*dy), len(*dz)),
        StockShape::Cylinder { diameter, height } => format!("\u{d8} {} \u{d7} {}", len(*diameter), len(*height)),
        StockShape::FromModel { source } => return (Check::Set, format!("The shape of {source}")),
    };
    if stock_proposal::of_setup(w, ctx) {
        return (Check::Issue, format!("proposed \u{b7} {size}"));
    }
    if beside_the_model(state, ctx) {
        return (Check::Issue, format!("{size} \u{b7} the model is not inside"));
    }
    let around = stock_fit::sides(w, ctx).is_some();
    (Check::Set, if around { format!("{size} \u{b7} around the model") } else { size })
}

/// The Issues rows about the work zero of the setup: nobody placed it, an offset that two
/// setups share, a zero that a later cut left beside the stock.
pub(super) fn zero_rows(state: &State, ctx: Option<&str>) -> Vec<IssueRow> {
    let mut rows = Vec::new();
    setup_refusals::collect(state, &mut rows);
    stock_corner_row::collect(state, &mut rows);
    rows.retain(|r| matches!(&r.fix, Fix::ChooseOffset(n) | Fix::SetWorkZero(n) if n == ctx.unwrap_or_default()));
    rows
}

/// The work offset by its name, and the point that the zero sits on.
pub(in crate::egui_app) fn work_zero(state: &State, ctx: Option<&str>) -> (Check, String) {
    let (w, u) = (&state.world, state.units());
    let offset = crate::gizmo_label::offset_words(w, ctx);
    let asked = !zero_rows(state, ctx).is_empty();
    if setup::wcs_entity(w, ctx).is_none() {
        let offset = match crate::lathe_zero::proposal(state, ctx) {
            Some(_) => format!("{} \u{b7} {}", setup::wcs_name(w, ctx), crate::lathe_zero::PROPOSED),
            None => offset,
        };
        return (if asked { Check::Issue } else { Check::Open }, offset);
    }
    let point = crate::lathe_zero::placed_words(state, ctx).map_or_else(|| crate::stock_corner_cache::origin_words(state, ctx, u, &|v| units::len(v, u, 2)), str::to_owned);
    (if asked { Check::Issue } else { Check::Set }, format!("{offset} \u{b7} {point}"))
}

/// How many tools the operations use. No tool is no hole in the setup: an
/// operation page can add one.
pub(in crate::egui_app) fn tools(state: &State, ctx: Option<&str>) -> (Check, String) {
    let used: Vec<String> = tool_list_page::tools_of(state, ctx).into_iter().map(|(tool, _)| tool).filter(|t| !t.is_empty()).collect();
    if used.is_empty() && setup_mount::kind_of_setup(&state.world, ctx) == Kind::WireEdm {
        // The wire is the machine's: no tool is missing.
        return (Check::None, "None".to_owned());
    }
    if used.is_empty() {
        // The walk of 22 Dec: "None yet" beside three tools in the job read as
        // a page that missed them. Say that they are there and not used yet.
        let in_job = model::named_entities(&state.world).iter().filter(|(_, e)| model::is_tool(&state.world, e)).count();
        let text = if in_job == 0 { "None yet".to_owned() } else { format!("{}, none used yet", count(in_job, "tool")) };
        return (Check::Open, text);
    }
    let clash = tool_numbers::clash(&state.world, &used).is_some();
    (if clash { Check::Issue } else { Check::Set }, count(used.len(), "tool"))
}

/// The Issues rows about the bodies that hold the part in the setup.
pub(super) fn holding_rows(state: &State, ctx: Option<&str>) -> Vec<IssueRow> {
    let holds = fixture::tagged(&state.world, ctx);
    if holds.is_empty() {
        return Vec::new();
    }
    let mut rows = seat_rows::rows(state);
    rows.extend(gap_rows::rows(state));
    rows.retain(|r| match &r.fix {
        // Fixtures that no check could judge: the row names their setup.
        Fix::ShowStockSource(of) => of == ctx.unwrap_or_default(),
        _ => r.level != Level::Note && r.subject().is_some_and(|name| holds.iter().any(|(n, _)| n == name)),
    });
    rows
}

/// The bodies that hold the part, for the collision checks: no tick while an
/// Issues row says that one of them does not stand right.
pub(in crate::egui_app) fn workholding(state: &State, ctx: Option<&str>) -> (Check, String) {
    let holds = fixture::tagged(&state.world, ctx).len();
    if holds == 0 {
        return (Check::None, "None".to_owned());
    }
    let asked = !holding_rows(state, ctx).is_empty();
    (if asked { Check::Issue } else { Check::Set }, count(holds, "fixture"))
}
