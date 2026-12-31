//! What the vise dialog reads: where the fitted vise goes, at each edit, and how it holds,
//! at each edit of a normal job and when the user asks in a large one.
//! Provenance: our own dialog state over our own vise fit.

use camcraft_app::commands::vise_turn_place::{advice, slow_to_judge, tried};
use camcraft_app::vise_fit;

use super::super::{FixtureLibDialog, State};

/// The seat check finds nothing against the vise, and has no good word either: a new vise is
/// placed by CamCraft, so the stock is the cause.
const NOT_A_BOX: &str = "The seat check finds nothing against it. How it holds is not judged: the stock is not a plain box";

/// `ViseDraft::advice` and `holds`: a large job reads them when the user asks, not at each
/// edit of the dialog (`slow_to_judge`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HoldRead {
    #[default]
    Waits,
    Asked,
    Done,
}

impl State {
    /// Refresh the vise dialog's `fit` when the document or its draft changed.
    pub(crate) fn read_vise_fit(&mut self) {
        let Some(FixtureLibDialog::Vise(d)) = self.fixture_lib.as_mut() else { return };
        let of = (self.history.identity(), self.doc_version, d.setup.clone(), d.params.clone(), d.yaw_deg);
        if d.fit.is_none() || d.fit_of.as_deref() != Some(&of) {
            let setup = (!d.setup.is_empty()).then_some(d.setup.as_str());
            d.fit = Some(vise_fit::preview(&self.world, &d.params, setup, d.yaw_deg));
            (d.advice, d.holds, d.no_word) = (None, false, None);
            d.hold = if slow_to_judge(&self.world, setup) { HoldRead::Waits } else { HoldRead::Asked };
            d.fit_of = Some(Box::new(of));
        }
        if d.hold == HoldRead::Asked {
            let setup = (!d.setup.is_empty()).then_some(d.setup.as_str());
            d.advice = advice(&self.world, &d.params, setup, d.yaw_deg);
            if matches!(d.fit, Some(vise_fit::VisePreview::Fits { .. })) {
                (d.holds, d.no_word) = match tried(&self.world, &d.params, setup, d.yaw_deg) {
                    Ok(Some(_)) => (true, None),
                    Ok(None) => (false, Some(NOT_A_BOX.to_owned())),
                    Err(why) => (false, Some(format!("It would not stand right there: {why}"))),
                };
            }
            d.hold = HoldRead::Done;
        }
    }
}
