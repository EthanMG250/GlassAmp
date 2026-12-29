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
    if crate::model::ext(path) == "ancl" {
        // ANCLE streams carry no tags yet: the file name is the title, the header gives the length.
        if let Some(h) = crate::ancle::probe(path) {
            t.duration_secs = h.duration_secs();
        }
        return t;
    }
    #[cfg(not(target_os = "android"))]
    if crate::model::ext(path) == "anne" {
        if let Some(h) = crate::anle::probe(path) {
            t.duration_secs = h.duration_secs();
        }
        return t;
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
