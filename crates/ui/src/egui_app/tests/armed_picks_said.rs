//! What an ended pick of `armed_picks` leaves behind: no pick in a draft of the
//! page that was left, a true line in the status, and no end by a frame that is
//! drawn twice (#9162).
//! Provenance: our own page law; no vendor material.

use super::*;

/// What the user does, and the line that has to stand after it.
type Said = (&'static str, fn(&mut H), &'static str);

/// How many picks the drafts of the setup page hold.
fn drafted(s: &State) -> usize {
    let axis = s.axis_pick.as_ref().map_or(0, |d| [&d.axes.y, &d.axes.x].into_iter().flatten().map(|a| a.picks.len()).sum());
    axis + s.plane_pick.as_ref().map_or(0, |d| d.picks.len())
        + s.wcs_pick.as_ref().map_or(0, |d| d.picks.len())
        + s.points_pick.as_ref().map_or(0, |d| d.picks.len())
        + usize::from(s.cylinder_pick.as_ref().is_some_and(|d| d.pick.is_some()))
        + usize::from(s.origin_pick.as_ref().is_some_and(|d| d.pick.is_some()))
}

/// The same for the picks of the setup page: such a click adds nothing to the
/// draft of the page that was left. On its page it does.
#[test]
fn a_click_right_after_the_page_was_left_adds_nothing_to_its_draft() {
    let settings = UiTarget::SetupNode("Setup1".into(), crate::state::SetupPage::Settings);
    let (face, edge, corner) = ([30.0, 30.0, 30.0], [60.0, 30.0, 30.0], [60.0, 60.0, 30.0]);
    let picks = [
        (Collector::Axis, &settings, edge),
        (Collector::Plane, &settings, face),
        (Collector::Points, &settings, corner),
        (Collector::Origin, &settings, corner),
        (Collector::Wcs, &UiTarget::Wcs, face),
    ];
    for (pick, page, at) in picks {
        for left in [false, true] {
            let mut h = job();
            let s = st(&mut h);
            s.hidden_paths.push("Contour1".into());
            s.pending.push_back(CommandKind::FrameAll);
            open(&mut h, page.clone());
            let s = st(&mut h);
            pick.arm_as_its_button(s);
            if left {
                crate::actions::target(s, UiTarget::Stock);
            }
            let at = px(s, at);
            interact::pick_at(s, at, Mods::default());
            assert_eq!(drafted(s), usize::from(!left), "{pick:?}, left {left}: {}", s.status);
        }
    }
}

/// The line that says that a pick ended does not wipe a line of the same frame,
/// and it gives the reason that is true.
#[test]
fn the_line_of_an_ended_pick_wipes_no_other_line_and_gives_its_reason() {
    let acts: [Said; 5] = [
        ("a refusal", |h| {
            crate::actions::target(st(h), UiTarget::Stock);
            st(h).refuse(crate::state::ErrorScope::Setup, "stock not set: probe".into());
        }, "stock not set: probe"),
        ("a delete", |h| {
            crate::actions::target(st(h), UiTarget::Stock);
            st(h).pending.push_back(CommandKind::DeleteByName("Contour2".into()));
        }, "deleted Contour2"),
        ("another setup, said", |h| st(h).pending.push_back(CommandKind::ActivateSetup(Some("Setup2".into()))), "setup Setup2 active"),
        ("another setup, not said", |h| {
            let s = st(h);
            s.history.execute(&s.world, camcraft_app::commands::ActivateSetup::new(&s.world, Some("Setup2")).expect("Setup2"));
            s.doc_version += 1;
        }, "The pick of the work zero ended: another setup is active now."),
        ("the page left", |h| crate::actions::target(st(h), UiTarget::Stock), GONE),
    ];
    for (what, act, want) in acts {
        let mut h = job();
        arm_zero(&mut h, true);
        act(&mut h);
        h.run_steps(4);
        assert!(!zero_armed(&h), "{what}");
        assert_eq!(h.state().state.status.to_string(), want, "{what}");
    }
}

/// The control of one pick keeps no other pick alive.
#[test]
fn a_pick_lives_by_its_own_control() {
    for drawn in [Collector::Axis, Collector::Plane] {
        let mut s = State::new();
        crate::actions::target(&mut s, UiTarget::SetupNode("Setup1".into(), crate::state::SetupPage::Settings));
        Collector::Axis.arm_as_its_button(&mut s);
        let mut h = Harness::builder().build_ui_state(
            move |ui: &mut egui::Ui, s: &mut State| {
                crate::pick_home::drawn(ui, drawn);
                crate::pick_home::end_undrawn(ui.ctx(), s);
            },
            s,
        );
        h.run_steps(3);
        assert_eq!(Collector::Axis.armed(h.state()), drawn == Collector::Axis, "{}", h.state().status);
    }
}

/// A frame that egui draws twice (`request_discard`) ends no wanted pick, and a
/// left page still ends it.
#[test]
fn a_frame_of_two_passes_ends_no_wanted_pick() {
    for every_frame in [false, true] {
        let twice = std::rc::Rc::new(std::cell::Cell::new(false));
        let ask = twice.clone();
        let mut h: H = Harness::builder().with_size(Vec2::new(1280.0, 720.0)).build_ui_state(
            move |ui: &mut egui::Ui, sh: &mut ShellUi| {
                if ask.get() && ui.ctx().current_pass_index() == 0 {
                    ask.set(every_frame);
                    ui.ctx().request_discard("a test");
                }
                frame(ui, sh);
            },
            ShellUi::seeded(),
        );
        h.run_steps(3);
        arm_zero(&mut h, true);
        let passes = |h: &H| h.ctx.cumulative_pass_nr() - h.ctx.cumulative_frame_nr();
        let before = passes(&h);
        twice.set(true);
        h.run_steps(5);
        assert!(passes(&h) > before, "a frame had two passes");
        assert!(zero_armed(&h), "every frame {every_frame}: {}", h.state().state.status);
        open(&mut h, UiTarget::Stock);
        assert!(!zero_armed(&h), "every frame {every_frame}");
    }
}
