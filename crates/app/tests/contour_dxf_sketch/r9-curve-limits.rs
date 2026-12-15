//! Drawn-circle clearance and pre-grid chord conflicts for chamfer (#4649).
//! Gate map: covers app::commands::import_dxf, app::operation
//! (chamfer_sketch, generate), app::posting.
//! Provenance: synthetic circles and exact binary64 orientation arithmetic.

use super::*;

fn circle_shape(x: f64, y: f64, radius: f64, layer: &'static str) -> (String,Chain) {
    (format!("0\nCIRCLE\n8\n{layer}\n10\n{x}\n20\n{y}\n40\n{radius}\n"),
        Chain { layer,corners:Vec::new(),segments:1 })
}

// These fixture coordinates have denominators dividing 2^60. Check that
// claim on the actual samples, then use checked integer products. The
// tested chord is short, so its determinants fit comfortably in i128.
fn exact_coordinate(value: f64) -> i128 {
    const SCALE: f64=1_152_921_504_606_846_976.0; // 2^60, exactly representable
    assert!(value.is_finite() && value.abs()<=4.0);
    let scaled=value*SCALE;
    assert_eq!(scaled.fract(),0.0,"fixture sample must have an exact common denominator");
    let integer=scaled as i128;
    assert_eq!(integer as f64/SCALE,value,"exact source-coordinate round trip");
    integer
}

fn exact_orientation(a: Point2,b: Point2,p: Point2) -> i128 {
    let dx=exact_coordinate(b.x).checked_sub(exact_coordinate(a.x)).expect("dx");
    let dy=exact_coordinate(b.y).checked_sub(exact_coordinate(a.y)).expect("dy");
    let px=exact_coordinate(p.x).checked_sub(exact_coordinate(a.x)).expect("px");
    let py=exact_coordinate(p.y).checked_sub(exact_coordinate(a.y)).expect("py");
    dx.checked_mul(py).and_then(|left|dy.checked_mul(px).and_then(|right|left.checked_sub(right)))
        .expect("fixture determinant fits i128")
}

fn prove_pre_grid_conflict(case: &str,inner: &[Point2],outer: &[Point2]) {
    assert_eq!(inner.len(),141,"actual R2 samples at tolerance 0.01");
    assert_eq!(outer.len(),199,"actual R4 samples at tolerance 0.01");
    let (a,b,p)=(outer[29],outer[30],inner[21]);
    assert!(outer.iter().all(|&point|exact_orientation(a,b,point)>=0),
        "chord 29 must actually support the native sampled outer polygon");
    let cross=exact_orientation(a,b,p);
    assert!(cross<0,"actual inner sample must already cross before grid rounding");
    let midpoint=Point2::new((inner[91].x+inner[92].x)/2.0,(inner[91].y+inner[92].y)/2.0);
    assert!(midpoint.x.hypot(midpoint.y)<0.05,"same inner edge supplies a deep interior interval");
    let apothem=4.0*(std::f64::consts::PI/199.0).cos();
    assert!(apothem>3.99 && apothem-midpoint.x.hypot(midpoint.y)>3.94);
    record(case,"pre_grid_curve_witness",json!({"inner_vertex":21,"outer_chord":[29,30],
        "orientation_numerator":cross.to_string(),"orientation_denominator_power_of_two":120,
        "point_bits":[p.x.to_bits(),p.y.to_bits()],
        "chord_bits":[[a.x.to_bits(),a.y.to_bits()],[b.x.to_bits(),b.y.to_bits()]],
        "inside_edge":[91,92],"inside_midpoint":[midpoint.x,midpoint.y],"clearance_lower_bound":3.94}));
}

fn curve_matrix(tag: &str,x: f64,y: f64,expected: Expected<'_>,prove_sampling: bool) {
    let mut batch=Batch::default();
    for whole in [true,false] {
        for reverse in [false,true] {
            let inner=circle_shape(x,y,2.0,"inner");
            let outer=circle_shape(0.0,0.0,4.0,"outer");
            let inner_index=usize::from(whole&&reverse);
            let docs=if whole {
                let (first,second)=if reverse {(outer,inner)}else{(inner,outer)};
                vec![Drawing { name:"rim",entities:format!("{}{}",first.0,second.0),
                    chains:vec![first.1,second.1] }]
            } else { vec![drawing("rim",inner),drawing("other",outer)] };
            let case=format!("sampled-curve-{tag}-whole-{whole}-reverse-{reverse}");
            let samples=batch.run_samples(&case,&docs,
                &Settings { whole,reverse,touch_contract:true,..Settings::default() },expected);
            assert_eq!(samples.len(),2,"both actual imported circles survive");
            if prove_sampling { prove_pre_grid_conflict(&case,&samples[inner_index],&samples[1-inner_index]); }
        }
    }
}

#[test]
fn sampled_curve_positive_drawn_gap_refuses_before_generation() {
    // Exact decimals: centre=1.9999*(3/5,4/5), so d=1.9999 and
    // R4-R2-d=0.0001 mm. This is a fixture, not a general gap bound.
    assert_eq!(119994_i64*119994+159992_i64*159992,199990_i64*199990);
    curve_matrix("positive-gap",1.19994,1.59992,
        Expected::Refuse { reason:"sampled boundaries conflict",labels:&[0,1] },true);
}

#[test]
fn sampled_curve_inside_touch_refuses_before_generation() {
    curve_matrix("inside-touch",1.2,1.6,
        Expected::Refuse { reason:"sampled boundaries conflict",labels:&[0,1] },true);
}

#[test]
fn sampled_curve_clear_nested_gap_generates_and_posts() {
    curve_matrix("clear-gap",0.0,0.0,Expected::GeneratePost(PostExpected::Clean),false);
}

#[test]
fn sampled_curve_real_crossing_refuses_before_generation() {
    // 2 < centre distance 3 < 6: the drawn circles really cross.
    curve_matrix("real-crossing",3.0,0.0,
        Expected::Refuse { reason:"sampled boundaries conflict",labels:&[0,1] },false);
}
