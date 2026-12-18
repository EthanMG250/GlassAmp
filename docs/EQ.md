# `.gaeq` equalizer presets (GlassAmp Equalizer)

Pretty-printed JSON with the preamp and ten band gains in dB (−12 … +12).

```json
{
  "format": "gaeq",
  "name": "My Rock",
  "preamp": -3.0,
  "gains": [4.0, 3.0, 2.0, -2.0, -3.0, -1.0, 2.0, 4.0, 5.0, 5.0]
}
```

Bands: 31 · 62 · 125 · 250 · 500 · 1k · 2k · 4k · 8k · 16k Hz (one-octave peaking filters).
Lists shorter than 10 are padded with 0, longer ones are cut. Presets you save live in `%APPDATA%\GlassAmp\eq`.
