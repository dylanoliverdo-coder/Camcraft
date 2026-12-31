## #9818 - a limit that stands one level too high in a machine file is refused

**What was decided.**

- A block of a machine file that holds limits must be an object when the file
  states it: `spindle`, `tool_station`, `tooling`, `controller`,
  `controller.synced_configuration`, each axis entry in its `parts`, and
  `kinematics.default.units`. Any other value is refused. The message names
  the field, the value and the right form.
- A limit that stands beside its block is refused too: `max_speed`,
  `min_speed` or `power` on the head, and an axis letter or an axis speed in
  `controller` or in `synced_configuration`.
- An absent block and a `null` stay legal. They state nothing.
- The guide names `vmc.mch` for the Fanuc post and for the Centroid CNC12
  mill post. A test loads each machine file that the guide names.

**Why.** The reader looks for each limit inside its block. Where the block is
a number, a word or a list, the reader finds nothing, and the machine has no
limit with no message. `"units": "inch"` is the same fault: the reader takes
the lengths of that file as mm.

The issue names the spindle and the axis entry. The other places are the same
fault in the same reader, and one rule covers all of them.

**What was considered and dropped.**

- A refusal of each unknown key. A file can hold keys of a different program,
  and they do no harm.
- A reader that accepts `"spindle": 4500` as the highest speed. The file does
  not say if the number is the highest speed, the lowest speed or the power.
- A special message for `3axis-vmc.mch`. The file is the default of the post
  and is not a machine to mount.

**What changes for a user.** A machine file with one of these faults loaded
before, with no limit. It is now refused until the file is corrected. A
project that holds such a machine opens as before.

**Cost to change later.** Low: the rules are in one file,
`crates/app/src/machine/limit_level.rs`.
