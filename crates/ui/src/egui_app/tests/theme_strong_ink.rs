//! #4655 (members #4537, #4612): strong text in the shell reads the
//! theme's text ink. The group titles of the property panes paint at
//! body contrast on the panel in both themes, and the G-code trace marks
//! its selected block with the selection fill, not with an ink alone.
//! Provenance: our own tests over our own layout helpers, G-code viewer
//! and theme tokens (WCAG 2.1 contrast); no HSMWorks material involved.

use super::*;
use crate::egui_app::{layout, theme};
use camcraft_ui_kit::contrast;

/// Every painted text shape with its effective colour: the shape's
/// override, else the first section's colour, else the fallback.
fn texts<S>(h: &Harness<'_, S>) -> Vec<(String, egui::Rect, egui::Color32)> {
    fn walk(shape: &egui::Shape, out: &mut Vec<(String, egui::Rect, egui::Color32)>) {
        match shape {
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            egui::Shape::Text(t) => {
                let section = t.galley.job.sections.first().map(|s| s.format.color);
                let color = t
                    .override_text_color
                    .or(section.filter(|c| *c != egui::Color32::PLACEHOLDER))
                    .unwrap_or(t.fallback_color);
                out.push((t.galley.text().to_owned(), t.galley.rect.translate(t.pos.to_vec2()), color));
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    for c in &h.output().shapes {
        walk(&c.shape, &mut out);
    }
    out
}

fn filled_rects<S>(h: &Harness<'_, S>, fill: egui::Color32) -> Vec<egui::Rect> {
    fn walk(shape: &egui::Shape, fill: egui::Color32, out: &mut Vec<egui::Rect>) {
        match shape {
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, fill, out)),
            egui::Shape::Rect(r) if r.fill == fill => out.push(r.rect),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for c in &h.output().shapes {
        walk(&c.shape, fill, &mut out);
    }
    out
}

/// #4537: the user saw the right panel's headings black on the dark
/// panel. Those headings are `layout::group` titles (strong text).
#[test]
fn group_titles_paint_readable_on_the_panel_in_both_themes() {
    for (name, t) in [("dark", theme::Tokens::DARK), ("light", theme::Tokens::LIGHT)] {
        let mut h = Harness::builder().with_size(Vec2::new(400.0, 200.0)).build_ui(move |ui| {
            theme::apply_to(ui.ctx(), &t);
            layout::group(ui, "Selection", None, |ui| {
                ui.label("body");
            });
        });
        h.run_steps(2);
        // #5962: the kit's section paints its caption in capitals.
        let (_, _, ink) = texts(&h)
            .into_iter()
            .find(|(s, _, _)| s == "SELECTION")
            .unwrap_or_else(|| panic!("{name}: the group title is painted"));
        let r = contrast::ratio(ink, t.ink);
        assert!(r >= contrast::BODY, "{name}: the group title reads {r:.2}:1 on the panel ({ink:?})");
    }
}

/// The trace pane told its selected block apart by the strong ink alone,
/// and that ink was black on the dark window. The block now wears the
/// selection fill (a frame without margin) and reads on it.
#[test]
fn the_selected_trace_block_wears_the_selection_fill() {
    let block = |label: &str, first: usize, last: usize| camcraft_app::post::TraceBlock {
        record: None,
        label: label.to_owned(),
        first,
        last,
    };
    // Two blocks cover every line, so the scroll cursor (which the
    // viewer derives each frame) always lands in one of them.
    let mut h = shell_harness();
    h.state_mut().state.post_view = Some(PostView {
        path: std::path::PathBuf::from("p.nc"),
        program: ["%", "G00 X0 Y0", "G01 X10", "M30", "%"].join("\n"),
        line_pos: vec![None; 5],
        open: true,
        line: 0,
        blocks: vec![block("head", 0, 3), block("tail", 3, 5)],
        trace: true,
        not_judged: None,
    });
    h.run_steps(3);
    let line = h.state().state.post_view.as_ref().map_or(0, |v| v.line);
    let (picked_label, idle_label) = if line < 3 { ("head", "tail") } else { ("tail", "head") };
    let fill = theme::current().selection_bg;
    let row = |label: &str| {
        texts(&h)
            .into_iter()
            .find(|(s, _, _)| s.ends_with(label) && s.trim_start().starts_with(|c: char| c.is_ascii_digit()))
            .unwrap_or_else(|| panic!("the trace row {label} is painted"))
    };
    let (_, picked, ink) = row(picked_label);
    let (_, idle, _) = row(idle_label);
    let fills = filled_rects(&h, fill);
    assert!(fills.iter().any(|r| r.contains_rect(picked)), "the selected block sits on the selection fill");
    assert!(!fills.iter().any(|r| r.contains_rect(idle)), "an idle block has no fill");
    let r = contrast::ratio(ink, fill);
    assert!(r >= contrast::BODY, "the selected block reads {r:.2}:1 on the selection fill");
}
