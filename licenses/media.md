# Recording component notices

AquaStar invokes FFmpeg as a separate executable. The minimal build enables OpenH264 for realtime capture and x264 for recompressing recordings when capture stops. Enabling x264 makes the FFmpeg binary GPLv2; no nonfree features are enabled.

| Component | Source | License |
| --- | --- | --- |
| FFmpeg 8.1.3 | https://ffmpeg.org/releases/ffmpeg-8.1.3.tar.xz | GPLv2 as built with libx264 (LGPLv2.1 upstream) |
| OpenH264 2.6.0 | https://github.com/cisco/openh264/tree/v2.6.0 | BSD 2-clause |
| x264 stable (build 165) | https://code.videolan.org/videolan/x264/-/archive/stable/x264-stable.tar.bz2 | GPLv2 |

The corresponding unmodified source archives, SHA-256 values and complete build recipe are provided by [`build-media.py`](../scripts/build-media.py). The generated `media/licenses-<os>-<arch>/` directory includes the actual license texts and a manifest with source URLs, hashes and build flags. Build the source bundle with `--source-bundle` when distributing the compiled component; the desktop release workflow publishes it separately from the installer.

The native capture code also uses XCap (Apache 2.0), windows-capture (MIT), ashpd and PipeWire Rust bindings (MIT). Their source versions are recorded in Cargo.lock. Operating-system multimedia libraries are supplied by the operating system.

Preserve the names, source availability, license texts and build recipe when redistributing these components. This feature does not modify the bundled game players or their notices.
