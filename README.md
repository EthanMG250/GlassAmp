<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/branding/glassamp-logo-dark.png">
    <source media="(prefers-color-scheme: light)" srcset="assets/branding/glassamp-logo-light.png">
    <img alt="GlassAmp" src="assets/branding/glassamp-logo.png" width="520">
  </picture>
</p>

<p align="center">
  <img alt="GlassAmp: liquid glass music player" src="assets/branding/banner.png" width="100%">
</p>

<p align="center">
  <img alt="Version" src="https://img.shields.io/badge/version-v1.1%20release-8a6bff">
  <img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-3b82f6">
  <img alt="Windows 10/11" src="https://img.shields.io/badge/platform-Windows%2010%20%2F%2011-0ea5e9">
  <img alt="Arch Linux" src="https://img.shields.io/badge/platform-Arch%20Linux-1793d1">
  <img alt="Rust 1.92+" src="https://img.shields.io/badge/rust-1.92%2B-f97316">
  <img alt="Made with egui + egui_glass" src="https://img.shields.io/badge/UI-egui%20%2B%20egui__glass-14b8a6">
  <img alt="AI-generated with Claude Sonnet 5.5" src="https://img.shields.io/badge/AI--generated-Claude%20Sonnet%205.5-d97757">
</p>

<p align="center">
  <b>An AIMP-style music player for Windows and Arch Linux with real, GPU-rendered Liquid Glass.</b><br>
  Turn the glass off and it's just <b>Amp</b>. 🙂
</p>

---

> ### 🤖 Built entirely with AI
> **Every line of this project (the Rust code, UI, icons, logos, packaging and docs) was written by [Claude Sonnet 5.5](https://www.anthropic.com/claude) from Anthropic**, working from [EthanMG250](https://www.youtube.com/@ethanmg250)'s ideas and bug reports.
> Claude had no compiler or Windows machine, so it **never built or ran the app itself**; all real-world testing and bug-finding came from Ethan. Expect rough edges, and please open an issue when you find one.

## ✨ Highlights

| | |
|---|---|
| 🪟 **Real liquid glass** | Edge refraction, chromatic aberration, frost, specular rim and shadow, rendered on the GPU with [`egui_glass`](https://crates.io/crates/egui_glass). The glass refracts a backdrop made from your blurred cover art or your own wallpaper. |
| 🅰️ **GlassAmp ⇄ Amp** | One switch. Glass **on** = *GlassAmp*. Glass **off** = flat Material look called just *Amp*: window title, title bar, Discord presence and credits all follow. |
| 🌈 **Visualizers** (new in v1.1) | Six styles: Bars, Mirror, **Glass bars**, Wave, Radial and a **Glass orb**. Live spectrum from your audio files, drawn from the notes for MIDI. **Off by default**: turn them on in **Settings → Visualizers**. |
| 🪟 **Mini mode** (new in v1.1) | A small always-on-top glass strip with cover, title, artist and controls. Button next to the title, or **Ctrl+M**. |
| 🎚️ **10-band equalizer** | 31 Hz–16 kHz, ±12 dB, preamp, live response curve, 15 presets, your own presets, and shareable **`.gaeq`** files. |
| 🎹 **MIDI with a big piano roll** | Large glassy falling notes with velocity shading, a full-size keyboard with key-press glow, drum indicator, adjustable fall time and the names of the notes sounding right now. |
| 🎨 **Themeable down to the font** | Colours, the whole glass material, fonts (UI + title bar), the title bar and its window buttons, wallpaper. Save and share as **`.gat`** files. |
| 🍎 **Cider (Apple Music)** | Cider 2 / v4.1+ shows up as a third source next to Local and Spotify: now-playing, play/pause/seek/volume/shuffle/repeat, queue and "play this Apple Music link", over Cider's local RPC. |
| 🟢 **Spotify mode** | Log in once; your playlists play through your Spotify account. A *Local \| Spotify* switch shows up while Spotify is open. |
| 💬 **Discord Rich Presence** | "Listening to *song*": artist, album, progress bar, cover art and the GlassAmp logo. Hidden automatically in Spotify mode. |
| 📚 **Real library** | Playlists, albums, search, drag and drop, editable tags (written into the files), Windows Media Player `.wpl` and `.m3u` import/export. |

## 📥 Download

Grab the latest build from the **[Releases page](../../releases)**: unzip and run `GlassAmp.exe`. No installer, no admin rights, nothing written outside `%APPDATA%\GlassAmp`.

> **Heads-up:** the executable isn't code-signed, so Windows SmartScreen may show *"Windows protected your PC"* the first time. Click **More info → Run anyway**. Every release includes `SHA256SUMS.txt` so you can verify the download.

**Requirements:** Windows 10 or 11 (64-bit) and a GPU/driver with Direct3D 12 or Vulkan.

### 🐧 Arch Linux (pacman)
Every release also ships a ready-made package, `glassamp-local-1.1-1-x86_64.pkg.tar.zst`:

```bash
sudo pacman -U glassamp-local-1.1-1-x86_64.pkg.tar.zst
```

Or build one yourself from a checkout (no GitHub needed):

```bash
sudo pacman -S --needed base-devel rust
cd packaging/arch/local && makepkg -si
```

`packaging/arch` also has a release `PKGBUILD` (for the AUR) and a `-git` one. See [packaging/arch/README.md](packaging/arch/README.md).
After installing, `glassamp` is in your app menu. You can also open files with it: `glassamp song.flac`.

**Linux notes**
* **MIDI** needs a running software synth, because Linux has no built-in one: `sudo pacman -S fluidsynth soundfont-fluid`, then e.g. `fluidsynth -a pipewire -m alsa_seq /usr/share/soundfonts/FluidR3_GM.sf2` (any GM soundfont in `/usr/share/soundfonts` works; use `-a pulseaudio` on PulseAudio). GlassAmp picks FluidSynth / TiMidity automatically.
* **File dialogs** use the desktop portal: install `xdg-desktop-portal-gtk` or `-kde`.
* **Graphics:** needs a Vulkan driver (`vulkan-radeon`, `vulkan-intel` or `nvidia-utils`).
* **Discord / Spotify / Cider** are found automatically (Discord via its IPC socket, including the Flatpak and Snap ones).
* The window is borderless; drag the title bar to move it and any edge or corner to resize.
* **X11** sessions also need `libxkbcommon-x11` (the pacman packages depend on it; Wayland doesn't use it).
* Your library, themes and presets live in `~/.config/GlassAmp` (`%APPDATA%\GlassAmp` on Windows), and so does `crash.log`.

### ANCLE (`.ancl`) playback
GlassAmp plays ANCLE files through **libancle**, which it loads when it starts, so GlassAmp itself builds and runs without it. Build and install libancle from the VMF1/ANCLE sources, for example into your home folder:

```bash
cmake -S ancle -B ancle/build -G Ninja -DCMAKE_BUILD_TYPE=Release -DANCLE_BUILD_TESTS=OFF
ninja -C ancle/build
cmake --install ancle/build --prefix ~/.local
```

GlassAmp looks for it in `$ANCLE_LIB` (a full path), the normal library path, `~/.local/lib`, `/usr/local/lib` and `/usr/lib`. **Settings → Library** shows whether it was found. Seeking works. Tags and cover art in `.ancl` and `.anne` files (written by `ancle`/`anle` from the source file, or with `ancle tag`) show in the library and the player, and **Edit metadata** changes them in place without touching the audio. Files without tags show their file name.

### ANLE (`.anne`) playback
Lossless and nearly lossless `.anne` files play through the `anle` decoder tool, which GlassAmp runs in the background. Build and install it from the same sources:

```bash
cmake -S anle -B anle/build -G Ninja -DCMAKE_BUILD_TYPE=Release
ninja -C anle/build
cmake --install anle/build --prefix ~/.local
```

GlassAmp looks for it in `$ANLE_BIN` (a full path), your `PATH`, next to `glassamp`, `~/.local/bin`, `/usr/local/bin` and `/usr/bin`. Seeking works, and **Settings → Library** shows whether it was found.

## 🎧 Supported formats

| Kind | Formats |
|---|---|
| Audio | MP3 · FLAC · OGG Vorbis · **Opus** (`.opus` and Opus-in-Ogg, mono/stereo) · WAV · AIFF · M4A / AAC / ALAC · **ANCLE** (`.ancl`, needs libancle) · **ANLE** (`.anne`, lossless, needs the `anle` tool); see below |
| MIDI | `.mid` · `.midi` · `.kar` (played through the built-in *Microsoft GS Wavetable Synth*) |
| Playlists | Windows Media Player `.wpl` · `.m3u` · `.m3u8` |
| Seeking | Works on every audio format above, including FLAC and Ogg |

Missing tags are simply not shown. If a file has no title, the file name is used instead.

## 🚀 Getting started

1. Press **Add files** / **Add folder**, or just **drop files or folders onto the window**.
2. Double-click… well, single-click a song. Press **Space** to pause, **Ctrl + ← / →** for previous/next.
3. Right-click a song (or press the **⋮** icon) for *Add to playlist / album*, *Edit metadata* and more.
4. Open **EQ** and pick a preset, or **Theme** and make it yours.

## 🌈 Visualizers

Visualizers are **off by default**. To turn them on:

> **Settings → Visualizers → Enable visualizers**

Then pick a style (Bars · Mirror · Glass bars · Wave · Radial · Glass orb), colours (Accent / Rainbow / Sunset / Ocean), the number of bars, sensitivity and smoothness, and where to show them: on the **Now playing** page, **behind the player bar**, and in **mini mode**. A live preview sits right under the options.

* Local audio files: a real FFT of what you hear (after the equalizer). MIDI: drawn from the notes that sound.
* Spotify and Cider play their audio outside GlassAmp, so there is nothing to analyse in those modes.
* When they're off, the audio tap and the FFT don't run at all, so there is no cost.

## 🪟 Liquid glass, or just Amp

<table>
<tr>
<td align="center"><img src="assets/branding/glassamp-icon.png" width="120"><br><b>GlassAmp</b><br>liquid glass <b>on</b></td>
<td align="center"><img src="assets/branding/amp-icon.png" width="120"><br><b>Amp</b><br>liquid glass <b>off</b></td>
</tr>
</table>

*Theme → Style & colours → Liquid glass.* With glass on, every surface is a refractive glass pane. With it off you get flat Material 3 panels: lighter on the GPU, great on older machines.

## 🎚️ Equalizer (`.gaeq`)

Rock, Pop, Metal, Hip-Hop, Dance, Electronic, Jazz, Classical, Acoustic, Vocal, Bass Boost, Treble Boost, Loudness, Late Night and Flat, or build your own, name it, **Save preset**, and share it as a `.gaeq` file (**Import / Export**). Details: [docs/EQ.md](docs/EQ.md).
The EQ applies to local audio files; MIDI (hardware synth) and Spotify bypass it.

## 🎨 Themes (`.gat`)

Everything on the **Theme** page is stored in the theme and applies live: text colours, Material accent roles, the full glass material (tint, frost, refraction, lens width, chromatic aberration, brightness, saturation, specular, edge light, shadow), what the glass refracts (colour glows, cover art or wallpaper), corner roundness, UI scale, **fonts** (any installed `.ttf`/`.otf`, with a separate title-bar font), and the **title bar** (height, colour, custom title text, window buttons left or right, icon / dot / pill styles, every button colour).
Save, load, **Import / Export `.gat`**, and tick *Embed background image* to make a single shareable file. Details: [docs/THEMES.md](docs/THEMES.md).

## 🧩 Every icon is its own PNG

No font glyphs, so nothing ever turns into a box. All 33 icons live in [`assets/icons`](assets/icons) and are tinted at runtime.

<p align="center"><img src="assets/branding/icon-set.png" alt="The GlassAmp icon set" width="100%"></p>

## 💬 Discord Rich Presence

Shows **Listening to \<song\>** with artist, album, a progress bar, the cover art and the GlassAmp logo as the small icon. With nothing playing it shows the app name; in **Spotify mode it's cleared** (Spotify has its own).

	<img alt="Discord Rich Presence Demonstration" src="assets/branding/Screenshot 2026-12-18 165208.png" width="75%">

If the release you're using has a built-in Discord application, it just works. Otherwise (or to use your own):

1. <https://discord.com/developers/applications> → **New Application** → name it *GlassAmp*.
2. **Rich Presence → Art Assets** → upload [`assets/logo.png`](assets/logo.png) with the key **`glassamp_logo`**.
3. Copy the **Application ID** → GlassAmp **Settings → Discord presence**.

Cover art for Discord has to be a public URL, so GlassAmp looks it up on Apple's iTunes Search by *artist + title* (falls back to the logo). It can be switched off in Settings.

## 🍎 Cider (Apple Music)

Works with **Cider 2 / v4.1 and newer** through Cider's built-in RPC server.

1. In Cider: **Settings → Connectivity → Manage External Application Access**: enable the RPC server and generate an **API token** (or turn authentication off).
2. In GlassAmp: **Settings → Cider (Apple Music)** → paste the token (port is `10767` unless you changed it).
3. A **Cider** button appears in the title bar and the nav rail as soon as Cider answers. GlassAmp then shows the current song and cover, controls play / pause / next / previous / seek / volume / shuffle / repeat, lists the queue (click to jump) and plays pasted Apple Music links.

Audio, Cider's own EQ and its own Discord presence stay inside Cider, so GlassAmp's presence and EQ are bypassed in this mode (same as Spotify mode). It connects to `localhost` only.
If Cider answers with something unexpected, the Cider page tells you the HTTP status.

## 🟢 Spotify mode

1. <https://developer.spotify.com/dashboard> → **Create app**, redirect URI `http://127.0.0.1:8888/callback`.
2. Paste its **Client ID** into **Settings → Spotify → Connect**. Log in in the browser (PKCE, no secret is stored).
3. Needs **Spotify Premium** and an open Spotify device (the desktop app counts).

## 🛠️ Build from source

```powershell
git clone <this repo>
cd GlassAmp
cargo run --release
```

* **Rust 1.92 or newer** (required by `egui_glass`). Windows: MSVC toolchain. Linux: `alsa-lib`, `libxkbcommon`, `wayland`, `libx11`, `libxcursor`, `libxi`, `libxrandr`, `libxcb`, `vulkan-icd-loader`, `pkgconf`.
* The icon is embedded into the `.exe` with `winresource`; if the Windows resource compiler isn't found you just get a warning.
* Make a release zip: `./scripts/package-release.ps1 -Tag v1.1` → `dist/`.
* Regenerate the PNG assets: `python tools/make_icons.py` and `python tools/make_branding.py` (needs Pillow).

Project layout: [CONTRIBUTING.md](CONTRIBUTING.md).

## 🧯 Troubleshooting

| Problem | What to do |
|---|---|
| Some song won't play | Check *Settings* for the format list. If a file crashes the decoder, GlassAmp skips it and writes details to `%APPDATA%\GlassAmp\crash.log`; please attach that to an issue. |
| MIDI is silent | Windows: MIDI uses *Microsoft GS Wavetable Synth*; make sure it isn't disabled or held by another app. Linux: start FluidSynth/TiMidity first (see above). |
| Cider button is grey / "token needed" | Enable the RPC server in Cider and paste its API token in GlassAmp's Settings. |
| Window looks flat | You're in **Amp** mode (glass off), or the GPU driver has no Direct3D 12 / Vulkan. |
| Cyrillic / CJK text missing | Pick a font that has those glyphs in **Theme → Fonts**. |
| Spotify buttons do nothing | Premium is required and a Spotify device must be open and active. |

## 🔒 Privacy

GlassAmp has no telemetry and no account. It talks to the network only if you turn those features on: **Spotify** (your own login), **Cider** (your own machine, `localhost` only), **Discord presence** (local IPC to your Discord app, plus the optional iTunes cover lookup described above). Your library, themes and presets stay in `%APPDATA%\GlassAmp`.

## 📱 Android

An experimental, **untested** scaffold exists (playback, library, themes). MIDI, Discord, Spotify login and file pickers are not available there yet. It's not part of the v1.0 release.

## 🙌 Credits

<table>
<tr>
<td align="center" width="50%">
<img src="assets/branding/claude-credit.png" width="110"><br>
<b>Claude Sonnet 5.5</b> <sub>(AI · Anthropic)</sub><br>
Made everything: code, UI, icons, audio engine, MIDI player.
<br><i>"Wrote every line without ever running it. Ethan's bug reports did the rest."</i>
</td>
<td align="center" width="50%">
<img src="assets/branding/ethanmg250.png" width="110"><br>
<b>EthanMG250</b><br>
Ideas, testing &amp; bug reports.
<br><i>"js a test for Claude."</i><br>
<a href="https://www.youtube.com/@ethanmg250">YouTube.com/@ethanmg250</a>
</td>
</tr>
</table>
and Rayla

Built with [egui](https://github.com/emilk/egui), [egui_glass](https://crates.io/crates/egui_glass), [Symphonia](https://github.com/pdeljanov/Symphonia), [rodio](https://github.com/RustAudio/rodio), [lofty](https://github.com/Serial-ATA/lofty-rs), [midly](https://github.com/negamartin/midly), [midir](https://github.com/Boddlnagg/midir), [rspotify](https://github.com/ramsayleung/rspotify), [opus-decoder](https://crates.io/crates/opus-decoder) and more (see `Cargo.toml`).

## 📄 License

[MIT](LICENSE). Third-party crates keep their own licenses.

<!--
SCREENSHOTS (add real ones before/after publishing):
  docs/screenshots/songs.png, now-playing.png, equalizer.png, themes.png, midi.png
Then add, for example:
  <p align="center"><img src="docs/screenshots/now-playing.png" width="48%"> <img src="docs/screenshots/equalizer.png" width="48%"></p>
-->
