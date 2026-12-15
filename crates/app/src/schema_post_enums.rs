//! Non-component post-option enums re-exported by `schema.rs`.
//!
//! Provenance: our own schema types (issue #34).

/// The thread-output choice of `PostOptions`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ThreadingOutput {
    /// Every pass as synchronized G32 moves - the stream's own passes.
    #[default]
    G32Passes,
    /// One G76 multi-pass threading cycle per thread record.
    G76Cycle,
}
