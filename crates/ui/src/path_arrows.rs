//! The direction arrows of a cached path (#2261): one filled arrow head
//! per `spacing` of straight feed travel, counted along the whole path,
//! so a run of short moves does not collect a mark on each move. An
//! arrow is one overlay pair - its anchor on the path and a point behind
//! it on the same move - and the viewport's arrow pipeline draws it as a
//! filled triangle of a fixed size in pixels (`viewport::arrow`). It
//! replaces the line chevrons, which drew one or more marks on each feed
//! in the feed colour and hid the path.
//! Provenance: our own display choice over our own path; no vendor
//! material consulted.

use camcraft_app::geometry::Point3;

use crate::interact::push_line;

/// The arrow spacing along the feed travel, in chevron arms (the arm is
/// 1% of the model extent): one arrow per 40% of the part's size.
const SPACING_ARMS: f64 = 40.0;
/// The spacing never goes under this many millimetres: six times the
/// 10 mm pitch of the old chevrons. Three times was not enough on a 3D
/// path of short moves, which had no chevrons where its moves were
/// shorter than two arms, and has arrows over that travel now.
const MIN_SPACING_MM: f64 = 60.0;
/// One path's arrow count has a ceiling. Past it the walk places no
/// more arrows and says so; the path lines still draw.
pub(crate) const MAX_ARROWS: usize = 1 << 16;

/// The feed travel between two arrows for a chevron arm of `arm`.
#[must_use]
pub(crate) fn spacing(arm: f64) -> f64 {
    let s = arm * SPACING_ARMS;
    if s.is_finite() { s.max(MIN_SPACING_MM) } else { MIN_SPACING_MM }
}

/// The walk along one path's straight feeds: it carries the distance to
/// the next arrow from move to move.
pub(crate) struct ArrowWalk {
    spacing: f64,
    /// Feed travel that is left before the next arrow.
    next: f64,
    /// How far back from the anchor the direction point sits.
    back: f64,
    /// The longest feed seen and its tag, for a path too short for one
    /// arrow.
    longest: Option<(f64, Point3, Point3, [f32; 3], u32)>,
    placed: bool,
    /// The tag of the feed that is walked now ([`ArrowWalk::tag`]).
    tag: u32,
    /// The tag of each placed arrow, in order.
    tags: Vec<u32>,
}

impl ArrowWalk {
    /// A walk whose first arrow sits half a spacing into the feed travel.
    #[must_use]
    pub(crate) fn new(arm: f64) -> Self {
        let spacing = spacing(arm);
        let back = if arm.is_finite() && arm > 0.0 { arm } else { 1.0 };
        Self { spacing, next: spacing * 0.5, back, longest: None, placed: false, tag: 0, tags: Vec::new() }
    }

    /// Tag the next feeds: each arrow placed on them records `tag`. The
    /// caller tags a feed with the line count that draws it (#2261), so
    /// an arrow shows only when its feed line shows.
    pub(crate) fn tag(&mut self, tag: u32) {
        self.tag = tag;
    }

    /// The tag of each placed arrow, in the order of the arrows.
    #[must_use]
    pub(crate) fn tags(&self) -> &[u32] {
        &self.tags
    }

    /// Walk one straight feed from `from` to `to`; push an arrow in
    /// colour `c` each time the carried distance runs out. False (logged)
    /// when the frame's arrow ceiling is reached.
    pub(crate) fn feed(&mut self, out: &mut Vec<[f32; 6]>, from: Point3, to: Point3, c: [f32; 3]) -> bool {
        let d = to - from;
        let len = d.dot(d).sqrt();
        if !len.is_finite() || len <= f64::EPSILON {
            return true;
        }
        if self.longest.is_none_or(|(l, ..)| len > l) {
            self.longest = Some((len, from, to, c, self.tag));
        }
        let mut t = self.next;
        while t <= len {
            if !self.push(out, from, d, len, t, c, self.tag) {
                return false;
            }
            t += self.spacing;
        }
        self.next = t - len;
        true
    }

    /// End the path: a path with feed travel but too short for one arrow
    /// gets one arrow at the middle of its longest feed.
    pub(crate) fn finish(&mut self, out: &mut Vec<[f32; 6]>) -> bool {
        match self.longest {
            Some((len, from, to, c, tag)) if !self.placed => self.push(out, from, to - from, len, len * 0.5, c, tag),
            _ => true,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn push(&mut self, out: &mut Vec<[f32; 6]>, from: Point3, d: Point3, len: f64, t: f64, c: [f32; 3], tag: u32) -> bool {
        if out.len() / 2 >= MAX_ARROWS {
            diag_warn!("overlay: the paths reached the {MAX_ARROWS}-arrow display ceiling; no more direction arrows");
            return false;
        }
        let at = |s: f64| Point3::new(from.x + d.x * s / len, from.y + d.y * s / len, from.z + d.z * s / len);
        push_line(out, at(t), at(t - self.back), c);
        self.tags.push(tag);
        self.placed = true;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const C: [f32; 3] = crate::egui_app::colorvision::Semantic::OFF.arrow;

    fn p(x: f64) -> Point3 {
        Point3::new(x, 0.0, 0.0)
    }

    #[test]
    fn the_spacing_is_forty_arms_and_never_under_sixty_mm() {
        assert_eq!(spacing(0.6), 60.0);
        assert_eq!(spacing(2.0), 80.0);
        assert_eq!(spacing(f64::NAN), 60.0);
    }

    /// A 200 mm feed at the floor spacing: arrows at 30, 90 and 150 mm,
    /// each anchored on the feed with its direction point behind it.
    #[test]
    fn one_long_feed_takes_an_arrow_per_spacing() {
        let mut out = Vec::new();
        let mut w = ArrowWalk::new(0.6);
        assert!(w.feed(&mut out, p(0.0), p(200.0), C));
        assert!(w.finish(&mut out));
        let anchors: Vec<f32> = out.chunks(2).map(|a| a[0][0]).collect();
        assert_eq!(anchors, [30.0, 90.0, 150.0]);
        for a in out.chunks(2) {
            assert!(a[1][0] < a[0][0], "the direction point sits behind the anchor");
            assert_eq!(a[0][3..6], C);
        }
    }

    /// A hundred 2 mm feeds are 200 mm of travel: the same three arrows
    /// as one long feed, not one arrow on each short move.
    #[test]
    fn short_feeds_carry_the_distance_between_them() {
        let mut out = Vec::new();
        let mut w = ArrowWalk::new(0.6);
        for i in 0..100 {
            let x = f64::from(i) * 2.0;
            assert!(w.feed(&mut out, p(x), p(x + 2.0), C));
        }
        assert!(w.finish(&mut out));
        assert_eq!(out.len() / 2, 3);
    }

    #[test]
    fn a_path_too_short_for_the_spacing_still_shows_its_direction() {
        let mut out = Vec::new();
        let mut w = ArrowWalk::new(0.6);
        assert!(w.feed(&mut out, p(0.0), p(4.0), C));
        assert!(w.feed(&mut out, p(4.0), p(10.0), C));
        assert!(w.feed(&mut out, p(10.0), p(12.0), C));
        assert!(w.finish(&mut out));
        assert_eq!(out.len(), 2, "one arrow");
        assert_eq!(out[0][0], 7.0, "at the middle of the longest feed");
    }

    /// A recorded CL dump (the motion goldens' own grammar, 0.001 mm
    /// units) as moves. Arc lines only move the tool: neither law marks
    /// an arc, so they are left out of both counts.
    fn recorded(text: &str) -> Vec<camcraft_app::cl::Move> {
        use camcraft_app::cl::{Move, MoveKind};
        let mut at: Option<Point3> = None;
        let mut out = Vec::new();
        for line in text.lines() {
            let w: Vec<&str> = line.split_whitespace().collect();
            let num = |i: usize| w.get(i).and_then(|v| v.parse::<i64>().ok()).map(|v| v as f64 * 0.001);
            let (Some(x), Some(y), Some(z)) = (num(1), num(2), num(3)) else { continue };
            let to = Point3::new(x, y, z);
            let kind = match w.first().copied() {
                Some("Feed") => Some(MoveKind::Feed),
                Some("Rapid") => Some(MoveKind::Rapid),
                Some("Plunge") => Some(MoveKind::Plunge),
                _ => None,
            };
            if let (Some(k), Some(from)) = (kind, at) {
                out.push(Move::new(k, from, to, None));
            }
            at = Some(to);
        }
        out
    }

    /// The marks the old line chevrons put on these moves: one per 10 mm
    /// of each straight feed, at least one on a feed longer than two arms.
    fn old_chevron_count(moves: &[camcraft_app::cl::Move], arm: f64) -> usize {
        moves
            .iter()
            .filter(|m| m.kind == camcraft_app::cl::MoveKind::Feed)
            .map(|m| {
                let d = m.to - m.from;
                let len = d.dot(d).sqrt();
                if len > 2.0 * arm { (len / 10.0).floor().max(1.0) as usize } else { 0 }
            })
            .sum()
    }

    /// The maintainer asked for a third of the arrows or fewer (#2261):
    /// pinned on recorded toolpaths through the real line builder.
    #[test]
    fn recorded_paths_draw_a_third_of_the_old_marks_or_fewer() {
        use camcraft_app::schema::Toolpath;
        let goldens = [
            ("offset2d_dogbone_inside", include_str!("../../motion/tests/golden/offset2d_dogbone_inside.cl")),
            ("kernel_pocket3d_rings_inside", include_str!("../../motion/tests/golden/kernel_pocket3d_rings_inside.cl")),
            ("kernel_adaptive_trochoidal", include_str!("../../motion/tests/golden/kernel_adaptive_trochoidal.cl")),
            ("kernel_face_picked", include_str!("../../motion/tests/golden/kernel_face_picked.cl")),
        ];
        let pal = &crate::egui_app::colorvision::Semantic::OFF;
        for (name, text) in goldens {
            let moves = recorded(text);
            assert!(moves.len() > 10, "{name}: the dump reads as moves");
            let tp = Toolpath::new(camcraft_app::cl::Toolpath { moves, ..Default::default() }, Vec::new());
            for arm in [0.6, 1.0] {
                let mut d = crate::path_lines::PathDraw::default();
                assert!(crate::path_lines::cache_lines(&mut d, &tp, pal, 1.0, arm));
                let old = old_chevron_count(&tp.path.moves, arm);
                let new = d.arrows.len() / 2;
                assert!(new >= 1, "{name} arm {arm}: the path still shows its direction");
                assert!(3 * new <= old, "{name} arm {arm}: {new} arrows against {old} old marks");
                assert!(d.arrows.iter().all(|v| v[3..6] == pal.arrow), "{name}: the arrow colour");
            }
        }
    }

    #[test]
    fn degenerate_feeds_get_no_arrows() {
        let mut out = Vec::new();
        let mut w = ArrowWalk::new(0.6);
        assert!(w.feed(&mut out, p(1.0), p(1.0), C));
        assert!(w.feed(&mut out, p(0.0), Point3::new(f64::NAN, 0.0, 0.0), C));
        assert!(w.finish(&mut out));
        assert!(out.is_empty());
    }
}
