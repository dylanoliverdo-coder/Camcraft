//! What the user works on: the marked row of the Browser, the page that Properties
//! shows with its editor, and what Delete and the menus act on. They are one thing, so
//! one step sets them ([`State::show`] for the user, [`State::land_on`] for a command
//! that opens the page of what it made), and each change of the document brings them in
//! step again ([`State::follow_subject`]). The page and the picks are private to the
//! window's build: no other file can set one of them alone.
//!
//! A click on a body in the view is the one exception, as before: it picks the body as
//! geometry for the page that is open, so it changes the pick and leaves the page.
//! Provenance: our own view-state law; no vendor material.

use camcraft_app::selection::Selection;
use camcraft_app::{model, program_entry, setup};

use super::thing::{Kind, Thing};
use super::{CommandKind, LayoutRequest, Panel, SetupPage, State, UiTarget};

/// A page to open, with what it belongs to.
#[derive(Clone)]
struct Subject {
    target: UiTarget,
    /// The setup that becomes active first (`""`: none).
    setup: String,
    /// The picked thing when it is not the page's own: a profile, a program entry.
    pick: Option<String>,
}

/// What the subject was in step with: the page, the setup of a stock or a work zero,
/// whether the page was in the document, the thing of the page, and the pick.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seen {
    target: Option<UiTarget>,
    seat: Option<String>,
    there: bool,
    own: Option<Thing>,
    picked: Option<Thing>,
    /// The newest step of the document.
    top: Option<u64>,
    /// The thing of the page is not there: how it comes.
    lost: Lost,
}

/// How the thing of a page comes: it is there, a queued command makes it, or it comes
/// back when the document stands at the step again where it was seen last (`None`: before
/// the first step). An agent can do several steps between two looks, so the step that took
/// it away is not known; at any other step a thing with its name is another one.
#[derive(Clone, Debug, Default, PartialEq)]
enum Lost {
    #[default]
    No,
    Made,
    At(Option<u64>),
}

/// The subject as it stood, for a step that is rolled back.
pub(crate) struct Kept(UiTarget, Selection, Seen);

impl State {
    /// The target of the page, also while it is not in the document
    /// ([`State::pane_target`] has the page that is drawn).
    #[must_use]
    pub fn target(&self) -> &UiTarget {
        &self.ui_target
    }

    /// The picked entities.
    #[must_use]
    pub fn selection(&self) -> &Selection {
        &self.selection
    }

    /// The user goes to `target`: its page opens, its row is marked, and Delete acts on
    /// its thing (for the page of a setup, its tools or its fixtures: on nothing).
    pub fn show(&mut self, target: UiTarget) {
        // The folder of a pattern has no page of its own, as an entry.
        if let UiTarget::Operation(n) = &target && self.thing(n).is_some_and(|t| t.kind == Kind::Folder) {
            return self.show_entry(&n.clone());
        }
        self.show_subject(Subject { target, setup: String::new(), pick: None });
    }

    /// [`Self::show`] of a page that edits the setup `setup`, which becomes active first.
    pub(crate) fn show_in(&mut self, setup: &str, target: UiTarget) {
        self.show_subject(Subject { target, setup: setup.to_owned(), pick: None });
    }

    /// The profile `name` on the stock of `setup`: the Stock page has its place.
    pub(crate) fn show_profile(&mut self, setup: &str, name: &str) {
        self.show_subject(Subject { target: UiTarget::Stock, setup: setup.to_owned(), pick: Some(name.to_owned()) });
    }

    /// The program entry `name`: it has no page of its own, so the page is the one of its
    /// setup. A look: no setup becomes active.
    pub(crate) fn show_entry(&mut self, name: &str) {
        let of = model::find_by_name(&self.world, name).and_then(|e| program_entry::effective_setup(&self.world, &e)).unwrap_or_default();
        self.show_subject(Subject { target: UiTarget::SetupNode(of, SetupPage::Settings), setup: String::new(), pick: Some(name.to_owned()) });
    }

    fn show_subject(&mut self, to: Subject) {
        // Two clicks can come in one frame: the setup that will be active counts.
        let waits = self.pending.iter().rev().find_map(|c| if let CommandKind::ActivateSetup(s) = c { Some(s.clone()) } else { None });
        let active = waits.unwrap_or_else(|| setup::active(&self.world));
        let first = Some(&to.setup).filter(|s| !s.is_empty() && active.as_ref() != Some(*s)).cloned();
        // Leaving the page by a click, a key or a screen reader while a number is
        // typed: the field ends first, so that the page applies it as it leaves.
        if first.is_some() || self.pane_target() != to.target {
            let again = to.clone();
            if self.hold_for_typing(move |s| s.show_subject(again)) {
                return;
            }
        }
        // A browser retarget changes the geometric subject. A held preview
        // belongs to its press-time target, so it never follows the new row.
        crate::move_drag::cancel(self);
        crate::turn_drag::cancel(self);
        // #6571: the Post node opens the Post process window.
        if self.post_node_opens_window(&to.target) || self.machine_node_opens_window(&to.target) {
            return;
        }
        if let UiTarget::Tool(name) = &to.target {
            // #3892: the empty name is the tool library: every door opens its window.
            if name.is_empty() {
                self.open_tool_library();
                return;
            }
            if self.tool_shape_editor.is_some() {
                self.close_tool_shape_editor();
            }
        }
        if matches!(&to.target, UiTarget::Tool(_) | UiTarget::ModelGroup(_)) {
            self.layout_request = Some(LayoutRequest::Show(Panel::Properties));
        }
        let seat = if to.setup.is_empty() { active } else { Some(to.setup) };
        // The undo of a click in the view is over with the page that it was made for.
        self.selection_undo = None;
        self.pending.extend(first.map(|s| CommandKind::ActivateSetup(Some(s))));
        self.put(to.target, to.pick, seat);
    }

    /// A command opens the page of what it made or brought back, or the page of nothing.
    pub(crate) fn land_on(&mut self, target: UiTarget) {
        let seat = setup::active(&self.world);
        self.put(target, None, seat);
    }

    /// The page of the operation `name`, which a queued command makes first.
    /// It is picked when it is there (`follow_subject`).
    pub(crate) fn show_when_made(&mut self, name: String) {
        self.land_on(UiTarget::Operation(name));
    }

    /// Another document is in the window: nothing of the old one is open or picked.
    pub(crate) fn forget_subject(&mut self) {
        self.selection.clear();
        self.selection_undo = None; // #6894: ids do not cross worlds
        self.land_on(UiTarget::None);
    }

    /// The tool of the open page has a new name.
    pub(crate) fn follow_tool_name(&mut self, new: String) {
        self.ui_target = UiTarget::Tool(new);
        self.subject_seen.target = Some(self.ui_target.clone());
    }

    pub(crate) fn keep_subject(&self) -> Kept {
        Kept(self.ui_target.clone(), self.selection.clone(), self.subject_seen.clone())
    }

    pub(crate) fn put_subject_back(&mut self, was: Kept) {
        (self.ui_target, self.selection, self.subject_seen) = (was.0, was.1, was.2);
        self.selection_version = self.selection_version.wrapping_add(1);
    }

    /// The one step: the page and its thing.
    fn put(&mut self, target: UiTarget, pick: Option<String>, seat: Option<String>) {
        // The Fixtures page marks a picked model as a fixture: that pick, and its mark
        // in the Browser, stay.
        let stays = matches!(target, UiTarget::SetupNode(_, SetupPage::Fixtures)) && self.a_body_is_picked();
        let own = pick.or_else(|| self.own_thing(&target, seat.as_deref()));
        self.settle_queue(if stays { None } else { own.as_deref() });
        self.setup_groups.go();
        self.ui_target = target;
        if !stays {
            self.pick_own(own.as_deref());
        }
        self.subject_seen = self.look(seat);
        // A door can open the page of an operation that the queue makes first.
        if let UiTarget::Operation(n) = &self.ui_target
            && self.pending.iter().any(|c| matches!(c, CommandKind::CreateOperation { name, .. } if name == n))
        {
            self.subject_seen.lost = Lost::Made;
        }
    }

    /// A Delete that waits in the queue is for what is picked now, and a click in the view
    /// that waits was before this one: a key and a click can come in one frame.
    fn settle_queue(&mut self, own: Option<&str>) {
        for command in std::mem::take(&mut self.pending) {
            match command.act() {
                CommandKind::DeleteSelected if matches!(command, CommandKind::DeleteSelected) => self.queue_delete_of_picks(),
                CommandKind::Select(_) => self.queue(CommandKind::Select(own.map(str::to_owned))),
                _ => self.pending.push_back(command),
            }
        }
    }

    fn pick_own(&mut self, name: Option<&str>) {
        let name = name.filter(|n| model::find_by_name(&self.world, n).is_some());
        if self.selected_names() != name.as_slice() {
            self.select(name);
        }
    }

    /// The thing of a page, by its name; also one that is not in the document yet.
    fn own_thing(&self, target: &UiTarget, seat: Option<&str>) -> Option<String> {
        match target {
            UiTarget::Operation(n) | UiTarget::Model(n) | UiTarget::ModelGroup(n) => Some(n.clone()),
            UiTarget::Stock => Some(setup::stock_entity_name(&self.world, seat)),
            UiTarget::Wcs => Some(setup::wcs_entity_name(&self.world, seat)),
            UiTarget::None | UiTarget::Tool(_) | UiTarget::SetupNode(..) => None,
        }
    }

    fn look(&self, seat: Option<String>) -> Seen {
        let seat = seat.filter(|_| matches!(self.ui_target, UiTarget::Stock | UiTarget::Wcs));
        // A name can be on a thing of another kind.
        let own = self.own_thing(&self.ui_target, seat.as_deref()).and_then(|n| self.thing(&n)).filter(|t| fits(&self.ui_target, t.kind));
        Seen {
            target: Some(self.ui_target.clone()),
            there: self.ui_target.resolves_in(&self.world),
            own,
            seat,
            picked: self.selection.first_name(&self.world).and_then(|n| self.thing(&n)),
            top: self.history.top_id(),
            lost: Lost::No,
        }
    }

    /// The document changed, by whatever door (undo, redo, the radio, a new setup, an
    /// agent). The Stock and the Work zero page are of the active setup, so the pick goes
    /// to its stock or zero. The thing of a page comes back with its own step only; a new
    /// thing with its name is another thing.
    pub(crate) fn follow_subject(&mut self) {
        let mut now = self.look(setup::active(&self.world));
        now.lost = self.subject_seen.lost.clone();
        if now.lost == Lost::Made && now.own.is_none() && self.pending.is_empty() {
            now.lost = Lost::No; // it was refused
        }
        if now == self.subject_seen {
            return;
        }
        let was = self.subject_seen.clone();
        if now.target != was.target {
            now.lost = Lost::No;
            self.subject_seen = now;
            return;
        }
        let of_a_name = matches!(self.ui_target, UiTarget::Operation(_) | UiTarget::Model(_) | UiTarget::ModelGroup(_));
        // The thing that the page is of now is not the one that it was of.
        let came = now.own.is_some() && was.own.as_ref().map(|t| t.name_and_id()) != now.own.as_ref().map(|t| t.name_and_id());
        let mine = match (&was.own, &was.lost) {
            // Replaced between two looks by one step, or gone and back. An agent can take a
            // thing away and make another one with its name before the next look.
            (Some(_), _) => {
                let ids = self.history.done_entry_ids();
                match was.top.map(|top| ids.iter().position(|id| *id == top)) {
                    Some(Some(at)) => ids.len() - at <= 2,
                    Some(None) => now.top < was.top,
                    None => ids.len() <= 1,
                }
            }
            (None, Lost::Made) => true,
            (None, Lost::At(top)) => now.top == *top,
            (None, Lost::No) => false,
        };
        if of_a_name && came && !mine {
            return self.land_on(UiTarget::None);
        }
        if now.own.is_some() {
            now.lost = Lost::No;
        } else if was.own.is_some() {
            now.lost = Lost::At(was.top);
        }
        self.subject_seen = now.clone();
        // The operation of the page is gone while another one is picked: that one is the
        // page now (`pane_target`), and it stays when the first comes back. (A tool that
        // is gone can have a new name.)
        if was.there && !now.there && matches!(self.ui_target, UiTarget::Operation(_)) && let Some(op) = self.selected_operation() {
            return self.land_on(UiTarget::Operation(op));
        }
        let moved = now.seat != was.seat;
        // A profile on the Stock page is deleted: the stock was not picked, so its row is not
        // the marked one, and a second Delete takes nothing. The page is of the setup now.
        // Any other pick that goes, goes alone.
        let profile = was.picked.as_ref().is_some_and(|t| t.kind == Kind::Profile && self.name_of_thing(t).is_none());
        if self.ui_target == UiTarget::Stock && !moved && now.picked.is_none() && profile {
            let page = UiTarget::SetupNode(now.seat.unwrap_or_default(), SetupPage::Settings);
            return self.land_on(page);
        }
        if !(moved || came) || self.a_body_is_picked() || (!moved && self.an_entry_is_picked()) {
            return;
        }
        let own = now.own.map(|t| t.name);
        self.pick_own(own.as_deref());
    }

    fn picked_is(&self, is: impl Fn(&camcraft_app::world::World, &camcraft_app::world::Entity) -> bool) -> bool {
        let names = self.selected_names();
        !names.is_empty() && names.iter().all(|n| model::find_by_name(&self.world, n).is_some_and(|e| is(&self.world, &e)))
    }

    fn a_body_is_picked(&self) -> bool {
        self.picked_is(model::is_model)
    }

    fn an_entry_is_picked(&self) -> bool {
        self.picked_is(program_entry::is_entry)
    }

    /// The picked thing that has its row under `setup` (`None`: the unnamed one), in the
    /// words of that row: a folded setup says what Delete takes.
    pub(crate) fn picked_inside(&self, setup: Option<&str>) -> Option<String> {
        let w = &self.world;
        let picked = self.selection.first_name(w).and_then(|n| self.thing(&n))?;
        let e = model::find_by_name(w, &picked.name)?;
        let here = match picked.kind {
            Kind::Operation | Kind::Entry | Kind::Folder => setup.is_none() || program_entry::effective_setup(w, &e).as_deref() == setup,
            Kind::Stock => picked.name == setup::stock_entity_name(w, setup),
            Kind::Zero => picked.name == setup::wcs_entity_name(w, setup),
            Kind::Body => camcraft_app::fixture::tagged(w, setup).iter().any(|(n, _)| *n == picked.name),
            Kind::Profile | Kind::Group | Kind::Tool | Kind::Other => false,
        };
        here.then(|| match picked.kind {
            Kind::Stock => "Stock".to_owned(),
            Kind::Zero => "Work zero".to_owned(),
            Kind::Operation | Kind::Folder => model::operation_label(w, &picked.name, &e),
            _ => picked.name,
        })
    }

    /// Whether the row of a page has the mark: only while nothing else than its own
    /// thing `own` is picked, as the marked row is the one that Delete acts on.
    pub(crate) fn page_row_marked(&self, own: Option<&str>) -> bool {
        let picked = self.selected_names();
        picked.is_empty() || own.is_some_and(|own| picked == [own])
    }
}

/// Whether a thing of this kind has the page `target`.
fn fits(target: &UiTarget, kind: Kind) -> bool {
    match target {
        UiTarget::Operation(_) => kind == Kind::Operation,
        UiTarget::Model(_) => kind == Kind::Body,
        UiTarget::ModelGroup(_) => kind == Kind::Group,
        UiTarget::Stock => kind == Kind::Stock,
        UiTarget::Wcs => kind == Kind::Zero,
        UiTarget::None | UiTarget::Tool(_) | UiTarget::SetupNode(..) => false,
    }
}

#[cfg(test)]
#[path = "state_target_tests.rs"]
mod target_tests;
