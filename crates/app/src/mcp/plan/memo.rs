//! Provenance: one completed solid query per MCP thread. Fresh recognition
//! and matching still run on every call, including after an edit.
use crate::drilling::Hole;
use crate::geometry::Point3;
use camcraft_plan::floor::{Floors, Reading};
use std::cell::RefCell;
struct Last {
    step: String,
    pos: Point3,
    rot: [f64; 4],
    holes: Vec<Hole>,
    rows: Vec<Reading>,
}
thread_local! { static LAST:RefCell<Option<Last>>=const{RefCell::new(None)}; }

pub(super) fn clear() {
    LAST.take();
    camcraft_plan::floor::clear_probe();
}

pub(super) fn read(step: String, pos: Point3, rot: [f64; 4], holes: &[Hole]) -> Vec<Reading> {
    if holes.is_empty() {
        return vec![];
    }
    if let Some(rows) = LAST.with_borrow(|m| {
        m.as_ref()
            .filter(|v| v.step == step && v.pos == pos && v.rot == rot && v.holes == holes)
            .map(|v| v.rows.clone())
    }) {
        return rows;
    }
    let mut probe = Floors::placed(step.as_bytes(), pos, rot);
    let rows: Vec<_> = holes.iter().map(|h| probe.read(h)).collect();
    if rows.iter().all(|v| v.floor != "cannot tell") {
        LAST.set(Some(Last {
            step,
            pos,
            rot,
            holes: holes.to_vec(),
            rows: rows.clone(),
        }));
    }
    rows
}
