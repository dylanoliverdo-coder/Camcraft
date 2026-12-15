//! How far a vertex of an imported STEP solid may sit off the ends of its
//! edges (#5119): the distance uncertainty that the file states for the
//! solid (its own representation context's, #6655), never
//! under [`HEAL_GAP_LIMIT`] (the limit of a file that states none) and
//! never over [`VERTEX_GAP_CAP_MM`], whatever the file states.
//! Provenance: ISO 10303-41/-43 (a representation context's
//! `GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT`, read and converted to millimetres
//! by solidcore-step's units module, see [`crate::step_edge_gap`]); the
//! rule is our own (docs/decisions/5119-step-vertex-gap-limit.md). No
//! HSMWorks material was consulted.

use crate::solidcore_import::HEAL_GAP_LIMIT;

/// The vertex gap limit that no file can raise (mm): the least edge-gap cap
/// of any file ([`crate::step_edge_gap::MAX_EDGE_GAP_MM`]), half the cap
/// that no file can raise there, and under the finishing tolerance of a
/// part. A file that states a looser tolerance is held to this value.
pub const VERTEX_GAP_CAP_MM: f64 = 0.01;

/// The vertex gap limit of one file and where it came from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VertexGapLimit {
    /// The distance uncertainty the file states (mm), if it states a
    /// finite positive one.
    pub stated_mm: Option<f64>,
    /// The largest vertex gap a solid of the file may keep (mm).
    pub limit_mm: f64,
}

impl Default for VertexGapLimit {
    fn default() -> Self {
        Self::from_stated(None)
    }
}

impl VertexGapLimit {
    /// The limit for a file that states `stated` mm.
    #[must_use]
    pub fn from_stated(stated: Option<f64>) -> Self {
        let stated_mm = stated.filter(|s| s.is_finite() && *s > 0.0);
        let limit_mm = stated_mm.map_or(HEAL_GAP_LIMIT, |s| {
            s.clamp(HEAL_GAP_LIMIT, VERTEX_GAP_CAP_MM)
        });
        Self {
            stated_mm,
            limit_mm,
        }
    }

    /// The limit of one solid item (#6655): the distance uncertainty that
    /// the item's own representation context states (`own`), or, when
    /// that context states none, the least that any context of the file
    /// states (`file`, the rule before #6655). Inside the same bounds as
    /// [`Self::from_stated`].
    #[must_use]
    pub fn for_item(own: Option<f64>, file: Option<f64>) -> Self {
        Self::from_stated(own.filter(|s| s.is_finite() && *s > 0.0).or(file))
    }

    /// The limit, and where it came from, for a refusal: "limit 0.01 mm;
    /// the file states a tolerance of 0.05 mm, over the cap of 0.01 mm".
    #[must_use]
    pub fn describe(&self) -> String {
        format!("limit {} mm; {}", self.limit_text(), self.source())
    }

    /// The limit in mm, as a message writes it: "0.00254".
    #[must_use]
    pub fn limit_text(&self) -> String {
        mm(self.limit_mm)
    }

    /// Where the limit came from: "the file states no tolerance".
    #[must_use]
    pub fn source(&self) -> String {
        match self.stated_mm {
            None => "the file states no tolerance".to_string(),
            Some(s) if s > VERTEX_GAP_CAP_MM => format!(
                "the file states a tolerance of {} mm, over the cap of {} mm",
                mm(s),
                mm(VERTEX_GAP_CAP_MM)
            ),
            Some(s) if s < HEAL_GAP_LIMIT => format!(
                "the file states a tolerance of {} mm, under the least limit of {} mm",
                mm(s),
                mm(HEAL_GAP_LIMIT)
            ),
            Some(s) => format!("the file states a tolerance of {} mm", mm(s)),
        }
    }
}

/// A length in millimetres for a message: plain decimals to the micron's
/// thousandth, the trailing zeros dropped; scientific under a
/// ten-thousandth.
fn mm(x: f64) -> String {
    if x != 0.0 && x.abs() < 1e-4 {
        return format!("{x:e}");
    }
    let s = format!("{x:.9}");
    let s = s.trim_end_matches('0');
    s.trim_end_matches('.').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_limit_follows_the_stated_tolerance_inside_its_bounds() {
        assert_eq!(VertexGapLimit::from_stated(None).limit_mm, HEAL_GAP_LIMIT);
        assert_eq!(
            VertexGapLimit::from_stated(Some(1e-6)).limit_mm,
            HEAL_GAP_LIMIT
        );
        assert_eq!(VertexGapLimit::from_stated(Some(0.005)).limit_mm, 0.005);
        assert_eq!(
            VertexGapLimit::from_stated(Some(0.01)).limit_mm,
            VERTEX_GAP_CAP_MM
        );
        assert_eq!(
            VertexGapLimit::from_stated(Some(5.0)).limit_mm,
            VERTEX_GAP_CAP_MM
        );
        assert_eq!(
            VertexGapLimit::from_stated(Some(f64::MAX)).limit_mm,
            VERTEX_GAP_CAP_MM
        );
        for bad in [0.0, -0.01, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let l = VertexGapLimit::from_stated(Some(bad));
            assert_eq!((l.stated_mm, l.limit_mm), (None, HEAL_GAP_LIMIT), "{bad}");
        }
    }

    #[test]
    fn an_item_takes_its_own_contexts_tolerance_before_the_files_least() {
        let limit = |own, file| VertexGapLimit::for_item(own, file).limit_mm;
        assert_eq!(limit(Some(0.003), Some(1e-5)), 0.003);
        assert_eq!(limit(Some(1e-5), Some(0.003)), HEAL_GAP_LIMIT);
        assert_eq!(limit(Some(0.05), Some(1e-5)), VERTEX_GAP_CAP_MM);
        assert_eq!(limit(None, Some(0.005)), 0.005);
        assert_eq!(limit(None, None), HEAL_GAP_LIMIT);
        for bad in [0.0, -0.01, f64::NAN, f64::INFINITY] {
            assert_eq!(limit(Some(bad), Some(0.004)), 0.004, "{bad}");
        }
    }

    #[test]
    fn the_description_names_the_limit_and_the_stated_tolerance() {
        assert_eq!(
            VertexGapLimit::from_stated(None).describe(),
            "limit 0.001 mm; the file states no tolerance"
        );
        assert_eq!(
            VertexGapLimit::from_stated(Some(0.005)).describe(),
            "limit 0.005 mm; the file states a tolerance of 0.005 mm"
        );
        assert_eq!(
            VertexGapLimit::from_stated(Some(0.05)).describe(),
            "limit 0.01 mm; the file states a tolerance of 0.05 mm, over the cap of 0.01 mm"
        );
        assert_eq!(
            VertexGapLimit::from_stated(Some(1e-6)).describe(),
            "limit 0.001 mm; the file states a tolerance of 1e-6 mm, under the least limit of 0.001 mm"
        );
    }
}
