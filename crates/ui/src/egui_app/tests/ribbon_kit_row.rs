//! #5889 P1: the ribbon's buttons in the SolidCraft kit's ribbon row. The
//! 800-point switch between the labelled row and the icon-only row (decided
//! by the UI owner on 2026-12-06), the reach of every command at every
//! size (#5493's acceptance: directly, through its group's menu or "»"),
//! one label size, and the PNG bridge's empty kit icon.
//! Gate map: covers ui::egui_app::panes::ribbon_row, ui::egui_app::panes::ribbon_strip, ui::egui_app::panes::section_drop.
//! Provenance: our own structural tests over our own egui ribbon; no HSMWorks material.

use camcraft_app::machine::Kind;
use egui::accesskit::Role;
use egui::{Rect, Shape, TextureId};
use egui_kittest::kittest::NodeT;
use solidcraft_ui_kit::ribbon as kit;

use crate::ribbon_tabs::{WorkTab, tabs_for};

use super::panes::Cmd;
use super::*;

#[path = "ribbon_kit_row/menus.rs"]
mod menus;
mod regenerate;

/// The row the last frame drew.
pub(super) fn drawn(h: &Harness<'static, ShellUi>) -> panes::RowDrawn {
    h.ctx
        .data(|d| d.get_temp::<panes::RowDrawn>(egui::Id::unique(panes::DRAWN_KEY)))
        .expect("the ribbon drew its row")
}

/// The rows of the group menu the last frame drew.
pub(super) fn drop_rows(h: &Harness<'static, ShellUi>) -> Vec<(Cmd, Rect)> {
    h.ctx
        .data(|d| d.get_temp::<Vec<(Cmd, Rect)>>(egui::Id::unique(panes::DROP_KEY)))
        .expect("a group menu is open")
}

/// A shell `w` x `h` points on `kind`'s `tab`.
fn shell_on(w: f32, h: f32, kind: Kind, tab: WorkTab) -> Harness<'static, ShellUi> {
    let mut hs = Harness::builder().with_size(Vec2::new(w, h)).build_ui_state(frame, ShellUi::seeded());
    hs.run();
    if kind != Kind::Mill {
        crate::machine_modes::set_machine_mode(&mut hs.state_mut().state, kind);
        // #5489: the seed has operations, so the switch asks first.
        crate::machine_modes::resolve_machine_mode(&mut hs.state_mut().state, true);
        hs.run_steps(3);
    }
    panes::select_tab(&mut hs.state_mut().state, tab);
    hs.run_steps(2);
    hs
}

/// Every text shape of the last frame: text, top-left, font size.
fn texts(h: &Harness<'static, ShellUi>) -> Vec<(String, egui::Pos2, f32)> {
    fn walk(shape: &Shape, out: &mut Vec<(String, egui::Pos2, f32)>) {
        match shape {
            Shape::Text(t) => {
                let size = t.galley.job.sections.first().map_or(0.0, |s| s.format.font_id.size);
                out.push((t.galley.text().to_owned(), t.pos, size));
            }
            Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for s in &h.output().shapes {
        walk(&s.shape, &mut out);
    }
    out
}

/// The commands of `row` that are reachable: drawn as a button, in the
/// menu of a group whose label is drawn, or in the » menu.
fn unreachable(h: &Harness<'static, ShellUi>, row: &panes::RowDrawn) -> Vec<Cmd> {
    let more = h.query_all_by_role_and_label(Role::Button, "\u{bb}").count() > 0;
    row.groups
        .iter()
        .flat_map(|g| g.cmds.iter().map(move |c| (g, *c)))
        .filter(|(g, c)| {
            let button = row.cells.iter().any(|cell| cell.cmd == *c);
            let menu = g.label.is_some();
            let in_more = g.rect.is_none() && row.more && more;
            !(button || menu || in_more)
        })
        .map(|(_, c)| c)
        .collect()
}

#[test]
fn every_ribbon_command_is_reachable_at_every_size() {
    // #5493's acceptance at 1024 x 640, and the plan's 1920, 1366 and 600.
    for (w, h) in [(1024.0, 640.0), (1920.0, 1080.0), (1366.0, 768.0), (600.0, 640.0)] {
        for kind in [Kind::Mill, Kind::Lathe, Kind::MillTurn] {
            let mut hs = shell_on(w, h, kind, WorkTab::Setup);
            for tab in tabs_for(kind) {
                panes::select_tab(&mut hs.state_mut().state, tab);
                hs.run_steps(2);
                let row = drawn(&hs);
                let plan = panes::tab_plan(tab, kind, &camcraft_app::ribbon::pinned_of(&hs.state().state.world));
                let want: Vec<Cmd> = plan.iter().flat_map(|g| g.cells.iter().copied()).collect();
                let have: Vec<Cmd> = row.groups.iter().flat_map(|g| g.cmds.iter().copied()).collect();
                assert_eq!(have, want, "{kind:?} {tab:?} at {w}x{h}: the row holds the plan");
                let lost = unreachable(&hs, &row);
                assert!(lost.is_empty(), "{kind:?} {tab:?} at {w}x{h}: unreachable {lost:?}");
                for g in &row.groups {
                    assert!(g.shown <= g.cmds.len(), "{kind:?} {tab:?}: {} shows more than it has", g.title);
                }
            }
        }
    }
}

#[test]
fn at_1366_by_768_no_2d_group_is_in_the_more_menu() {
    let h = shell_on(1366.0, 768.0, Kind::Mill, WorkTab::Ops(camcraft_app::operation::Section::Mill2D));
    let row = drawn(&h);
    assert!(!row.labels, "1366 x 768 is the compact row");
    assert!(!row.more, "no group in the » menu");
    assert!(row.groups.iter().all(|g| g.label.is_some()), "every group stands on the row");
}

#[test]
fn the_800_point_switch_labels_the_row_or_not() {
    use camcraft_app::operation::Section;
    // The harness frame margin (16) is inside the window, as in the shell:
    // 815 and 816 are where the shell sees 799 and 800 (the live edge).
    let cases = [(1920.0, 1080.0, true), (1366.0, 768.0, false), (1024.0, 640.0, false), (1366.0, 815.0, false), (1366.0, 816.0, true)];
    for (w, h, labelled) in cases {
        for tab in [WorkTab::Setup, WorkTab::Ops(Section::Mill2D)] {
            let hs = shell_on(w, h, Kind::Mill, tab);
            let row = drawn(&hs);
            assert_eq!(row.labels, labelled, "{w}x{h} {tab:?}");
            let pal = theme::current();
            let card = panes::ribbon_panel_h(&pal, h - 16.0) - 2.0 * panes::RIBBON_GAP_Y;
            assert!((card - if labelled { 116.0 } else { 92.0 }).abs() < 0.01, "{w}x{h}: card {card}");
            let button_h = if labelled { kit::BUTTON_HEIGHT } else { kit::ICON_BUTTON_HEIGHT };
            let painted = texts(&hs);
            assert!(!row.cells.is_empty(), "{w}x{h} {tab:?}: buttons drawn");
            for cell in &row.cells {
                assert!((cell.rect.height() - button_h).abs() < 0.5, "{:?}: height {}", cell.cmd, cell.rect.height());
                // A label may wrap or end in an ellipsis: any text in the button.
                let label = panes::text_of(cell.cmd);
                let shown = painted.iter().any(|(t, p, _)| !t.is_empty() && cell.rect.contains(*p));
                assert_eq!(shown, labelled, "{w}x{h}: the label of {label} painted: {shown}");
                // Every button keeps its name and its tip (the compact row's
                // only words).
                let node = hs
                    .query_all_by_role(Role::Button)
                    .find(|n| (n.rect().center() - cell.rect.center()).length() < 1.0)
                    .unwrap_or_else(|| panic!("{label}: no AccessKit button at {:?}", cell.rect));
                assert!(node.accesskit_node().label().is_some_and(|l| !l.is_empty()), "{label}: a name");
                assert!(node.accesskit_node().description().is_some_and(|d| !d.is_empty()), "{label}: a tip");
            }
        }
    }
}

#[test]
fn every_ribbon_label_has_one_font_size() {
    // Labelled at 1920 x 1080, and a 1024-point window tall enough for
    // labels (the one size of #5493: a label never shrinks, it wraps).
    for w in [1920.0, 1024.0] {
        for tab in [WorkTab::Setup, WorkTab::Ops(camcraft_app::operation::Section::Mill2D)] {
            let hs = shell_on(w, 1080.0, Kind::Mill, tab);
            let row = drawn(&hs);
            assert!(row.labels);
            let sizes: Vec<f32> = texts(&hs)
                .into_iter()
                .filter(|(_, p, _)| row.cells.iter().any(|c| c.rect.contains(*p)))
                .map(|(_, _, s)| s)
                .collect();
            assert!(!sizes.is_empty(), "{w} {tab:?}: labels painted");
            let first = sizes[0];
            assert!(sizes.iter().all(|s| (s - first).abs() < 0.01), "{w} {tab:?}: label sizes {sizes:?}");
        }
    }
}

#[test]
fn every_admitted_kind_has_one_home_on_its_tabs() {
    // The reach law (M6.2) on the tabs: every kind the machine runs is in
    // exactly one group of its tabs (its section's Create group; its menu
    // lists it whether or not it is drawn), and a kind it cannot run in none.
    for machine in [Kind::Mill, Kind::Lathe, Kind::MillTurn] {
        let cells: Vec<Cmd> = tabs_for(machine)
            .into_iter()
            .flat_map(|t| panes::tab_plan(t, machine, &[]))
            .flat_map(|g| g.cells)
            .collect();
        for (i, k) in camcraft_app::operation::KindInfo::ALL.iter().enumerate() {
            let homes = cells.iter().filter(|c| **c == Cmd::Create(i)).count();
            assert_eq!(homes, usize::from(k.admits(machine)), "kind {i} ({}) on a {}", k.label, machine.word());
        }
    }
}

/// The textured meshes (not the font atlas) that the frame painted in `inside`.
fn icon_meshes<S>(h: &Harness<'_, S>, inside: Rect) -> usize {
    fn walk(shape: &Shape, inside: Rect, n: &mut usize) {
        match shape {
            Shape::Vec(v) => v.iter().for_each(|s| walk(s, inside, n)),
            Shape::Mesh(m) if m.texture_id != TextureId::default() && inside.intersects(m.calc_bounds()) => *n += 1,
            _ => {}
        }
    }
    let mut n = 0;
    for c in &h.output().shapes {
        walk(&c.shape, inside, &mut n);
    }
    n
}

#[test]
fn an_empty_kit_icon_paints_nothing_and_a_compact_row_no_label() {
    // The P1 bridge passes "" to the kit: CamCraft's kit set has no
    // placeholder master, so the kit paints no icon (the PNG takes its place).
    crate::egui_app::layout::ensure_kit_icons();
    let r = solidcraft_ui_kit::icons::resolve("");
    assert!(r.placeholder, "an empty name is the placeholder");
    assert!(solidcraft_ui_kit::icons::doc_for(r.master, 26).is_none(), "our set has no placeholder master");
    for labels in [false, true] {
        let seen = std::sync::Arc::new(std::sync::Mutex::new(Rect::NOTHING));
        let put = std::sync::Arc::clone(&seen);
        let mut h = Harness::builder().with_size(Vec2::new(400.0, 120.0)).build_ui(move |ui| {
            let button = kit::Button {
                id: "probe",
                run: "probe",
                label: "Probe label",
                name: "Probe",
                icon: "",
                size: if labels { kit::ButtonSize { width: 76.0, min_width: 54.0 } } else { panes::COMPACT },
                enabled: true,
                planned: false,
                pressed: false,
                exit: false,
                split: None,
                app_paints: false,
                covers: &[],
            };
            let group = kit::Group {
                key: "g",
                name: "G",
                label: "G",
                tip: "G",
                buttons: vec![button],
                cells: Vec::new(),
                commands: vec!["probe"],
                icon: None,
                enabled: true,
                open: false,
                running: None,
                more: Vec::new(),
            };
            let t = solidcraft_theme::Tokens::get();
            let row = kit::Row {
                groups: vec![group],
                labels,
                small_icons: false,
                accent: solidcraft_theme::TabAccent::for_ramp(&t, solidcraft_theme::AccentRamp::Main),
                exit: false,
                reveal: None,
                more_tip: "More",
                handles: panes::KIT_HANDLES,
            };
            let rect = Rect::from_min_size(egui::Pos2::new(8.0, 8.0), Vec2::new(380.0, kit::GROUP_HEIGHT));
            let out = kit::show(ui, &row, rect, &mut |_| None);
            if let (Ok(mut r), Some(b)) = (put.lock(), out.buttons.first()) {
                *r = b.whole;
            }
        });
        h.run_steps(2);
        let button = seen.lock().map(|r| *r).unwrap_or(Rect::NOTHING);
        assert!(button.is_positive(), "labels {labels}: the button was drawn");
        // The group label's chevron is a kit icon too; it stands under the button.
        assert_eq!(icon_meshes(&h, button), 0, "labels {labels}: the empty icon painted a mesh");
        let painted = h.output().shapes.iter().any(|c| matches!(&c.shape, Shape::Text(t) if t.galley.text() == "Probe label"));
        assert_eq!(painted, labels, "the label paints only on the labelled row");
    }
}
