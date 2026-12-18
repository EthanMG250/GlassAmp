# `.gat` themes (GlassAmp Theme)

A `.gat` file is pretty-printed JSON. Missing fields fall back to defaults, unknown fields are ignored, so old
themes keep working. Colours are `[r, g, b, a]` (0–255).

```json
{
  "format": "gat2",
  "name": "My theme",
  "glass": true,
  "light": false,
  "text": [238, 233, 243, 255],
  "text_dim": [196, 190, 206, 255],
  "bg": [18, 16, 30, 255],
  "accent_from_cover": true,
  "accent_hue": 265.0,
  "glass_tint": [14, 12, 28, 70],
  "glass_blur": 14.0,
  "glass_refraction": 16.0,
  "glass_edge": 14.0,
  "glass_chromatic": 0.35,
  "specular": 0.7,
  "glow": 1.0,
  "cover_backdrop": true,
  "radius_scale": 1.0,
  "ui_scale": 1.0,
  "font_path": null,
  "title_font_path": null,
  "tb": { "height": 48.0, "controls_left": false, "style": "Glyphs", "custom_title": "" },
  "bg_image": { "path": null, "embedded": null, "fit": "Cover", "opacity": 1.0, "blur": 0.0 }
}
```

* `glass: false` gives the flat **Amp** look.
* `bg_image.embedded` holds the wallpaper as base64 when *Embed background image* is ticked.
* `tb.style` is `Glyphs`, `Dots` or `Pills`.
* Saved themes live in `%APPDATA%\GlassAmp\themes`; your live theme is `current.gat` next to it.
