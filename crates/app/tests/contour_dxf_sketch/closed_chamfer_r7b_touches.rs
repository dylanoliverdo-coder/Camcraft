//! Drawn touch, sampled touch and lattice touch comparisons (#4649).
//! Gate map: covers app::commands::import_dxf, app::operation
//! (chamfer_sketch, contour_sketch_pick, generate), app::posting.
//! Provenance: exact synthetic line constructions and circular segments.

use super::*;

fn fixed_pair(batch: &mut Batch, tag: &str, first: (String, Chain), second: (String, Chain), join: Option<f64>, expected: Expected<'_>) {
    for reverse in [false, true] {
        batch.run(&format!("{tag}-join-{join:?}-reverse-{reverse}"),
            &[drawing("rim", polygon_copy(&first)), drawing("other", polygon_copy(&second))],
            &Settings { join, reverse, touch_contract:true, ..Settings::default() }, expected);
    }
}

fn polygon_copy(shape: &(String, Chain)) -> (String, Chain) {
    (shape.0.clone(), Chain { layer: shape.1.layer, corners: shape.1.corners.clone(), segments: shape.1.segments })
}

fn full_precision_polygon(layer: &'static str, points: &[(f64,f64)]) -> (String, Chain) {
    let mut shape = polygon(layer, points);
    shape.0 = format!("0\nLWPOLYLINE\n8\n{layer}\n90\n{}\n70\n1\n",points.len());
    for (x,y) in points { shape.0.push_str(&format!("10\n{x:.24}\n20\n{y:.24}\n")); }
    shape
}

#[test]
fn inside_and_outside_straight_wall_touches_record_each_stage() {
    let mut batch = Batch::default();
    let box_wall = || square("outer", -4.0, 4.0);
    fixed_pair(&mut batch,"inside-straight-grid-touch", polygon("touch", &[(4.0,0.0),(0.0,-1.0),(0.0,1.0)]), box_wall(), Some(1e-5),Expected::GeneratePost(PostExpected::Clean));
    fixed_pair(&mut batch,"outside-straight-grid-touch", polygon("touch", &[(4.0,0.0),(8.0,-1.0),(8.0,1.0)]), box_wall(), Some(1e-5),Expected::GeneratePost(PostExpected::Clean));
    let slant = || polygon("outer", &[(0.0,0.0),(10.0,0.0),(0.0,10.0)]);
    fixed_pair(&mut batch,"inside-slanted-grid-touch", polygon("touch", &[(2.0,8.0),(2.0,2.0),(4.0,2.0)]), slant(), Some(1e-5),Expected::GeneratePost(PostExpected::Clean));
    fixed_pair(&mut batch,"outside-slanted-grid-touch", polygon("touch", &[(2.0,8.0),(2.0,10.0),(4.0,10.0)]), slant(), Some(1e-5),Expected::GeneratePost(PostExpected::Clean));
    // 3*x+10*y=30 exactly at this authored decimal point. This
    // Retain the named refusal observed on both baseline versions;
    // their deciding pair reasons differ and remain recorded separately.
    let q = (1.0000006, 2.69999982);
    let off_grid_wall = || polygon("outer", &[(0.0,0.0),(10.0,0.0),(0.0,3.0)]);
    fixed_pair(&mut batch,"inside-slanted-off-grid-near-origin", polygon("touch", &[q,(1.0,1.0),(2.0,1.0)]), off_grid_wall(), Some(1e-5),Expected::RefuseNamed { labels:&[0,1] });
    fixed_pair(&mut batch,"outside-slanted-off-grid-near-origin", polygon("touch", &[q,(2.0,4.0),(3.0,3.0)]), off_grid_wall(), Some(1e-5),Expected::GeneratePost(PostExpected::Clean));
}

#[test]
fn inside_touch_rounded_outside_requires_the_named_deep_conflict() {
    let mut batch = Batch::default();
    // Decimal-rational proof is kept with the comparison contract. The
    // authored corner has 17*x+10*y=-2699660 exactly. On the 1e-6
    // grid its residual is +2 integer units. The opposite edge's midpoint
    // is 6 mm from the nearest outer boundary, far beyond E=16e-6.
    for reverse in [false, true] {
        batch.run(&format!("inside-touch-approved-round-out-reverse-{reverse}"), &[
            drawing("rim", polygon("touch", &[(-99980.479384,-99999.1850472),(-99996.0,-99993.2),(-99992.0,-99993.2)])),
            drawing("other", polygon("outer", &[(-100000.0,-100000.0),(-99980.0,-100000.0),(-100000.0,-99966.0)])),
        ], &Settings { reverse, stock_center: Point2::new(-99990.0,-99983.0),
            placement: Point2::new(99990.0,99983.0), touch_contract:true, ..Settings::default() },
            Expected::Refuse { reason:"sampled boundaries conflict", labels:&[0,1] });
    }
}

#[test]
fn slanted_shared_edge_round_out_and_stay_in_record_each_stage() {
    let mut batch = Batch::default();
    for (tag, x, y, x2, y2, expected) in [
        ("shared-slant-edge-round-out",19.520616,0.8149528,18.520616,2.5149528,Expected::Refuse { reason:"sampled boundaries conflict",labels:&[0,1] }),
        ("shared-slant-edge-stay-in",19.520614,0.8149562,18.520614,2.5149562,Expected::GeneratePost(PostExpected::Clean)),
        // These two pairs are exactly dyadic, so both authored decimal
        // and binary64 endpoints lie on the wall before grid rounding.
        // x=20-10*m/2^24, y=17*m/2^24; the second endpoint adds
        // (-5/4,+17/8). Rounded wall residuals are +8 and -6 units.
        ("shared-slant-dyadic-edge-round-out",19.520623683929443,0.8149397373199463,18.270623683929443,2.9399397373199463,Expected::Refuse { reason:"sampled boundaries conflict",labels:&[0,1] }),
        ("shared-slant-dyadic-edge-stay-in",19.520622491836548,0.8149417638778687,18.270622491836548,2.9399417638778687,Expected::GeneratePost(PostExpected::Clean)),
    ] {
        // As drawn, both shared endpoints satisfy 17*x+10*y=340.
        // Decimal pairs shift by (-1,+1.7); dyadic pairs by
        // (-5/4,+17/8). Grid rounding gives the residuals above.
        let points = [(x,y),(x2,y2),(8.0,6.8),(4.0,6.8)];
        // Preserve the full terminating decimal of the dyadic contact
        // points in the DXF, rather than a shortest decimal approximation.
        let shape = if tag.contains("dyadic") { full_precision_polygon("touch",&points) }
            else { polygon("touch",&points) };
        fixed_pair(&mut batch,tag, shape,
            polygon("outer", &[(0.0,0.0),(20.0,0.0),(0.0,34.0)]), Some(1e-5),expected);
    }
}

#[test]
fn almost_inside_gap_and_touch_share_the_grid_and_refuse_whole_and_picked() {
    let mut batch=Batch::default();
    // Exact decimal arithmetic in 1e-7 mm units, before import or f64.
    // Convexity extends these strict inside signs over each whole edge.
    for (x,y) in [(195206160_i64,8149527_i64),(185206160,25149527)] {
        assert_eq!(17*x+10*y-3_400_000_000,-10);
        assert_eq!((y+5)/10,(y+1+5)/10,"gap and touching decimal y round to the same 1e-6 grid");
    }
    for whole in [true,false] {
        for reverse in [false,true] {
            let mut compared=Vec::new();
            for (tag,x,y,x2,y2,expected) in [
                ("touch",19.520616,0.8149528,18.520616,2.5149528,
                    Expected::Refuse { reason:"sampled boundaries conflict",labels:&[0,1] }),
                ("gap",19.520616,0.8149527,18.520616,2.5149527,
                    Expected::Refuse { reason:"sampled boundaries conflict",labels:&[0,1] }),
                ("stay-in",19.520614,0.8149562,18.520614,2.5149562,
                    Expected::GeneratePost(PostExpected::Clean)),
            ] {
                // The gap's first two exact drawn wall residuals are
                // -1e-6 for 17*x+10*y-340: every edge lies strictly
                // inside the convex outer triangle. Its rounded ring
                // nevertheless equals the touch's native normalized ring.
                let inner=polygon("inner",&[(x,y),(x2,y2),(8.0,6.8),(4.0,6.8)]);
                let outer=polygon("outer",&[(0.0,0.0),(20.0,0.0),(0.0,34.0)]);
                // A whole profile has no pick order. Reverse authored
                // entity order there; the picked route reverses the picks.
                let (first,second)=if whole&&reverse {(outer,inner)}else{(inner,outer)};
                let doc=Drawing { name:"rim",entities:format!("{}{}",first.0,second.0),
                    chains:vec![first.1,second.1] };
                let grids=batch.run_grids(&format!("almost-inside-gap-{tag}-whole-{whole}-reverse-{reverse}"),
                    &[doc],&Settings { whole,reverse,touch_contract:true,..Settings::default() },expected);
                if tag!="stay-in" { compared.push(grids); }
            }
            require(&mut batch.0,compared[0]==compared[1],
                format!("drawn positive gap and touch must have identical actual normalized grids: whole={whole}, reverse={reverse}"));
        }
    }
}

fn circular(x: f64, y: f64, radius: f64, layer: &'static str) -> (String, Chain) {
    (format!("0\nCIRCLE\n8\n{layer}\n10\n{x}\n20\n{y}\n40\n{radius}\n"),
        Chain { layer, corners: Vec::new(), segments:1 })
}

#[test]
fn internal_circle_axis_and_non_sampled_angle_touches_record_each_stage() {
    let mut batch = Batch::default();
    for join in [Some(1e-5),None] {
        for (tag,x,y,r,expected) in [("circle-inside-axis-touch",2.0,0.0,2.0,Expected::GeneratePost(PostExpected::Clean)),
            ("circle-inside-axis-touch-r1.5",2.5,0.0,1.5,Expected::GeneratePost(PostExpected::Crossing)),
            ("circle-inside-rational-direction-touch",1.2,1.6,2.0,Expected::RefuseNamed { labels:&[0,1] })] {
            // The centres are exactly 4-r mm apart in decimal-rational
            // geometry (1.2^2+1.6^2=4). Each inner circle touches R4
            // internally. The last touch direction (3/5,4/5) is not a
            // sampled angle. Analytic tangency alone does NOT certify
            // polygon nesting; source samples and grid points are
            // recorded independently.
            // Both axis touches are touches. The R2 rides have chord
            // joints under 1 um apart there, which the verifier reads as
            // one vertex (#7035), so it posts; the sim suite
            // `gouge_laws::crossing_tangent_rings` measures that pair
            // (#7309). The R1.5 joints stand farther apart: the exact law
            // still holds that post, the stricter reading.
            fixed_pair(&mut batch,tag, circular(x,y,r,"inner"), circular(0.0,0.0,4.0,"outer"), join,expected);
        }
    }
}

#[test]
fn arc_inside_a_slanted_wall_records_each_stage_at_both_join_tolerances() {
    let mut batch = Batch::default();
    for join in [Some(1e-5),None] {
        // The upper R2 semicircle is closed by its diameter. It lies
        // within 3*x+4*y<=10 and touches at (1.2,1.6). Every chord is
        // in the disk; the actual sampled outline need not touch the wall.
        let arc = ("0\nARC\n8\ninner\n10\n0\n20\n0\n40\n2\n50\n0\n51\n180\n0\nLINE\n8\ninner\n10\n-2\n20\n0\n11\n2\n21\n0\n".into(),
            // Trigonometric arc endpoints can differ from the diameter's
            // decimal endpoints by sin(pi) rounding. Keep both primitives;
            // record actual samples rather than asserting bit equality.
            Chain { layer:"inner", corners:Vec::new(), segments:2 });
        fixed_pair(&mut batch,"arc-inside-slanted-wall-touch",arc,
            polygon("outer", &[(-10.0,-5.0),(10.0,-5.0),(-10.0,10.0)]),join,Expected::GeneratePost(PostExpected::Clean));
    }
}

#[test]
fn strictly_nested_and_external_separate_controls_generate() {
    let mut batch = Batch::default();
    for reverse in [false,true] {
        for (tag, inner) in [("nested-grid-control",square("inner",-2.0,2.0)),
            ("separate-grid-control",polygon("inner", &[(6.0,-2.0),(8.0,-2.0),(8.0,2.0),(6.0,2.0)]))] {
            batch.run(&format!("{tag}-reverse-{reverse}"), &[drawing("rim",inner),drawing("other",square("outer",-4.0,4.0))],
                &Settings { reverse,touch_contract:true,..Settings::default() },Expected::GeneratePost(PostExpected::Clean));
        }
    }
}
