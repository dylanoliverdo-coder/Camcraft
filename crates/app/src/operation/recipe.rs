//! Which values an operation runs for the material of its stock, in words: the quiet line of its
//! page, and the warning where its tool has none for that material. The one answer for the page and
//! for Issues. It reads the document and keeps nothing.
//!
//! Provenance: our own words over our own rules (`open_feeds`, `cutting_rows`).

use flecs_ecs::prelude::World;

use super::OpParams;
use crate::open_feeds::{self, OpenFeeds};
use crate::schema::Operation;
use crate::tools::{Tool, WorkMaterial};
use crate::units::{self, Unit};
use crate::{cutting, cutting_hole, cutting_rows, posting, stock_material, stock_one_piece};

/// Has a tool of this kind values for each material, in an operation like `p`?
fn speaks(p: &OpParams, tool: &Tool) -> bool {
    let hole = matches!(p, OpParams::Drill { .. }) && cutting_hole::tabulated(tool.kind);
    (hole || open_feeds::takes(p) && cutting::tabulated(tool.kind)) && !posting::feed_depends_on_spindle(p, Some(tool.kind))
}

/// Has the tool a row for `material`?
fn has_row(tool: &Tool, material: WorkMaterial) -> bool {
    cutting_rows::row_in(tool, Some(material)).is_some_and(|r| r.material.is_some())
}

/// "Mild steel \u{b7} values from the tool" where nobody gave the feed, with the reason where it is
/// the start value and not the one of the tool; else the material alone. `op` as it runs, with the feeds
/// `open` that nobody gave.
#[must_use]
pub fn line(world: &World, op: &Operation, open: OpenFeeds, tool: &Tool) -> String {
    let material = stock_material::in_force(world, op.setup.as_deref());
    let label = material.map_or("The stock has no material", WorkMaterial::label);
    if let Some(piece) = stock_one_piece::beside(world, op.setup.as_deref()) {
        return format!("{label}. {} for the same piece.", piece.says());
    }
    let Some((feed, _)) = open_feeds::pair(&op.params).filter(|_| open.feed && speaks(&op.params, tool)) else { return label.to_owned() };
    let words = match open_feeds::stated(tool, material) {
        _ if open_feeds::held(world, op, open, tool).is_some() => "nobody gave the feed".to_owned(),
        None => "the tool states no feed".to_owned(),
        // The stored feed runs: the start value, or the one that a row of before left.
        Some(gives) if feed < gives => {
            let runs = if feed == open_feeds::MOST { "start values" } else { "the feed of before" };
            let f = |feed: f64| units::feed(feed, units::of(world));
            match material {
                // No warning stands under the line then, so it says how the feed of the row gets in here.
                Some(m) if has_row(tool, m) => format!("{runs}. The tool gives F{}: click \"Use suggestion\" or type the feed to run more than F{} here", f(gives), f(feed)),
                _ => format!("{runs}, the tool gives F{}", f(gives)),
            }
        }
        _ if material.is_some_and(|m| has_row(tool, m)) => "values from the tool".to_owned(),
        _ => "general values of the tool".to_owned(),
    };
    format!("{label} \u{b7} {words}")
}

/// What the user can do where his tool has no values for the material.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Remedy {
    /// The kind takes its numbers from its tool: the suggestion goes in there.
    SaveInTool,
    UseSuggestion,
    /// The plunge feed is missing, and a suggestion has none.
    TypeFeed,
    /// There is no suggestion: the tool does not say what the table needs.
    OpenTool,
}

/// The tool of an operation has no values for the material of the stock.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Missing {
    /// "My mill 10 has no values for mild steel", the same for each operation of the tool.
    pub head: String,
    /// "It runs S5800 F1200. Suggested: S5889 F1413."
    pub rest: String,
    pub remedy: Remedy,
}

impl Missing {
    #[must_use]
    pub fn text(&self) -> String {
        format!("{}. {}", self.head, self.rest)
    }
}

/// The warning of the page of the operation `name` (`op`, as it runs, with the feeds `open` that nobody gave): why
/// the post waits for a feed ([`open_feeds::held`]), else [`missing`].
#[must_use]
pub fn warning(world: &World, name: &str, op: &Operation, open: OpenFeeds, tool: &Tool) -> Option<Missing> {
    let Some(why) = open_feeds::held(world, op, open, tool) else { return missing(world, name, op, tool) };
    let head = why.chars().take(1).flat_map(char::to_uppercase).chain(why.chars().skip(1)).collect();
    if !open.feed {
        let plunge = open_feeds::pair(&op.params).map_or(0.0, |p| p.1);
        return Some(Missing { head, rest: format!("It plunges at F{} now.", units::feed(plunge, units::of(world))), remedy: Remedy::TypeFeed });
    }
    Some(match cutting::suggest(world, name) {
        Ok(s) => Missing { head, rest: format!("Suggested: {}.", pair(s.rpm, s.feed, units::of(world))), remedy: Remedy::UseSuggestion },
        Err(why) => Missing { head, rest: format!("No suggestion: {why}."), remedy: Remedy::OpenTool },
    })
}

/// "S1500 F120".
fn pair(rpm: f64, feed: f64, u: Unit) -> String {
    format!("S{rpm:.0} F{}", units::feed(feed, u))
}

/// The warning where the tool of the operation `name` (`op`, as it runs) has no values for the
/// material of the stock. An operation that runs the suggestion needs none.
#[must_use]
pub fn missing(world: &World, name: &str, op: &Operation, tool: &Tool) -> Option<Missing> {
    let material = stock_material::in_force(world, op.setup.as_deref()).filter(|m| speaks(&op.params, tool) && !has_row(tool, *m))?;
    let u = units::of(world);
    let feed = cutting_hole::hole_feed(&op.params).or_else(|| cutting::feed_of(&op.params))?;
    let rpm = posting::posted_rpm_in(world, op, tool);
    let runs = format!("It runs {}.", pair(rpm, feed, u));
    let head = format!("{} has no values for {}", op.tool, material.label().to_lowercase());
    Some(match cutting::suggest(world, name) {
        // It runs them, by "Use suggestion" or from the tool: there is nothing left to do.
        Ok(s) if s.rpm == rpm && s.feed == feed => return None,
        Ok(s) => {
            let remedy = if open_feeds::takes(&op.params) { Remedy::UseSuggestion } else { Remedy::SaveInTool };
            Missing { head, rest: format!("{runs} Suggested: {}.", pair(s.rpm, s.feed, u)), remedy }
        }
        Err(_) => {
            let why = match (tool.tool_material, tool.flutes) {
                (None, _) => "the tool does not say HSS or carbide",
                (_, None) => "the tool does not say how many flutes it has",
                _ => "the chip table does not speak for it",
            };
            Missing { head: format!("{head}, and there is no suggestion: {why}"), rest: runs, remedy: Remedy::OpenTool }
        }
    })
}
