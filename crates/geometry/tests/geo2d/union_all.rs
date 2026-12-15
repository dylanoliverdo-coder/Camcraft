//! Provenance: #3035 regression tests for tree-chunked `Region::union_all`.
//!
//! Gate map: covers camcraft_geometry::geo2d (Region::union_all, hole pairing,
//! disjoint convergence).

use super::rect;
use camcraft_geometry::geo2d::Region;

#[test]
fn union_all_keeps_holes_and_terminates_over_many_disjoint_and_overlapping_loops() {
    // Frame formed by >512 overlapping bars around a central 20x20 hole:
    // exercises tree chunking (`> 512`), total outer area 60x60 minus 20x20 = 3200.
    let mut frame_bars = Vec::new();
    for i in 0..140 {
        let off = i as f64 * (20.0 / 139.0);
        frame_bars.push(rect(off, 0.0, off + 22.0, 20.0));
        frame_bars.push(rect(off, 40.0, off + 22.0, 60.0));
        frame_bars.push(rect(0.0, off, 20.0, off + 22.0));
        frame_bars.push(rect(40.0, off, 60.0, off + 22.0));
    }
    // Add corners to complete the 60x60 ring with 20..40 x 20..40 hole.
    frame_bars.push(rect(20.0, 0.0, 60.0, 20.0));
    frame_bars.push(rect(20.0, 40.0, 60.0, 60.0));
    frame_bars.push(rect(0.0, 20.0, 20.0, 60.0));
    frame_bars.push(rect(40.0, 20.0, 60.0, 60.0));
    assert!(frame_bars.len() > 512);

    let frame = Region::union_all(frame_bars).expect("frame union_all");
    assert_eq!(frame.loops().len(), 2, "frame keeps one outer and one hole");
    assert!((frame.area() - 3200.0).abs() < 1e-6, "frame area {}", frame.area());

    // 600 disjoint 1x1 squares (> 512): must terminate and sum to 600.0 mm^2.
    let disjoint: Vec<_> = (0..600)
        .map(|k| {
            let x = (k % 30) as f64 * 5.0;
            let y = (k / 30) as f64 * 5.0;
            rect(x, y, x + 1.0, y + 1.0)
        })
        .collect();
    let grid = Region::union_all(disjoint).expect("disjoint union_all");
    assert_eq!(grid.loops().len(), 600);
    assert!((grid.area() - 600.0).abs() < 1e-6, "grid area {}", grid.area());
}
