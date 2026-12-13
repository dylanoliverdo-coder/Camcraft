//! Provenance: CamCraft geometry and drilling recognizers. Facet cross-check, mm.
use camcraft_geometry::geometry::{Point3, Triangle, feature::features_of_facets};
use camcraft_motion::drilling;
use serde_json::{Value, json};

pub fn recognize(faces: Vec<[[f64; 3]; 3]>) -> Value {
    let start = std::time::Instant::now();
    let tris = faces
        .into_iter()
        .map(|t| {
            let [a, b, c] = t.map(|[x, y, z]| Point3::new(x, y, z));
            Triangle::new(a, b, c)
        })
        .collect::<Vec<_>>();
    let groups = features_of_facets(&tris);
    let grouped = start.elapsed();
    let z: Vec<_> = drilling::recognize(&tris)
        .into_iter()
        .map(|h| json!([h.xy.x, h.xy.y, 2. * h.radius]))
        .collect();
    let drilled = start.elapsed();
    let cross: Vec<_> = drilling::recognize_cross(&tris)
        .into_iter()
        .map(|h| {
            json!([
                [h.origin.x, h.origin.y, h.origin.z],
                [h.dir.x, h.dir.y, h.dir.z],
                2. * h.radius
            ])
        })
        .collect();
    if std::env::var_os("PLAN_PROFILE").is_some() {
        eprintln!(
            "debug_assertions={} faces_s={} drilling_s={} cross_s={}",
            cfg!(debug_assertions),
            grouped.as_secs_f64(),
            (drilled - grouped).as_secs_f64(),
            (start.elapsed() - drilled).as_secs_f64()
        );
    }
    json!({"faces":groups.faces.len(),"facet_face":groups.facet_face,"z":z,"cross":cross})
}
