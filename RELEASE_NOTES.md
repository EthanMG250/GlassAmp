## GlassAmp v1.1 release 🌈

**New: visualizers.** GlassAmp now has six visualizers, including glass ones, driven by a live spectrum of what you're playing.

> ### Where to enable them
> They are **off by default**. Go to **Settings → Visualizers → Enable visualizers**, pick a style, and choose where it shows (Now playing page, behind the player bar, mini mode).

### What's new
- 🌈 **Visualizers**: Bars · Mirror · **Glass bars** · Wave · Radial · **Glass orb**, four colour schemes, adjustable bars/sensitivity/smoothness, live preview. Local audio gets a real FFT; MIDI is drawn from its notes.
- 🪟 **Mini mode**: small, always-on-top glass strip with cover, title, artist and controls. Title-bar button or **Ctrl+M**.
- 🎹 **Bigger, better MIDI piano roll** with a full-size keyboard, glowing key presses, velocity shading, drum indicator and adjustable fall time.
- 🐧 **Fixed the Arch Linux release**: the package build in GitHub Actions no longer fails, and releases always include the Windows files.

### Download
* **Windows:** `GlassAmp-v1.1-windows-x64.zip` (unzip, run `GlassAmp.exe`) or the standalone `.exe`. Verify with `SHA256SUMS.txt`.
* **Arch Linux:** `glassamp-local-1.1-1-x86_64.pkg.tar.zst`, then `sudo pacman -U <file>`.

### Good to know
- The executable is **not code-signed**, so SmartScreen may warn on first launch (*More info → Run anyway*).
- Visualizers don't work in Spotify or Cider mode (their audio plays outside GlassAmp).
- Linux has no built-in MIDI synth: run FluidSynth or TiMidity (see README).
- Android is an experimental scaffold and not part of this release.

Found a bug? Open an issue and attach `%APPDATA%\GlassAmp\crash.log` if it exists. Full list: [CHANGELOG.md](CHANGELOG.md).
