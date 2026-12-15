//! Provenance: our own viewport layout law, inspected through egui's painted text.

use super::{Harness, ShellUi, frame, snapshot_guard};
use egui::{Color32, Rect, Shape, vec2};

fn plane_text(shape: &Shape, plane_colors: &[Color32], labels: &mut Vec<(String, Rect)>) {
    match shape {
        Shape::Text(text) if plane_colors.contains(&text.fallback_color) => {
            let name = text.galley.text();
            if ["Clearance", "Retract", "Top", "Bottom"]
                .iter()
                .any(|plane| name == *plane || name.starts_with(&format!("Contour1 · {plane} ")))
            {
                labels.push((name.to_owned(), Rect::from_min_size(text.pos, text.galley.size())));
            }
        }
        Shape::Vec(children) => children
            .iter()
            .for_each(|shape| plane_text(shape, plane_colors, labels)),
        _ => {}
    }
}

#[test]
fn plane_labels_are_short_and_do_not_overlap_at_both_window_sizes() {
    let _guard = snapshot_guard();
    let mut failures = Vec::new();
    for [width, height] in [[1366.0, 768.0], [1024.0, 640.0]] {
        let mut shell = ShellUi::seeded();
        // At this zoom the projected corners and heights nearly coincide.
        shell.state.cam.dist = 100_000.0;
        let mut harness = Harness::builder()
            .with_size(vec2(width, height))
            .build_ui_state(frame, shell);
        harness.run_steps(3);
        // The card and the operation form can also paint a plane name.
        let plane_colors: Vec<_> = crate::interact::height_planes(&harness.state().state)
            .iter()
            // #5545: a plane label is text on the view, so it wears the text ink.
            .map(|plane| crate::egui_app::ground_ink::text_ink(plane.rgb))
            .collect();
        let mut labels = Vec::new();
        for painted in &harness.output().shapes {
            plane_text(&painted.shape, &plane_colors, &mut labels);
        }
        let mut names: Vec<_> = labels.iter().map(|(name, _)| name.as_str()).collect();
        names.sort_unstable();
        if names != ["Bottom", "Clearance", "Retract", "Top"] {
            failures.push(format!(
                "{width}x{height}: expected four short labels, got {names:?}"
            ));
        }
        for (index, (name, bounds)) in labels.iter().enumerate() {
            for (other, other_bounds) in &labels[index + 1..] {
                if bounds.intersects(*other_bounds) {
                    failures.push(format!(
                        "{width}x{height}: {name:?} {bounds:?} overlaps {other:?} {other_bounds:?}"
                    ));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
