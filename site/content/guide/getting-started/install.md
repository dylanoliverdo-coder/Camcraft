+++
title = "Install"
description = "Download the one file for your computer and install it, step by step."
weight = 1
aliases = ["guide/install/"]
+++

CamCraft is pre-1.0 software for testing. Before you cut metal, check every
program in your machine's own simulation and dry-run it with the spindle off
and Z raised.

You do not need a GitHub account to download. Open the
[latest release](https://github.com/NeoTech/Camcraft/releases/latest), scroll
down to the **Assets** list and click one file. Ignore the two files named
**Source code**: they are for programmers.

## Which file do I download?

| Your computer | Download this file | Then |
|---|---|---|
| Windows | `camcraft-<version>-win-x64-setup.exe`, for example `camcraft-0.30.0-win-x64-setup.exe` | Double-click it and follow the installer. |
| Mac with Apple Silicon (M1 or later) | `camcraft-<version>-macos-arm64.dmg`, for example `camcraft-0.30.0-macos-arm64.dmg` | Open it and drag CamCraft to Applications. |
| Linux | `camcraft-<version>-linux-x86_64.AppImage`, for example `camcraft-0.30.0-linux-x86_64.AppImage`, or the `.deb` on Ubuntu or Debian | See the Linux steps below. |

`<version>` stands for the release number, such as `0.30.0`. Your file has
the number in its name.

Intel Macs: there is no ready-made download yet; ask on
[Discord](https://discord.gg/XFPrDqday4).

## Windows

1. Download `camcraft-<version>-win-x64-setup.exe`.
2. Double-click it. It installs for your user only and does not ask for an
   administrator password.
3. Windows may show a blue **Windows protected your PC** (SmartScreen) box,
   because the installer is new and not widely downloaded. Click
   **More info**, then **Run anyway**. Run it only if you downloaded it from
   the CamCraft releases page.
4. Start **CamCraft** from the Start menu.

If the app closes at startup, the display freezes, or you need to report a
problem, see [Windows troubleshooting](@/guide/reference/windows-troubleshooting.md).

## macOS

1. Download `camcraft-<version>-macos-arm64.dmg`. It is for Apple Silicon
   Macs (M1 or later).
2. Open it and drag `CamCraft.app` to Applications.
3. Open CamCraft from Applications. If macOS says it cannot check the app or
   blocks it, try to open the app once first. If you trust the download, go
   to **System Settings → Privacy & Security**, scroll down and choose
   **Open Anyway**. See
   [Apple's first-launch instructions](https://support.apple.com/en-us/102445).

Releases built with Developer ID credentials are signed and notarized. Other
builds use ad hoc signing, which is why macOS 15 or later may ask for the
step above.

## Linux

AppImage (any distribution; nothing is installed):

1. Download the `.AppImage` file.
2. In your file manager, right-click it, choose **Properties**, then
   **Permissions**, and allow executing the file as a program (the wording
   varies by desktop). In a terminal, `chmod +x` the file does the same.
3. Double-click the file, or run it from the terminal.

Ubuntu or Debian: download the `.deb`, open it with your software installer
(or install it with your package tool), then start **CamCraft** from the
application menu, or run `camcraft`.

## Other formats

- **Windows portable zip:** unzip it anywhere and run `camcraft-ui.exe`.
- **Linux DEB or RPM:** install the package and start **CamCraft** from the
  application menu, or run `camcraft`.
- **Linux TAR.GZ:** extract it and run `./camcraft-ui` from the extracted
  folder.
- **Snap:** `sudo snap install --dangerous ./camcraft-*.snap`, then run
  `camcraft`.
- **Flatpak:** `flatpak install --user ./camcraft-*.flatpak`, then
  `flatpak run io.github.NeoTech.Camcraft`. The Freedesktop runtime is
  downloaded separately the first time.
- **Arch Linux:** install the `pkg.tar.zst` from the release, or build the
  recipe in the repository's `aur/` folder with `makepkg -si`.
- **macOS ZIP:** extract it instead of using the DMG. The app runs from
  `CamCraft.app/Contents/MacOS/camcraft-ui`, and the command-line tool
  (`camcraft-cli`) and the post processor (`post`) sit in the same `MacOS`
  folder. The file is `camcraft-<version>-macos-arm64.zip`.
- `SHA256SUMS.txt` lists a checksum for each file, if you want to verify a
  download.

## What is in the archives

The portable archives carry the desktop app (`camcraft-ui`), the
command-line tool (`camcraft-cli`), the standalone post processor (`post`),
and the assets the app needs: post processors, machine definitions, icons,
fonts and themes. `TESTING.md` in each archive lists hand-test checks.

## Build from source

You need Rust 1.95 or newer.

```sh
cargo run   --release -p camcraft-ui                       # build and start the app
cargo build --release -p camcraft-app --bin camcraft-cli   # headless command line
cargo build --release -p camcraft-post --bin post          # standalone post processor
```

The command line is described, with runnable examples, in
[Command line](@/guide/automate/cli.md).

Next: your first part, in [First run](@/guide/getting-started/first-run.md).
