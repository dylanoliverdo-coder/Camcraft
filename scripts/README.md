# scripts

## Gate tiers (`cargo xtask gate`)

`cargo xtask gate` runs the test gate in three tiers so a change never costs
hours - one Rust implementation (`xtask/`, #748) on Windows, macOS and
Linux. Every step is one cargo command (`-j 6`, `--test-threads=6`), logged
to `gate-logs/<tier>-<timestamp>/`; the run ends with a per-step pass/fail
summary (failing binaries named) and a non-zero exit on any failure.
`--dry-run` (or `--plan`) prints the plan without running anything.

| Tier | When | What |
|---|---|---|
| `quick` | every patch (agent / gate-runner), ~minutes | what the diff touches, in debug |
| `batch` | before committing a batch | every debug suite minus `SLOW_BINARIES`, ui (CWD `crates/ui`), clippy `-D warnings` |
| `release` | at a cut | everything: all debug suites incl. slow and kernel, ui, clippy, then `--release -- --ignored` for motion and app |

The tiers run locally only (the Actions budget): nothing runs on push, PR or a
schedule.

The command is the same on every OS:

    cargo xtask gate quick [--base main] [--heavy]
    cargo xtask gate batch
    cargo xtask gate release

from PowerShell or cmd on Windows, or a shell on macOS / Linux, e.g.

    PS C:\src\camcraft> cargo xtask gate quick --dry-run
    ~/src/camcraft$ cargo xtask gate quick --base origin/main

The old entry points still work and forward to it: `scripts/gate.ps1`
(`-Tier quick`, `-Test <name>`, ...) and `scripts/gate.sh` (`quick`,
`test <name>`, ...).

**quick** diffs the working tree against `merge-base(<base>, HEAD)`
(committed + uncommitted + untracked) and prints what it chose before
running it:

- a changed suite file (`crates/<c>/tests/<b>.rs`) runs only the `#[test]`
  fns whose lines the diff hunks touch (`--exact`); a change outside any test
  fn (header, helpers, `use`) or a new suite runs the whole binary. Changed
  `#[ignore]`d fns are heavy-lane: skipped (the binary is still compiled)
  unless `--heavy`, which runs them `--release -- --ignored`.
- a changed source file (`crates/<c>/src/<mod>/<sub>.rs`) runs the crate's
  lib tests plus the suites whose `Gate map` header names the module -
  narrowed to the suites naming `mod::sub` / `mod (.., sub, ..)` when any
  do. Suites of other crates match when they name `<c>::<mod>`.
- `tests/common`, Rust code in a fixture folder or a crate `Cargo.toml` run
  the crate's lib and all of its suites. A data file (`tests/golden`,
  snapshots) runs the suites that name its folder; the others wait for
  `--wide` when the crate has more than 40. If no suite names the folder,
  each suite runs.
- a touch to the workspace manifest / lock falls back to `batch`. So does a
  shared crate (`geometry`, `cl`), but not a file below its `src/` that a
  `Gate map` names.

`SLOW_BINARIES` (`xtask/src/plan.rs`) lists the debug binaries over ~40 s;
batch skips them, release runs them. A test that takes more than ~60 s in
debug belongs in the heavy lane (`#[ignore = "heavy lane: ..."]`), not here.

### Single tests

    cargo xtask gate test <filter> [--crate app] [--binary operations] [--exact]

Runs exactly the matching `#[test]` fn(s) and nothing else. Without
`--binary` the binary is found by searching `fn <filter>` under
`crates/*/tests` and `crates/*/src` (`--crate` narrows it); a substring
filter by default, the exact fn name with `--exact`. A match that is
`#[ignore]`d runs in release with `--ignored`; lib unit tests run via
`--lib`; ui tests run from `crates/ui`. Example:

    cargo xtask gate test an_open_level_holds_the_planner_laws --exact

## Decisions

`cargo xtask decisions --version X.Y.Z` gathers `docs/decisions/*.md` into
`RECOMMENDED.md` at a cut (release step 2); `collect-decisions.ps1` /
`.sh` forward to it.

## Release

`cargo xtask release` cuts a release (xtask/src/release*.rs, #749):
preflight, the release gate tier (in process), version bump, commits
(`--no-tag` on a `release/vX.Y.Z` branch: no tag - `cut.yml` tags the gated
tip of that branch, AGENTS.md "A cut goes split -> gate -> tag -> merge
back"), release build of the
product packages, signing (Windows, if configured), the portable zip (the
section below, `cargo xtask package`) and, on request, the installer
(Windows). On Linux and macOS the packaging phase runs that OS's
`package-*.sh` instead, and `--installer` is refused by name.
`release.ps1` is a thin wrapper forwarding its old switches.

    cargo xtask release --version 0.8.0 --no-tag --title "..."

Switches: `--skip-gate`, `--skip-build`, `--installer`, `--dry-run` (prints
every command, changes nothing). The wrapper takes the old spelling
(`-SkipGate`, `-SkipBuild`, `-Installer`, `-DryRun`).
Update RELEASE_NOTES.md / TESTING.md first; the cut commits them.
It never pushes; it prints the push command for you to run.

## Portable zip (`cargo xtask package`)

The Windows portable tree and its zip, and nothing else (no bump, no
commit, no build). The layout lives once, in `xtask/src/release_pack.rs`:
`cargo xtask release`'s zip phase and `release.yml`'s Windows job both call
this, so the local cut and the published release cannot drift apart.

    cargo xtask package [--version X.Y.Z] [--out dist] [--bin-dir target/release] [--dry-run]

- Stages `<out>/camcraft-<ver>-win-x64/`: `camcraft-ui.exe`,
  `camcraft-cli.exe`, `camcraft-sim.exe`, `post.exe` from `--bin-dir`; `assets/{posts,machines,
  ui,scripts,themes}`; `RELEASE_NOTES.md`, `TESTING.md`, `LICENSE`, `NOTICE`.
  Then zips that folder to `<out>/camcraft-<ver>-win-x64.zip` with
  PowerShell's `Compress-Archive` (`pwsh` when on PATH, else Windows
  PowerShell). The Inno Setup installer is built from the same stage.
- Without `--version` the version is read from `<bin-dir>/post.exe
  --version` - the binary we ship is its one truth. Relative paths are
  taken from the workspace root.
- Under GitHub Actions it appends `version=`, `stage=` and `zip=` to
  `$GITHUB_OUTPUT` and `CAMCRAFT_VERSION=` to `$GITHUB_ENV` (the installer
  and publish steps read them).
- The zip is the Windows package: a real run on macOS / Linux is
  refused by name (their packages come from `package-*.sh`); `--dry-run`
  prints the file list on any host.

## Installer (M13.3)

The portable zip stays the release and the primary test vehicle. The
installer is additive: `installer.ps1` compiles `installer/camcraft.iss`
(Inno Setup 6) against the SAME staged tree the zip was made from and
writes `dist/camcraft-<ver>-win-x64-setup.exe` beside the zip.

    cargo xtask release --version 0.8.0 --no-tag --installer         # as a phase of the cut
    powershell -File scripts/installer.ps1 -Version 0.8.0            # on an existing dist/ stage

- Per-user by default: no administrator prompt, installs under
  `%LOCALAPPDATA%\Programs\camcraft`, Start Menu shortcuts (app, hand-test
  checklist, release notes, uninstaller), optional desktop shortcut. The
  first page offers an all-users install (Program Files, elevated).
- Upgrades install over the previous version in place (fixed AppId); the
  uninstaller removes what was installed and leaves user files alone.
- Locally, a missing `ISCC.exe` is a named skip ("installer skipped: ...")
  and the cut still succeeds with the zip. In CI (`release.yml`) Inno Setup
  is preinstalled on `windows-latest` and the step is required.
- Why Inno Setup: one script file, no extra toolchain on the runner, free
  for any use; WiX needs its own CLI and XML authoring, MSIX cannot install
  at all unsigned.

## Signing (M13.3)

`sign.ps1` signs exes and the installer with `signtool` (SHA-256 digest,
RFC-3161 timestamp so signatures outlive the certificate). It is called by
`cargo xtask release` after the build and before the zip; `release.yml` does
the same.

The installer and the uninstaller Inno Setup embeds in it are signed by
ISCC itself, through `sign.ps1`: when `sign.ps1 -Status` reports a
certificate, `installer.ps1` passes `/DSignToolName=camcraft` (which turns
on `SignTool=camcraft` and `SignedUninstaller=yes` in `camcraft.iss`) and
`/Scamcraft=powershell.exe ... sign.ps1 -Path $f`, so ISCC runs the same
signtool command on the uninstaller and on the setup exe. Without a
certificate neither switch is passed (`installer signing: off ...` in the
log) and the build is the unsigned one it always was.

With no certificate configured it prints `unsigned: no certificate
configured` and exits 0: the unsigned release is a legitimate release, as
every cut so far has been (SmartScreen will warn on first run). A
certificate that IS configured but cannot be used (missing signtool, bad
path, signtool failure) fails the cut - a half-configured signing setup is
an error, silence is not.

Configure through the environment only; nothing is committed:

| Variable | Meaning |
|---|---|
| `CAMCRAFT_SIGN_THUMBPRINT` | SHA-1 thumbprint of a certificate in your Windows certificate store (local cuts) |
| `CAMCRAFT_SIGN_CERT_PATH` + `CAMCRAFT_SIGN_CERT_PASSWORD` | a PFX file and its password |
| `CAMCRAFT_SIGN_TIMESTAMP_URL` | optional; overrides the default public RFC-3161 server |

In CI the optional repository secrets are `CAMCRAFT_SIGN_CERT_BASE64` (the
PFX, base64-encoded) and `CAMCRAFT_SIGN_CERT_PASSWORD`; the workflow writes
the PFX to the runner's temp dir, signs, and deletes it. Unset secrets mean
an unsigned release, not a failed one.

Obtaining a certificate: buy an OV or EV code-signing certificate from any
public CA (EV ones live on hardware tokens or a cloud signing service, which
is the local-thumbprint route).

### macOS signing and notarization (#1642)

`package-macos.sh` packages the Apple Silicon app and disk image by default
(or a universal app with `--universal`), and can sign and submit them to Apple
for notarization with Developer ID. It works in `build-macos.yml` (called by
`release.yml`) and when run locally on macOS with Xcode tools.

Export one Developer ID Application identity, including its private key, as
a password-protected PKCS#12 file. Include the matching Apple Developer ID
intermediate certificate in the export if the signing host does not have it.
Create a team API key for notarization in App Store Connect. Save the `.p8`
private key, key ID, and issuer ID. See [Apple's Developer ID
instructions](https://developer.apple.com/developer-id/) and its
[App Store Connect API key instructions](https://developer.apple.com/documentation/appstoreconnectapi/creating-api-keys-for-app-store-connect-api).

Set these values as GitHub Actions repository secrets. For a local run, pass
the same names as environment variables. Join the base64 output into one
line before saving it.

| Name | Value |
|---|---|
| `CAMCRAFT_MACOS_CERT_P12_BASE64` | Base64-encoded PKCS#12 file (`.p12`) |
| `CAMCRAFT_MACOS_CERT_PASSWORD` | Nonempty password for the PKCS#12 file |
| `CAMCRAFT_MACOS_NOTARY_KEY_BASE64` | Base64-encoded App Store Connect team private key (`.p8`) |
| `CAMCRAFT_MACOS_NOTARY_KEY_ID` | App Store Connect API key ID |
| `CAMCRAFT_MACOS_NOTARY_ISSUER_ID` | App Store Connect issuer ID |

With all five values unset or empty, the script logs that the release is
unsigned for distribution and uses ad hoc app signing. A partial
configuration stops packaging. With all values configured, the script signs
the app with the hardened runtime and a secure timestamp, checks the
signature, and staples Apple's ticket before making the final ZIP. It then
signs, notarizes, and staples the DMG. It checks both tickets and copies both
packages into the distribution folder after packaging succeeds.

If Apple rejects a submission, use the submission ID in the package log to
retrieve the report with `xcrun notarytool log` and the same API key. See
[Apple's notarization workflow](https://developer.apple.com/documentation/security/customizing-the-notarization-workflow).
