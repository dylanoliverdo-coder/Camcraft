//! The viewport Measure tool's draft (#5176): while it is armed, a Face,
//! Edge or Vertex click lands here instead of in the open operation's
//! geometry - one pick reads its feature, a second reads the pair, a third
//! starts a new pair. The readings and their words are the app's
//! (`camcraft_app::pick::measure`), the same the MCP `measure` tool gives.
//! View state only: nothing here writes the world or the History. The
//! draft keeps the picks as ids and reads them again whenever the document,
//! the active setup or the frame changes, so the panel never shows an old
//! number as current; a pick that is gone is dropped and said so.
//!
//! Provenance: our own UI over our own pick API; no vendor material.

use camcraft_app::operation::GeoSel;
use camcraft_app::pick::measure::{self, Frame};

use crate::state::{GeoPick, State};

/// What the panel says while no pick is taken.
pub const PROMPT: &str = "Measure: click a face, an edge or a point in the view";
/// The status when the tool closes.
pub const OFF: &str = "Measure: off";
/// The frame-cost name of one read of the panel's lines (#2238): it runs
/// only when the cache key changed, never on a still frame.
pub const READ_SPAN: &str = "ui/measure.read";

/// The readings as last read, and what they were read for.
#[derive(Clone, Debug, Default, PartialEq)]
struct Cache {
    key: (u64, Option<String>, Frame),
    lines: Vec<String>,
}

/// The Measure tool's view state (held in the viewport bar's state).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MeasureDraft {
    /// Viewport feature clicks go to the tool.
    pub armed: bool,
    /// One or two picks, in click order.
    pub picks: Vec<GeoSel>,
    /// The frame the numbers are shown in (the WCS by default).
    pub frame: Frame,
    /// Why a pick was dropped (it is no longer in the document).
    pub dropped: Option<String>,
    /// The pick mode arming replaced, and the one it set.
    mode: Option<(GeoPick, GeoPick)>,
    cache: Option<Cache>,
}

/// Is the tool taking viewport clicks?
#[must_use]
pub fn collecting(state: &State) -> bool {
    state.handle_bar.measure.armed
}

/// Arm the tool: the other pick drafts stop (one collects at a time), and
/// the Model pick mode turns to Edge so clicks take features.
pub fn arm(state: &mut State) {
    crate::pick_collectors::activate(state, crate::pick_collectors::Collector::Measure);
    let d = &mut state.handle_bar.measure;
    d.armed = true;
    d.picks.clear();
    d.dropped = None;
    d.cache = None;
    if state.geo_pick == GeoPick::Model {
        d.mode = Some((GeoPick::Model, GeoPick::Edge));
        state.geo_pick = GeoPick::Edge;
    }
    *state.status = PROMPT.to_owned();
}

/// Close the tool: its picks go, and the pick mode it replaced comes back
/// unless the user changed it meanwhile.
pub fn disarm(state: &mut State) {
    let d = &mut state.handle_bar.measure;
    if !d.armed {
        return;
    }
    let mode = d.mode.take();
    let frame = d.frame;
    *d = MeasureDraft { frame, ..MeasureDraft::default() };
    if let Some((before, set)) = mode
        && state.geo_pick == set
    {
        state.geo_pick = before;
    }
    state.clear_pick_highlight();
    *state.status = OFF.to_owned();
}

/// #6941: the one switch of the Display menu row, the `I` key and the
/// Search commands entry: arm the tool when it is off, close it when it is
/// on. Returns whether it collects now.
pub fn toggle(state: &mut State) -> bool {
    if collecting(state) {
        disarm(state);
    } else {
        arm(state);
    }
    collecting(state)
}

/// Drop the picks; the tool keeps collecting.
pub fn clear(state: &mut State) {
    let d = &mut state.handle_bar.measure;
    d.picks.clear();
    d.dropped = None;
    d.cache = None;
    *state.status = PROMPT.to_owned();
}

/// Show the numbers in `frame`.
pub fn set_frame(state: &mut State, frame: Frame) {
    state.handle_bar.measure.frame = frame;
}

/// One viewport pick: read at once (a pick that gives no reading is
/// refused by name and changes nothing), then kept as the first or second
/// of a pair; a third starts a new pair.
pub fn take(state: &mut State, pick: GeoSel) {
    match measure::read(&state.world, &pick) {
        Ok(m) => {
            let d = &mut state.handle_bar.measure;
            if d.picks.len() >= 2 {
                d.picks.clear();
            }
            d.picks.push(pick);
            d.dropped = None;
            d.cache = None;
            let n = d.picks.len();
            *state.status = format!("Measure: {} ({} of 2)", m.label, n);
        }
        Err(why) => *state.status = format!("Measure: {why}"),
    }
}

/// The panel's lines: the frame notes, each pick's reading, the pair's,
/// and a dropped pick's note - read again when the document version, the
/// active setup or the frame changed since the last read.
pub fn lines(state: &mut State) -> Vec<String> {
    let key = (state.doc_version, camcraft_app::setup::active(&state.world), state.handle_bar.measure.frame);
    if let Some(c) = state.handle_bar.measure.cache.as_ref().filter(|c| c.key == key) {
        return c.lines.clone();
    }
    let _span = crate::frame_cost::span(READ_SPAN);
    let frame = key.2;
    let w = &state.world;
    let mut kept = Vec::new();
    let mut read = Vec::new();
    let mut dropped = state.handle_bar.measure.dropped.clone();
    for g in &state.handle_bar.measure.picks {
        match measure::read(w, g) {
            Ok(m) => {
                kept.push(g.clone());
                read.push(m);
            }
            Err(why) => dropped = Some(why),
        }
    }
    let mut out = Vec::new();
    if read.is_empty() {
        out.push(PROMPT.to_owned());
    } else {
        out.extend(measure::frame_notes(w, frame));
        for m in &read {
            out.extend(measure::lines(w, frame, m));
        }
        if let [a, b] = read.as_slice() {
            out.push(String::from("Between the two picks:"));
            out.extend(measure::pair_lines(w, frame, a, b));
        }
    }
    if let Some(why) = &dropped {
        out.push(why.clone());
    }
    let d = &mut state.handle_bar.measure;
    d.picks = kept;
    d.dropped = dropped;
    d.cache = Some(Cache { key, lines: out.clone() });
    out
}
