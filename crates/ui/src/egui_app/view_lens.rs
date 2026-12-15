//! The view under the cards (#5354, UI revD): the 3D target covers the
//! whole workspace ground, and the cards draw over it. The visible view
//! (the viewport pane's image, `State::viewport_rect`) keeps the exact
//! projection it had alone: a clip-space lens maps the visible view's
//! NDC square onto its place in the ground, so the frustum only widens
//! under the cards. The visible pixels, the picks, the orbit centre and
//! the fit stay as they were; nothing reads the hidden part.
//! Provenance: an off-axis (asymmetric) frustum made by a clip-space
//! scale and shift, textbook projection math; our own code, no HSMWorks
//! material involved.

/// A screen rect in logical points: (min corner, max corner).
pub(crate) type Span = ([f32; 2], [f32; 2]);

/// The NDC scale and shift that put the visible view's NDC square at its
/// place in the ground's NDC square: `ndc_ground = s * ndc_view + t`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Lens {
    pub(crate) sx: f32,
    pub(crate) sy: f32,
    pub(crate) tx: f32,
    pub(crate) ty: f32,
}

/// The size of a laid-out rect: finite corners and more than one point
/// each way, else `None`.
fn size(r: Span) -> Option<[f32; 2]> {
    let finite = r.0.iter().chain(r.1.iter()).all(|v| v.is_finite());
    let (w, h) = (r.1[0] - r.0[0], r.1[1] - r.0[1]);
    (finite && w > 1.0 && h > 1.0).then_some([w, h])
}

/// Half a point of slack for a rect that egui rounded at the edge.
const SLACK: f32 = 0.5;

/// The lens of the visible view `view` in the ground `ground`. `None`
/// when either rect is not laid out, or the view is not inside the
/// ground (a stale rect): the caller then draws as before, the target
/// being the view alone.
pub(crate) fn lens(view: Span, ground: Span) -> Option<Lens> {
    let [vw, vh] = size(view)?;
    let [gw, gh] = size(ground)?;
    let inside = view.0[0] >= ground.0[0] - SLACK
        && view.0[1] >= ground.0[1] - SLACK
        && view.1[0] <= ground.1[0] + SLACK
        && view.1[1] <= ground.1[1] + SLACK;
    if !inside {
        return None;
    }
    Some(Lens {
        sx: vw / gw,
        sy: vh / gh,
        tx: (2.0 * (view.0[0] - ground.0[0]) + vw) / gw - 1.0,
        ty: 1.0 - (2.0 * (view.0[1] - ground.0[1]) + vh) / gh,
    })
}

/// `mvp` (column-major, as `Camera::mvp` gives it) seen through `l`:
/// clip x and y get the lens, depth and w are untouched, so the depth
/// test and the pick depth stay as before.
pub(crate) fn apply(mvp: &[[f32; 4]; 4], l: Lens) -> [[f32; 4]; 4] {
    let mut m = *mvp;
    for col in &mut m {
        col[0] = l.sx * col[0] + l.tx * col[3];
        col[1] = l.sy * col[1] + l.ty * col[3];
    }
    m
}

/// Where the visible view lies in a target of `extent` pixels that covers
/// the ground: its top-left pixel and its pixel size, held inside the
/// target and never zero. `None` as for `lens`.
pub(crate) fn view_px(view: Span, ground: Span, extent: (u32, u32)) -> Option<((u32, u32), (u32, u32))> {
    lens(view, ground)?;
    let [gw, gh] = size(ground)?;
    let [vw, vh] = size(view)?;
    let axis = |off: f32, len: f32, whole: f32, px: u32| -> (u32, u32) {
        let px = px.max(1);
        let k = px as f32 / whole;
        let at = ((off * k).round().max(0.0) as u32).min(px - 1);
        let n = ((len * k).round().max(1.0) as u32).min(px - at);
        (at, n)
    };
    let (x, w) = axis(view.0[0] - ground.0[0], vw, gw, extent.0);
    let (y, h) = axis(view.0[1] - ground.0[1], vh, gh, extent.1);
    Some(((x, y), (w, h)))
}

/// The size in points the 3D target is made for: the ground's when the
/// view has a lens in it, else `view_points` (the view alone, as before).
pub(crate) fn target_points(view: Span, ground: Span, view_points: [f32; 2]) -> [f32; 2] {
    match (lens(view, ground), size(ground)) {
        (Some(_), Some(g)) => g,
        _ => view_points,
    }
}

/// How far the target's aspect may differ from the ground's before the
/// lens is dropped: a target made for the view alone (a capture tool, the
/// first frames) must not get it.
const ASPECT_SLACK: f32 = 0.02;

/// The ONE lens decision of a frame (#5354 review): the view and ground
/// rects the lens is taken for, or `None` for the plain view-alone
/// projection of the whole target. `decide` makes it once, right after the
/// target is sized; the 3D frame (`frame`) and the viewport pane's crop
/// (`uv`) both read this one value, so the picture drawn and the part of
/// it shown can never disagree, at a resize included.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Cut(Option<(Span, Span)>);

/// Decide the frame's lens for a target of `extent` pixels: the lens when
/// the view lies in the ground and the target is made for the ground (its
/// aspect within `ASPECT_SLACK`), else none.
pub(crate) fn decide(view: Span, ground: Span, extent: (u32, u32)) -> Cut {
    let (ew, eh) = (extent.0.max(1), extent.1.max(1));
    let (Some(_), Some([gw, gh])) = (lens(view, ground), size(ground)) else { return Cut(None) };
    let (target, ground_aspect) = (ew as f32 / eh as f32, gw / gh);
    if ((target - ground_aspect) / ground_aspect).abs() > ASPECT_SLACK || view_px(view, ground, (ew, eh)).is_none() {
        return Cut(None);
    }
    Cut(Some((view, ground)))
}

#[cfg(test)]
impl Cut {
    /// Is the lens taken this frame?
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn has_lens(&self) -> bool {
        self.0.is_some()
    }
}

/// One frame's projection into a target of `extent` pixels: the mvp, and
/// the visible view's pixel size and top-left pixel in the target (the
/// traced stock is marched for the view alone).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Frame {
    pub(crate) mvp: [[f32; 4]; 4],
    pub(crate) view: (u32, u32),
    pub(crate) origin: (u32, u32),
}

/// The frame for `cam` by the frame's one decision `cut`: through the lens
/// when it is taken, else the plain view-alone projection of the whole
/// target. It never decides again.
pub(crate) fn frame(cam: &crate::viewport::Camera, cut: Cut, extent: (u32, u32)) -> Frame {
    let (ew, eh) = (extent.0.max(1), extent.1.max(1));
    let plain = Frame { mvp: cam.mvp(f64::from(ew) / f64::from(eh)), view: (ew, eh), origin: (0, 0) };
    let Some((view, ground)) = cut.0 else { return plain };
    let (Some(l), Some([vw, vh]), Some((origin, px))) = (lens(view, ground), size(view), view_px(view, ground, (ew, eh)))
    else {
        return plain;
    };
    Frame { mvp: apply(&cam.mvp(f64::from(vw / vh)), l), view: px, origin }
}

/// The texture coordinates of the visible view in the target, for the
/// viewport pane's own image, by the frame's one decision `cut`: the
/// view's part of the ground when the lens is taken, else the whole
/// texture. It never decides again.
pub(crate) fn uv(cut: Cut) -> egui::Rect {
    let full = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    let Some((view, ground)) = cut.0 else { return full };
    let Some([gw, gh]) = size(ground) else { return full };
    let u = |x: f32| (x - ground.0[0]) / gw;
    let v = |y: f32| (y - ground.0[1]) / gh;
    egui::Rect::from_min_max(egui::pos2(u(view.0[0]), v(view.0[1])), egui::pos2(u(view.1[0]), v(view.1[1])))
}

/// Make the frame's one lens decision, right after the 3D target is sized
/// to `extent`: from the rects that sized it (last frame's layout).
pub(crate) fn settle(state: &mut crate::state::State, extent: (u32, u32)) {
    state.view_cut = decide(state.viewport_rect, state.ground_rect, extent);
}

/// The 3D pass's frame into a target of `extent`, by the decision `settle`
/// made (never a new one from this frame's layout).
pub(crate) fn frame_of(state: &crate::state::State, extent: (u32, u32)) -> Frame {
    frame(&state.cam, state.view_cut, extent)
}

/// The viewport pane's crop of the target, by the decision `settle` made
/// (never a new one from this frame's layout).
pub(crate) fn crop_of(state: &crate::state::State) -> egui::Rect {
    uv(state.view_cut)
}

#[cfg(test)]
#[path = "view_lens_tests.rs"]
mod tests;
