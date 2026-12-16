## #7051 - get_job reads back the path notes that generate answered

**Decided:** each operation row of the MCP `get_job` reply gets a `notes`
key with the notes of the cached path (`Toolpath.path.notes`), the same list
that the `generate` row shows. The key is absent when the path has no note.
The `warnings` count and `needs_review` do not change.

**Why:** the refused ring entries of a 3D Finish (and the other notes: uncut
flanks, refused ramp and run entries) were stored in the path, saved with it
and shown in the UI status line, but `get_job` did not read them. A client
that came back after the generate could not see the skipped coverage. The
note was not lost; the job view did not show it.

**Dropped:** to make the ring-entry note a `Warning`. A warning counts in
`warnings` and holds the post; the issue asks for the diagnostic, not for a
new hold, and the generator documents notes as "never a warning". A copy of
each note into `warnings` was also dropped: it counts one fact two times.

**Cost to change:** small. A later issue can promote one note to a Verify
warning (as #5784 did for the axial plunge note) without a change here.
