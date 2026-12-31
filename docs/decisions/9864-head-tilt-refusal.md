## #9864 - The posts for a rotary table refuse a tilt that the head makes

**What was decided.**

- One rule and one text, `headTilt` in `crates/post/src/post/head_tilt.rs`, in the prelude of each script. It refuses a tilted move when the machine says that the rotary of the tilt is in the head (`machine.rotaries[i].turnsPart === false`). The text names the angles, the operation, the machine, the axis and the post, and the posts for a tilting head (Fanuc, Doosan DNM).
- Seven posts call it. Haas, Tormach PathPilot and LinuxCNC wrote the program of a table (LinuxCNC only on a machine whose one rotary is an A in the head). Grbl 1.1, FluidNC, grblHAL and Mach4 refused already, for a different reason; they now refuse by this rule also. The coordinator asked for this in the issue.
- The text tells the user to select the Fanuc or the Doosan DNM post "on a control with tool tip control (RTCP)", because the two posts need it (decision 3 of the coordinator, #9901 issuecomment-8194796259).
- A rotary refuses only a tilt that needs it. A B in the head refuses only a tilt that no A about X reaches, so a machine with a table A and a head B still posts its A tilts, which are correct. An A in the head is not named for a tilt that only a table B makes: there the part does turn. The posts refuse that tilt for their own reason.
- On their own 4-axis model, Grbl 1.1 and FluidNC keep their text "it does not turn the part": it is the same rule, and tests pin it.
- A machine that does not state what its rotary turns (a job from before #804) is refused for a tilt, by name: "<machine> does not state whether its rotary A turns the part or tilts the head: load the machine again, or state it on the machine page" (decision 1 of the coordinator, the same comment). An upright operation (A0 B0) posts as before.
  - The rows of `pivot_off_line` (#9892) that post such a job with a stated figure now expect this refusal. After the machine is loaded again, the job posts the program of the job before the save, word for word.
  - The same question covers the rotaries a post commands that `headTilt`'s pose law does not read alone: both `A` and `C` on any Mach4 trunnion tilt, and both `A` and `B` on the Haas A B trunnion (`trunnionSetups` = `index` and solved simultaneous 5-axis sections). A tilt is refused when any rotary that the post commands for it does not state what it turns (decision of the coordinator, #9901 issuecomment-8208385955).
  - A solved simultaneous section on the Haas trunnion is asked at its first move, whatever its angles are: it is an operation that turns the table. The question is in the Haas post and not in `ac_trunnion` (`trunnion_config.rs`), beside the one for the part turn, with the same text.
- Mach4 judges each tilt, also after an upright section has resolved the trunnion.
- The tests of the app are in `crates/app/tests/posting_rotaries_first.rs`, with a tilted Slot, and not in `first_traverse_posed.rs` with a 2D Pocket as the issue says.

**Why.**

- These posts turn the positions with the part. When the head tilts, the part stands still, so each X, Y and Z is in the wrong place, and the program posted with no warning.
- One helper keeps the rule and the words the same in seven scripts.
- `posting_rotaries_first.rs` has the order tests of the same two posts on their table machines, which are the controls that the issue names. `first_traverse_posed.rs` is near the 400-line limit. The defect is in the pose of the section, so the kind of the operation does not change it.

**Dropped.**

- To write the positions of a part that stands still. These posts have no output for a tilting head (tool length along the tilted axis, pivot distance), so it is a new function and not a repair.
- To post an old job that does not state the value, as the first version of this change did. On a table machine the program is right, on a tilting head it cuts in the wrong place, and nobody can know which one it is. The way out is one step: load the machine again. #9844 decided the same for the fixtures.
- A refusal of each tilt on a machine that has any rotary in the head. It refuses the correct A tilts of a table A beside a head B.
- A clause in the program gate of the app, where #9849 asks if the work zero is on the rotary line. The gate does not know which positions a script writes, and a user script can support a tilting head.

**Cost to change.**

- Small and local: one helper, and one call in each of the seven scripts.
