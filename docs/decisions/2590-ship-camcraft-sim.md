## #2590 - ship camcraft-sim in the release packages

**Decided.** `camcraft-sim` (crate `camcraft-simview`) ships in each release package beside
`camcraft-ui` and `camcraft-cli`:

- Windows zip and installer: `camcraft-sim.exe` in the staged tree (xtask `EXES`), built through
  `PRODUCT` and signed with the other executables.
- Linux tar.gz, deb and rpm: `/usr/lib/camcraft/camcraft-sim`, with a `/usr/bin/camcraft-sim`
  wrapper like `camcraft-cli`. AppImage: `usr/bin/camcraft-sim`. Flatpak: `/app/bin/camcraft-sim`.
  Snap: the binary comes with the tarball, and a `sim` app exposes it (`home` plug only).
- AUR: the recipe builds and installs it, and the CI check compares its SHA256 with the tarball.
- macOS: `CamCraft.app/Contents/MacOS/camcraft-sim`, made universal with `lipo` when Intel is on,
  and signed before the bundle as a subsidiary executable.
- FreeBSD tar.gz: beside `camcraft-ui`.

**Why.** The issue scope asks for it on the three platforms. The launch of #2589 finds the program
beside `camcraft-ui`. The Linux, FreeBSD, AUR, Flatpak and Snap packages ship the same set of
executables as the tarball today. A package that left one out would make the "Simulate" launch fail
on that package only.

**Dropped.**
- Linux, FreeBSD, AUR, Flatpak and Snap only for a later PR: this would split one list into two
  states, and the pin test would need an exception list.
- No `/usr/bin` wrapper (the UI starts it by its path): a wrapper is cheap, and a user can run the
  simulator headless from a shell, as the crate description says.

**Cost to change.** Low. Removing the program from one package is one line in that script, plus the
pin `release_tests::packages::every_package_that_ships_the_cli_ships_camcraft_sim`.
