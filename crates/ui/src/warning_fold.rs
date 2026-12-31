//! Display fold of verifier warnings (#261, #6030): the fold itself
//! lives beside the warning type in `camcraft_sim::verify` since #6716
//! (the verify report and the operation pane are one fold; the app
//! re-exports it through `warned_moves`), and this re-export keeps the
//! pane's imports unchanged.
pub use camcraft_app::warned_moves::fold_warnings_located;

#[cfg(test)]
mod tests {
    use super::*;
    use camcraft_app::verify::Warning;

    #[test]
    fn rest_material_left_surfaces_as_advisory_status_line_in_own_group() {
        let w = [
            Warning::EngagementExceeded { at: 2, measured_deg: 102.5, limit_deg: 90.0 },
            Warning::RestMaterialLeft { at: 7, area_mm2: 1.35 },
        ];
        assert!(!w[1].blocks_post());
        let located = fold_warnings_located(&w);
        assert_eq!(located.len(), 2, "{located:?}");
        assert_eq!(located[1].1, Some(7));
        assert!(located[1].0.contains("1.35 mm2 of rest material") && located[1].0.contains("move 7"), "{:?}", located[1]);
    }
}