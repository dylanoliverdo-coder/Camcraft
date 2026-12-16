## STI insert grant - a wire thread insert declared on a Thread operation

**What was decided.** A Thread operation takes an optional `insert`
declaration, `{"nominal_diameter": D, "pitch": P}` (params DTO key
`insert`, additive, absent in every older file). With it, a model wall
recognised on the insert's NOMINAL circle (the same band rules the minor
wall uses: `WALL_BAND`, nearest point and vertices) is read as the
insert's prep bore, and the thread is capped at the DECLARED major circle
(hole radius + thread depth, plus the law's existing allowance) instead of
that wall plus the depth. The same reading is applied in the crest region
(`thread_rims::major_rims`), the solid law (`verify::thread_bore`), the
tap-drill pair (`tap_pair`: the band's floor is the drawn nominal wall,
so a drill from the nominal up to D1 + TD1 is judged inside it) and the
program verdict (`stock_sim::credit_insert_bores`: columns between the
nominal wall and the declared major, under no part above the entry and
above the bore's floor, are judged against the floor the thread is cut
to).

**Why.** CAD draws a wire-insert hole at the insert's nominal size; the
shop cuts the larger STI tapped hole. Without a notion of the insert the
thread grant reads the nominal wall as the minor wall and convicts every
STI thread as a gouge.

**Bounds (the grant is narrow).** The door refuses a declaration whose
pitch is not the thread's resolved pitch, on an external thread, on a form
other than the 60-degree one, or whose declared minor radius lies outside
the STI minor band: from the nominal radius up to the STI basic minor
(nominal + H/8 = 0.10825 x pitch) plus half the ISO 965-1 6H TD1. A
nominal that is not the model's wall (off band, off centre) leaves every
reading exactly as before.

**Considered and dropped.** Shrinking the thread's simulated sweep (as the
tap-drill pair does) - rejected for the thread because the stock view
would then show less material removed than the program cuts; a credit
keeps the simulation true and only re-judges the verdict. Inferring an
insert from the drawn size - rejected: the declaration must be the
author's, never a guess.

**Cost to change later.** One optional DTO key and one stamp byte block
(`0xEA`, written only when declared); removing it only drops a grant.
