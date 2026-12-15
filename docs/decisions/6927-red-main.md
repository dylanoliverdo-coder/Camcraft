# 6927: red main after train #6922

## Update the two tests, revert no rider

Chosen: change the two test pins. No product code changes.

- #6605 (#2628) gave the bull nose an f32 twin on purpose, so the
  program in `a_program_with_no_twin_op_keeps_the_layer_mode_off` had an
  op for the layer. The test now runs one drill cycle, which has no
  twin. It asserts the same things, and that the reason names the op.
  A dovetail face is refused at create, so it could not be the fixture.
- #6686 (#2220) made the tool table function `all(headless)` and chained
  `nc_sim_tools::TOOL`. The drift walker looked for `fn all()` and for
  `TOOLS` / `all` only. It now reads `fn all(`, follows a single `TOOL`
  row too, and the Gate map names `app::mcp::nc_sim_tools`.

Dropped: revert of #6605 or #6686 (neither behaviour is wrong).
