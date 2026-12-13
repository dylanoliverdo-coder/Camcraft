//! Provenance: CamCraft stock_sim. Expensive checks belong downstream of the list.
use camcraft_geometry::geometry::Point3;
use camcraft_sim::stock_sim::{
    Backend, CarriedStock, FIELD_BAND, LatticeTurn, SimOp, Stock, StockError,
};

/// Finite stock for a pose change or undercut, column stock for top-only work.
pub fn blank(lo: Point3, hi: Point3, cell: f64, finite: bool) -> Result<Stock, StockError> {
    if finite {
        Stock::field_box(lo, hi, cell, FIELD_BAND)
    } else {
        Stock::block(Backend::Column, lo.x, lo.y, hi.x, hi.y, hi.z, cell)
    }
}
/// Replay only a materialised path, keeping sibling branches independent.
pub fn cut(parent: &Stock, ops: &[SimOp]) -> Result<Stock, StockError> {
    let mut child = parent.clone();
    child.simulate(ops)?;
    Ok(child)
}
pub fn turn(stock: CarriedStock, turn: &LatticeTurn) -> Result<CarriedStock, String> {
    stock.carry(turn)
}
