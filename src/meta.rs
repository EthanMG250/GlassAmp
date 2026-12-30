use crate::model::{is_midi, Track};
use lofty::config::WriteOptions;
use lofty::prelude::*;
use lofty::tag::Tag;
use crate::platform::guard;
use std::path::Path;

fn clean(s: Option<std::borrow::Cow<'_, str>>) -> Option<String> {
    s.map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

/// Read tags + duration. Missing fields stay `None` so the UI can hide them.
pub fn probe(path: &Path, id: u64) -> Track {
    let mut t = Track {
        id,
        path: path.to_path_buf(),
        stamp: crate::model::file_stamp(path),
        ..Default::default()
    };
    if is_midi(path) {
        t.is_midi = true;
        if let Ok(sc) = crate::midi::load(path) {
            t.title = sc.title.clone().filter(|s| !s.trim().is_empty());
            t.duration_secs = sc.length;
        }
        return t;
    }
    #[cfg(not(target_os = "android"))]
    {
        let e = crate::model::ext(path);
        if e == "ancl" || e == "anne" {
            // the header gives the length; tags (title, artist, ...) are in the file's tag chunk, if it has one
            t.duration_secs = if e == "ancl" {
                crate::ancle::probe(path).map(|h| h.duration_secs())
            } else {
                crate::anle::probe(path).map(|h| h.duration_secs())
            }
            .unwrap_or(0.0);
            if let Some(tg) = crate::avtags::read(path) {
                let g = |k: &str| tg.get(k).map(|v| v.to_string());
                t.title = g("title");
                t.artist = g("artist").or_else(|| g("album_artist"));
                t.album = g("album");
                t.genre = g("genre");
                t.year = tg.get("date").or_else(|| tg.get("year")).and_then(crate::avtags::year);
                t.track_no = tg.get("track").and_then(crate::avtags::number);
            }
            return t;
        }
    }
    if let Some(Ok(tf)) = guard(|| lofty::read_from_path(path)) {
        t.duration_secs = tf.properties().duration().as_secs_f64();
        if let Some(tag) = tf.primary_tag().or_else(|| tf.first_tag()) {
            t.title = clean(tag.title());
            t.artist = clean(tag.artist());
            t.album = clean(tag.album());
            t.genre = clean(tag.genre());
            t.year = tag.year();
            t.track_no = tag.track();
        }
    }
    t
}

pub fn cover(path: &Path) -> Option<Vec<u8>> {
    if is_midi(path) {
        return None;
    }
    #[cfg(not(target_os = "android"))]
    if matches!(crate::model::ext(path).as_str(), "ancl" | "anne") {
        return crate::avtags::read(path)?.cover().map(|c| c.to_vec());
    }
    let tf = guard(|| lofty::read_from_path(path))?.ok()?;
    let tag = tf.primary_tag().or_else(|| tf.first_tag())?;
    tag.pictures().first().map(|p| p.data().to_vec())
}

pub struct Edit {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub genre: String,
    pub year: Option<u32>,
    pub track: Option<u32>,
}

/// Write tags into the file itself. Empty fields remove the tag item.
pub fn write(path: &Path, e: &Edit) -> Result<(), String> {
    if is_midi(path) {
        return Err("MIDI files have no tag block".into());
    }
    #[cfg(not(target_os = "android"))]
    if matches!(crate::model::ext(path).as_str(), "ancl" | "anne") {
        let mut tg = crate::avtags::read(path).unwrap_or_default();
        tg.set("title", &e.title);
        tg.set("artist", &e.artist);
        tg.set("album", &e.album);
        tg.set("genre", &e.genre);
        tg.set("date", &e.year.map(|y| y.to_string()).unwrap_or_default());
        tg.set("track", &e.track.map(|n| n.to_string()).unwrap_or_default());
        return crate::avtags::write(path, &tg);
    }
    let mut tf = guard(|| lofty::read_from_path(path)).ok_or_else(|| "tag reader crashed".to_string())?.map_err(|x| x.to_string())?;
    if tf.primary_tag().is_none() {
        let tt = tf.primary_tag_type();
        tf.insert_tag(Tag::new(tt));
    }
    {
        let tag = tf
            .primary_tag_mut()
            .ok_or_else(|| "no writable tag".to_string())?;
        macro_rules! text {
            ($v:expr, $set:ident, $rm:ident) => {
                if $v.trim().is_empty() {
                    tag.$rm();
                } else {
                    tag.$set($v.trim().to_string());
                }
            };
        }
        text!(e.title, set_title, remove_title);
        text!(e.artist, set_artist, remove_artist);
        text!(e.album, set_album, remove_album);
        text!(e.genre, set_genre, remove_genre);
        match e.year {
            Some(y) => tag.set_year(y),
            None => tag.remove_year(),
        }
        match e.track {
            Some(n) => tag.set_track(n),
            None => tag.remove_track(),
        }
    }
    guard(|| tf.save_to_path(path, WriteOptions::default()))
        .ok_or_else(|| "tag writer crashed".to_string())?
        .map_err(|x| x.to_string())
}
