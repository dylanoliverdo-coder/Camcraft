## #6566 - the Settings window's cadmpeg parts are desktop only

**Decided:** the three cadmpeg steps of the Settings window (write the held
path at Apply/OK, keep a typed draft, write the old path back at Cancel)
move into small `State` helpers in `crates/ui/src/state_settings.rs`. The
native helpers keep the code that was there, line for line. On wasm32 the
helpers hold and write nothing: the held path and the draft are dropped,
and `commit_cadmpeg_draft` returns `Ok(())`. The `PrefsHold` methods
`hold_cadmpeg` and `cadmpeg` get the same native-only gate as their only
callers in `state_prefs.rs`.

**Why:** the cadmpeg setters (`cadmpeg_path`, `set_cadmpeg_path`,
`write_cadmpeg_path`) are native-only (`state_prefs.rs`: a browser cannot
start a program), and the cadmpeg row of the window (`settings_cadmpeg.rs`)
is native-only too. The browser shell therefore never sets a held path or a
draft, so the wasm32 helpers have nothing to do. The ungated calls broke the
wasm32 build of the browser shell (E0599) in the v0.31.0 release run.

**Dropped:** wasm32 no-op versions of the three setters in `state_prefs.rs`
(the issue's second option). They would make the setters look callable in a
browser, where a path to a program has no meaning. Gating each call with a
statement-level `#[cfg]` was also dropped: whole `impl` blocks per target
keep the two bodies side by side and easy to read.

**Cost to change later:** small. If the browser shell gets a cadmpeg
service, the wasm32 helpers are the one place to fill in.
