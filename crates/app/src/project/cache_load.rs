//! Load a cached toolpath from a project file and detect dropped
//! move-indexed records (#9714). When a saved compensation span,
//! probing touch, threading cycle, or plasma cut record fails its
//! sanity check against the loaded moves, the loader drops the invalid
//! record, clears the operation stamp so the operation reads Stale,
//! and records a load note.
//! Provenance: our own `.camproj` loader; no vendor material.

use super::{CompSpanDto, CycleDto, GenStamp, OperationDto, PathDto, ProjectError, ToolpathCache};
use crate::cl::{CompSpan, Toolpath};

/// The loaded toolpath cache and an optional load note when invalid
/// move-indexed records were dropped.
pub(super) struct LoadedCache {
    pub cache: ToolpathCache,
    pub note: Option<String>,
}

/// Decode and validate one operation's cached path and stamp. When load
/// drops any invalid move-indexed record, clear the stamp to `None` and
/// append the load note to `notes` (which `wire.rs` logs).
pub(super) fn load_for_op(
    odto: &OperationDto,
    op_name: &str,
    notes: &mut Vec<String>,
) -> Result<(Option<ToolpathCache>, Option<GenStamp>), ProjectError> {
    let Some(decoded) = super::cache_codec::decode_cache(odto, op_name)? else {
        return Ok((None, odto.stamp.map(GenStamp)));
    };
    let loaded = load(&decoded, op_name);
    let stamp = match loaded.note {
        Some(note) => {
            notes.push(note);
            None
        }
        None => odto.stamp.map(GenStamp),
    };
    Ok((Some(loaded.cache), stamp))
}

/// Build a [`ToolpathCache`] from `dto`. If any move-indexed record
/// (`comps`, `probes`, `threads`, or `plasma`) fails its sanity check
/// against the loaded moves, or if a compensation span overlaps an
/// earlier span, drop the invalid record and return a note so the
/// caller clears the operation stamp.
pub(super) fn load(dto: &PathDto, op_name: &str) -> LoadedCache {
    let mut path = Toolpath::new(dto.moves.iter().map(|m| m.to_move()).collect());
    path.cycles = dto.cycles.iter().copied().map(CycleDto::to_cycle).collect();
    path.notes = dto.notes.clone();
    let mut sane_comps: Vec<CompSpan> = dto
        .comps
        .iter()
        .map(CompSpanDto::to_span)
        .filter(|c| c.is_sane(&path.moves))
        .collect();
    sane_comps.sort_by_key(|c| c.first);
    let mut kept_comps: Vec<CompSpan> = Vec::with_capacity(sane_comps.len());
    for span in sane_comps {
        if kept_comps.last().is_some_and(|prev| span.first <= prev.last) {
            continue;
        }
        kept_comps.push(span);
    }
    path.comps = kept_comps;
    path.probes = super::touch_dto::load(&dto.probes, &path.moves);
    path.threads = dto
        .threads
        .iter()
        .filter_map(|t| t.to_cycle(&path.moves))
        .collect();
    path.breaks = super::break_dto::load(&dto.breaks);
    path.plasma = dto.plasma.as_ref().and_then(|p| p.load(&path.moves));
    path.skipped = dto.skipped;
    path.lost = dto.lost.clone();

    let mut dropped: Vec<&'static str> = Vec::new();
    if path.comps.len() < dto.comps.len() {
        dropped.push("compensation spans");
    }
    if path.probes.len() < dto.probes.len() {
        dropped.push("probing touches");
    }
    if path.threads.len() < dto.threads.len() {
        dropped.push("threading cycles");
    }
    if dto.plasma.is_some() && path.plasma.is_none() {
        dropped.push("plasma cut record");
    }

    let note = if dropped.is_empty() {
        None
    } else {
        let what = dropped.join(", ");
        Some(format!(
            "operation '{op_name}': dropped invalid {what} on load; generate the operation again before posting"
        ))
    };

    LoadedCache {
        cache: ToolpathCache::new(path, dto.warnings.clone()),
        note,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::{MoveDto, MoveKindDto};
    use serde_json::json;

    fn one_feed_path() -> PathDto {
        PathDto {
            moves: vec![MoveDto {
                kind: MoveKindDto::Feed,
                from: [0.0, 0.0, 0.0],
                to: [10.0, 0.0, 0.0],
                feed: Some(500.0),
                arc: None,
                axis: None,
                rotary: None,
            }],
            warnings: Vec::new(),
            cycles: Vec::new(),
            notes: Vec::new(),
            comps: Vec::new(),
            threads: Vec::new(),
            probes: Vec::new(),
            breaks: Vec::new(),
            plasma: None,
            skipped: 0,
            lost: Vec::new(),
        }
    }

    #[test]
    fn unsane_probe_touch_is_dropped_with_note() {
        let mut dto = one_feed_path();
        dto.probes.push(
            serde_json::from_value(json!({
                "index": 99,
                "target": [10.0, 0.0, 0.0]
            }))
            .expect("probe dto"),
        );
        let loaded = load(&dto, "Probe1");
        assert!(loaded.cache.path.probes.is_empty());
        let note = loaded.note.expect("load note");
        assert!(note.contains("Probe1") && note.contains("probing touches"), "{note}");
    }

    #[test]
    fn unsane_thread_cycle_is_dropped_with_note() {
        let mut dto = one_feed_path();
        dto.threads.push(
            serde_json::from_value(json!({
                "start": [0.0, 0.0, 0.0],
                "end": [0.0, 0.0, -10.0],
                "major_diameter": 10.0,
                "minor_diameter": 8.5,
                "lead": 1.5,
                "height": 0.75,
                "first_depth": 0.25,
                "min_depth": 0.1,
                "finish_allowance": 0.05,
                "infeed_angle": 29.5,
                "spring_passes": 1,
                "pull_out": 1.5,
                "first": 99,
                "last": 100
            }))
            .expect("thread dto"),
        );
        let loaded = load(&dto, "Thread1");
        assert!(loaded.cache.path.threads.is_empty());
        let note = loaded.note.expect("load note");
        assert!(note.contains("Thread1") && note.contains("threading cycles"), "{note}");
    }

    #[test]
    fn unsane_plasma_cut_is_dropped_with_note() {
        let mut dto = one_feed_path();
        dto.plasma = Some(
            serde_json::from_value(json!({
                "kerf": 1.2,
                "control_comp": false,
                "pierce_height": 3.0,
                "cut_height": 1.5,
                "pierce_delay": 0.5,
                "auto_feed": false,
                "reversed": false,
                "edge_start": false,
                "torches": [{
                    "contour": 0,
                    "role": "outer",
                    "on": 99,
                    "off": 100
                }]
            }))
            .expect("plasma dto"),
        );
        let loaded = load(&dto, "Plasma1");
        assert!(loaded.cache.path.plasma.is_none());
        let note = loaded.note.expect("load note");
        assert!(note.contains("Plasma1") && note.contains("plasma cut record"), "{note}");
    }

    fn feed_move(from: [f64; 3], to: [f64; 3]) -> MoveDto {
        MoveDto {
            kind: MoveKindDto::Feed,
            from,
            to,
            feed: Some(500.0),
            arc: None,
            axis: None,
            rotary: None,
        }
    }

    #[test]
    fn overlapping_comp_spans_are_dropped_with_note() {
        let m0 = feed_move([0.0, 0.0, 0.0], [10.0, 0.0, 0.0]);
        let m1 = feed_move([10.0, 0.0, 0.0], [20.0, 0.0, 0.0]);
        let m2 = feed_move([20.0, 0.0, 0.0], [30.0, 0.0, 0.0]);
        let span_a: CompSpanDto = serde_json::from_value(json!({
            "side": "left",
            "radius": 3.0,
            "wear": false,
            "first": 0,
            "last": 1,
            "programmed": [&m0, &m1]
        }))
        .expect("span a");
        let span_b: CompSpanDto = serde_json::from_value(json!({
            "side": "left",
            "radius": 3.0,
            "wear": false,
            "first": 1,
            "last": 2,
            "programmed": [&m1, &m2]
        }))
        .expect("span b");

        // Supply in reverse order to verify sort-by-first before overlap drop.
        let mut dto = one_feed_path();
        dto.moves = vec![m0, m1, m2];
        dto.comps = vec![span_b, span_a];

        let loaded = load(&dto, "Contour1");
        assert_eq!(loaded.cache.path.comps.len(), 1);
        assert_eq!(loaded.cache.path.comps[0].first, 0);
        assert_eq!(loaded.cache.path.comps[0].last, 1);
        let note = loaded.note.expect("load note");
        assert!(note.contains("Contour1") && note.contains("compensation spans"), "{note}");
    }
}
