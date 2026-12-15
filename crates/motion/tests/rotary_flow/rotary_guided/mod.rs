//! Issue #6461, the Rotary Guided kernel (slice 1 of #6460): passes
//! end to end, steered by picked guide chains through one twist
//! function of the axial station, spaced on the pushed-out ball
//! centres, guarded and proved. Joined to the Rotary Flow suite (one
//! binary, one fixture module): the guide and twist laws (`guides`),
//! the spacing laws (`spacing`), the cusp on a steep screw (`screw`),
//! the flute and end laws (`flutes`),
//! every refusal by its words (`refusals`) and the two checks only one
//! law reads - the final proof and the walked jump law (`guards`) -
//! share the part builders of `parts`. The #6466 containment (the
//! angular and radial bands, their refusals) is `containment`; the
//! bands under the #6464 link options are `containment_links`.
//!
//! Provenance: our own test layout (AGENTS.md "New tests join a
//! directory suite"); the parts are elementary radial height fields
//! and helicoids, built here.

mod containment;
mod containment_links;
mod flutes;
mod guards;
mod guides;
mod links;
mod one_way;
mod parts;
mod refusals;
mod screw;
mod spacing;
