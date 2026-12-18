use std::{
    fs,
    path::{Path, PathBuf},
};

pub struct Imported {
    pub name: String,
    pub files: Vec<PathBuf>,
}

fn unescape(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}
fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Reads Windows Media Player (.wpl) and M3U/M3U8 playlists.
pub fn import(path: &Path) -> Result<Imported, String> {
    let bytes = fs::read(path).map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&bytes);
    let text = text.trim_start_matches('\u{feff}');
    let base = path.parent().unwrap_or(Path::new("."));
    let ext = crate::model::ext(path);
    let mut name = path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "Imported".into());
    let mut raw: Vec<String> = vec![];

    if ext == "wpl" {
        if let Some(a) = text.find("<title>") {
            if let Some(b) = text[a + 7..].find("</title>") {
                let t = unescape(text[a + 7..a + 7 + b].trim());
                if !t.is_empty() {
                    name = t;
                }
            }
        }
        let mut rest = text;
        while let Some(i) = rest.find("<media") {
            rest = &rest[i + 6..];
            let end = rest.find('>').unwrap_or(rest.len());
            let tag = &rest[..end];
            if let Some(s) = tag.find("src=\"") {
                let v = &tag[s + 5..];
                if let Some(q) = v.find('"') {
                    raw.push(unescape(&v[..q]));
                }
            }
        }
    } else {
        for line in text.lines() {
            let l = line.trim();
            if !l.is_empty() && !l.starts_with('#') {
                raw.push(l.to_string());
            }
        }
    }
    let files = raw
        .into_iter()
        .map(|r| {
            let r = r.strip_prefix("file:///").unwrap_or(&r).to_string();
            let p = PathBuf::from(r);
            if p.is_relative() {
                base.join(p)
            } else {
                p
            }
        })
        .collect();
    Ok(Imported { name, files })
}

/// Writes .wpl (Windows Media Player) or .m3u/.m3u8 depending on the extension.
pub fn export(path: &Path, name: &str, files: &[PathBuf]) -> std::io::Result<()> {
    let mut out = String::new();
    if crate::model::ext(path) == "wpl" {
        out.push_str("<?wpl version=\"1.0\"?>\r\n<smil>\r\n<head>\r\n");
        out.push_str("<meta name=\"Generator\" content=\"GlassAmp\"/>\r\n");
        out.push_str(&format!("<title>{}</title>\r\n</head>\r\n<body>\r\n<seq>\r\n", escape(name)));
        for f in files {
            out.push_str(&format!("<media src=\"{}\"/>\r\n", escape(&f.to_string_lossy())));
        }
        out.push_str("</seq>\r\n</body>\r\n</smil>\r\n");
    } else {
        out.push_str("#EXTM3U\r\n");
        for f in files {
            out.push_str(&format!("{}\r\n", f.to_string_lossy()));
        }
    }
    fs::write(path, out)
}
