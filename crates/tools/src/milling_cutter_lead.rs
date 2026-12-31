//! #6543: which lead angles (`KAPR`) an insert shape can give. Our own
//! rule from textbook cutting-edge geometry: in plan view the lead angle,
//! the cutting corner of the insert and the end edge angle add up to 180
//! degrees, and the end edge clears the work only while its angle is over
//! 0. So the lead angle plus the cutting (active) corner must stay under
//! 180 degrees; exactly 180 is refused. The cutting corner is the shape's
//! stated corner angle (`corner_deg`, the acute one of a rhombus or a
//! parallelogram), not its obtuse corner. No vendor source or file consulted.

use crate::insert_codes::InsertShape;
use crate::insert_iso1832::InsertSpec;
use crate::milling_cutter::MillingError;

/// Refuse a lead angle `kapr_deg` that the insert `ins` cannot give, by
/// the cutter `name`. A round insert has no lead angle and takes none.
pub fn check_lead_angle(name: &str, kapr_deg: f64, ins: &InsertSpec) -> Result<(), MillingError> {
    let refuse = |why: String| {
        Err(MillingError::LeadAngleUnsupported {
            name: name.to_owned(),
            deg: kapr_deg,
            insert: ins.to_string(),
            why,
        })
    };
    if !kapr_deg.is_finite() {
        return Err(MillingError::NonFinite { name: name.to_owned(), what: "cutting edge angle", value: kapr_deg });
    }
    if !(kapr_deg > 0.0 && kapr_deg <= 90.0) {
        return Err(MillingError::BadLeadAngle { name: name.to_owned(), deg: kapr_deg });
    }
    if ins.shape == InsertShape::R {
        return refuse("a round insert has no lead angle".to_owned());
    }
    let Some(corner) = ins.shape.corner_deg() else {
        return refuse("a round insert has no lead angle".to_owned());
    };
    if kapr_deg + corner >= 180.0 {
        return refuse(format!(
            "its {corner} degree cutting corner and that lead angle add up to {} degrees, 180 or more, so the end edge has no clearance and would rub the work",
            kapr_deg + corner
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::indexable_catalog::starter_inserts;

    fn insert(id: &str) -> InsertSpec {
        let all = starter_inserts().expect("starter inserts");
        all.iter()
            .find(|i| i.component.id() == id)
            .and_then(|i| i.component.insert().cloned())
            .unwrap_or_else(|| panic!("no insert {id}"))
    }

    fn with_shape(id: &str, shape: InsertShape) -> InsertSpec {
        let mut i = insert(id);
        i.shape = shape;
        i
    }

    #[test]
    fn each_arm_of_the_lead_angle_rule_refuses_by_name() {
        let se = insert("builtin:insert:SEHT120408");
        let ap = insert("builtin:insert:APMT113508");
        let wn = insert("builtin:insert:WNMU060408");
        let rp = insert("builtin:insert:RPMT1204M0-AL");
        // A square insert: any angle under 90 (45 + 90 = 135); 90 + 90 = 180 has no end clearance.
        for k in [45.0, 60.0, 75.0, 89.999] {
            assert!(check_lead_angle("C", k, &se).is_ok(), "SE at {k}");
        }
        let e = check_lead_angle("C", 90.0, &se).expect_err("90 + 90 is exactly 180");
        assert!(matches!(e, MillingError::LeadAngleUnsupported { .. }), "{e}");
        assert!(e.to_string().contains("'C'") && e.to_string().contains("180 or more"), "{e}");
        // The shoulder insert APMT (cutting corner 85, obtuse 95): a 90 degree shoulder is valid.
        for k in [45.0, 85.5, 90.0] {
            assert!(check_lead_angle("C", k, &ap).is_ok(), "AP at {k}");
        }
        // The trigon WNMU (cutting corner 80): high-feed and any lead up to 90.
        for k in [15.0, 20.0, 45.0, 90.0] {
            assert!(check_lead_angle("C", k, &wn).is_ok(), "WN at {k}");
        }
        // The acute corner decides, not the obtuse one: C 80, D 55, E 75, K 55, M 86, V 35.
        for (shape, corner) in [
            (InsertShape::C, 80.0),
            (InsertShape::D, 55.0),
            (InsertShape::E, 75.0),
            (InsertShape::K, 55.0),
            (InsertShape::M, 86.0),
            (InsertShape::V, 35.0),
        ] {
            let ins = with_shape("builtin:insert:APMT113508", shape);
            for k in [45.0, 60.0, 75.0, 90.0] {
                assert!(check_lead_angle("C", k, &ins).is_ok(), "{shape:?} ({corner}) at {k}");
            }
        }
        // Wide cutting corners limit the angle: hexagon 120 (under 60), pentagon 108 (under 72), octagon 135 (under 45).
        for (shape, limit) in [(InsertShape::H, 60.0), (InsertShape::P, 72.0), (InsertShape::O, 45.0)] {
            let ins = with_shape("builtin:insert:SEHT120408", shape);
            assert!(check_lead_angle("C", limit - 0.001, &ins).is_ok(), "{shape:?} just under {limit}");
            for k in [limit, limit + 0.001, 90.0] {
                assert!(
                    matches!(check_lead_angle("C", k, &ins), Err(MillingError::LeadAngleUnsupported { .. })),
                    "{shape:?} at {k}"
                );
            }
        }
        for k in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert!(matches!(check_lead_angle("C", k, &se), Err(MillingError::NonFinite { .. })), "{k}");
        }
        for k in [0.0, -1.0, 90.0001, 1e300] {
            assert!(matches!(check_lead_angle("C", k, &se), Err(MillingError::BadLeadAngle { .. })), "{k}");
        }
        assert!(matches!(check_lead_angle("C", 45.0, &rp), Err(MillingError::LeadAngleUnsupported { .. })));
    }
}
