//! #5892: glyphs of the viewport toolbar's standard-view and job buttons.
//! Provenance: original geometric glyphs (an oblique cube with the face of
//! the view lit, a play triangle, a page); no vendor assets.

use super::viewport_bar::{NAV_PX, Nav};

/// Draw one of the new button kinds into the icon square `r`.
pub(super) fn draw(ui: &egui::Ui, kind: Nav, r: egui::Rect, s: egui::Stroke) {
    let c = r.center();
    match kind {
        Nav::Front | Nav::Back | Nav::Left | Nav::Right | Nav::Top | Nav::Bottom => cube(ui, kind, c, s),
        Nav::Generate => {
            let p = [c + egui::vec2(-4.0, -6.0), c + egui::vec2(-4.0, 6.0), c + egui::vec2(6.0, 0.0)];
            ui.painter().add(egui::Shape::convex_polygon(p.to_vec(), egui::Color32::TRANSPARENT, s));
        }
        Nav::Simulate => {
            ui.painter().circle_stroke(c, NAV_PX * 0.32, s);
            let p = [c + egui::vec2(-2.5, -4.0), c + egui::vec2(-2.5, 4.0), c + egui::vec2(4.0, 0.0)];
            ui.painter().add(egui::Shape::convex_polygon(p.to_vec(), s.color, egui::Stroke::NONE));
        }
        Nav::Post => {
            let page = egui::Rect::from_center_size(c, egui::vec2(NAV_PX * 0.42, NAV_PX * 0.56));
            ui.painter().rect_stroke(page, 1.5, s, egui::StrokeKind::Inside);
            for dy in [-3.0f32, 0.0, 3.0] {
                let y = c.y + dy;
                ui.painter().line_segment([egui::pos2(page.min.x + 2.5, y), egui::pos2(page.max.x - 2.5, y)], s);
            }
        }
        _ => {}
    }
}

/// An oblique cube; the face that the view looks at is lit.
fn cube(ui: &egui::Ui, kind: Nav, c: egui::Pos2, s: egui::Stroke) {
    let q = NAV_PX * 0.36;
    let k = NAV_PX * 0.14;
    let f0 = c + egui::vec2(-(q + k) * 0.5, -(q + k) * 0.5 + k);
    let off = egui::vec2(k, -k);
    let front = [f0, f0 + egui::vec2(q, 0.0), f0 + egui::vec2(q, q), f0 + egui::vec2(0.0, q)];
    let back = front.map(|p| p + off);
    let faint = egui::Stroke::new(1.0, s.color.gamma_multiply(0.45));
    for i in 0..4 {
        let j = (i + 1) % 4;
        ui.painter().line_segment([front[i], front[j]], faint);
        ui.painter().line_segment([back[i], back[j]], faint);
        ui.painter().line_segment([front[i], back[i]], faint);
    }
    // Corner order of `front`: top-left, top-right, bottom-right, bottom-left.
    let lit: [egui::Pos2; 4] = match kind {
        Nav::Front => front,
        Nav::Back => back,
        Nav::Top => [front[0], front[1], back[1], back[0]],
        Nav::Bottom => [front[3], front[2], back[2], back[3]],
        Nav::Left => [front[0], front[3], back[3], back[0]],
        _ => [front[1], front[2], back[2], back[1]],
    };
    ui.painter().add(egui::Shape::convex_polygon(lit.to_vec(), s.color.gamma_multiply(0.5), s));
}
