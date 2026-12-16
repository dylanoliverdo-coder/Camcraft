//! #2501: the document's post section of the setup pages (the post picker, its options and the post offer banner), moved verbatim out of `pages` at the 400-line law; our own port, specced from imgui setup.rs (our code), no HSMWorks material involved.

use super::*;

/// The AccessKit name of the post picker's Refresh button (#2380).
pub(in crate::egui_app) const REFRESH_POSTS: &str = "Refresh post list";

/// The document's post script (M3.3 A/B): setup furniture, read live
/// off the world singleton like the machine section above. The label
/// is exactly what the post resolves - one truth, so a pane can never
/// advertise a script the gate did not run. The combo offers the five
/// shipped posts BY NAME (an index would silently re-point the
/// document when the registry grows or reorders); loading a `.cps` of
/// your own and returning to the default are commands too - undo puts
/// the previous post back.
pub(in crate::egui_app) fn post_section(ui: &mut Ui, state: &mut State) {
    let current = posting::post_of(&state.world);
    ui.label("Post");
    super::super::issues_card::separation_reason::post_row(ui, state);
    // #902: the unit the program is written in - the document's own.
    super::super::post_options::units_row(ui, state, "Program units");
    post_offer_banner(ui, state);
    // #2380: the folder as last scanned - a removed file has no entry,
    // an added `.cps` has one (loaded as a file, like "Load post").
    let scan = super::super::post_pick::scan();
    // Keep the actions reachable when a selected file uses most of the row.
    ui.horizontal_wrapped(|ui| {
        // The registry by name; the combo OFFERS only the dialects
        // that serve the mounted machine's kind (M13.5: a lathe lists
        // its turning post, a mill-turn lists both), while the
        // selected text still names whatever the document chose.
        let kind = camcraft_app::machine::kind_of(&state.world);
        let super::super::post_pick::PostChoice { names, sel, file_sel, text } = super::super::post_pick::choose(&current, &scan);
        let mut pick: Option<String> = None;
        let mut pick_file: Option<std::path::PathBuf> = None;
        let r = egui::ComboBox::from_id_salt("post_registry")
            .truncate()
            .selected_text(text.as_str())
            .show_ui(ui, |ui| {
                for (i, n) in names.iter().enumerate() {
                    if !posting::post_serves(n, kind) && sel != Some(i) {
                        continue;
                    }
                    if ui.selectable_label(sel == Some(i), *n).clicked() {
                        pick = Some((*n).to_owned());
                    }
                }
                for (n, p) in &scan.extra {
                    if ui.selectable_label(file_sel.is_some_and(|(_, q)| q == p), n).clicked() {
                        pick_file = Some(p.clone());
                    }
                }
            });
        // #1119: the "Post" caption above names the combo.
        let _ = super::super::fields::named(r.response.on_hover_text(text.as_str()), "Post");
        let refresh = ui.button("Refresh").on_hover_text("Read the post folder again");
        if super::super::fields::named(refresh, REFRESH_POSTS).clicked() {
            posting::rescan();
        }
        if let Some(name) = pick {
            state.pending.push_back(CommandKind::SelectPostNamed(name));
        }
        if let Some(p) = pick_file {
            state.pending.push_back(CommandKind::SelectPostFile(p));
        }
        if crate::browser_files::button(ui, state.browser_refusal_of(&CommandKind::SelectPostDialog), "Load post (.cps)", "") {
            state.pending.push_back(CommandKind::SelectPostDialog);
        }
        if matches!(current, PostRef::File(_)) && ui.button("Built-in").clicked() {
            state.pending.push_back(CommandKind::SelectPostBuiltin);
        }
    });
    if let Some(why) = &scan.problem {
        let msg = super::super::post_pick::folder_problem(why);
        super::super::error_text::error_text(ui, super::super::colorvision::text_inks(ui, &state.world).error, &msg);
    }
    // #110: post the program straight through - every operation keeps
    // its stop or trip home, the post leaves them all out. A command.
    let skip = posting::post_options(&state.world).skip_stops;
    let mut want = skip;
    ui.checkbox(&mut want, "Skip pauses and homes").on_hover_text(
        "post without any operation's optional stop, program stop or trip home - the operations keep their choices",
    );
    if want != skip {
        state.pending.push_back(CommandKind::SetSkipStops(want));
    }
    // #111: one combined program, or one standalone file per operation
    // (a folder at post time). A command, like the switch above.
    let per_op = posting::post_options(&state.world).per_op;
    let mut pick = per_op;
    ui.horizontal(|ui| {
        let lab = ui.label("Output");
        let r = egui::ComboBox::from_id_salt("post_output")
            .selected_text(if per_op { "One file per operation" } else { "One program" })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut pick, false, "One program");
                ui.selectable_value(&mut pick, true, "One file per operation");
            })
            .response
            .on_hover_text("one file per operation writes each operation as its own standalone program into a folder, so it can be rerun on its own");
        // #1119: the row's label is the combo's accessible name.
        let _ = r.labelled_by(lab.id);
    });
    if pick != per_op {
        state.pending.push_back(CommandKind::SetPerOpOutput(pick));
    }
    super::super::post_options::explain_switch(ui, state);
    // #258: the program's number and comment, each one undoable command.
    super::super::program_info::program_rows(ui, state);
    super::super::post_options::threading_picker(ui, state);
    super::super::post_options::smoothing_switch(ui, state);
    super::super::post_options::end_units_picker(ui, state);
    super::super::post_options::between_setups_picker(ui, state);
    super::super::post_options::wcs_rotation_picker(ui, state);
}

/// The post offer (M13.5 B): when the mounted machine's kind is not
/// served by the document's registry post, one warning line names
/// what the current post serves and the registry's default for the
/// mount, with the switch a button away - the SAME `SelectPost`
/// command the combo queues, so undo puts the previous post back.
/// Never a switch on the mount itself: the banner offers, the user
/// chooses. The law (`posting::post_offer`) lives in app; this only
/// draws it.
fn post_offer_banner(ui: &mut Ui, state: &mut State) {
    let Some(offer) = posting::post_offer(&state.world) else {
        return;
    };
    let Some(name) = posting::post_name(&offer.post).map(str::to_owned) else {
        return;
    };
    // #2374: the machine's own post, or the post for the mount's kind.
    let line = match offer.why {
        posting::OfferWhy::Machine => format!("the machine names {name} as its post; switch to it?"),
        posting::OfferWhy::Kind(serves) => format!("the current post serves a {serves}; switch to {name}?"),
    };
    let ink = super::super::colorvision::text_inks(ui, &state.world).warn;
    super::super::layout::status_banner(ui, "post_offer", &line, ink, &[]);
    if ui.button("Switch post").clicked() {
        state.pending.push_back(match offer.post {
            PostRef::Builtin => CommandKind::SelectPostBuiltin,
            PostRef::Named(n) => CommandKind::SelectPostNamed(n),
            // A file post is never the registry's default (post_offer
            // only ever names one), so there is nothing to queue.
            PostRef::File(_) => return,
        });
    }
}
