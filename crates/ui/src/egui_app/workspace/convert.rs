//! The one-way converter of saved panel setups (#5229): a setup that an
//! older build saved (#2339, #4483) holds the egui_dock 0.22 serde form of
//! its arrangement - a binary split tree for the main area, one tree for
//! each floating window. This reads that JSON (no egui_dock code: the
//! crate is gone) and rebuilds the arrangement on panel-layout:
//! - each pane left or right of the view becomes a card in a side column;
//!   panes stacked top over bottom on one side share a column, panes side
//!   by side get a column each; the column keeps the pane's width;
//! - a pane stacked over or under the view goes to the bottom row (the
//!   engine has no top row);
//! - each floating window becomes a floating card at its place and size;
//! - tabs, the active tab and (for a setup with the fold mark) the folded
//!   flag carry over; a folded side pane keeps its open width.
//!
//! The old "Tool library" tab is dropped, as before (#3892). A setup with
//! no view, two views, a view in a floating window or a pane twice is
//! refused by name; the caller then keeps the default layout.
//! Provenance: our own code, specced from the JSON our own builds wrote
//! (fixtures in tests/fixtures/egui_dock_setups) and the panel-layout
//! crate's public API; no HSMWorks material involved.

use serde_json::Value;
use solidcraft_panel_layout::{
    ColumnId, Destination, Layout, Mutation, Point, RelativePlacement, SectionId, SectionLocation, Size, Zone,
};

use super::engine::{self, Engine};
use crate::egui_app::shell::Tab;

/// The key marker of an old setup that carries fold state (#4483).
pub(super) const FOLD_MARK: &str = "camcraft_pane_folds";
/// Bounds on what a converter reads: a hand-edited file cannot make it
/// walk without end.
const MAX_NODES: usize = 1024;
const MAX_SURFACES: usize = 64;
/// egui_dock's gap between two split halves, half on each side.
const OLD_GAP: f32 = 6.0;

#[derive(Clone, Debug)]
struct OldLeaf {
    tabs: Vec<Tab>,
    active: usize,
    collapsed: bool,
    rect: Option<egui::Rect>,
    /// The leaf's open width from its parent split's share, when the parent
    /// splits side by side.
    share_width: Option<f32>,
    /// The splits from the root: (horizontal, this side is the left/top).
    path: Vec<(bool, bool)>,
}

fn num(v: &Value, key: &str) -> Option<f32> {
    #[allow(clippy::cast_possible_truncation)]
    v.get(key)?.as_f64().map(|x| x as f32).filter(|x| x.is_finite())
}

fn rect(v: Option<&Value>) -> Option<egui::Rect> {
    let v = v?;
    let (min, max) = (v.get("min")?, v.get("max")?);
    let r = egui::Rect::from_min_max(egui::pos2(num(min, "x")?, num(min, "y")?), egui::pos2(num(max, "x")?, num(max, "y")?));
    r.is_positive().then_some(r)
}

fn tabs(leaf: &Value) -> Result<Vec<Tab>, String> {
    let list = leaf.get("tabs").and_then(Value::as_array).ok_or("a pane without tabs")?;
    let mut out = Vec::with_capacity(list.len());
    for t in list {
        let tab: Tab = serde_json::from_value(t.clone()).map_err(|_| format!("an unknown pane {t}"))?;
        out.push(tab);
    }
    Ok(out)
}

/// A node still to visit: its index, its path from the root and the width
/// its parent split gives it.
type Pending = (usize, Vec<(bool, bool)>, Option<f32>);

/// The leaves of one old split tree, with their path from the root.
fn leaves(tree: &Value) -> Result<Vec<OldLeaf>, String> {
    let nodes = tree.get("nodes").and_then(Value::as_array).ok_or("a surface without nodes")?;
    if nodes.len() > MAX_NODES {
        return Err(format!("a surface with {} nodes (at most {MAX_NODES})", nodes.len()));
    }
    let mut out = Vec::new();
    // Depth-first, left (top) child first: the old reading order.
    let mut stack: Vec<Pending> = vec![(0, Vec::new(), None)];
    while let Some((i, path, share)) = stack.pop() {
        let Some(node) = nodes.get(i) else { continue };
        if let Some(leaf) = node.get("Leaf") {
            out.push(OldLeaf {
                tabs: tabs(leaf)?,
                active: leaf.get("active").and_then(Value::as_u64).and_then(|a| usize::try_from(a).ok()).unwrap_or(0),
                collapsed: leaf.get("collapsed").and_then(Value::as_bool).unwrap_or(false),
                rect: rect(leaf.get("rect")),
                share_width: share,
                path,
            });
            continue;
        }
        let (split, horizontal) = match (node.get("Horizontal"), node.get("Vertical")) {
            (Some(s), _) => (s, true),
            (None, Some(s)) => (s, false),
            _ => continue, // "Empty"
        };
        let fraction = num(split, "fraction").filter(|f| (0.0..=1.0).contains(f)).unwrap_or(0.5);
        let width = rect(split.get("rect")).map(|r| r.width());
        let (left, right) = if horizontal {
            (width.map(|w| w * fraction - OLD_GAP * 0.5), width.map(|w| w * (1.0 - fraction) - OLD_GAP * 0.5))
        } else {
            (share, share)
        };
        let (l, r) = (i.saturating_mul(2).saturating_add(1), i.saturating_mul(2).saturating_add(2));
        let mut lp = path.clone();
        lp.push((horizontal, true));
        let mut rp = path;
        rp.push((horizontal, false));
        // Right first, so the left child pops first.
        stack.push((r, rp, right));
        stack.push((l, lp, left));
    }
    Ok(out)
}

/// The split where two paths part: (horizontal, `a` on the left/top side).
fn parting(a: &[(bool, bool)], b: &[(bool, bool)]) -> Option<(bool, bool)> {
    a.iter().zip(b).find(|(x, y)| x.1 != y.1).map(|(x, _)| (x.0, x.1))
}

/// One old pane, read for the new engine.
struct Card {
    tabs: Vec<Tab>,
    active: Tab,
    folded: bool,
    width: f32,
    height: f32,
}

fn card(leaf: &OldLeaf, folds_kept: bool, fallback_width: f32) -> Option<Card> {
    let active = leaf.tabs.get(leaf.active).cloned();
    let tabs: Vec<Tab> = leaf.tabs.iter().filter(|t| !matches!(t, Tab::Tools)).cloned().collect();
    let active = active.filter(|t| tabs.contains(t)).or_else(|| tabs.first().cloned())?;
    let folded = folds_kept && leaf.collapsed;
    // A folded pane's rect is its strip; its open width is its share.
    let measured = if folded { leaf.share_width } else { leaf.rect.map(|r| r.width()).or(leaf.share_width) };
    let width = measured.filter(|w| w.is_finite() && *w > 0.0).unwrap_or(fallback_width);
    let height = leaf.rect.map_or(400.0, |r| r.height());
    Some(Card { tabs, active, folded, width, height })
}

fn card_of(leaf: &OldLeaf, folds_kept: bool, zone: Zone) -> Option<Card> {
    card(leaf, folds_kept, default_width(zone))
}

fn default_width(zone: Zone) -> f32 {
    if zone == Zone::Left { engine::BROWSER_WIDTH } else { engine::PROPERTIES_WIDTH }
}

fn ids(n: usize) -> Result<(SectionId, ColumnId), String> {
    let s = SectionId::new(format!("old.{n}")).map_err(|e| engine::err(&e))?;
    let c = ColumnId::new(format!("old.col.{n}")).map_err(|e| engine::err(&e))?;
    Ok((s, c))
}

fn clamp_size(width: f32, height: f32) -> Size {
    Size { width: width.clamp(engine::MIN_WIDTH, engine::MAX_WIDTH), height: height.clamp(engine::MIN_HEIGHT, engine::MAX_HEIGHT) }
}

/// Open `card` with its first tab at `destination`, the other tabs beside
/// it, its active tab active and its fold.
fn place(fresh: &mut Engine, card: &Card, section: &SectionId, destination: Destination) -> Result<(), String> {
    let mut steps = Vec::new();
    for (k, tab) in card.tabs.iter().enumerate() {
        let (Some(kind), Some(instance)) = (engine::kind_of(tab), engine::instance_of(tab)) else { continue };
        let destination = if k == 0 { destination.clone() } else { Destination::JoinTab { section: section.clone(), index: k } };
        steps.push(Mutation::Open { kind, instance, destination: Some(destination) });
    }
    if let Some(instance) = engine::instance_of(&card.active) {
        steps.push(Mutation::Activate { instance });
    }
    if card.folded {
        steps.push(Mutation::Collapse { section: section.clone(), collapsed: true });
    }
    fresh.apply(steps)
}

/// Convert an old (egui_dock) setup to a panel-layout arrangement.
pub(super) fn convert(value: &Value) -> Result<Layout, String> {
    let folds_kept = value.get(FOLD_MARK).is_some();
    let surfaces = value.get("surfaces").and_then(Value::as_array).ok_or("not a panel arrangement (no surfaces)")?;
    if surfaces.len() > MAX_SURFACES {
        return Err(format!("{} floating windows (at most {MAX_SURFACES})", surfaces.len()));
    }
    let main = surfaces.first().and_then(|s| s.get("Main")).ok_or("the main area is empty")?;
    let main_leaves = leaves(main)?;
    let mut floats = Vec::new();
    for s in surfaces.iter().skip(1) {
        if let Some(tree) = s.get("Window").and_then(|w| w.get(0)) {
            floats.extend(leaves(tree)?);
        }
    }
    // The permanence law: one view, in the main area; each pane once.
    let views_in_floats = floats.iter().filter(|l| l.tabs.contains(&Tab::Viewport)).count();
    if views_in_floats > 0 {
        return Err(String::from("the viewport was saved in a floating window"));
    }
    let views: Vec<&OldLeaf> = main_leaves.iter().filter(|l| l.tabs.contains(&Tab::Viewport)).collect();
    let view = match views.as_slice() {
        [one] if one.tabs.iter().filter(|t| matches!(t, Tab::Viewport)).count() == 1 => (*one).clone(),
        _ => {
            let n: usize = main_leaves.iter().map(|l| l.tabs.iter().filter(|t| matches!(t, Tab::Viewport)).count()).sum();
            return Err(format!("the arrangement has {n} viewports instead of one"));
        }
    };
    let mut seen: Vec<&Tab> = Vec::new();
    // The retired tab may stand twice (egui_dock let it): it is dropped.
    for t in main_leaves.iter().chain(&floats).flat_map(|l| &l.tabs).filter(|t| !matches!(t, Tab::Tools)) {
        if seen.contains(&t) {
            return Err(format!("the {} pane is saved twice", t.title()));
        }
        seen.push(t);
    }
    // A tab beside the view in its pane has no card to join: it gets its
    // own card at the right.
    let mut zoned: Vec<(Zone, bool, OldLeaf)> = Vec::new();
    let beside: Vec<Tab> = view.tabs.iter().filter(|t| !matches!(t, Tab::Viewport)).cloned().collect();
    if !beside.is_empty() {
        let leaf = OldLeaf { tabs: beside, active: 0, collapsed: false, rect: None, share_width: None, path: Vec::new() };
        zoned.push((Zone::Right, true, leaf));
    }
    for leaf in main_leaves.iter().filter(|l| !l.tabs.contains(&Tab::Viewport)) {
        let Some((horizontal, first)) = parting(&leaf.path, &view.path) else { continue };
        let zone = match (horizontal, first) {
            (true, true) => Zone::Left,
            (true, false) => Zone::Right,
            (false, _) => Zone::Bottom,
        };
        zoned.push((zone, false, leaf.clone()));
    }
    let empty = Layout::empty(engine::workspace_id().map_err(|e| engine::err(&e))?);
    let mut fresh = Engine::new(empty)?;
    let mut n = 0_usize;
    for zone in [Zone::Left, Zone::Right, Zone::Bottom] {
        // In reading order: a new column starts where two neighbours of
        // this side sat side by side.
        let mut prev: Option<(&OldLeaf, SectionId, SectionId)> = None; // (leaf, its section, its column's first section)
        for (_, alone, leaf) in zoned.iter().filter(|(z, _, _)| *z == zone) {
            let Some(card) = card(leaf, folds_kept, default_width(zone)) else { continue };
            n += 1;
            let (section, column) = ids(n)?;
            let size = clamp_size(card.width, card.height);
            let destination = match (&prev, zone) {
                (None, _) | (_, Zone::Bottom) => Destination::NewSection {
                    section: section.clone(),
                    index: fresh.layout().sections.len(),
                    location: SectionLocation::Dock { zone },
                    size,
                },
                (Some((p, last, _)), _) if !alone && parting(&p.path, &leaf.path).is_some_and(|(h, _)| !h) => {
                    Destination::Relative { section: last.clone(), placement: RelativePlacement::Below, new_section: section.clone(), new_column: None, size }
                }
                (Some((_, _, first)), _) => Destination::Relative {
                    section: first.clone(),
                    placement: RelativePlacement::AfterColumn,
                    new_section: section.clone(),
                    new_column: Some(column),
                    size,
                },
            };
            let starts_column = !matches!(destination, Destination::Relative { placement: RelativePlacement::Below, .. });
            place(&mut fresh, &card, &section, destination)?;
            if !starts_column {
                // Stacked cards keep their old heights: the one above and
                // this one take their saved extents in the column.
                if let Some((p, last, _)) = &prev
                    && let Some(above) = card_of(p, folds_kept, zone)
                {
                    fresh.apply(vec![Mutation::SetSize { section: last.clone(), size: clamp_size(above.width, above.height) }])?;
                }
                fresh.apply(vec![Mutation::SetSize { section: section.clone(), size }])?;
            }
            let first = match (&prev, starts_column) {
                (Some((_, _, first)), false) => first.clone(),
                _ => section.clone(),
            };
            prev = Some((leaf, section, first));
        }
    }
    for leaf in &floats {
        let Some(card) = card(leaf, folds_kept, engine::PROPERTIES_WIDTH) else { continue };
        n += 1;
        let (section, _) = ids(n)?;
        let at = leaf.rect.map_or(egui::pos2(120.0, 120.0), |r| r.min);
        let destination = Destination::NewSection {
            section: section.clone(),
            index: fresh.layout().sections.len(),
            location: SectionLocation::Floating { origin: Point { x: at.x.max(0.0), y: at.y.max(0.0) } },
            size: clamp_size(card.width, card.height),
        };
        place(&mut fresh, &card, &section, destination)?;
    }
    Ok(fresh.layout().clone())
}
