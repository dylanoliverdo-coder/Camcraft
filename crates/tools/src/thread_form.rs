//! Thread forms (#987): the profile a thread mill's teeth are ground to, and the depth and flank laws of each form the Thread operation cuts.
//!
//! Provenance: the public thread standards, behaviour only.
//! - ISO 60-degree metric / unified: ISO 68-1 basic profile; ISO 724
//!   basic dimensions (internal depth 5/8 H = 0.5413 x pitch); ISO 965-1 /
//!   DIN 13 external design root (17/24 H = 0.6134 x pitch).
//! - Whitworth 55-degree (BSW, BSF, BSP parallel): BS 84 and ISO 228-1.
//!   The fundamental triangle is H = 0.960491 x pitch; one sixth of H is
//!   rounded away at the crest and at the root (radius 0.137329 x pitch),
//!   so the basic depth of the internal and of the external thread is
//!   2/3 H = 0.640327 x pitch.
//!
//! No vendor catalog or CAM product material consulted.
//!
//! Pure module: no flecs, no I/O. A form with no law here has no variant,
//! so a record cannot state it: the reader refuses its word by name.

use serde::{Deserialize, Deserializer, Serialize};

use crate::thread_mill::{EXTERNAL_DEPTH_PER_PITCH, INTERNAL_DEPTH_PER_PITCH};

/// Radial depth of a Whitworth thread per mm of pitch, internal and
/// external: 2/3 of the fundamental triangle (BS 84, ISO 228-1).
pub const WHITWORTH_DEPTH_PER_PITCH: f64 = 0.640327;

/// The profile a thread mill cuts. The default is the ISO 60-degree form
/// every record before #987 meant.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ThreadForm {
    /// ISO metric and unified threads: 60 degrees, flat crests.
    #[default]
    Iso60,
    /// Whitworth threads (BSW, BSF, BSP parallel): 55 degrees, rounded
    /// crests and roots.
    Whitworth55,
}

impl ThreadForm {
    /// Every form the Thread operation cuts.
    pub const ALL: [Self; 2] = [Self::Iso60, Self::Whitworth55];

    /// Is this the form an older record means (the key left out)?
    #[must_use]
    pub fn is_iso60(&self) -> bool {
        *self == Self::Iso60
    }

    /// The word a file states the form with.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Iso60 => "iso60",
            Self::Whitworth55 => "whitworth55",
        }
    }

    /// The form's name in a message.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Iso60 => "60-degree ISO metric / unified",
            Self::Whitworth55 => "55-degree Whitworth",
        }
    }

    /// The included angle of the flanks, degrees.
    #[must_use]
    pub fn angle_deg(self) -> f64 {
        match self {
            Self::Iso60 => 60.0,
            Self::Whitworth55 => 55.0,
        }
    }

    /// The angle of one flank against the normal of the axis, degrees.
    #[must_use]
    pub fn half_angle_deg(self) -> f64 {
        self.angle_deg() * 0.5
    }

    /// Radial depth per mm of pitch: minor cylinder to major in a hole,
    /// major cylinder to the design root on a boss (`external`).
    #[must_use]
    pub fn depth_per_pitch(self, external: bool) -> f64 {
        match (self, external) {
            (Self::Iso60, false) => INTERNAL_DEPTH_PER_PITCH,
            (Self::Iso60, true) => EXTERNAL_DEPTH_PER_PITCH,
            (Self::Whitworth55, _) => WHITWORTH_DEPTH_PER_PITCH,
        }
    }

    /// The radial thread depth at `pitch`, mm.
    #[must_use]
    pub fn depth(self, pitch: f64, external: bool) -> f64 {
        pitch * self.depth_per_pitch(external)
    }

    /// The tooth height a mill of this form carries at `pitch`, mm: the
    /// deeper of the two threads it cuts.
    #[must_use]
    pub fn tooth_height(self, pitch: f64) -> f64 {
        pitch * self.depth_per_pitch(true).max(self.depth_per_pitch(false))
    }

    /// The byte a stamp digests for a form that is not the default.
    #[must_use]
    pub fn stamp(self) -> u8 {
        match self {
            Self::Iso60 => 0,
            Self::Whitworth55 => 1,
        }
    }
}

impl<'de> Deserialize<'de> for ThreadForm {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = serde_json::Value::deserialize(deserializer)?;
        Self::ALL.into_iter().find(|f| value.as_str() == Some(f.word())).ok_or_else(|| {
            serde::de::Error::custom(format!(
                "thread form must be iso60 or whitworth55 - no other form has a depth law (it states {value})"
            ))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_form_reads_the_depth_of_its_public_standard() {
        // ISO 724 and ISO 965-1: 5/8 H and 17/24 H of H = sqrt(3)/2 x pitch.
        let h = 3f64.sqrt() * 0.5;
        assert!((ThreadForm::Iso60.depth(1.0, false) - 0.625 * h).abs() < 5e-5);
        assert!((ThreadForm::Iso60.depth(1.0, true) - 17.0 / 24.0 * h).abs() < 5e-5);
        assert_eq!(ThreadForm::Iso60.depth(1.5, false), 1.5 * 0.5413);
        assert_eq!(ThreadForm::Iso60.depth(1.5, true), 1.5 * 0.6134);
        // BS 84: H = pitch / (2 tan 27.5 deg) = 0.960491 x pitch, depth 2/3 H.
        let h = 0.5 / 27.5f64.to_radians().tan();
        assert!((h - 0.960491).abs() < 5e-7, "{h}");
        for external in [false, true] {
            let d = ThreadForm::Whitworth55.depth(1.0, external);
            assert_eq!(d, 0.640327);
            assert!((d - 2.0 / 3.0 * h).abs() < 5e-7, "{d}");
        }
        // 11 threads per inch (G 1 of ISO 228-1): 1.479 mm deep.
        assert!((ThreadForm::Whitworth55.depth(25.4 / 11.0, false) - 1.479).abs() < 5e-4);
        assert_eq!(ThreadForm::Whitworth55.tooth_height(2.0), 2.0 * 0.640327);
        assert_eq!(ThreadForm::Iso60.tooth_height(2.0), 2.0 * 0.6134);
    }

    #[test]
    fn each_form_states_its_flank_angle() {
        assert_eq!((ThreadForm::Iso60.angle_deg(), ThreadForm::Iso60.half_angle_deg()), (60.0, 30.0));
        assert_eq!((ThreadForm::Whitworth55.angle_deg(), ThreadForm::Whitworth55.half_angle_deg()), (55.0, 27.5));
        assert_eq!(ThreadForm::default(), ThreadForm::Iso60);
    }

    #[test]
    fn a_form_reads_and_writes_its_word_and_an_unknown_word_is_refused_by_name() {
        for form in ThreadForm::ALL {
            let text = serde_json::to_string(&form).expect("a word");
            assert_eq!(text, format!("\"{}\"", form.word()));
            assert_eq!(serde_json::from_str::<ThreadForm>(&text).ok(), Some(form));
        }
        for word in ["\"trapezoidal30\"", "\"acme29\"", "\"npt60\"", "\"bspt55\"", "60", "null"] {
            let err = serde_json::from_str::<ThreadForm>(word).expect_err("no law").to_string();
            assert!(err.contains("thread form must be iso60 or whitworth55"), "{word}: {err}");
        }
    }
}
