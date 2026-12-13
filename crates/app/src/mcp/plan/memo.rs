//! Provenance: one checked placement per MCP thread. Fresh recognition
//! and matching still run on every call, including after an edit.
use crate::drilling::Hole;
use crate::geometry::Point3;
use camcraft_plan::floor::{Floors, Reading};
use std::cell::RefCell;
struct Last {
    step: String,
    pos: Point3,
    rot: [f64; 4],
    probe: Floors,
    misses: usize,
    holes: Vec<Hole>,
    rows: Vec<Reading>,
}
thread_local! { static LAST:RefCell<Option<Last>>=const{RefCell::new(None)}; }

pub(super) fn clear() {
    LAST.take();
    camcraft_plan::floor::clear_probe();
}

#[cfg(test)]
thread_local! {
    static PLACEMENTS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}
#[cfg(test)]
mod tests;

// Bound the number of retained sections independently of the number of
// calls. As before, recognition and through-bore confirmation stay outside.
const MAX_ROWS: usize = 512;
impl Last {
    fn section(&mut self, hole: &Hole) -> Reading {
        if let Some(index) = self.holes.iter().position(|h| h == hole) {
            return self.rows[index].clone();
        }
        // Bound kernel allocations as well as the memo. A new boolean may
        // retain operands even after the caller has dropped their handles.
        if self.misses == MAX_ROWS {
            self.probe = Floors::placed(self.step.as_bytes(), self.pos, self.rot);
            self.misses = 0;
            #[cfg(test)]
            PLACEMENTS.set(PLACEMENTS.get() + 1);
        }
        self.misses += 1;
        let row = self.probe.read(hole);
        if row.floor != "cannot tell" && self.rows.len() < MAX_ROWS {
            self.holes.push(*hole);
            self.rows.push(row.clone());
        }
        row
    }
}

pub(super) fn read(
    step: String,
    pos: Point3,
    rot: [f64; 4],
    holes: &[Hole],
) -> (Vec<Reading>, Option<(f64, f64)>) {
    // Take ownership before entering the kernel. A panic or failed boolean
    // must never leave the same kernel available for the next request.
    let mut last = LAST
        .take()
        .filter(|v| v.step == step && v.pos == pos && v.rot == rot)
        .unwrap_or_else(|| {
            #[cfg(test)]
            PLACEMENTS.set(PLACEMENTS.get() + 1);
            Last {
                misses: 0,
                probe: Floors::placed(step.as_bytes(), pos, rot),
                step,
                pos,
                rot,
                holes: Vec::new(),
                rows: Vec::new(),
            }
        });
    let measures = last.probe.area_volume();
    let rows: Vec<_> = holes.iter().map(|h| last.section(h)).collect();
    if measures.is_some() && rows.iter().all(|v| v.floor != "cannot tell") {
        LAST.set(Some(last));
    }
    (rows, measures)
}
