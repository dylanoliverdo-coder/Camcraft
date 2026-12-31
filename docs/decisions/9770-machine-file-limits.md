## #9770 - each way to mount a machine file runs the same validation

**What was decided.**

- A machine file that is loaded by its path is read by
  `library::read_for_assign`, the read of the machine list. It runs
  `validate_text`. The refusal names the file, the field and the value. This
  is so for the document and for a setup, thus for the file dialog, a dropped
  file and the MCP tool `load_machine`.
- A machine of the shipped library that is mounted by its name goes through
  the same read. Its file is read from the disk (#2282), and a person can
  edit it.
- A refusal says how many more there are (`(and 2 more)`), as the button of
  the machine list does.
- A project that holds a machine with a spindle and no highest speed opens,
  with a note that names the machine and its owner. The project keeps the
  parsed machine and not the text. Thus the note is also given for a machine
  whose file states no limit: the project cannot tell the two apart.

**Why.** The reader `parse_mch` reads a rate that is not a number as "not
stated". A mount without the validation then had no limit, and no person
heard it.

**What was considered and dropped.**

- A reader that refuses each bad rate. The reader also serves the display of
  a bad file in the machine list, where the user must see the file and each
  refusal.
- A warning in place of the refusal. The machine list refuses the same file,
  and a limit that is not read must not let a program pass.
- A refusal at the open of a project. The user would lose access to a
  project that opened before.

**What changes for a user.** A file that the machine list refuses is now
refused by its path too, for each rule of the validator: for example a file
with no `general.model` or with no axis tree. The default machine file
`3axis-vmc.mch` is such a file. It has the form of the post
(`kinematics.static`) and not the `.mch` form, and a mount by its path gave a
machine with no limits. The machine to mount is `vmc.mch` ("VMC 3-axis").

**Cost to change later.** Low: the two `from_file` doors and the two
`builtin` doors call one function.
