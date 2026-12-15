# AquaStar NEO 1.0.7

This release makes game recordings much smaller. Like earlier NEO releases, it is not marked Latest; classic AquaStar stays on the [Latest release](https://github.com/aquaspy/AquaStar/releases/latest).

## Recording

Recordings are now recompressed when capture stops. Realtime capture still uses OpenH264, so recording itself costs the same as before. When you stop, the bundled FFmpeg recompresses the finished recording with libx264 (preset medium, CRF 30), at the same resolution, frame rate and duration.

On a 4-minute 31-second test recording, the saved file went from 242 MB to 102 MB. If recompression is unavailable or fails, the recording is kept exactly as captured, so a failed recompression never loses the video.

Finalization takes longer than before on long recordings, because the whole file is encoded again after you stop. The status stays on finalizing while that runs.

## Downloads

| System | File |
| --- | --- |
| Windows 10 or 11 x64, installer | `aquastar-neo_1.0.7_x64-setup.exe` |
| Windows 10 or 11 x64, portable | `aquastar-neo_1.0.7_x64-portable.zip` |
| macOS 12.3 or later, Apple Silicon and Intel | `aquastar-neo_1.0.7_universal.dmg` |
| Debian or Ubuntu x64 | `aquastar-neo_1.0.7_amd64.deb` |
| Other Linux x64 | `aquastar-neo_1.0.7_amd64.AppImage` |
| Arch Linux x64 | `aquastar-neo-1.0.7-1-x86_64.pkg.tar.zst` |
| Arch Linux x64, AppImage using system libraries | `aquastar-neo_1.0.7_Arch-native_x86_64.AppImage` |

`PKGBUILD`, `default.SRCINFO` and `aquastar-neo-1.0.7.tar.gz` are the Arch build recipe and source. `AquaStar-media-sources.tar.xz` is the source of the bundled FFmpeg, OpenH264 and x264 recording component; the FFmpeg binary is GPLv2 as built with libx264. The install notes from [1.0.0](https://github.com/aquaspy/AquaStar/releases/tag/neo-v1.0.0) still apply. On macOS 11 through 12.2, use [1.0.0](https://github.com/aquaspy/AquaStar/releases/tag/neo-v1.0.0).

## Known gaps

- **macOS signing.** The app is ad-hoc signed and not notarized. If macOS says the app is damaged or can't be opened, move it to Applications and run `xattr -cr "/Applications/AquaStar NEO.app"`, or allow it under System Settings > Privacy & Security > Open Anyway.
- **Windows and Linux signing.** The packages are not code signed. If SmartScreen blocks the installer, choose More info, then Run anyway.
- **No in-app updater.** To update, download a newer `neo-v*` release.
- **Wayland.** On Hyprland the launcher installs and removes its own keybinds. On other Wayland desktops, global shortcuts need the GlobalShortcuts portal and only work while a game is running, and you pick the game window in the system picker.
- **Closing during finalization.** If you close AquaStar NEO while a recording is still finalizing, the recompression can be interrupted. The temporary `.recording.mp4` file is kept in the recordings folder in that case.
