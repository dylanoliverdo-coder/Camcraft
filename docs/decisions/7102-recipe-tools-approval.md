# #7102: the cut recipe tools ask before a write, the user's own library too

**Chosen.** A live call of `save_cut_recipe`, `rename_cut_recipe` or
`delete_cut_recipe` needs the operator's approval (`GateKind::FileWrite`) by
its name, with or without a `library` argument. `list_cut_recipes` and
`apply_cut_recipe` with a `library` argument are file-path reads
(`GateKind::FilePathAccess`); without one they read the user's own library
and pass ungated.

**Why.** The precedent is the tool component library:
`save_library_component` and `delete_library_component` write the user's own
component library and are gated `FileWrite` by name, with no argument check.
The recipe library is the same kind of file (a user library in the platform
data folder), so the recipe writes follow it. A read of the user's own
library is not gated for components either (`list_tool_components` is gated
only with `library`), so the recipe reads follow that.

**The class sweep.** Each MCP tool with a path-like argument was checked
against `requires_approval`. Two more were ungated and are fixed in the
same match, as they are the same gate:

- `convert_tool_step_to_profile` reads `step_path` (any STEP file) and with
  `dxf_out_path` writes a DXF with `std::fs::write`: `FileWrite` with
  `dxf_out_path`, else `FilePathAccess` (as `set_tool_body`, which reads a
  STEP body).
- `insert_outline_text` reads the `font` file: `FilePathAccess`.

`import_holders` takes `library` as well, but its `path` is required, so
the generic `path` arm gates each call already.

**Dropped.**

- Gate only a call with `library` (the narrow reading of the issue): the
  user's own library would still be written without the operator's word,
  unlike the component library.
- A separate gate kind for user libraries: no other user-library write has
  one, and the operator's Allow/Deny reads the same either way.
