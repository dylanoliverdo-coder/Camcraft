//! What the page of a setup says about a group: the warnings, the refusals of the post,
//! the notes that the pages of before drew between their fields, and why a header has
//! "!". Each group asks one function for all of it. A line stands under the outermost
//! fold that is closed over its control, so no fold hides one, and a header has no tick
//! while its function says something.
//! Provenance: our own page design; no vendor material.

use egui::Ui;

use camcraft_app::schema::PostRef;
use camcraft_app::setup_stock::{self, StockSource};
use camcraft_app::{posting, setup_mount, setup_offsets, setup_wcs_flip, setup_wcs_tilt, sketch, stock_proposal, stock_source, tool_list, tool_numbers};

use crate::state::State;

use super::super::issues_card::rows::IssueRow;
use super::super::{layout, stock_page, tool_list_page, wcs_page};
use super::checklist;

/// Where the page says a line when every fold is open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Place {
    /// Under the header of its group only.
    Header,
    /// Beside its control in the group.
    Body,
    /// Beside its control in this fold behind "Advanced".
    Inner(&'static str),
}

#[derive(Clone, Debug)]
pub(super) struct Line {
    pub place: Place,
    pub text: String,
}

fn header(text: String) -> Line {
    Line { place: Place::Header, text }
}

/// The first sentence of an Issues row, which has the rest and the way out.
fn issue(row: &IssueRow) -> Line {
    let first = row.cause.split(". ").next().unwrap_or_default().trim_end_matches('.');
    header(format!("{first} - see Issues"))
}

/// The lines, each text one time.
fn once(lines: impl IntoIterator<Item = Line>) -> Vec<Line> {
    let mut out: Vec<Line> = Vec::new();
    for line in lines {
        if !out.iter().any(|l| l.text == line.text) {
            out.push(line);
        }
    }
    out
}

/// A post by a name that this version does not have, and one that is not of the machine.
pub(super) fn machine(_: &Ui, state: &mut State, ctx: Option<&str>) -> Vec<Line> {
    let post = setup_mount::post_of(&state.world, ctx);
    let gone = matches!(&post, PostRef::Named(name) if !posting::BUILTINS.iter().any(|(n, _)| n == name));
    let gone = gone.then(|| format!("Post {}: this version does not have it. Choose another post.", posting::post_ref_label(&post)));
    let rows = checklist::machine_issues(state, ctx);
    once(gone.into_iter().chain(checklist::post_misfit(state, ctx)).map(header).chain(rows.iter().map(issue)))
}

/// The stock that nobody took yet, that does not hold the model, or that the setup before
/// cannot give; a profile that hangs over it, a turn that the simulation cannot cut, and a
/// raw-stock mark that is void.
pub(super) fn stock(ui: &Ui, state: &mut State, ctx: Option<&str>) -> Vec<Line> {
    let body = |text: String| Line { place: Place::Body, text };
    let inner = |fold: &'static str| move |text: String| Line { place: Place::Inner(fold), text };
    let (w, u) = (&state.world, state.units());
    let mut out = Vec::new();
    let carried = ctx.filter(|n| setup_stock::effective(w, n) == Some(StockSource::FromPrevious)).and_then(|n| setup_stock::previous(w, n).map(|prev| (n, prev)));
    if let Some((name, prev)) = &carried {
        if checklist::carry_refused(state, name) {
            out.push(body(super::super::setup_stock_pick::cannot_carry(prev)));
        } else if let Err(why) = super::super::setup_stock_pick::incoming_of(ui, state, name) {
            out.push(body(super::super::setup_stock_pick::not_known(&why)));
        }
    } else if stock_proposal::of_setup(w, ctx) {
        out.push(body(stock_page::PROPOSED.to_owned()));
    } else if checklist::beside_the_model(state, ctx) {
        out.push(header("The model is not inside its stock - see Issues".to_owned()));
    }
    out.extend(stock_source::void_note_of(w, ctx).map(header));
    out.extend(state.stock_ui.sim_note().map(str::to_owned).map(inner(stock_page::POSITION)));
    let profiles = sketch::placed_in(w, ctx).into_iter().filter_map(|name| crate::off_stock_memo::off_stock_warning(w, u, &name));
    out.extend(profiles.map(inner(stock_page::PROFILES)));
    once(out)
}

/// A zero that nobody placed, that is shared or beside the stock, an offset that the post
/// does not have, a zero that is tilted or turned, and a flip: what the post makes of it.
pub(super) fn work_zero(_: &Ui, state: &mut State, ctx: Option<&str>) -> Vec<Line> {
    let _span = crate::frame_cost::span("ui/properties.wcs.says");
    let w = &state.world;
    let mut out: Vec<Line> = checklist::zero_rows(state, ctx).iter().map(issue).collect();
    // The words of the post gate.
    if let Err(why) = setup_offsets::check_context(w, ctx, setup_offsets::index(w, ctx)) {
        out.push(header(format!("The post refuses it: {why}")));
    }
    if setup_wcs_tilt::setup_problem(w, ctx).is_some() {
        out.push(header("This milling WCS is tilted off machine Z and generation will refuse it. Click Level, then turn the part with Part alignment on the Setup page.".to_owned()));
    }
    out.extend(posting::bake_yaw_setup_warning(w, ctx, None, None, None).map(header));
    out.extend(flip(state, ctx).map(|text| Line { place: Place::Inner(wcs_page::QUARTER_TURNS), text }));
    once(out)
}

/// What the post makes of a flipped zero (#2497: the same refusal as the status, from
/// a cache for display only).
pub(in crate::egui_app) fn flip(state: &mut State, ctx: Option<&str>) -> Option<String> {
    if let Some(why) = state.wcs_flip_refusal() {
        return Some(format!("The post refuses this flip: {why}"));
    }
    setup_wcs_flip::of_setup(&state.world, ctx).contains(&true).then(|| {
        "The posted program is mirrored: the machine control must run the flipped axis reversed. \
         Toolpaths do not change. Probing does not post in a flipped setup."
            .to_owned()
    })
}

/// Two tools with one number, and a time without the turns of a rotary axis.
pub(super) fn tools(_: &Ui, state: &mut State, ctx: Option<&str>) -> Vec<Line> {
    let rows = tool_list::for_setup(&state.world, ctx);
    let names: Vec<String> = tool_list_page::table_rows(state, ctx).into_iter().map(|(tool, _)| tool).collect();
    let rate = rows.iter().any(|r| r.rotary_rate_missing).then(|| Line {
        place: Place::Inner(tool_list_page::TIMES),
        text: format!("Time: {}", camcraft_app::op_time::ROTARY_RATE_MISSING_NOTE),
    });
    tool_numbers::clash(&state.world, &names).into_iter().map(header).chain(rate).collect()
}

/// The Issues rows about the fixtures of the setup, in full: the buttons that answer them
/// are in this group, and a fold hides no hold.
pub(super) fn workholding(_: &Ui, state: &mut State, ctx: Option<&str>) -> Vec<Line> {
    once(super::super::fixture_says::lines(state, ctx).into_iter().map(header))
}

/// Draw the lines that `here` takes.
pub(super) fn draw(ui: &mut Ui, state: &State, lines: &[Line], here: impl Fn(Place) -> bool) {
    for line in lines.iter().filter(|l| here(l.place)) {
        small(ui, state, &line.text);
    }
}

fn small(ui: &mut Ui, state: &State, text: &str) {
    let ink = super::super::colorvision::text_inks(ui, &state.session_prefs).warn;
    super::super::error_text::error_rich(ui, egui::RichText::new(text).small().color(ink), text, false);
}

/// One fold behind "Advanced". While it is closed, the lines of its controls stand under
/// its title. Gives back whether its body was drawn.
pub(in crate::egui_app) fn fold(ui: &mut Ui, state: &mut State, title: &'static str, open_first: bool, add: impl FnOnce(&mut Ui, &mut State)) -> bool {
    let shown = layout::group_open(ui, title, None, open_first, |ui| add(ui, state)).inner.is_some();
    if !shown {
        let lines: Vec<String> = state.setup_groups.inner.iter().filter(|(t, _)| *t == title).map(|(_, l)| l.clone()).collect();
        for line in lines {
            small(ui, state, &line);
        }
    }
    shown
}
