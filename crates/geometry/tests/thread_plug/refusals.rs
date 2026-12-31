//! Refusals by name: blind threads, cone entries, threads cut by another
//! feature, unverified finds, bad numbers and degenerate input. A refusal
//! never changes the input and never panics.

use camcraft_geometry::geometry::{cube, Point3, Triangle};
use camcraft_geometry::thread_plug::{from_find, plug, PlugCause, PlugOptions, PlugThread};
use camcraft_kernel::thread_detect::{EndKind, ThreadCause, ThreadFind};

use crate::fixture::{assert_watertight, facets, facets_of, finds, plug_thread, tube};
use crate::thread_util::{thread, Model, Spec};

/// One edit of a plug thread.
type Edit = fn(&mut PlugThread);

fn m8() -> (Model, ThreadFind) {
    let m = tube(8.0, 1.25, 12.0, 8.0);
    let f = finds(&m).remove(0);
    (m, f)
}

fn find_cause(m: &Model, f: &ThreadFind) -> PlugCause {
    from_find(7, f, 3.4, facets_of(m, &f.thread_faces), facets_of(m, &f.end_faces)).expect_err("refused").cause
}

fn plug_cause(orig: &[Triangle], threads: &[PlugThread]) -> PlugCause {
    plug(orig, threads, PlugOptions::default()).expect_err("refused").cause
}

#[test]
fn blind_thread_is_refused_by_name() {
    let mut s = Spec::iso(8.0, 1.25, 12.0);
    s.outer = 8.0;
    s.floor = true;
    let m = thread(&s);
    let f = finds(&m).remove(0);
    assert_eq!(find_cause(&m, &f), PlugCause::BlindEnd);
}

#[test]
fn each_end_kind_but_open_is_refused_by_name() {
    let (m, f) = m8();
    let cases = [
        (EndKind::Chamfer, PlugCause::ConeEntry),
        (EndKind::Bore, PlugCause::BlindEnd),
        (EndKind::StepToBore, PlugCause::BlindEnd),
        (EndKind::DrillPoint, PlugCause::BlindEnd),
        (EndKind::Floor, PlugCause::BlindEnd),
        (EndKind::General, PlugCause::EndNotBuildable),
        (EndKind::Missing, PlugCause::EndNotBuildable),
    ];
    for (kind, want) in cases {
        for end in 0..2 {
            let mut g = f.clone();
            g.ends[end] = kind;
            assert_eq!(find_cause(&m, &g), want, "{kind:?} at end {end}");
        }
    }
    let mut g = f.clone();
    g.through = false;
    assert_eq!(find_cause(&m, &g), PlugCause::BlindEnd);
}

#[test]
fn each_find_cause_is_refused_by_name() {
    let (m, f) = m8();
    let cases = [
        (ThreadCause::NotFullCircle, PlugCause::CutByFeature),
        (ThreadCause::EndNotBuildable, PlugCause::EndNotBuildable),
        (ThreadCause::ProfileUnread, PlugCause::ProfileUnread),
        (ThreadCause::Tapered, PlugCause::NotVerified("tapered thread")),
        (ThreadCause::FlankAngle, PlugCause::NotVerified("not a 60 degree thread")),
        (ThreadCause::MultiStart, PlugCause::NotVerified("multi-start thread")),
        (ThreadCause::Partial, PlugCause::NotVerified("partial thread")),
        (ThreadCause::PitchNotConstant, PlugCause::NotVerified("pitch is not constant")),
    ];
    for (c, want) in cases {
        let mut g = f.clone();
        g.causes = vec![c];
        assert_eq!(find_cause(&m, &g), want, "{c:?}");
    }
    let mut g = f.clone();
    g.helix = None;
    assert_eq!(find_cause(&m, &g), PlugCause::ProfileUnread);
}

#[test]
fn a_thread_cut_by_another_feature_is_refused_by_the_geometry() {
    // Half of the thread facets: the rest borders facets of no thread.
    let (m, f) = m8();
    let mut t = plug_thread(&m, &f, 1, 3.4);
    let half = t.thread_facets.len() / 2;
    t.thread_facets.truncate(half);
    assert_eq!(plug_cause(&facets(&m), &[t]), PlugCause::CutByFeature);
}

#[test]
fn bad_numbers_are_refused_by_name() {
    let (m, f) = m8();
    let orig = facets(&m);
    let base = plug_thread(&m, &f, 1, 3.4);
    let cases: Vec<(Edit, PlugCause)> = vec![
        (|t| t.bore_radius = f64::NAN, PlugCause::BadNumber("bore radius")),
        (|t| t.bore_radius = 3.0, PlugCause::BoreBelowCrest),
        (|t| t.bore_radius = 4.0, PlugCause::BoreAtRoot),
        (|t| t.top = t.bottom, PlugCause::BadNumber("extent")),
        (|t| t.axis_dir = Point3::ZERO, PlugCause::BadNumber("axis direction")),
        (|t| t.axis_origin.x = f64::INFINITY, PlugCause::BadNumber("axis")),
        (|t| t.pitch = 0.0, PlugCause::BadNumber("profile")),
        (|t| t.crest_radius = t.root_radius, PlugCause::BadNumber("radii")),
        (|t| t.thread_facets.push(usize::MAX), PlugCause::FacetOutOfRange),
        (|t| t.end_facets.clear(), PlugCause::NoFacets),
        (|t| t.end_facets.push(t.thread_facets[0]), PlugCause::FacetShared),
        (|t| t.axis_dir = Point3::new(0.0, 0.02, 1.0), PlugCause::EndNotSquare),
    ];
    for (edit, want) in cases {
        let mut t = base.clone();
        edit(&mut t);
        assert_eq!(plug_cause(&orig, &[t]), want);
    }
    let bad = PlugOptions { chord_mm: 0.0, ..PlugOptions::default() };
    assert_eq!(plug(&orig, std::slice::from_ref(&base), bad).expect_err("chord").cause, PlugCause::BadNumber("chord tolerance"));
    let mut twin = base.clone();
    assert_eq!(plug_cause(&orig, &[base.clone(), twin.clone()]), PlugCause::DuplicateId);
    twin.id = 2;
    assert_eq!(plug_cause(&orig, &[base, twin]), PlugCause::FacetShared);
}

#[test]
fn a_bore_circle_too_near_another_loop_is_refused() {
    // The outer wall is 0.04 mm outside the root: a bore just under the
    // root comes within 0.05 mm of the outer loop of the end face.
    let m = tube(8.0, 1.25, 12.0, 4.04);
    let t = plug_thread(&m, &finds(&m)[0], 1, 3.99);
    assert_eq!(plug_cause(&facets(&m), &[t]), PlugCause::CircleNearLoop);
}

#[test]
fn degenerate_input_is_refused_cleanly_and_left_unchanged() {
    let (m, f) = m8();
    let orig = facets(&m);
    let t = plug_thread(&m, &f, 1, 3.4);
    // An open model: the last facet (outer wall) is gone.
    let open = orig[..orig.len() - 1].to_vec();
    let before = open.clone();
    assert_eq!(plug_cause(&open, std::slice::from_ref(&t)), PlugCause::InputNotClosed);
    assert_eq!(open, before, "the input is unchanged");
    // A stray open facet away from the thread.
    let mut stray = orig.clone();
    let far = |x: f64, y: f64| Point3::new(x, y, 50.0);
    stray.push(Triangle::new(far(0.0, 0.0), far(1.0, 0.0), far(0.0, 1.0)));
    assert_eq!(plug_cause(&stray, std::slice::from_ref(&t)), PlugCause::InputNotClosed);
    // A non-finite vertex.
    let mut nan = orig.clone();
    let last = nan.len() - 1;
    nan[last].a.x = f64::NAN;
    assert_eq!(plug_cause(&nan, std::slice::from_ref(&t)), PlugCause::BadNumber("facet coordinate"));
    // A zero-area facet that repeats a vertex.
    let mut flat = orig.clone();
    flat[last].b = flat[last].a;
    assert_eq!(plug_cause(&flat, std::slice::from_ref(&t)), PlugCause::InputNotClosed);
    // No facets at all.
    assert_eq!(plug_cause(&[], std::slice::from_ref(&t)), PlugCause::FacetOutOfRange);
}

#[test]
fn jittered_and_dropped_facets_never_panic() {
    let (m, f) = m8();
    let orig = facets(&m);
    let t = plug_thread(&m, &f, 1, 3.4);
    let mut seed = 0x2545_f491_4f6c_dd1du64;
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    for _ in 0..24 {
        let mut g = orig.clone();
        let i = (next() % g.len() as u64) as usize;
        match next() % 3 {
            0 => g[i].a.z += 1e-3,
            1 => g[i] = Triangle::new(g[i].a, g[i].c, g[i].b),
            _ => g[i].c = Point3::new(g[i].c.x * 0.999, g[i].c.y * 0.999, g[i].c.z),
        }
        if let Ok(out) = plug(&g, std::slice::from_ref(&t), PlugOptions::default()) {
            assert_watertight(&out.facets);
        }
    }
}

#[test]
fn an_end_face_over_the_vertex_limit_is_refused() {
    let (m, f) = m8();
    let t = plug_thread(&m, &f, 1, 3.4);
    let small = PlugOptions { max_face_vertices: 10, ..PlugOptions::default() };
    assert_eq!(plug(&facets(&m), &[t], small).expect_err("refused").cause, PlugCause::FaceTooLarge);
}

#[test]
fn an_end_loop_off_the_crest_root_band_is_missing() {
    // The stated crest is 0.07 mm over the modeled one: the end loop does
    // not lie in the stated band.
    let (m, f) = m8();
    let mut t = plug_thread(&m, &f, 1, 3.4);
    t.crest_radius = 3.39;
    assert_eq!(plug_cause(&facets(&m), &[t]), PlugCause::EndLoopMissing);
}

#[test]
fn thread_facets_without_an_end_loop_are_missing_their_ends() {
    // The "thread" is a closed cube beside the tube: no end loop meets it.
    let (m, f) = m8();
    let mut orig = facets(&m);
    let first = orig.len();
    orig.extend(cube(Point3::new(20.0, 20.0, 20.0), Point3::new(21.0, 21.0, 21.0)).facets.iter().copied());
    let mut t = plug_thread(&m, &f, 1, 3.4);
    t.thread_facets = (first..orig.len()).collect();
    assert_eq!(plug_cause(&orig, &[t]), PlugCause::EndLoopMissing);
}

#[test]
fn two_end_loops_at_one_end_are_ambiguous() {
    // A wrong extent: both end loops are nearer the bottom.
    let (m, f) = m8();
    let mut t = plug_thread(&m, &f, 1, 3.4);
    t.top = t.bottom + 1000.0;
    assert_eq!(plug_cause(&facets(&m), &[t]), PlugCause::EndLoopAmbiguous);
}

#[test]
fn an_end_face_with_a_pinch_vertex_is_refused() {
    // Leave out one end facet that touches the thread loop at one vertex
    // only: the end face boundary then passes that vertex twice.
    let (m, f) = m8();
    let orig = facets(&m);
    let mut t = plug_thread(&m, &f, 1, 3.4);
    let r = |p: Point3| (p.x * p.x + p.y * p.y).sqrt();
    let notch = t
        .end_facets
        .iter()
        .position(|&i| [orig[i].a, orig[i].b, orig[i].c].iter().filter(|&&p| r(p) < 4.0 + 1e-6).count() == 1)
        .expect("an end facet with one vertex on the thread loop");
    t.end_facets.remove(notch);
    assert_eq!(plug_cause(&orig, &[t]), PlugCause::PinchVertex);
}

#[test]
fn a_pitch_and_a_chord_over_their_caps_are_refused() {
    let (m, f) = m8();
    let orig = facets(&m);
    let mut t = plug_thread(&m, &f, 1, 3.4);
    let wide = PlugOptions { chord_mm: 0.2, ..PlugOptions::default() };
    assert_eq!(plug(&orig, std::slice::from_ref(&t), wide).expect_err("chord").cause, PlugCause::BadNumber("chord tolerance"));
    t.pitch = 11.0;
    assert_eq!(plug_cause(&orig, &[t]), PlugCause::BadNumber("profile"));
}

#[test]
fn a_non_finite_volume_window_is_refused() {
    // A huge root radius overflows the analytic volume: never a pass.
    let (m, f) = m8();
    let mut t = plug_thread(&m, &f, 1, 3.4);
    t.root_radius = 1e110;
    let err = plug(&facets(&m), &[t], PlugOptions::default()).expect_err("refused");
    assert!(matches!(err.cause, PlugCause::PostVolume { .. }), "{err}");
}
