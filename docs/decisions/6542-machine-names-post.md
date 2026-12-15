## #6542 - a machine that names its post selects it for the setup

**Decided.**
- `post_source` (`default`, `machine`, `user`) records who chose the post of the document and of each setup that owns a post. It is a new data slice in this PR: it was not on main. `SetupDef::post_source` and the `PostSource` singleton hold it; the project file stores it under the key `post_source`.
- A mount (`LoadMachine`, `SetSetupMachine`, so the UI and MCP `load_machine`) of a machine whose controller names a post selects that post, marked `machine`, in the same undo step as the mount. A post the user picked (`SelectPost`, `SetSetupPost`) is `user` and is never overwritten. The #2374 banner and MCP `post_offer` stay for that case.
- A machine that names no post leaves the post as it is. If a machine chose that post before, it is marked `default`, because no machine states it any more.
- A setup that follows the document's post stays a follower, unless the document's post is not the user's: then the setup gets its own post marked `machine`.
- Picking the post that a machine chose is still a pick: it becomes `user` (the same-post refusal applies only to a post that is already `user`).
- A machine that names a post that is not installed, or one that does not serve its kind, is refused by name when it is mounted.
- MCP shows the source as `post_source`: in `load_machine`, `select_post`, `set_setup_post` and `get_job` (setups).
- Files: the key is written only when it differs from what a file without it reads as. A file without the key reads a post other than the built-in default as `user`, and the built-in default as `default`. Older files therefore load with their post kept, post byte for byte as before, and save as they were. No project version step: an older reader ignores the key and keeps the post.

- An unknown `post_source` word (for example from a newer build) reads as the inferred source and keeps the post. The file is never refused for an optional field.
- An old file whose user chose the built-in Fanuc by hand reads as `default`, because the file cannot tell that pick from no pick. A later mount of a machine that names a post can then replace it. This is accepted: only the built-in default is affected, no other post is ever overwritten, and a new build writes `user` for a Fanuc pick, so the gap closes at the next save.

**Why.** The owner's decisions on #6570 and #6571: the machine owns its post by default, a hand pick wins, and the project stores where the post came from. A wrong post is a wrong program, so a hand pick is never replaced and a missing post is refused.

**Dropped.**
- "A machine that names no post takes the default post, marked as such" (owner, #6570): the issue and the brief keep the setup's post as it is. The `default` mark is stored, so the later manager can show it.
- A project version step: it would block older readers for no safety gain, since the post itself is stored as before.
- Re-pointing a setup that follows the document machine when the document machine changes: the setup's own post keeps its record. A later manager issue can do it.

**Cost to change.** The rule is in `post_source::after_mount` and the two mount commands. A different default order changes only that function and its pins in `crates/app/tests/post_source.rs`.

**Posted output.** A mount of a machine that names a post now posts with that post when no post was picked. Old project files load with their post kept (pinned), so a saved job posts as before. No generator cache is involved: the post is applied at post time, so no stamp moves.
