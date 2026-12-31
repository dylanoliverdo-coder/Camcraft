//! The caption under the view compass: the active WCS and the view name (#5495).
//!
//! Provenance: names the camera's eye direction by the standard views' names
//! (top / front / right ...), the plain drafting words for a view; no
//! vendor material.

use crate::state::State;
use crate::viewport::Camera;

/// An eye-direction component this large (of a unit vector) counts as
/// "seen from" that side, so an isometric eye names all three sides and a
/// near-straight view names one.
const SIDE: f64 = 0.35;

/// The view's name from the side(s) the eye looks from, vertical first:
/// "Top", "Front", "Top back right". World directions, as the cube names them.
#[must_use]
pub(crate) fn view_name(cam: &Camera) -> String {
    let (_, _, (fx, fy, fz)) = cam.view_basis();
    // The eye sits opposite the view direction.
    let e = [-fx, -fy, -fz];
    let sides = [(2, "top", "bottom"), (1, "back", "front"), (0, "right", "left")];
    let mut words: Vec<&str> = Vec::new();
    for (k, pos, neg) in sides {
        let c = e.get(k).copied().unwrap_or(0.0);
        if c >= SIDE {
            words.push(pos);
        } else if c <= -SIDE {
            words.push(neg);
        }
    }
    if words.is_empty() {
        return "Custom view".to_owned();
    }
    let joined = words.join(" ");
    let mut chars = joined.chars();
    chars.next().map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
}

/// "G54 · Top back right": the active setup's work offset, then the view.
#[cfg(test)]
#[must_use]
pub(crate) fn caption(state: &State, cam: &Camera) -> String {
    caption_fit(state, cam, f32::INFINITY, |_| 0.0)
}

/// The caption, cut to `max_w` px as `width_of` measures it: the work
/// offset name gives way first ("G54.1 P12…", then dropped), so the view
/// name stays whole while it fits; only then is the view itself cut.
#[must_use]
pub(crate) fn caption_fit(
    state: &State,
    cam: &Camera,
    max_w: f32,
    width_of: impl Fn(&str) -> f32,
) -> String {
    let active = camcraft_app::setup::active(&state.world);
    let wcs = crate::gizmo_label::offset_words(&state.world, active.as_deref());
    let view = view_name(cam);
    // "not placed" are the words that must not be cut: without room the name of
    // the offset goes first, then the name of the view, which the compass shows.
    let placed = camcraft_app::setup::wcs_entity(&state.world, active.as_deref()).is_some();
    if !placed {
        let short = "not placed";
        let name = camcraft_app::setup::wcs_name(&state.world, active.as_deref());
        let forms = [
            format!("{wcs} \u{b7} {view}"),
            format!("{} \u{b7} {view}", crate::gizmo_label::NOT_PLACED),
            format!("{short} \u{b7} {view}"),
            format!("{name} \u{b7} {short}"),
        ];
        return forms.into_iter().find(|t| width_of(t) <= max_w).unwrap_or_else(|| short.to_owned());
    }
    fit(&wcs, &view, max_w, width_of)
}

fn fit(wcs: &str, view: &str, max_w: f32, width_of: impl Fn(&str) -> f32) -> String {
    let join = |w: &str| format!("{w} \u{b7} {view}");
    let full = join(wcs);
    if width_of(&full) <= max_w {
        return full;
    }
    let chars: Vec<char> = wcs.chars().collect();
    // Shorten the work offset name only; "…" alone (keep 0) is its last form.
    for keep in (0..chars.len()).rev() {
        let head: String = chars.iter().take(keep).collect();
        let cut = join(&format!("{}\u{2026}", head.trim_end()));
        if width_of(&cut) <= max_w {
            return cut;
        }
    }
    // Even "… · view" does not fit: drop the work offset and keep the view
    // name whole when it fits alone; cut the view only as the last resort.
    if width_of(view) <= max_w {
        return view.to_owned();
    }
    let mut v: Vec<char> = view.chars().collect();
    while v.len() > 1 {
        v.pop();
        let s = format!("{}\u{2026}", v.iter().collect::<String>());
        if width_of(&s) <= max_w {
            return s;
        }
    }
    "\u{2026}".to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_view_is_named_by_its_three_sides() {
        assert_eq!(view_name(&Camera::default()), "Top front right");
    }

    #[test]
    fn a_straight_view_is_named_by_one_side() {
        let c = Camera::default();
        assert_eq!(view_name(&c.toward([0.0, 0.0, 1.0])), "Top");
        assert_eq!(view_name(&c.toward([0.0, -1.0, 0.0])), "Front");
        assert_eq!(view_name(&c.toward([-1.0, 0.0, 0.0])), "Left");
        assert_eq!(view_name(&c.toward([0.0, 0.0, -1.0])), "Bottom");
    }

    #[test]
    fn the_caption_names_the_active_wcs_then_the_view() {
        let mut state = State::new();
        let wcs = camcraft_app::setup::wcs_name(&state.world, None);
        // Nobody placed the zero: the caption says so, also where it is narrow.
        let cam = Camera::default();
        assert_eq!(caption(&state, &cam), format!("{wcs} \u{b7} model origin (not placed) \u{b7} Top front right"));
        let width = |t: &str| t.chars().count() as f32 * 7.0;
        assert_eq!(caption_fit(&state, &cam, 210.0, width), "not placed \u{b7} Top front right");
        assert_eq!(caption_fit(&state, &cam, 125.0, width), "G54 \u{b7} not placed", "never the bare name of the offset");
        assert_eq!(caption_fit(&state, &cam, 77.0, width), "not placed");
        state.run(crate::state::CommandKind::SetWcs { pos: [0.0; 3], roll_deg: 0.0, pitch_deg: 0.0, yaw_deg: 0.0 });
        assert_eq!(caption(&state, &cam), format!("{wcs} \u{b7} Top front right"));
    }

    #[test]
    fn a_long_work_offset_name_is_cut_to_the_space_and_keeps_the_view() {
        let width = |t: &str| t.chars().count() as f32 * 7.0;
        let out = fit("G54.1 P12 Fixture plate left", "Bottom front right", 280.0, width);
        assert!(width(&out) <= 280.0, "{out}");
        assert!(out.contains('\u{2026}'), "{out}");
        assert!(out.ends_with("Bottom front right"), "{out}");
        assert_eq!(fit("G54", "Top", 140.0, width), "G54 \u{b7} Top");
    }

    #[test]
    fn the_view_name_stays_whole_when_it_fits_alone() {
        let width = |t: &str| t.chars().count() as f32 * 7.0;
        let out = fit("G54", "Bottom front right", 140.0, width);
        assert_eq!(out, "Bottom front right");
    }

    #[test]
    fn a_very_long_work_offset_name_is_cut_and_the_view_stays_whole() {
        let width = |t: &str| t.chars().count() as f32 * 7.0;
        let wcs = "G54.1 P99 Fixture plate left rear vise";
        let out = fit(wcs, "Top back right", 210.0, width);
        assert!(width(&out) <= 210.0, "{out}");
        assert!(out.contains('\u{2026}'), "{out}");
        assert!(out.ends_with("Top back right"), "{out}");
    }

    #[test]
    fn a_too_narrow_width_still_gives_a_short_text_that_fits() {
        let width = |t: &str| t.chars().count() as f32 * 7.0;
        for w in [7.0, 14.0, 35.0, 70.0] {
            let out = fit("G54", "Bottom front right", w, width);
            assert!(!out.is_empty());
            assert!(width(&out) <= w, "{out} at {w}");
        }
    }

    /// A temp post file of one named offset, for the probe tests.
    fn file_post(tag: &str, body: &str) -> String {
        let dir = std::env::temp_dir().join(format!("camcraft-5515c-{}-{tag}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("p.cps");
        std::fs::write(&path, body).expect("write post");
        path.to_str().expect("utf8 path").to_owned()
    }

    fn select(state: &mut State, path: &str) {
        state.pending.push_back(crate::state::CommandKind::SelectPostFile(path.into()));
        state.drain_actions();
    }

    #[test]
    fn frames_of_caption_and_chip_read_the_post_file_at_most_once() {
        use camcraft_app::setup_offsets::file_reads;
        let path = file_post("once", "function onOpen() { writeln(\"(A)\"); }");
        let mut state = State::new();
        select(&mut state, &path);
        // The post file is not retained by the session: a plain disk file.
        let before = file_reads(&path);
        for _ in 0..50 {
            let _ = caption(&state, &Camera::default());
            let _ = crate::egui_app::panes::status_chips::texts(&state);
        }
        assert!(file_reads(&path) - before <= 1, "reads: {}", file_reads(&path) - before);
        assert!(file_reads(&path) <= 1, "one read in all");
    }

    #[test]
    fn a_changed_post_file_updates_the_caption_and_the_chip() {
        use camcraft_app::setup_offsets::{expire_file_stamps, file_reads};
        let path = file_post("change", "function onOpen() { writeln(\"(A)\"); }");
        let mut state = State::new();
        select(&mut state, &path);
        let first = caption(&state, &Camera::default());
        // A different post text with a different size gives a new stamp.
        let next = std::fs::read_to_string(&path).expect("read") + "\n// changed, longer than before\n";
        std::fs::write(&path, next).expect("rewrite post");
        expire_file_stamps();
        let reads = file_reads(&path);
        let again = caption(&state, &Camera::default());
        let chip = crate::egui_app::panes::status_chips::texts(&state)[1].0.clone();
        assert_eq!(file_reads(&path), reads + 1, "the new stamp is read once");
        assert!(again.starts_with(&chip), "{again} / {chip}");
        let _ = first;
        // A third ask in the same instant reads nothing.
        let _ = caption(&state, &Camera::default());
        assert_eq!(file_reads(&path), reads + 1);
    }

    #[test]
    fn an_absent_file_post_keeps_the_documented_fallback_name() {
        use camcraft_app::setup_offsets::file_reads;
        use camcraft_app::setup_offsets::expire_file_stamps;
        let path = file_post("absent", "function onOpen() { writeln(\"(A)\"); }");
        let mut state = State::new();
        select(&mut state, &path);
        std::fs::remove_file(&path).expect("remove the post file");
        expire_file_stamps();
        let first = caption(&state, &Camera::default());
        assert!(first.starts_with("G54 \u{b7} "), "the legacy table names offset 1: {first}");
        let reads = file_reads(&path);
        for _ in 0..20 {
            assert_eq!(caption(&state, &Camera::default()), first);
        }
        assert_eq!(file_reads(&path), reads, "the missing file is not asked again");
    }
}
