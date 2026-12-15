//! Empty GPU mesh submission contract.
//! Gate map: covers ui::egui_app::shell.
//! Provenance: our own test, moved from egui_app/tests.rs.

use super::super::shell;

#[test]
fn empty_egui_meshes_are_filtered_before_gpu_submission() {
    let empty = egui::ClippedPrimitive {
        clip_rect: egui::Rect::EVERYTHING,
        primitive: egui::epaint::Primitive::Mesh(egui::Mesh::default()),
    };
    assert!(!shell::renderable_paint_job(&empty));
    let mut mesh = egui::Mesh::default();
    mesh.add_colored_rect(
        egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(10.0, 10.0)),
        egui::Color32::WHITE,
    );
    let nonempty = egui::ClippedPrimitive {
        clip_rect: egui::Rect::EVERYTHING,
        primitive: egui::epaint::Primitive::Mesh(mesh),
    };
    assert!(shell::renderable_paint_job(&nonempty));
}
