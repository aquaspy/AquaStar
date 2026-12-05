# AquaStar NEO 1.0.6

This release updates the game player and the desktop shell. Like earlier NEO releases, it is not marked Latest; classic AquaStar stays on the [Latest release](https://github.com/aquaspy/AquaStar/releases/latest).

## Hyprland and shortcuts

On Hyprland, keybinds are installed through the compositor's sockets while a game is open and removed when the game exits. There is no manual registration step. If Hyprland rejects a keyword, the binds from that attempt are removed. On Windows and X11, app hotkeys are registered only while the game is focused. Other Wayland desktops keep those chords on the GlobalShortcuts portal.

## Recording

Odd frame sizes are cropped or padded instead of resampled. A window that changes size during a recording is center-cropped or padded. PipeWire is capped to the recorder rate. Windows keeps one frame gate and shares the latest frame. X11 keeps one connection for the recording.

The tray menu starts and stops a recording and opens the tools. While a recording is running, the tray entry reads Stop.

## Players

The player binary is checked before it starts. On Windows the player joins a job that ends when AquaStar NEO does. The job uses the extended limit, so the player is not killed at launch. On Linux the player is stopped when the launcher exits. The Flash projector is no longer in the package. The first launch downloads it and checks the archive SHA-256. Artix Ruffle stays bundled and stays the default.

## Artix Experimental Launcher 8.1.0

AquaStar NEO now ships the player from [Artix Experimental Launcher 8.1.0](https://www.artix.com/experiments/artixexperimentallauncher/), The BattleOn Engine (December 4, 2026), on Windows, macOS and Linux, replacing 5.6.1. The 8.1.0 is Artix's launcher version; this AquaStar NEO release is 1.0.6.

Artix's notes for this player say heavy scenes run faster on weaker PCs that draw on the processor, and that the game uses less memory. Windows uses a leaner memory manager inside the player. AquaStar NEO still does not pass `--performance-mode`. The command-line hint in Preferences is `--ruffle8.1`. The Mac player binary's own minimum is macOS 11. AquaStar NEO still requires macOS 12.3.

## Downloads

| System | File |
| --- | --- |
| Windows 10 or 11 x64, installer | `aquastar-neo_1.0.6_x64-setup.exe` |
| Windows 10 or 11 x64, portable | `aquastar-neo_1.0.6_x64-portable.zip` |
| macOS 12.3 or later, Apple Silicon and Intel | `aquastar-neo_1.0.6_universal.dmg` |
| Debian or Ubuntu x64 | `aquastar-neo_1.0.6_amd64.deb` |
| Other Linux x64 | `aquastar-neo_1.0.6_amd64.AppImage` |
| Arch Linux x64 | `aquastar-neo-1.0.6-1-x86_64.pkg.tar.zst` |
| Arch Linux x64, AppImage using system libraries | `aquastar-neo_1.0.6_Arch-native_x86_64.AppImage` |

`PKGBUILD`, `default.SRCINFO` and `aquastar-neo-1.0.6.tar.gz` are the Arch build recipe and source. `AquaStar-media-sources.tar.xz` is the source of the bundled FFmpeg and OpenH264 recording component. The install notes from [1.0.0](https://github.com/aquaspy/AquaStar/releases/tag/neo-v1.0.0) still apply. On macOS 11 through 12.2, use [1.0.0](https://github.com/aquaspy/AquaStar/releases/tag/neo-v1.0.0).

## Known gaps

- **macOS signing.** The app is ad-hoc signed and not notarized. If macOS says the app is damaged or can't be opened, move it to Applications and run `xattr -cr "/Applications/AquaStar NEO.app"`, or allow it under System Settings > Privacy & Security > Open Anyway.
- **Windows and Linux signing.** The packages are not code signed. If SmartScreen blocks the installer, choose More info, then Run anyway.
- **No in-app updater.** To update, download a newer `neo-v*` release.
- **Wayland.** On Hyprland the launcher installs and removes its own keybinds. On other Wayland desktops, global shortcuts need the GlobalShortcuts portal and only work while a game is running, and you pick the game window in the system picker.
