//! The notes and stop messages of the whole-model 2D contour (#2436, #2539),
//! shared by the plain and the protected planner so that the two say the
//! same words: a ring with no floor level, a ring note handed on to the
//! user, and the three stops of the band loop. Provenance: our own message
//! texts over the 2.5D Z-level band plan; no vendor material consulted.

use crate::geo2d::{Point2, Region};

use super::contour::PreparedBand;
use super::contour_depth::Ladder;
use super::contour_entry::say;
use super::face::GenError;

/// The in-between band (the outline changes between the last cut level
/// `ceiling` and the next flat level `z_next`) has no floor level.
pub(super) fn no_floor_between(z_next: f64, ceiling: f64) -> String {
    format!(
        "whole-model contour: the outline changes between Z {z_next:.3} and Z {ceiling:.3} but has \
         no floor level there - that wall is not cut; reduce the stepdown"
    )
}

/// The boundary controls leave no region to cut at `z` after a band.
pub(super) fn no_region_at(ceiling: f64, bottom: f64, z: f64, e: &GenError) -> String {
    format!(
        "whole-model contour stopped at Z {ceiling:.3} (Bottom Z {bottom:.3}): \
         no machinable region at Z {z:.3} ({e})"
    )
}

/// The band limit stopped the loop with the levels from `z` down left.
pub(super) fn band_limit(ceiling: f64, bottom: f64, z: f64) -> String {
    format!(
        "whole-model contour stopped at Z {ceiling:.3} (Bottom Z {bottom:.3}): \
         too many outline changes above Z {z:.3}"
    )
}

/// Per ring of `band`: a hole ring (a bore) that a hole of the next band's
/// cut region `next` continues below (#2539). Its ring note ("levels below
/// skipped") is not handed on: the next band cuts those levels in the
/// narrower bore. `d` is the tool radius plus the stock to leave, the
/// offset of the band's own rings.
pub(super) fn continued_bores(band: &PreparedBand, next: &Region, d: f64) -> Result<Vec<bool>, GenError> {
    let holes: Vec<Point2> =
        next.offset(d)?.loops().iter().filter(|l| !l.is_ccw()).filter_map(|l| l.points().first().copied()).collect();
    let mut out = Vec::with_capacity(band.loops.len());
    for l in &band.loops {
        let inside = !l.is_ccw() && {
            let disk = Region::new(vec![l.clone()])?;
            holes.iter().any(|&q| disk.contains(q))
        };
        out.push(inside);
    }
    Ok(out)
}

/// Hand the ring notes of `band` on to the user. `continued` is `None` for
/// the last band; else the band goes on below, so the notes of its outer
/// rings are dropped (the next band takes those rings), and those of the
/// bores marked in `continued` ([`continued_bores`]).
pub(super) fn forward_band_notes(
    band: &PreparedBand,
    lad: &Ladder,
    remaining_last: f64,
    continued: Option<&[bool]>,
    ring_notes: Vec<String>,
    lead_notes: &mut Vec<String>,
) {
    let mut it = ring_notes.into_iter();
    for (li, l) in band.loops.iter().enumerate() {
        if !lad.walks(li, remaining_last)
            && let Some(n) = it.next()
        {
            let dropped = continued.is_some_and(|c| l.is_ccw() || c.get(li).copied().unwrap_or(false));
            if !dropped {
                say(lead_notes, n);
            }
        }
    }
}

/// A band that stops at the next flat level `z_next` and still emits floor
/// passes: an outer ring that stops there and has no floor level above it
/// gets no pass, and the re-slice does not return to it (#2538). Name the
/// uncut Z range of each such ring.
pub(super) fn note_rings_without_floor(
    band: &PreparedBand,
    lad: &Ladder,
    trimmed: &Ladder,
    z_next: f64,
    ceiling: f64,
    lead_notes: &mut Vec<String>,
) {
    for (li, l) in band.loops.iter().enumerate() {
        if !l.is_ccw() || lad.walks(li, z_next) || !trimmed.ring(li).is_empty() {
            continue;
        }
        let at = band.plan.get(li).and_then(|r| r.first().copied()).unwrap_or(Point2::new(0.0, 0.0));
        say(
            lead_notes,
            format!(
                "whole-model contour: the ring at ({:.3}, {:.3}) has no floor level between Z {z_next:.3} \
                 and Z {ceiling:.3} - that wall is not cut; reduce the stepdown",
                at.x, at.y
            ),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One space between words: no run of the source indent in the text.
    fn one_line(s: &str) {
        assert!(!s.contains("  ") && !s.contains('\n'), "{s:?}");
    }

    #[test]
    fn the_in_between_note_reads_as_one_line() {
        let s = no_floor_between(5.0, 20.0);
        one_line(&s);
        assert!(s.contains("between Z 5.000 and Z 20.000 but has no floor level there"), "{s}");
    }

    #[test]
    fn the_region_stop_reads_as_one_line() {
        let s = no_region_at(20.0, 0.0, 18.0, &GenError::Empty("empty footprint".into()));
        one_line(&s);
        assert!(s.contains("stopped at Z 20.000 (Bottom Z 0.000): no machinable region at Z 18.000"), "{s}");
    }

    #[test]
    fn the_band_limit_stop_names_the_level_left() {
        let s = band_limit(12.0, 0.0, 8.0);
        one_line(&s);
        assert!(s.contains("stopped at Z 12.000 (Bottom Z 0.000): too many outline changes above Z 8.000"), "{s}");
    }
}
