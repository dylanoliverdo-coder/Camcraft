//! The picker rows of the colour-vision remap (M13.4); the component
//! itself is declared in `schema.rs`. Provenance: our own view preference.

use super::ColorVision;

impl ColorVision {
    /// Every mode, Off first - the picker's row order.
    pub const ALL: [ColorVision; 4] =
        [ColorVision::Off, ColorVision::Protan, ColorVision::Deutan, ColorVision::Tritan];

    /// The picker's label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            ColorVision::Off => "Off",
            ColorVision::Protan => "Protanopia",
            ColorVision::Deutan => "Deuteranopia",
            ColorVision::Tritan => "Tritanopia",
        }
    }
}
