//! Selected singleton preservation and retained thin crossings (#4649).
//! Gate map: covers app::commands::import_dxf, app::operation
//! (chamfer_sketch, contour_sketch_pick, generate), app::posting.
//! Provenance: exact synthetic triangles and nested squares.

use super::*;

#[test]
fn r7b_thin_stem_crossing_refuses_both_roles_orders_and_translations() {
    let mut batch = Batch::default();
    for at in [0.0,2968.0] {
        for swap in [false,true] {
            for reverse in [false,true] {
                let a = polygon("first", &[(-0.000012+at,-500.0+at),(at,-500.0+at),(at,at)]);
                let b = polygon("second", &[(0.000001+at,-500.0+at),(4.0+at,-500.0+at),(4.0+at,4.0+at),
                    (-4.0+at,4.0+at),(-4.0+at,-4.0+at),(0.000001+at,-4.0+at)]);
                let docs = if swap { vec![drawing("rim",b),drawing("other",a)] }
                    else { vec![drawing("rim",a),drawing("other",b)] };
                batch.run(&format!("thin-stem-crossing-at-{at}-roles-{swap}-reverse-{reverse}"),&docs,
                    &Settings { reverse,stock_center:Point2::new(at,at),placement:Point2::new(-at,-at),..Settings::default() },
                    Expected::Refuse { reason:"sampled boundaries conflict",labels:&[0,1] });
            }
        }
    }
}

#[test]
fn r7b_thin_stem_stopping_on_lower_edge_records_the_unchanged_touch_rule() {
    let mut batch = Batch::default();
    for at in [0.0,2968.0] {
        for swap in [false,true] {
            for reverse in [false,true] {
                let a = polygon("first", &[(-0.000012+at,-500.0+at),(at,-500.0+at),(at,-4.0+at)]);
                let b = polygon("second", &[(0.000001+at,-500.0+at),(4.0+at,-500.0+at),(4.0+at,4.0+at),
                    (-4.0+at,4.0+at),(-4.0+at,-4.0+at),(0.000001+at,-4.0+at)]);
                let docs = if swap { vec![drawing("rim",b),drawing("other",a)] }
                    else { vec![drawing("rim",a),drawing("other",b)] };
                batch.run(&format!("thin-stem-edge-stop-at-{at}-roles-{swap}-reverse-{reverse}"),&docs,
                    &Settings { reverse,stock_center:Point2::new(at,at),placement:Point2::new(-at,-at),..Settings::default() },Expected::Generate);
            }
        }
    }
}

fn square_and_triangle(height: f64) -> Drawing {
    let (square, sq) = polygon("square", &[(25.0,0.0),(35.0,0.0),(35.0,10.0),(25.0,10.0)]);
    let (triangle, tri) = polygon("thin", &[(0.0,0.0),(20.0,0.0),(10.0,height)]);
    Drawing { name:"rim",entities:format!("{square}{triangle}"),chains:vec![sq,tri] }
}

#[test]
fn r7b_empty_selected_triangle_refuses_whole_and_both_pick_orders() {
    let mut batch = Batch::default();
    for (whole,reverse) in [(true,false),(false,false),(false,true)] {
        batch.run(&format!("empty-selected-triangle-whole-{whole}-reverse-{reverse}"), &[square_and_triangle(0.0000003)],
            &Settings { whole,reverse,side:Side::Auto,..Settings::default() },
            Expected::Refuse { reason:"too thin to keep on the grid",labels:&[1] });
    }
}

#[test]
fn r7b_nonempty_thin_triangle_keeps_its_own_ride() {
    let mut batch = Batch::default();
    // Three grid units of height keep positive area. A grid emptiness
    // refusal must not become a blanket small-feature refusal.
    for (whole,reverse) in [(true,false),(false,false),(false,true)] {
        batch.run(&format!("nonempty-thin-triangle-whole-{whole}-reverse-{reverse}"), &[square_and_triangle(0.000003)],
            &Settings { whole,reverse,side:Side::Auto,..Settings::default() },Expected::Generate);
    }
}

#[test]
fn r7b_nested_squares_at_origin_and_far_stock_keep_the_same_admission() {
    let mut batch = Batch::default();
    for at in [0.0,9999999.0] {
        for reverse in [false,true] {
            // Source geometry stays local and within the DXF reader's
            // limit. Stock placement supplies the world translation;
            // MoveSketch's 1e6 local-offset limit is not bypassed.
            batch.run(&format!("nested-squares-stock-x-{at}-reverse-{reverse}"), &[
                drawing("rim",square("outer",-10.0,10.0)),drawing("other",square("inner",-5.0,5.0)),
            ],&Settings { reverse,stock_center:Point2::new(at,0.0),..Settings::default() },Expected::Generate);
        }
    }
}
