//! #5228 (UI revD slice 3): the shell's workspace frame. The panes draw
//! as cards a gap apart and a gap from the window edge, in the order
//! Browser | Viewport | Properties, at the plan's 1366 x 768 and at
//! 1280 x 720. And the seam holds: no UI source file outside
//! `egui_app/workspace/` names the panel engine. #5229: the old dock
//! crate is gone from the build; only the converter of old saved
//! setups names it.
//! Gate map: covers ui::egui_app::workspace (cards, the seam).
//! Provenance: our own tests over the egui_kittest harness; no HSMWorks
//! material involved.

use super::*;

/// The named layout check of the card frame at one window size.
fn assert_cards(w: f32, h_px: f32) {
    let mut h = Harness::builder()
        .with_size(Vec2::new(w, h_px))
        .build_ui_state(frame, ShellUi::seeded());
    h.run_steps(3);
    let gap = workspace::CARD_GAP;
    let mut cards = h.state().dock.rects();
    assert_eq!(cards.len(), 3, "{w}x{h_px}: three cards by default: {cards:?}");
    cards.sort_by(|a, b| a.card.left().total_cmp(&b.card.left()));
    let order: Vec<Tab> = cards.iter().map(|c| c.tab.clone()).collect();
    assert_eq!(order, [Tab::Browser, Tab::Viewport, Tab::Properties], "{w}x{h_px}: card order");
    let (first, last) = (&cards[0].card, &cards[2].card);
    assert!(first.left() >= gap - 0.5, "{w}x{h_px}: a gap at the left edge: {first:?}");
    assert!(last.right() <= w - gap + 0.5, "{w}x{h_px}: a gap at the right edge: {last:?}");
    for pair in cards.windows(2) {
        let (a, b) = (&pair[0].card, &pair[1].card);
        assert!(b.left() - a.right() >= gap - 1.0, "{w}x{h_px}: a gap between cards: {a:?} | {b:?}");
        assert!((a.top() - b.top()).abs() < 1.0, "{w}x{h_px}: the cards share a top: {a:?} | {b:?}");
    }
    for c in &cards {
        assert!(c.card.contains_rect(c.body), "{w}x{h_px}: {:?} body inside its card", c.tab);
        assert!(!c.folded, "{w}x{h_px}: the default folds nothing");
    }
    let props = &cards[2].body;
    assert!(props.width() > 200.0, "{w}x{h_px}: Properties keeps a usable width: {props:?}");
    assert!(cards[1].card.width() > props.width(), "{w}x{h_px}: the view is the widest card");
    // The cards are still docked panes: their resize handles stay (#5229:
    // the kit's, one at the inner edge of each side column).
    let splitters = h.query_all_by_role(egui::accesskit::Role::Splitter).count();
    assert!(splitters >= 2, "{w}x{h_px}: the cards resize at their gaps ({splitters} splitters)");
}

#[test]
fn layout_shell_cards() {
    assert_cards(1366.0, 768.0);
    assert_cards(1280.0, 720.0);
}

/// Each line of each `.rs` file under `dir` (recursive, skipping `skip`)
/// that holds `needle`, with whether the hit is in code (not a comment).
fn hits(dir: &std::path::Path, skip: Option<&std::path::Path>, needle: &str) -> (usize, Vec<(String, bool)>) {
    let mut stack = vec![dir.to_path_buf()];
    let mut out = Vec::new();
    let mut read = 0_usize;
    while let Some(dir) = stack.pop() {
        let entries = std::fs::read_dir(&dir).unwrap_or_else(|e| panic!("{dir:?}: {e}"));
        for entry in entries {
            let path = entry.unwrap_or_else(|e| panic!("{dir:?}: {e}")).path();
            if path.is_dir() {
                if Some(path.as_path()) != skip {
                    stack.push(path);
                }
                continue;
            }
            if path.extension().is_none_or(|x| x != "rs") {
                continue;
            }
            read += 1;
            let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path:?}: {e}"));
            for (n, line) in text.lines().enumerate() {
                if line.contains(needle) {
                    let code = line.split("//").next().unwrap_or("").contains(needle);
                    out.push((format!("{}:{}: {}", path.display(), n + 1, line.trim()), code));
                }
            }
        }
    }
    (read, out)
}

/// The seam (#5228 done-means): only `egui_app/workspace/` names the
/// panel engine in code. A comment may name it; a `use` or a path may not.
#[test]
fn only_the_workspace_seam_names_the_dock_engine() {
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let seam = src.join("egui_app").join("workspace");
    // Spelled in parts, so this file does not find itself.
    for engine in [concat!("solidcraft", "_panel_layout"), concat!("panel", "_runtime"), concat!("egui", "_dock")] {
        let (read, found) = hits(&src, Some(&seam), engine);
        assert!(read > 100, "the walk read the UI sources ({read} files)");
        let code: Vec<String> = found.into_iter().filter(|(_, code)| *code).map(|(l, _)| l).collect();
        assert!(code.is_empty(), "{engine} outside the workspace seam:\n{}", code.join("\n"));
    }
}

/// #5229 done-means: the old dock engine is gone. No manifest names it,
/// the lock holds no such package, and in the UI sources only the
/// converter of old saved setups (and its test hooks) names it - in code
/// or in a comment.
#[test]
fn the_old_dock_engine_is_gone_from_the_build() {
    let ui = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let root = ui.join("..").join("..");
    let old = concat!("egui", "_dock");
    let mut manifests = vec![root.join("Cargo.toml"), root.join("Cargo.lock")];
    for entry in std::fs::read_dir(root.join("crates")).expect("the crates folder") {
        let toml = entry.expect("a crate").path().join("Cargo.toml");
        if toml.is_file() {
            manifests.push(toml);
        }
    }
    for m in &manifests {
        let text = std::fs::read_to_string(m).unwrap_or_else(|e| panic!("{m:?}: {e}"));
        let deps: Vec<&str> = text.lines().filter(|l| l.contains(old) && !l.trim_start().starts_with('#')).collect();
        assert!(deps.is_empty(), "{m:?} still names the old dock: {deps:?}");
    }
    assert!(manifests.len() > 10, "the walk read the manifests: {manifests:?}");
    let seam = ui.join("src").join("egui_app").join("workspace");
    let allowed = ["convert.rs", "convert_tests.rs", "setups.rs", "mod.rs", "test_hooks.rs"].map(|f| seam.join(f));
    let (read, found) = hits(&ui.join("src"), None, old);
    assert!(read > 100, "the walk read the UI sources ({read} files)");
    let stray: Vec<String> = found
        .into_iter()
        .map(|(l, _)| l)
        .filter(|l| !allowed.iter().any(|a| l.starts_with(&a.display().to_string())))
        .collect();
    assert!(stray.is_empty(), "the old dock is named outside the converter:\n{}", stray.join("\n"));
}

/// #4483 on #5888: at the plan's 1366 x 768, both side panes folded: each
/// stays at its own place as its header strip, as SolidCraft's panel host
/// draws a collapsed card, and the view takes the columns under the strips.
#[test]
fn layout_shell_folded() {
    let mut h = Harness::builder()
        .with_size(Vec2::new(1366.0, 768.0))
        .build_ui_state(frame, ShellUi::seeded());
    h.run_steps(3);
    let open: Vec<egui::Rect> =
        [Tab::Browser, Tab::Properties].iter().map(|t| super::layout::leaf_rect(&h.state().dock, t).expect("open")).collect();
    for tab in [Tab::Browser, Tab::Properties] {
        assert!(h.state_mut().dock.fold(&tab));
    }
    h.run_steps(4);
    let d = &h.state().dock;
    let v = super::layout::leaf_rect(d, &Tab::Viewport).expect("the view");
    // #6191: the "16 px from each edge", "strip under 40 px" and "no tab
    // bar height" pixel pins left. The view takes the columns under the
    // strips: it reaches past both open cards' inner edges.
    assert!(v.left() < open[0].right() && v.right() > open[1].left(), "the view takes the room: {v:?}");
    let cube = hud(h.state()).compass;
    for (tab, was) in [Tab::Browser, Tab::Properties].iter().zip(&open) {
        let strip = super::layout::leaf_rect(d, tab).expect("the strip");
        let title = tab.title();
        assert!((strip.left_top() - was.left_top()).length() < 2.0, "{title}: at its own place {was:?}: {strip:?}");
        assert!(strip.bottom() <= v.top(), "{title}: the strip {strip:?} stands above the view {v:?}");
        assert!(!strip.intersects(cube), "{title}: the strip {strip:?} is clear of the cube {cube:?}");
    }
}
