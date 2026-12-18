## GlassAmp v1.0 release 🎉

The first public release of **GlassAmp**, an AIMP-style music player for Windows with real, GPU-rendered Liquid Glass. Turn the glass off and it's just **Amp**.

### Highlights
- 🪟 Real liquid glass (refraction, chromatic aberration, frost, specular rim) or a flat Amp look
- 🎚️ 10-band equalizer with presets and shareable `.gaeq` files
- 🎨 Full theming with shareable `.gat` files, down to the fonts and the title bar
- 🎹 MIDI playback with a piano roll
- 🍎 Cider (Apple Music, v4.1+) · 🟢 Spotify mode · 💬 Discord Rich Presence · 📚 playlists, albums, tag editing, `.wpl` / `.m3u`
- 🎧 MP3, FLAC, OGG, Opus, WAV, AIFF, M4A/AAC with working seeking

### Download
* **Windows:** `GlassAmp-v1.0-windows-x64.zip` — unzip and run `GlassAmp.exe` (or grab the standalone `.exe`). Verify with `SHA256SUMS.txt`.
* **Arch Linux:** `glassamp-local-1.0-1-x86_64.pkg.tar.zst` — `sudo pacman -U <file>`.

### Requirements
Windows 10/11 (64-bit) or Arch Linux (x86_64), GPU with Direct3D 12 or Vulkan. Spotify mode needs Spotify Premium; Cider mode needs Cider 4.1+ with its RPC server enabled.

### Good to know
- The executable is **not code-signed**, so SmartScreen may warn on first launch (*More info → Run anyway*).
- The EQ applies to local audio files; MIDI and Spotify bypass it.
- Multichannel (surround) Opus isn't supported yet.
- Linux has no built-in MIDI synth: run FluidSynth or TiMidity (see README).
- Cider mode targets the documented Cider RPC API; if a Cider build answers differently, the Cider page shows the HTTP status. Please report it.
- Android is an experimental scaffold and not part of this release.

### Found a bug?
Please open an issue and attach `%APPDATA%\GlassAmp\crash.log` if it exists. Full changelog: [CHANGELOG.md](CHANGELOG.md).
