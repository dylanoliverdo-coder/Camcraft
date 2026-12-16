## #7015 - the origin triad is named with its post's work offset

**Decided.** The name beside a work-offset triad is the offset name of the
post that the owning setup posts with (`G54` on an ISO post, `preset 1` on
the Heidenhain Klartext post). It comes from `setup::wcs_name`, the call
the Browser, the status chip and the view cube caption already use. A setup
that is not found for a WCS entity gets the neutral word `WCS`.

**Why.** The old label was the entity name. It showed `G54` on a Klartext
post, where the program carries no G54. The `hidden_offsets` check still
uses the entity name.

**Dropped.** Keeping `Setup2/WCS` as a label for the second setup: the
issue asks for the post's name, so two setups on one post now both read the
same name (for example two `G54`). The Browser tells them apart. A new
cache: `wcs_name` is already memoised by post and file stamp in
`setup_offsets`, so a still frame reads no file and runs no script.

**Cost to change.** One function, `gizmo_label::of_wcs`, and one line in
`interact::gizmos`.
