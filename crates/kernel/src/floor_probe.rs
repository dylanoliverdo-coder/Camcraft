//! Solid-only cylinder evidence for planning. Empty output is meaningful here.
//! Provenance: solidcore public boolean, copy and rigid transform APIs.
use crate::solidcore_impl::{SolidcoreKernel, checked};
use crate::{CancelToken, Kernel, P3, solidcore_step};
use solidcore::boolean::api_brep::{boolean_difference, boolean_intersection};
use solidcore::topology::Brep;
use solidcore::topology::brep::{mirror::transform_matrix, p3::brep_copy};
use std::panic::{AssertUnwindSafe, catch_unwind};

pub mod capture;
pub struct ProbeBody {
    kernel: SolidcoreKernel,
    body: Brep,
    lower_bound: Option<f64>,
    area_volume: (f64, f64),
}

impl ProbeBody {
    /// Basis vectors are rows, followed by the translation. Right-handed rigid poses only.
    pub fn placed(step: &[u8], rows: [P3; 4]) -> Result<Self, String> {
        let (mut kernel, mut body, area_volume) = if let Some(pair) = capture::take(step) {
            pair
        } else {
            let mut kernel = SolidcoreKernel::default();
            let read = solidcore_step::import_step_model(&mut kernel, step, &CancelToken::new())
                .map_err(|e| e.to_string())?;
            capture::eligible(&read)?;
            let solid = read.solids.into_iter().next().ok_or("no solid")?;
            (kernel, solid.brep, (solid.area, solid.measure.volume))
        };
        let [u, v, w, _] = rows;
        let dot = |x: P3, y: P3| x[0] * y[0] + x[1] * y[1] + x[2] * y[2];
        let cross = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        if !rows.iter().flatten().all(|n| n.is_finite())
            || [u, v, w].iter().any(|&p| (dot(p, p) - 1.).abs() > 1e-9)
            || [dot(u, v), dot(v, w), dot(w, u), dot(cross, w) - 1.]
                .iter()
                .any(|d| d.abs() > 1e-9)
        {
            return Err("invalid rigid placement".into());
        }
        let mut mat = rows.map(|[x, y, z]| [x, y, z, 0.]);
        mat[3][3] = 1.;
        transform_matrix(&mut kernel.k, &mut body, &mat, false).map_err(|e| e.to_string())?;
        let mut body = checked("place", body).map_err(|e| e.to_string())?;
        // A section below the entire placed body cannot meet a face.
        // Use the kernel enclosure (including face tolerances), never the display mesh.
        use solidcore::query::brep::{BoundingBoxOptions, calculate_bounding_box};
        let options = BoundingBoxOptions {
            approx: false,
            tight: true,
            expand_by_zone_tol_3d: true,
        };
        let lower_bound = calculate_bounding_box(&kernel.k, &mut body, options)
            .ok()
            .map(|b| b.min().z)
            .filter(|v| v.is_finite());
        Ok(Self {
            kernel,
            body,
            lower_bound,
            area_volume,
        })
    }

    /// Imported surface area estimate (mm²) and volume (mm³) are invariant
    /// under the checked rigid placement. Neither measures stock removed.
    pub fn area_volume(&self) -> (f64, f64) {
        self.area_volume
    }

    /// (material present, void present) in the cylinder. A boolean failure is
    /// never evidence of free space. Use fresh operands for each boolean.
    pub fn cylinder(&mut self, base: P3, r: f64, h: f64) -> Result<(bool, bool), String> {
        catch_unwind(AssertUnwindSafe(|| {
            if base.iter().all(|v| v.is_finite())
                && r.is_finite()
                && r > 0.
                && h.is_finite()
                && h > 0.
                && self.lower_bound.is_some_and(|z| base[2] + h < z)
            {
                return Ok((false, true));
            }
            let mut test = |subtract: bool| -> Result<f64, String> {
                let probe = self
                    .kernel
                    .make_cylinder(base, r, h)
                    .map_err(|e| e.to_string())?;
                let k = &mut self.kernel.k;
                let copy = brep_copy(k, &self.body).map_err(|e| e.to_string())?;
                let out = if subtract {
                    boolean_difference(k, probe, copy)
                } else {
                    boolean_intersection(k, probe, copy)
                }
                .map_err(|e| e.to_string())?;
                if out.faces().is_empty() {
                    return Ok(0.0);
                }
                let mut result = checked("probe", out).map_err(|e| e.to_string())?;
                Ok(self
                    .kernel
                    .measure(&mut result)
                    .map_err(|e| e.to_string())?
                    .volume)
            };
            let material = test(false)?;
            let void = test(true)?;
            let expected = std::f64::consts::PI * r * r * h;
            // Independent integrations of two partitions must recover the slab.
            // This check can only demote a reading to unknown.
            let budget = 4. * crate::solidcore_impl::VOLUME_ACCURACY * expected;
            if !expected.is_finite()
                || expected <= 0.
                || (material + void - expected).abs() > budget
            {
                return Err("inconsistent cylinder partition volumes".into());
            }
            Ok((material > 0., void > 0.))
        }))
        .map_err(|_| "solid probe interrupted".to_owned())?
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn local_exit_meets_a_wider_or_narrower_bore() {
        for (lower, expected) in [(6., (false, true)), (1., (true, true))] {
            let mut kernel = SolidcoreKernel::default();
            let block = kernel.make_box([-20., -20., -6.], [40., 40., 12.]).unwrap();
            let bore = kernel.make_cylinder([0., 0., -7.], lower, 8.).unwrap();
            let body = kernel.boolean_subtract(block, bore).unwrap();
            let mut p = ProbeBody {
                kernel,
                body,
                lower_bound: None,
                area_volume: (f64::NAN, f64::NAN),
            };
            assert_eq!(p.cylinder([0., 0., 0.9799], 2.9999, 0.02), Ok(expected));
        }
    }

    #[test]
    fn cylinder_across_block() {
        let mut kernel = SolidcoreKernel::default();
        let body = kernel.make_box([0., 0., 0.], [10., 10., 10.]).unwrap();
        let mut p = ProbeBody {
            kernel,
            body,
            lower_bound: None,
            area_volume: (f64::NAN, f64::NAN),
        };
        for (x, expected) in [
            (5., (true, false)),
            (-2., (false, true)),
            (0., (true, true)),
        ] {
            assert_eq!(p.cylinder([x, 5., 2.], 0.9999, 0.02), Ok(expected));
        }
    }
}

#[cfg(test)]
mod input_tests {
    use super::*;
    const ID: [P3; 4] = [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.], [0.; 3]];
    fn refuses(bytes: &[u8], reason: &str) {
        let fresh = ProbeBody::placed(bytes, ID)
            .err()
            .expect("second import should refuse");
        assert!(fresh.contains(reason), "{fresh}");
        capture::with_probe(|| {
            let load = capture::Loaded::read(bytes, &CancelToken::new(), None)
                .map_err(|e| e.to_string())?;
            load.retain();
            Ok(())
        })
        .unwrap();
        assert!(capture::take(bytes).is_none());
    }
    #[test]
    fn sheet_and_solid() {
        refuses(
            include_bytes!("../../../testdata/models/floor-probe/sheet.step"),
            "sheet",
        );
    }
    #[test]
    fn unstated_unit() {
        refuses(
            include_bytes!("../../../testdata/models/floor-probe/unitless.step"),
            "unit",
        );
    }
    #[test]
    fn two_solids() {
        refuses(
            include_bytes!("../../../testdata/models/floor-probe/two.step"),
            "one solid",
        );
    }
}
