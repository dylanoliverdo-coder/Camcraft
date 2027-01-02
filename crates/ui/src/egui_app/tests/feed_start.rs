//! #4720: the Lead in / Lead out tab of the 2D Contour and the 2D Pocket
//! carries the "Feed starts" row (Auto / Above material / At Z, Auto by
//! default), with the value row of a stated choice; a 3D kind shows no
//! such row. Provenance: our own page law; asserted structurally
//! (labels, the combo's value; no pixels).

// Nested under `pass_start` (#4720): the shared test prelude is two up.
use super::super::*;
use camcraft_app::links::FeedStart;
use camcraft_app::machining3d::Entry3D;
use camcraft_app::operation::{KindInfo, OpType};
use egui::accesskit::Role;

use crate::egui_app::approach_page::{FEED_START_LABEL, FEED_START_MODES, RETRACT_FEED_LABEL};

fn leads_of(ty: OpType) -> Harness<'static, ShellUi> {
    let mut harness = shell_harness();
    let cur = harness.state().state.op_ui.params.clone();
    let kind = KindInfo::ALL.iter().position(|k| k.ty == ty).unwrap_or(usize::MAX);
    harness.state_mut().state.op_ui.params = crate::operations::retype(&cur, kind);
    let leads = crate::egui_app::op_tabs::SECTIONS.iter().position(|s| s.starts_with("Lead"));
    harness.state_mut().state.op_tab = leads.unwrap_or(0);
    harness.run();
    harness
}

fn combos_showing(h: &Harness<'static, ShellUi>, text: &str) -> usize {
    h.query_all_by(|n| n.role() == Role::ComboBox && n.value().as_deref() == Some(text)).count()
}

fn set(h: &mut Harness<'static, ShellUi>, fs: FeedStart) {
    if let Some(l) = h.state_mut().state.op_ui.params.links_mut() {
        l.approach.feed_start = fs;
    }
    h.run();
}

#[test]
fn feed_start_row_shows_on_2d_contour_and_pocket_only() {
    assert_eq!(FEED_START_MODES, ["Auto", "Above material", "At Z"]);
    for ty in [OpType::Contour, OpType::Pocket] {
        let mut h = leads_of(ty);
        assert_eq!(h.query_all_by_label(FEED_START_LABEL).count(), 1, "{ty:?}: the Feed starts row");
        assert!(combos_showing(&h, "Auto") >= 1, "{ty:?}: Auto by default");
        set(&mut h, FeedStart::AboveMaterial(0.0));
        assert!(combos_showing(&h, "Above material") >= 1, "{ty:?}: the stated mode shows");
        assert_eq!(h.query_all_by_label("Height above material").count(), 2, "{ty:?}: Plunge and Feed start rows");
        set(&mut h, FeedStart::AbsoluteZ(1.0));
        assert!(combos_showing(&h, "At Z") >= 1, "{ty:?}: At Z shows");
        assert_eq!(h.query_all_by_label("Z").count(), 1, "{ty:?}: the Z row");
    }
    let h = leads_of(OpType::Pocket3D);
    assert_eq!(h.query_all_by_label(FEED_START_LABEL).count(), 0, "a 3D kind has no Feed starts row");
}

#[test]
fn retract_feed_row_shows_on_2d_pocket_only() {
    let h = leads_of(OpType::Pocket);
    assert_eq!(h.query_all_by_label(RETRACT_FEED_LABEL).count(), 1, "2D Pocket shows Retract feed");
    for ty in [OpType::Contour, OpType::Adaptive2D, OpType::Pocket3D] {
        let h = leads_of(ty);
        assert_eq!(h.query_all_by_label(RETRACT_FEED_LABEL).count(), 0, "{ty:?} has no Retract feed row");
    }
}

/// #10184: with a Ramp and no ramp angle a helix can stand in, and the
/// refusal names the helix radius: the 3D roughs then show that field. A
/// Ramp with its angle set hides it, as before.
#[test]
fn a_3d_ramp_with_no_angle_shows_the_helix_radius() {
    for ty in [OpType::Pocket3D, OpType::MultiAxisRough] {
        let mut h = leads_of(ty);
        for (entry, angle, shown) in [
            (Entry3D::Ramp, 0.0, 1),
            (Entry3D::Ramp, 3.0, 0),
            (Entry3D::Helix, 0.0, 1),
            (Entry3D::Plunge, 0.0, 0),
        ] {
            match &mut h.state_mut().state.op_ui.params {
                OpParams::Pocket3D {
                    entry: e, links, ..
                }
                | OpParams::MultiAxisRough {
                    entry: e, links, ..
                } => {
                    *e = entry;
                    links.approach.ramp_angle = angle;
                }
                _ => panic!("{ty:?}: the draft is another kind"),
            }
            h.run();
            assert_eq!(
                h.query_all_by_label("Helix radius").count(),
                shown,
                "{ty:?} {entry:?} at {angle}"
            );
        }
    }
}
