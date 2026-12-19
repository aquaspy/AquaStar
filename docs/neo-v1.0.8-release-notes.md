# AquaStar NEO 1.0.8

This release updates the bundled Artix player to The BattleOn Engine 9.3.0. Like earlier NEO releases, it is not marked Latest; classic AquaStar stays on the [Latest release](https://github.com/aquaspy/AquaStar/releases/latest).

## Player

The Artix Experimental Launcher 9.3.0 build (December 17, 2026) replaces 8.1.0 on Linux x64, Windows x64, and macOS. Artix calls 9.3.0 a release candidate.

Artix's notes for 9.3.0 say crowded rooms use less memory, Linux on AMD graphics and Steam Deck no longer leak memory over time, the game no longer freezes while moving the mouse on X11, and PCs where graphics fail to start now still open the game.

Nothing else changes in this release: the Flash projector stays optional and downloads on first use, and your settings and shortcuts carry over.

## Downloads

| System | File |
| --- | --- |
| Windows 10 or 11 x64, installer | `aquastar-neo_1.0.8_x64-setup.exe` |
| Windows 10 or 11 x64, portable | `aquastar-neo_1.0.8_x64-portable.zip` |
| macOS 12.3 or later, Apple Silicon and Intel | `aquastar-neo_1.0.8_universal.dmg` |
| Debian or Ubuntu x64 | `aquastar-neo_1.0.8_amd64.deb` |
| Other Linux x64 | `aquastar-neo_1.0.8_amd64.AppImage` |
| Arch Linux x64 | `aquastar-neo-1.0.8-1-x86_64.pkg.tar.zst` |
| Arch Linux x64, AppImage using system libraries | `aquastar-neo_1.0.8_Arch-native_x86_64.AppImage` |

`PKGBUILD`, `default.SRCINFO` and `aquastar-neo-1.0.8.tar.gz` are the Arch build recipe and source. `AquaStar-media-sources.tar.xz` is the source of the bundled FFmpeg, OpenH264 and x264 recording component; the FFmpeg binary is GPLv2 as built with libx264. The install notes from [1.0.0](https://github.com/aquaspy/AquaStar/releases/tag/neo-v1.0.0) still apply. On macOS 11 through 12.2, use [1.0.0](https://github.com/aquaspy/AquaStar/releases/tag/neo-v1.0.0).

## Known gaps

- **macOS signing.** The app is ad-hoc signed and not notarized. If macOS says the app is damaged or can't be opened, move it to Applications and run `xattr -cr "/Applications/AquaStar NEO.app"`, or allow it under System Settings > Privacy & Security > Open Anyway.
- **Windows and Linux signing.** The packages are not code signed. If SmartScreen blocks the installer, choose More info, then Run anyway.
- **No in-app updater.** To update, download a newer `neo-v*` release.
- **Wayland.** On Hyprland the launcher installs and removes its own keybinds. On other Wayland desktops, global shortcuts need the GlobalShortcuts portal and only work while a game is running, and you pick the game window in the system picker.
