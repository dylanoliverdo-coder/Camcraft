//! #6370: the Drill page's depth summary - the deepest tip Z that the posted
//! program cuts over the listed holes - and its frame cache. The depth comes
//! from the generator's own `drilling::through_tip_run`, the same call the
//! cycle makes; a blind hole stops at its floor. Provenance: our own UI over
//! the motion kernel's drill depth rule (the through-hole rule of machining
//! handbooks); no vendor material.

use std::sync::Arc;

use camcraft_app::drilling::{self as d, BreakThroughFrom, CycleChoice, Hole};
use camcraft_app::tools::{Tool, ToolKind};
use camcraft_app::units::{self, Unit};

/// What the Drill page's inputs say about the deepest tip.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TipSummary {
    /// The Z the deepest tip reaches.
    pub tip_z: f64,
    /// The floor Z of the hole that sets it.
    pub floor_z: f64,
    /// That hole runs through; a blind hole has no break-through or point.
    pub through: bool,
    /// The break-through run as stated (or the default), mm.
    pub run: f64,
    /// The basis the run is measured from.
    pub from: BreakThroughFrom,
    /// The drill point length added to the run, mm (0 from the tip).
    pub point: f64,
}

/// The page's inputs, as the generator reads them.
#[derive(Clone, Copy)]
pub(crate) struct TipInput<'a> {
    pub holes: &'a [Hole],
    /// No radial hole is listed (a mixed list is refused at generate).
    pub cross_empty: bool,
    pub bottom_set: bool,
    pub lathe: bool,
    pub cycle: CycleChoice,
    pub tool: Option<&'a Tool>,
    pub break_through: Option<f64>,
    pub from: BreakThroughFrom,
}

/// The summary, or `None` where the program's depth is not this rule: no
/// holes, a radial hole in the list, a stated Bottom, a Spot cycle (it stops
/// at the entry dimple), an unknown tool or a refused tip angle.
pub(crate) fn tip_summary(i: &TipInput<'_>) -> Option<TipSummary> {
    if i.holes.is_empty() || !i.cross_empty || i.bottom_set || i.cycle == CycleChoice::Spot {
        return None;
    }
    // A lathe's axial drill always measures to the tip, and refuses a stated run.
    let from = if i.lathe { BreakThroughFrom::Tip } else { i.from };
    let run = if i.lathe { None } else { i.break_through };
    let run = run.unwrap_or(d::THROUGH_CLEAR);
    let clear = if run.is_finite() { run.max(0.0) } else { 0.0 };
    let tip_run = i.tool.and_then(|t| d::through_tip_run(t, i.cycle, run, from).ok());
    let mut deepest: Option<TipSummary> = None;
    for h in i.holes.iter().filter(|h| h.floor_z.is_finite()) {
        let (tip_z, point) = if h.through {
            let tip_run = tip_run?;
            (h.floor_z - tip_run, tip_run - clear)
        } else {
            (h.floor_z, 0.0)
        };
        if deepest.is_none_or(|b| tip_z < b.tip_z) {
            deepest = Some(TipSummary { tip_z, floor_z: h.floor_z, through: h.through, run: clear, from, point });
        }
    }
    deepest
}

/// The two lines of the summary, in the document unit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TipLines {
    /// "Deepest tip Z ..." - the value a shop checks.
    pub tip: String,
    /// What makes it up.
    pub detail: String,
}

pub(crate) fn lines(s: &TipSummary, u: Unit) -> TipLines {
    let basis = match s.from {
        BreakThroughFrom::FullDiameter => "full diameter",
        BreakThroughFrom::Tip => "tip",
    };
    let detail = if s.through {
        format!(
            "Floor Z {}, break-through {} from the {basis}, point extension {}",
            units::len(s.floor_z, u, 3),
            units::len(s.run, u, 3),
            units::len(s.point, u, 3)
        )
    } else {
        format!("Floor Z {}, a blind hole: the tip stops at its floor", units::len(s.floor_z, u, 3))
    };
    TipLines { tip: format!("Deepest tip Z {}", units::len(s.tip_z, u, 3)), detail }
}

/// What the lines were built from (#2238: the cache key is the input).
struct Key {
    holes: Vec<Hole>,
    cross_empty: bool,
    bottom_set: bool,
    lathe: bool,
    cycle: CycleChoice,
    tool: Option<(ToolKind, u64, u64)>,
    break_through: Option<u64>,
    from: BreakThroughFrom,
    unit: Unit,
}

fn tool_key(t: Option<&Tool>) -> Option<(ToolKind, u64, u64)> {
    t.map(|t| (t.kind, t.diameter.to_bits(), t.tip_angle.to_bits()))
}

impl Key {
    fn is(&self, i: &TipInput<'_>, unit: Unit) -> bool {
        self.holes == i.holes
            && self.cross_empty == i.cross_empty
            && self.bottom_set == i.bottom_set
            && self.lathe == i.lathe
            && self.cycle == i.cycle
            && self.tool == tool_key(i.tool)
            && self.break_through == i.break_through.map(f64::to_bits)
            && self.from == i.from
            && self.unit == unit
    }
}

/// The summary lines of the page's draft, held on `State` (frame cache):
/// a still frame compares the inputs and builds nothing.
#[derive(Default)]
pub(crate) struct DrillTipCache {
    entry: Option<(Key, Option<Arc<TipLines>>)>,
    builds: usize,
}

impl DrillTipCache {
    pub(crate) fn read(&mut self, i: &TipInput<'_>, unit: Unit) -> Option<Arc<TipLines>> {
        let _span = crate::frame_cost::span("ui/properties.op.fields.drill_tip");
        if let Some((key, lines)) = &self.entry
            && key.is(i, unit)
        {
            return lines.clone();
        }
        let lines = tip_summary(i).map(|s| Arc::new(lines(&s, unit)));
        let key = Key {
            holes: i.holes.to_vec(),
            cross_empty: i.cross_empty,
            bottom_set: i.bottom_set,
            lathe: i.lathe,
            cycle: i.cycle,
            tool: tool_key(i.tool),
            break_through: i.break_through.map(f64::to_bits),
            from: i.from,
            unit,
        };
        self.entry = Some((key, lines.clone()));
        self.builds += 1;
        lines
    }

    /// How many times the lines were built (a still frame adds none).
    #[cfg(test)]
    pub(crate) fn builds(&self) -> usize {
        self.builds
    }
}
