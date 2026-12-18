# Changelog

All notable changes to this project are documented here. Format based on
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [1.0.0] — v1.0 release — 2026-12

First public release.

### Added
- Real GPU **liquid glass** UI (egui 0.35 + wgpu + `egui_glass`) with a flat **Amp** mode (glass off).
  The app name, window title, title bar, Discord presence and credits follow the switch (GlassAmp / Amp).
- **10-band equalizer** with preamp, response curve, 15 built-in presets, custom presets and `.gaeq` import/export.
- **`.gat` themes**: colours, glass material, fonts (UI + title bar), title bar and window buttons, layout, wallpaper.
- **Discord Rich Presence** ("Listening to …", artist, album, progress, cover art, logo); cleared in Spotify mode.
- **Spotify mode** (PKCE login, playlists, playback through your account) with automatic Local ⇄ Spotify switch.
- **MIDI** playback with a falling-notes piano roll, keyboard and sounding-note names.
- Library with playlists, albums, search, tag editing, Windows Media Player `.wpl` and `.m3u` import/export.
- **Cider (Apple Music) support**, Cider 2 / v4.1+: now-playing, cover, play/pause/next/previous/seek/volume/shuffle/repeat, queue (click to jump) and "play Apple Music link" through Cider's local RPC; presence and EQ are bypassed in that mode.
- **Arch Linux support**: pacman packages (`PKGBUILD` for releases/AUR, `-git`, and a local-tree one), desktop entry, hicolor icons, CI that attaches `.pkg.tar.zst` to releases.
- Linux: MIDI synth auto-detection (FluidSynth/TiMidity), Discord Flatpak/Snap sockets, edge/corner window resizing, system font discovery, "open with" file arguments.
- Credits page; every icon shipped as an individual PNG.
- Windows executable icon and version info; GitHub Actions for CI and tagged releases.

### Fixed
- Opus / Ogg playback (own Symphonia-based decoder plus a pure-Rust Opus decoder).
- M4A files can no longer crash the app: every codec and tag call is panic-guarded, panics go to `crash.log`.
- FLAC (and Ogg/M4A/Opus) seeking.
- MIDI drum parts: SysEx is preserved and the synth is reset to General MIDI before each song.
- Icons rendering as empty boxes (icons are now PNG textures, not font glyphs).
- `egui_wants_keyboard_input` rename for egui 0.35 (build error).
