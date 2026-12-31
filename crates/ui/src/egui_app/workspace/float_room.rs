//! #9759: a floating card is stored where it is drawn. The host draws a
//! float inside the workspace, but stores the origin where the card was
//! dropped and the size it had, so a card dropped low, or in a window that
//! then gets smaller, was stored under the window edge while it was drawn
//! inside: the stored place and the place under the pointer were two. Each
//! frame without a pressed pointer, a float whose drawn rect is not its
//! stored rect gets the drawn one (`SetFloatingRect`). A card below the view
//! (`below_view`) and a folded float keep their own law.
//!
//! The size and the place that the USER gave are kept apart (`Wish`): the
//! stored rect of a small window is the drawn one, but the wish is not
//! touched by a change of the window. When the window changes size, the
//! wish is tried again (the stored rect is the wish, the cards are laid out,
//! and what is drawn is stored), so the card comes back when the window is
//! large again. A drop, a move or a resize by the user, and a card that
//! another command put there, make the drawn rect the new wish; a loaded
//! setup makes its stored rects the wish. A saved setup holds the wish.
//! Provenance: our own code over the public API of the panel-layout crate;
//! no HSMWorks material involved.

use egui::{Rect, Vec2, pos2, vec2};
use solidcraft_panel_layout::{Layout, Mutation, Point, Section, SectionId, SectionLocation, Size, Zone};
use solidcraft_ui_kit::panel_runtime::egui_rect;

use super::below_view;
use super::engine::Engine;

/// Two rects within this distance are one.
const SAME: f32 = 1.0;

fn same(a: Rect, b: Rect) -> bool {
    (a.min - b.min).length() <= SAME && (a.size() - b.size()).length() <= SAME
}

/// The rect that the layout stores for a free float.
fn stored_of(section: &Section) -> Option<Rect> {
    let SectionLocation::Floating { origin } = &section.location else { return None };
    Some(Rect::from_min_size(pos2(origin.x, origin.y), vec2(section.size.width, section.size.height)))
}

fn set(section: &SectionId, rect: Rect) -> Mutation {
    Mutation::SetFloatingRect {
        section: section.clone(),
        origin: Point { x: rect.min.x, y: rect.min.y },
        size: Size { width: rect.width(), height: rect.height() },
    }
}

/// What the user gave each free float (`user`), and the rect that this module
/// stored last (`ours`): a stored rect that is not `ours` was written by
/// someone else (the host after a gesture, a command).
#[derive(Default)]
pub(super) struct Wish {
    user: Vec<(SectionId, Rect)>,
    ours: Vec<(SectionId, Rect)>,
    window: Option<Vec2>,
}

impl Wish {
    /// A layout that was just loaded: its stored rects are what the user gave.
    pub(super) fn of(layout: &Layout) -> Self {
        let rects: Vec<(SectionId, Rect)> = layout.sections.iter().filter_map(|s| Some((s.id.clone(), stored_of(s)?))).collect();
        Self { user: rects.clone(), ours: rects, window: None }
    }

    fn at(list: &[(SectionId, Rect)], id: &SectionId) -> Option<Rect> {
        list.iter().find(|(i, _)| i == id).map(|(_, r)| *r)
    }

    fn put(list: &mut Vec<(SectionId, Rect)>, id: &SectionId, rect: Rect) {
        match list.iter_mut().find(|(i, _)| i == id) {
            Some(entry) => entry.1 = rect,
            None => list.push((id.clone(), rect)),
        }
    }

    /// The steps that give each float that is still where this module put it
    /// the rect that the user gave. For the file of a saved setup.
    pub(super) fn saved(&self, layout: &Layout) -> Vec<Mutation> {
        layout
            .sections
            .iter()
            .filter_map(|s| {
                let (stored, user) = (stored_of(s)?, Self::at(&self.user, &s.id)?);
                (Self::at(&self.ours, &s.id).is_some_and(|o| same(o, stored)) && !same(user, stored)).then(|| set(&s.id, user))
            })
            .collect()
    }
}

/// The free floats of the last frame with their drawn rect.
fn drawn_floats(engine: &Engine) -> Vec<(SectionId, Rect)> {
    let Some(frame) = engine.frame() else { return Vec::new() };
    frame
        .layout
        .sections
        .iter()
        .filter(|s| s.zone == Zone::Floating && !s.collapsed && s.section.0 != below_view::SECTION_ID)
        .map(|s| (s.section.clone(), egui_rect(s.outer)))
        .filter(|(_, r)| r.is_finite() && r.is_positive())
        .collect()
}

fn stored_rect(engine: &Engine, id: &SectionId) -> Option<Rect> {
    engine.layout().sections.iter().find(|x| x.id == *id).and_then(stored_of)
}

/// Keep each free float stored where it is drawn, and the wish of the user apart.
/// Gives whether it changed the layout (the cards are then prepared again).
pub(super) fn keep_drawn(engine: &mut Engine, wish: &mut Wish, ctx: &egui::Context, area: Rect, gap: f32) -> Result<bool, String> {
    // The window size that was last answered: a window that grows one point in a frame adds up.
    let resized = wish.window.is_none_or(|w| (w - area.size()).length() > SAME);
    if resized {
        wish.window = Some(area.size());
    }
    let mut changed = false;
    if resized {
        // The window changed: the wish is stored again, and what the host draws of it is stored below.
        // Also a folded float: it is not drawn, but its stored rect is what it unfolds to.
        let floats: Vec<SectionId> = engine
            .layout()
            .sections
            .iter()
            .filter(|s| stored_of(s).is_some() && s.id.0 != below_view::SECTION_ID)
            .map(|s| s.id.clone())
            .collect();
        let again: Vec<(SectionId, Rect)> = floats
            .iter()
            .filter_map(|id| {
                let (stored, user) = (stored_rect(engine, id)?, Wish::at(&wish.user, id)?);
                (Wish::at(&wish.ours, id).is_some_and(|o| same(o, stored)) && !same(user, stored)).then(|| (id.clone(), user))
            })
            .collect();
        let mut steps = Vec::new();
        for (id, user) in again {
            Wish::put(&mut wish.ours, &id, user);
            steps.push(set(&id, user));
        }
        if !steps.is_empty() {
            engine.apply(steps)?;
            engine.prepare(ctx, area, gap)?;
            changed = true;
        }
    }
    let mut steps = Vec::new();
    for (id, drawn) in drawn_floats(engine) {
        let Some(stored) = stored_rect(engine, &id) else { continue };
        let by_window = Wish::at(&wish.ours, &id).is_some_and(|o| same(o, stored));
        if !by_window {
            // A drop, a move or a resize by the user, or a card that a command put here: what is drawn is the wish.
            Wish::put(&mut wish.user, &id, drawn);
        }
        Wish::put(&mut wish.ours, &id, drawn);
        if !same(stored, drawn) {
            steps.push(set(&id, drawn));
        }
    }
    let live: Vec<SectionId> = engine.layout().sections.iter().filter(|s| stored_of(s).is_some()).map(|s| s.id.clone()).collect();
    wish.user.retain(|(i, _)| live.contains(i));
    wish.ours.retain(|(i, _)| live.contains(i));
    if steps.is_empty() {
        return Ok(changed);
    }
    engine.apply(steps)?;
    Ok(true)
}
