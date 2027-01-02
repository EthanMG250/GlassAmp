# Changelog

All notable changes to this project are documented here. Format based on
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

### Added
- **ANCLE (`.ancl`) playback** with seeking, through libancle loaded at run time (GlassAmp still builds and runs without it). Settings → Library shows whether libancle was found.
- **ANLE (`.anne`) playback**, lossless and nearly lossless, with seeking, through the `anle` decoder tool (GlassAmp runs without it). Settings → Library shows whether it was found.
- `audio/x-ancle` and `audio/x-anle` MIME types and desktop entry association, so file managers open `.ancl` files with GlassAmp.

- **Media keys and `playerctl` on Linux (MPRIS)**: play/pause, next, previous, seek and volume from keybinds, and the song shows in desktop media widgets.
- **Tags and cover art in `.ancl` and `.anne`** (the VMF1 tag chunk): title, artist, album, genre, year, track and the front cover show in the library and the player, and *Edit metadata* writes them back without touching the audio.
- Three more visualizer styles: **Blocks** (LED cells with held peaks), **Waveform** (filled min/max envelope) and **Seismograph** (a scrolling pen trace).
- A **Show visualizer** button on the *Now playing* page (and *Hide* beside the styles), so visualizers no longer have to be found in Settings.
- Visualizer **frame rate**: 24, 30, 50, 60, 72, 90 or 120 fps (`Settings → Visualizers → Frame rate`, default 60).

### Changed
- **Vector icons**: every icon is an SVG rendered with resvg at the exact pixel size it is drawn at, so icons are sharp at any size and UI scale. The Theme sparkle is redrawn taller.
- Smoother text: font hinting is off and the dark-mode glyph coverage curve is milder, so text no longer looks blocky.
- The *Now playing* header: the visualizer's style picker and *Hide* sit at its right, and the title block is centred on the cover.
- The accent colour follows the cover's main colour (a histogram of its vivid hues) instead of the average of every pixel, which made most covers grey. On Linux the cover is read with mutagen when it is installed, with lofty as the fallback.
- Credits: Rayla (Linux port, ANCLE and ANLE playback).
- The nav rail is clear liquid glass, and the panels no longer draw separator lines beside it.
- Linux uses the system UI font (Segoe UI, Inter or SF Pro if installed, else fontconfig's sans-serif) instead of egui's bundled Ubuntu Light.
- Icons are mipmapped, so they stay crisp at small sizes; nav icons are a little bigger; text fields use a soft glass fill instead of a solid black box.
- The song right-click menu uses the same clear glass as the player bar, has a fixed width, and its section titles line up with the items.
- Player bar: the title is centred on the cover art, the transport buttons sit exactly over the seek bar, and the times line up with the bar.

### Fixed
- Files tagged or changed outside GlassAmp kept their old details in the library; their tags are now read again when the file changes.
- **Playback sounded noisy (all formats)**: the output opened at the device default (44.1 kHz on PipeWire/ALSA), so every 48 kHz file went through a linear resampler. The output now opens at the track's own rate and channel count, so GlassAmp no longer resamples.
- Linux: the app crashed at start on X11 when `libxkbcommon-x11` wasn't installed; the pacman packages now depend on it.

## [1.1.0] — v1.1 release — 2026-12

### Added: Visualizers 🌈 (the headline feature)
- Six visualizer styles: **Bars, Mirror, Glass bars, Wave, Radial, Glass orb**; four colour schemes (Accent, Rainbow, Sunset, Ocean).
- Real-time FFT spectrum and waveform of local audio (tapped after the equalizer); for MIDI the bars and wave are drawn from the notes that sound (drums as broadband hits).
- **Off by default. Where to enable: `Settings → Visualizers → Enable visualizers`.** There you also choose the style, colours, number of bars, sensitivity, smoothness, peak caps, and where it shows: the *Now playing* page, behind the *player bar*, and in *mini mode*. A live preview is shown in Settings.
- Zero cost while disabled: the audio tap and the analyzer only run when a visualizer is on screen.
- Not available for Spotify / Cider (their audio plays outside GlassAmp).

### Added
- **Mini mode**: a small always-on-top glass strip with cover art, title, artist, transport controls and seek bar (and an optional visualizer). Toggle with the new button in the title bar or **Ctrl+M**; double-click the strip to expand again. The "keep on top" pin is in the strip.
- **Bigger, better MIDI piano roll**: it now fills the Now playing page, with a taller keyboard (octave labels, key-press glow), glassy velocity-shaded notes with hit sparks, a scrolling time grid, a drum indicator, drums no longer stretch the keyboard range, and an adjustable *Fall time*.

### Fixed
- **Arch Linux release job**: the GitHub Actions job could fail with "Permission denied" inside the Arch container (pacman 7 download sandbox + building in the mounted workspace). It now disables the sandbox, builds in a private copy as a normal user, and a separate publish job attaches both the Windows and Arch files. Windows is published even if Arch fails.
- Arch packages no longer try to split a debug package or add LTO flags.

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
