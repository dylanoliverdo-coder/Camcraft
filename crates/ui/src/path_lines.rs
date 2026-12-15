//! One cached path as overlay lines, with its warned moves marked
//! (#261): moves a verify warning names draw in the palette's gouge
//! colour instead of their kind colour, and each folded warning's first
//! move gets a small 3-axis cross in the same colour, so a warned plunge
//! (whose house red sits near the gouge red) still reads as warned.
//! Provenance: our own display choice over our own warning list; split
//! out of `interact::toolpath_lines` (the move loop, unchanged for a
//! path with no warnings). No vendor material consulted.

use camcraft_app::cl::MoveKind;
use camcraft_app::geometry::Point3;
use camcraft_app::schema::Toolpath;
use camcraft_app::warned_moves::{move_focus, warned_mask};

use crate::egui_app::colorvision::Semantic;
use crate::interact::{MAX_OVERLAY_VERTICES, arc_segments, push_line};
use crate::path_arrows::ArrowWalk;
use crate::operations::fold_warnings_located;

/// The marker cross's half-arm, in chevron arms.
const MARK_ARMS: f64 = 1.5;

/// The colour one move draws in: the gouge colour when warned, else its
/// kind's - dimmed by `dim` (unselected paths under "show all").
#[must_use]
pub(crate) fn move_colour(pal: &Semantic, kind: MoveKind, warned: bool, dim: f32) -> [f32; 3] {
    let base = if warned {
        pal.gouge
    } else {
        match kind {
            MoveKind::Rapid => pal.rapid,
            MoveKind::Feed => pal.feed,
            MoveKind::Plunge => pal.plunge,
        }
    };
    // #698: a light ground fades a dimmed path toward itself, not black.
    crate::egui_app::ground_ink::dimmed(base, dim, crate::egui_app::theme::current().viewport)
}

fn over_budget(out: &mut Vec<[f32; 6]>) {
    diag_warn!(
        "overlay: the cached paths outgrew the {MAX_OVERLAY_VERTICES}-vertex \
         display budget; the rest is truncated (the full path still posts)"
    );
    out.truncate(out.len() & !1);
}

/// The colour of a path's direction arrows (#2261): the palette's arrow
/// ink, dimmed with its path.
#[must_use]
pub(crate) fn arrow_colour(pal: &Semantic, dim: f32) -> [f32; 3] {
    crate::egui_app::ground_ink::dimmed(pal.arrow, dim, crate::egui_app::theme::current().viewport)
}

/// One path's display lists (#2261). The viewport draws them in this
/// order: the path lines, then the direction arrows over them, then the
/// warning marks over both, so an arrow never covers a warning cross.
#[derive(Default)]
pub(crate) struct PathDraw {
    /// The move lines, two vertices each.
    pub(crate) lines: Vec<[f32; 6]>,
    /// The direction arrows, one pair each (`crate::path_arrows`).
    pub(crate) arrows: Vec<[f32; 6]>,
    /// For each arrow, the line vertex count up to and with its feed: the
    /// arrow shows only when the lines show that many vertices.
    pub(crate) arrow_at: Vec<u32>,
    /// The warning crosses of the warned moves (#261).
    pub(crate) marks: Vec<[f32; 6]>,
}

/// Append `cache`'s lines, direction arrows (#2261, `crate::path_arrows`)
/// and warning marks to `d`. Returns false once the vertex budget, which
/// the lines and the marks share, is spent (the caller stops drawing
/// further paths); the truncation is logged, never silent. A full arrow
/// list only stops the arrows.
pub(crate) fn cache_lines(d: &mut PathDraw, cache: &Toolpath, pal: &Semantic, dim: f32, arm: f64) -> bool {
    let out = &mut d.lines;
    let moves = &cache.path.moves;
    let warned = warned_mask(&cache.warnings, moves.len());
    let ink = arrow_colour(pal, dim);
    let mut walk = ArrowWalk::new(arm);
    let mut walking = true;
    for (i, m) in moves.iter().enumerate() {
        let c = move_colour(pal, m.kind, warned.get(i).copied().unwrap_or(false), dim);
        if m.arc.is_some() {
            // Arcs draw as chords (one law, one tolerance story) and
            // take no arrows: the curve itself reads as direction.
            let cs = arc_segments(m);
            if out.len() + 2 * cs.len() + 2 > MAX_OVERLAY_VERTICES {
                over_budget(out);
                return false;
            }
            for (a, b) in cs {
                push_line(out, a, b, c);
            }
            continue;
        }
        if out.len() + 10 > MAX_OVERLAY_VERTICES {
            // A pathological cache (millions of file-loaded moves)
            // must not allocate millions of segments either.
            over_budget(out);
            return false;
        }
        push_line(out, m.from, m.to, c);
        if walking && m.kind == MoveKind::Feed {
            walk.tag(u32::try_from(out.len()).unwrap_or(u32::MAX));
            walking = walk.feed(&mut d.arrows, m.from, m.to, ink);
        }
    }
    if walking {
        walk.finish(&mut d.arrows);
    }
    d.arrow_at = walk.tags().to_vec();
    if warned.is_empty() {
        return true;
    }
    let c = move_colour(pal, MoveKind::Feed, true, dim);
    let r = arm * MARK_ARMS;
    for at in fold_warnings_located(&cache.warnings).into_iter().filter_map(|(_, at)| at) {
        let Some(q) = move_focus(moves, at) else { continue };
        if !push_cross(&mut d.marks, d.lines.len(), q, r, c) {
            return false;
        }
    }
    true
}

/// A 3-axis cross of half-arm `r` at `q`, with `used` vertices of the
/// budget drawn before `out`. False (logged) when the budget is spent.
fn push_cross(out: &mut Vec<[f32; 6]>, used: usize, q: Point3, r: f64, c: [f32; 3]) -> bool {
    if used + out.len() + 6 > MAX_OVERLAY_VERTICES {
        over_budget(out);
        return false;
    }
    for axis in 0..3 {
        let (mut a, mut b) = (q, q);
        match axis {
            0 => (a.x, b.x) = (q.x - r, q.x + r),
            1 => (a.y, b.y) = (q.y - r, q.y + r),
            _ => (a.z, b.z) = (q.z - r, q.z + r),
        }
        push_line(out, a, b, c);
    }
    true
}

/// The refusal mark's half-arm, in chevron arms: twice a warned move's,
/// so "refused here" never reads as "this move is warned" (#261 part 2).
const REFUSAL_ARMS: f64 = 3.0;

/// #261 part 2: the spot a refused generation names, as a cross in the
/// gouge colour. Nothing was generated, so this is the only thing the
/// refusal draws - no path, nothing that could post. A non-finite spot
/// draws nothing.
pub(crate) fn refusal_mark(out: &mut Vec<[f32; 6]>, used: usize, at: [f64; 3], pal: &Semantic, arm: f64) -> bool {
    if !at.iter().all(|v| v.is_finite()) {
        return true;
    }
    // `used` vertices of the budget are drawn before `out`.
    if used + out.len() + 6 > MAX_OVERLAY_VERTICES {
        over_budget(out);
        return false;
    }
    push_cross(out, used, Point3::new(at[0], at[1], at[2]), arm * REFUSAL_ARMS, pal.gouge)
}

/// Where each folded warning line of `cache` looks (#261), aligned with
/// [`crate::operations::fold_warnings`]: the midpoint of the group's
/// first move, `None` for a line that locates nothing or names a move
/// past the path's end.
#[must_use]
pub fn warning_focus(cache: &Toolpath) -> Vec<Option<[f64; 3]>> {
    fold_warnings_located(&cache.warnings)
        .into_iter()
        .map(|(_, at)| at.and_then(|i| move_focus(&cache.path.moves, i)).map(|q| [q.x, q.y, q.z]))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use camcraft_app::cl::{Move, Toolpath as ClPath};
    use camcraft_app::verify::Warning;

    fn p(x: f64, y: f64, z: f64) -> Point3 {
        Point3::new(x, y, z)
    }

    /// Rapid in, plunge, two feeds, rapid out: five moves.
    fn path() -> ClPath {
        let moves = vec![
            Move::new(MoveKind::Rapid, p(0.0, 0.0, 10.0), p(0.0, 0.0, 2.0), None),
            Move::new(MoveKind::Plunge, p(0.0, 0.0, 2.0), p(0.0, 0.0, -1.0), Some(100.0)),
            Move::new(MoveKind::Feed, p(0.0, 0.0, -1.0), p(30.0, 0.0, -1.0), Some(500.0)),
            Move::new(MoveKind::Feed, p(30.0, 0.0, -1.0), p(30.0, 30.0, -1.0), Some(500.0)),
            Move::new(MoveKind::Rapid, p(30.0, 30.0, -1.0), p(30.0, 30.0, 10.0), None),
        ];
        ClPath { moves, ..ClPath::default() }
    }

    /// The colour of the line whose first vertex sits at `a`.
    fn colours_at(out: &[[f32; 6]], a: Point3) -> Vec<[f32; 3]> {
        out.as_chunks::<2>().0.iter()
            .filter(|l| l[0][0] == a.x as f32 && l[0][1] == a.y as f32 && l[0][2] == a.z as f32)
            .map(|l| [l[0][3], l[0][4], l[0][5]])
            .collect()
    }

    #[test]
    fn a_clean_path_draws_exactly_as_before() {
        let pal = &Semantic::OFF;
        let mut d = PathDraw::default();
        assert!(cache_lines(&mut d, &Toolpath::new(path(), Vec::new()), pal, 1.0, 0.6));
        let out = d.lines;
        assert!(d.marks.is_empty(), "no warning mark on a clean path");
        assert!(!out.iter().any(|v| v[3..6] == pal.gouge), "no gouge colour on a clean path");
        assert_eq!(colours_at(&out, p(30.0, 0.0, -1.0)).first(), Some(&pal.feed));
    }

    /// #2261: the direction marks are in their own list, in the arrow
    /// colour, on a warned feed too; no path line wears that colour.
    #[test]
    fn the_arrows_are_a_list_of_their_own_in_the_arrow_colour() {
        let pal = &Semantic::OFF;
        let mut d = PathDraw::default();
        let w = vec![Warning::ShankHit { at: 3, part: false }];
        assert!(cache_lines(&mut d, &Toolpath::new(path(), w), pal, 1.0, 0.6));
        // 60 mm of feed at the 60 mm floor spacing: one arrow at 30 mm,
        // the end of the first feed; the warned second feed is next.
        assert_eq!(d.arrows.len(), 2, "one arrow, one pair");
        assert!(d.arrows.iter().all(|v| v[3..6] == pal.arrow));
        assert_eq!((d.arrows[0][0], d.arrows[0][1]), (30.0, 0.0), "half a spacing into the feed travel");
        assert!(!d.lines.iter().any(|v| v[3..6] == pal.arrow), "the lines carry no arrow");
        assert_eq!(d.lines.len(), 5 * 2, "five move lines");
        assert_eq!(d.marks.len(), 6, "one warning cross, in its own list");
    }

    /// #2261 review finding 2: each arrow records the line count that
    /// draws its feed, so a budget that cuts the lines cuts the arrows of
    /// the cut feeds too.
    #[test]
    fn each_arrow_records_the_lines_that_draw_its_feed() {
        let pal = &Semantic::OFF;
        // Four 60 mm feeds in a row: arrows at 30, 90, 150 and 210 mm.
        let moves = (0..4)
            .map(|k| {
                let x = f64::from(k) * 60.0;
                Move::new(MoveKind::Feed, p(x, 0.0, 0.0), p(x + 60.0, 0.0, 0.0), Some(500.0))
            })
            .collect();
        let mut d = PathDraw::default();
        assert!(cache_lines(&mut d, &Toolpath::new(ClPath { moves, ..ClPath::default() }, Vec::new()), pal, 1.0, 0.6));
        assert_eq!(d.arrows.len(), 2 * 4, "one arrow on each feed");
        assert_eq!(d.arrow_at, [2, 4, 6, 8], "the arrow on feed k needs 2(k+1) line vertices");
    }

    #[test]
    fn warned_moves_wear_the_gouge_colour_and_the_first_gets_a_cross() {
        let pal = &Semantic::OFF;
        // Move 3 is shank-hit; 99 (past the end) must be ignored, not indexed.
        let w = vec![Warning::ShankHit { at: 3, part: false }, Warning::Gouge { at: 99 }];
        let mut d = PathDraw::default();
        assert!(cache_lines(&mut d, &Toolpath::new(path(), w), pal, 1.0, 0.6));
        let out = d.lines;
        assert_eq!(colours_at(&out, p(30.0, 0.0, -1.0)).first(), Some(&pal.gouge), "move 3 is warned");
        assert_eq!(colours_at(&out, p(0.0, 0.0, -1.0)).first(), Some(&pal.feed), "move 2 is not");
        assert_eq!(colours_at(&out, p(0.0, 0.0, 2.0)).first(), Some(&pal.plunge));
        // The cross at move 3's midpoint (30, 15, -1): its X arm starts
        // 0.9 left of it (1.5 chevron arms of 0.6).
        let x_arm = colours_at(&d.marks, p(30.0 - 0.9, 15.0, -1.0));
        assert_eq!(x_arm, vec![pal.gouge], "one cross, in the gouge colour");
    }

    #[test]
    fn each_folded_line_frames_its_first_moves_midpoint() {
        let w = vec![
            Warning::ShankHit { at: 3, part: false },
            Warning::ShankHit { at: 4, part: false },
            Warning::RapidInStock { at: 0 },
            Warning::Gouge { at: 99 },
            Warning::RestUnjudged { at: 2, cells: 1, claims: 1 },
        ];
        let f = warning_focus(&Toolpath::new(path(), w));
        assert_eq!(f, vec![Some([30.0, 15.0, -1.0]), Some([0.0, 0.0, 6.0]), None, None]);
    }

    #[test]
    fn a_refused_spot_draws_one_wide_gouge_cross_and_nothing_when_non_finite() {
        let pal = &Semantic::RED_GREEN;
        let mut out = Vec::new();
        assert!(refusal_mark(&mut out, 0, [10.0, -55.5, 0.0], pal, 0.6));
        assert_eq!(out.len(), 6, "three arms, two vertices each");
        assert!(out.iter().all(|v| v[3..6] == pal.gouge), "the palette's gouge colour");
        // The X arm spans 3 chevron arms each way (1.8 at arm 0.6):
        // twice a warned move's cross, so the two never read alike.
        assert_eq!(colours_at(&out, p(10.0 - 1.8, -55.5, 0.0)), vec![pal.gouge]);
        let mut none = Vec::new();
        assert!(refusal_mark(&mut none, 0, [f64::NAN, 0.0, 0.0], pal, 0.6));
        assert!(none.is_empty(), "a non-finite spot draws nothing");
    }

    #[test]
    fn the_mark_follows_the_colour_vision_palette_and_the_dim() {
        let pal = &Semantic::RED_GREEN;
        let w = vec![Warning::Gouge { at: 2 }];
        let mut d = PathDraw::default();
        assert!(cache_lines(&mut d, &Toolpath::new(path(), w), pal, 0.5, 0.6));
        let g = pal.gouge;
        assert_eq!(colours_at(&d.lines, p(0.0, 0.0, -1.0)).first(), Some(&[g[0] * 0.5, g[1] * 0.5, g[2] * 0.5]));
    }
}
