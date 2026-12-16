## #7120 - detect_pockets reads the setup alignment

**Decided:** `detect_pockets` lists pockets in the active setup's frame. The setup's part alignment is composed onto the model's document pose, and that pose is the one the wall read uses. Weld keys stay in the file frame. A document with no alignment is unchanged. The reply still says `"frame": "world"`, the same word `detect_holes` uses for this frame.

**Why:** After `lay_part_on_face`, the file frame is not the setup. A pocket listed from the file frame has the wrong floor and the wrong depth, and `create` would cut that pocket. Hole recognition already uses this compose (`setup_align::alignment` on the active setup). The issue's expected floors are the setup-frame floors.

**Dropped:** A refusal that names the alignment. The issue allows that refusal only when the read cannot use an alignment. This read can. A new `setup` argument on the tool. The model form of `detect_holes` uses the active setup, and `lay_part_on_face` writes that setup.

**Change later:** A named setup on the tool would follow the operation form of `detect_holes`. A call that passes no setup keeps the active one.
