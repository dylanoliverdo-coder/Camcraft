//! Height labels of the 3D view that keep clear of the view furniture (split out of `shell.rs` to keep it short).
//! Provenance: our own view code; no vendor material.

pub(super) fn paint_height_labels(
    painter: &egui::Painter,
    pane: egui::Rect,
    font: &egui::FontId,
    furniture: [Option<egui::Rect>; 2],
    labels: impl Iterator<Item = (egui::Pos2, egui::Color32, &'static str)>,
) {
    const MARGIN: f32 = 4.0;
    const GAP: f32 = 2.0;
    let mut labels: Vec<_> = labels
        .map(|(at, color, name)| {
            let galley = painter.layout_no_wrap(name.to_owned(), font.clone(), color);
            (at, color, galley)
        })
        .collect();
    labels.sort_by(|a, b| a.0.y.total_cmp(&b.0.y));

    let line_height = labels
        .iter()
        .map(|(_, _, galley)| galley.size().y)
        .fold(0.0, f32::max);
    let row_step = line_height + GAP;
    let mut first_y = pane.top() + MARGIN;
    let last_start = pane.bottom() - MARGIN - line_height
        - row_step * labels.len().saturating_sub(1) as f32;
    if first_y > last_start {
        return;
    }
    for (index, (at, color, galley)) in labels.into_iter().enumerate() {
        let size = galley.size();
        // Use the same range for all rows before adding their spacing.
        let offset = row_step * index as f32;
        first_y = (at.y - size.y * 0.5 - offset).clamp(first_y, last_start);
        let y = first_y + offset;
        let right = (pane.right() - MARGIN - size.x).max(pane.left());
        let x = (at.x + MARGIN).clamp(pane.left(), right);
        let clear = |x| {
            let bounds = egui::Rect::from_min_size(egui::pos2(x, y), size);
            (pane.left()..=right).contains(&x)
                && furniture.iter().flatten().all(|rect| !rect.intersects(bounds))
        };
        let beside_furniture = furniture.iter().flatten().flat_map(|rect| {
            [rect.left() - MARGIN - size.x, rect.right() + MARGIN]
        });
        let Some(x) = std::iter::once(x)
            .chain(beside_furniture)
            .filter(|x| clear(*x))
            .min_by(|a, b| (*a - x).abs().total_cmp(&(*b - x).abs()))
        else {
            continue;
        };
        painter.galley(egui::pos2(x, y), galley, color);
    }
}

#[test]
fn height_labels_fit_near_the_bottom_at_fractional_scale() {
    use egui::{FontId, Rect, Shape, pos2};

    let ctx = egui::Context::default();
    ctx.set_pixels_per_point(1.25);
    let pane = Rect::from_min_max(pos2(0.0, 0.0), pos2(500.0, 500.0));
    let blocker = Rect::from_min_max(pos2(10.0, 400.0), pos2(150.0, 500.0));
    let names = ["Clearance", "Retract", "Top", "Bottom"];
    let input = egui::RawInput { screen_rect: Some(pane), ..Default::default() };
    let mut output = ctx.run_ui(input, |ui| {
        let text_color = ui.visuals().text_color();
        let labels = names.into_iter().map(|name| (pos2(25.0, 500.0), text_color, name));
        let painter = ui.ctx().layer_painter(egui::LayerId::background());
        paint_height_labels(&painter, pane, &FontId::proportional(11.25), [Some(blocker), None], labels);
    });
    output.textures_delta.clear();
    let bounds: Vec<_> = output.shapes.iter().filter_map(|shape| match &shape.shape {
        Shape::Text(text) if names.contains(&text.galley.text()) => {
            Some(Rect::from_min_size(text.pos, text.galley.size()))
        }
        _ => None,
    }).collect();
    assert_eq!(bounds.len(), names.len());
    for bounds in &bounds {
        assert!(pane.contains_rect(*bounds));
        assert!(!blocker.intersects(*bounds));
    }
    assert!(bounds.windows(2).all(|pair| pair[0].bottom() < pair[1].top()));
}
