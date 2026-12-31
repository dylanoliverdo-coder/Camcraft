//! The warning-refusal and expected-writer policy of the #9651 suite, split
//! out of `support.rs` along the domain seam the #10202 review named (the
//! 400-line law). A post's warnings are the refusal, and each job names the
//! posts that must write it over R.
//!
//! Provenance: our own tests over our own posts and stream format.

/// The app refuses a program that carries warnings (`Refusal::by_warnings` in
/// `posting.rs`): a row is a post only when it is `Ok` and its warnings are
/// empty. A post script refuses with `message()`, which the engine returns as
/// `Ok` with a warning, so reading `Ok` alone hides most refusals (the #10202
/// review BLOCKER: the comparison stayed green while TinyG was refused at R
/// with "the first cutting move must start above the stock"). This reads the
/// warnings as the refusal: `None` is a clean post, `Some` is a refusal with
/// its text.
pub(crate) fn refusal(row: &Result<(String, Vec<String>), String>) -> Option<String> {
    match row {
        Ok((_, warnings)) if warnings.is_empty() => None,
        Ok((_, warnings)) => Some(warnings.join("; ")),
        Err(e) => Some(e.clone()),
    }
}

/// The posts that must write the tap of the point-3 comparison over R (#10202
/// review, SHOULD-FIX: the test did not say which posts it compared, so a
/// later change that makes every post refuse a job kept it green). The tap
/// runs the generator route: nine posts write it, the other mill posts refuse
/// the tap stream with a warning, and `heidenhain-klartext` and `agie-native`
/// give an error for all three jobs. Validated by the comparison run: a post
/// on the list that refuses, or off the list that writes, fails the test with
/// the actual text.
pub(crate) const TAP_WRITERS: &[&str] = &[
    "centroid-mill",
    "fanuc",
    "haas",
    "sinumerik",
    "sinumerik-810m",
    "doosan-dnm",
    "tormach",
    "heidenhain",
    "mach4",
];

/// The posts that must write the plain drill and the deep choice (no group) of
/// the point-3 comparison over R (#10162 pre-read fix, #10202 review
/// SHOULD-FIX). Both run the world route on the EMCO VMC-200. Validated by the
/// comparison run: a post on the list that refuses, or off the list that
/// writes, fails the test with the actual refusal text.
pub(crate) const MILL_JOB_WRITERS: &[&str] = &[
    "centroid-mill",
    "fanuc",
    "haas",
    "sinumerik",
    "sinumerik-810m",
    "mazak",
    "doosan-dnm",
    "grblhal",
    "tormach",
    "heidenhain",
    "linuxcnc",
    "mach3",
    "mach4",
    "grbl",
    "tinyg",
    "carvera",
    "richauto",
    "fluidnc",
];

/// The posts that must write a point-3 comparison job over R, by job label
/// (#10202 review, SHOULD-FIX). The list is validated by the comparison run
/// itself, so every entry carries its reason.
pub(crate) fn expected_writers_over_r(label: &str) -> Vec<&'static str> {
    match label {
        "tap" => TAP_WRITERS.to_vec(),
        // "plain drill" and "deep, no group": the world-route mill job.
        _ => MILL_JOB_WRITERS.to_vec(),
    }
}