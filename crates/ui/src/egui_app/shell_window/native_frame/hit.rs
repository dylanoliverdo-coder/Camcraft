//! Platform-independent native title-bar hit and size arithmetic.
//!
//! Provenance: adapted with recorded permission from SolidCraft
//! `apps/solidcraft/src/native_frame.rs` at
//! `f6c96216790db2919f160f531981975550bf5c6c`, under Apache-2.0.

use egui::{Pos2, Rect, ResizeDirection, Vec2, pos2, vec2};

pub(super) fn resize_border_px(scale: f32) -> f32 {
    let scale = if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    };
    (8.0 * scale.min(f32::MAX / 8.0)).round().max(1.0)
}

pub(super) fn framed_dimensions(
    client: Option<(i32, i32)>,
    frame: Option<(i32, i32, i32)>,
) -> Option<(i32, i32)> {
    let ((width, height), (left, right, bottom)) = (client?, frame?);
    if width <= 0 || height <= 0 || left < 0 || right < 0 || bottom < 0 {
        return None;
    }
    Some((width.checked_add(left)?.checked_add(right)?, height.checked_add(bottom)?))
}

pub(super) fn resize_hit(window: Rect, point: Pos2, edge: f32) -> Option<ResizeDirection> {
    use ResizeDirection::*;
    if !(window.is_positive()
        && window.is_finite()
        && edge > 0.0
        && edge.is_finite()
        && point.x >= window.left()
        && point.x < window.right()
        && point.y >= window.top()
        && point.y < window.bottom())
    {
        return None;
    }
    let corner = edge.min(f32::MAX / 2.0) * 2.0;
    [
        (zone(window.left_top(), vec2(window.width(), edge)), North),
        (
            zone(
                pos2(window.left(), window.bottom() - edge),
                vec2(window.width(), edge),
            ),
            South,
        ),
        (zone(window.left_top(), vec2(edge, window.height())), West),
        (
            zone(
                pos2(window.right() - edge, window.top()),
                vec2(edge, window.height()),
            ),
            East,
        ),
        (zone(window.left_top(), Vec2::splat(corner)), NorthWest),
        (
            zone(window.right_top() - vec2(corner, 0.0), Vec2::splat(corner)),
            NorthEast,
        ),
        (
            zone(
                window.left_bottom() - vec2(0.0, corner),
                Vec2::splat(corner),
            ),
            SouthWest,
        ),
        (
            zone(
                window.right_bottom() - Vec2::splat(corner),
                Vec2::splat(corner),
            ),
            SouthEast,
        ),
    ]
    .into_iter()
    .rev()
    .find(|(rect, _)| rect.contains(point))
    .map(|(_, direction)| direction)
}

fn zone(at: Pos2, size: Vec2) -> Rect {
    Rect::from_min_size(at, size)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct AutoHideEdges {
    pub left: bool,
    pub top: bool,
    pub right: bool,
    pub bottom: bool,
}

pub(super) fn shrink_for_auto_hide(
    rect: (i32, i32, i32, i32),
    edges: AutoHideEdges,
) -> (i32, i32, i32, i32) {
    let (left, top, right, bottom) = rect;
    let next = (
        left.saturating_add(i32::from(edges.left)),
        top.saturating_add(i32::from(edges.top)),
        right.saturating_sub(i32::from(edges.right)),
        bottom.saturating_sub(i32::from(edges.bottom)),
    );
    if next.2 > next.0 && next.3 > next.1 {
        next
    } else {
        rect
    }
}
