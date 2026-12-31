//! One Classic Cut 2S job as the application hands it over, and its two uses: a check that writes
//! nothing and the export (#9685). The two run the same builder, so a check and an export refuse a
//! job in the same words. Provenance: our own code over the writers of this folder.

use std::path::{Path, PathBuf};

use camcraft_geometry::wire_round_profile::WireProfile;

use super::{AgieJob, ExportedJob, group, opening, publish, punch_files, punch_only, round_profile, separation, valid_name};
use crate::agie_setup::{InspectionSegment, Quality};

/// The text of each file of a job, before anything is written.
pub(super) struct JobFiles {
    pub files: Vec<(String, String)>,
    pub controller_review: String,
}

/// The works of one job, each with the writer that its shape needs.
pub enum AgieWork<'a> {
    /// A DXF circle, racetrack or convex tangent loop punch.
    Round(&'a AgieJob, &'a WireProfile),
    /// One die opening of lines and arcs.
    Opening(&'a AgieJob, &'a [InspectionSegment]),
    /// One closed punch with a work quality other than CCB030.
    Punch(&'a AgieJob, Quality),
    /// One work of straight walls, or a group of them.
    Works(&'a [AgieJob]),
}

impl AgieWork<'_> {
    fn files(&self, program: &str) -> Result<JobFiles, String> {
        match *self {
            Self::Round(job, shape) => round_profile::files(job, shape, program),
            Self::Opening(job, spans) => opening::files(job, spans, program),
            Self::Punch(job, quality) => punch_files(job, quality, program),
            Self::Works(jobs) => group::files(jobs, program),
        }
    }

    /// Build the job and write nothing.
    ///
    /// # Errors
    /// Each refusal of [`Self::export`] but those of the job name, the separation cut length and
    /// the destination.
    pub fn check(&self) -> Result<(), String> {
        // Short enough for the number that a group adds to the name of each geometry file.
        self.files("CHECK").map(|_| ())
    }

    /// How many works the job cuts.
    #[must_use]
    pub fn count(&self) -> usize {
        if let Self::Works(jobs) = self { jobs.len() } else { 1 }
    }

    /// Write the job to a new directory.
    ///
    /// # Errors
    /// Refuses a job, a name, a separation cut length and a destination that the control cannot
    /// use, before it publishes.
    pub fn export(&self, destination: &Path, program: &str, separation_length_mm: f64) -> Result<ExportedJob, String> {
        if let Self::Punch(job, quality) = *self {
            punch_only(job, quality)?;
        }
        // An open cut has no separation section (#2962). A closed contour keeps the 1 mm
        // separation rule of #2984.
        let open = matches!(self, Self::Works([job]) if job.side.is_open());
        separation::check(open, separation_length_mm)?;
        if !valid_name(program) {
            return Err("The job program name must be a non-reserved 1–8 character DOS name starting with a letter and using uppercase letters or digits".into());
        }
        let JobFiles { files, controller_review } = self.files(program)?;
        let files: Vec<PathBuf> = publish(destination, &files)?;
        Ok(ExportedJob { files, controller_review })
    }
}
