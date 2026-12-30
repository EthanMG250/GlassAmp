//! MPRIS (Linux): lets media keys, `playerctl` and desktop shells control GlassAmp and show what
//! it plays. The D-Bus name is `org.mpris.MediaPlayer2.glassamp`.
use egui::Context;
use souvlaki::{MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition, PlatformConfig, SeekDirection};
use std::{
    sync::mpsc::{channel, Receiver},
    time::{Duration, Instant},
};

use crate::app::Act;

pub struct Mpris {
    controls: MediaControls,
    rx: Receiver<MediaControlEvent>,
    last_meta: Option<(String, Option<String>, Option<String>, u64)>,
    last_state: Option<(u8, u64)>,
    last_push: Instant,
}

/// What the player shows right now, as MPRIS needs it.
pub struct Now<'a> {
    pub title: &'a str,
    pub artist: Option<&'a str>,
    pub album: Option<&'a str>,
    pub pos: f64,
    pub dur: f64,
    pub playing: bool,
}

impl Mpris {
    pub fn new(ctx: &Context) -> Option<Self> {
        let cfg = PlatformConfig { dbus_name: "glassamp", display_name: "GlassAmp", hwnd: None };
        let mut controls = MediaControls::new(cfg).ok()?;
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        controls
            .attach(move |e| {
                let _ = tx.send(e);
                ctx.request_repaint();
            })
            .ok()?;
        Some(Self { controls, rx, last_meta: None, last_state: None, last_push: Instant::now() })
    }

    /// Turns pending media-key / playerctl requests into app actions.
    pub fn actions(&mut self, now: Option<&Now>) -> Vec<Act> {
        let playing = now.map_or(false, |n| n.playing);
        let pos = now.map_or(0.0, |n| n.pos);
        let mut out = vec![];
        while let Ok(e) = self.rx.try_recv() {
            match e {
                MediaControlEvent::Toggle => out.push(Act::Toggle),
                MediaControlEvent::Play if !playing => out.push(Act::Toggle),
                MediaControlEvent::Pause | MediaControlEvent::Stop if playing => out.push(Act::Toggle),
                MediaControlEvent::Next => out.push(Act::Next),
                MediaControlEvent::Previous => out.push(Act::Prev),
                MediaControlEvent::SetPosition(MediaPosition(p)) => out.push(Act::Seek(p.as_secs_f64())),
                MediaControlEvent::SeekBy(d, by) => {
                    let s = by.as_secs_f64();
                    out.push(Act::Seek(if d == SeekDirection::Forward { pos + s } else { (pos - s).max(0.0) }))
                }
                MediaControlEvent::Seek(d) => out.push(Act::Seek(if d == SeekDirection::Forward { pos + 10.0 } else { (pos - 10.0).max(0.0) })),
                MediaControlEvent::SetVolume(v) => {
                    let v = v.clamp(0.0, 1.0);
                    out.push(Act::Volume(v as f32, true));
                    let _ = self.controls.set_volume(v);
                }
                _ => {}
            }
        }
        out
    }

    /// Publishes metadata and play state; cheap to call every frame (only sends changes, and the
    /// position about once a second while playing).
    pub fn publish(&mut self, now: Option<&Now>) {
        match now {
            Some(n) => {
                let meta = (n.title.to_string(), n.artist.map(str::to_string), n.album.map(str::to_string), (n.dur * 1000.0) as u64);
                if self.last_meta.as_ref() != Some(&meta) {
                    let _ = self.controls.set_metadata(MediaMetadata {
                        title: Some(n.title),
                        artist: n.artist,
                        album: n.album,
                        duration: if n.dur > 0.0 { Some(Duration::from_secs_f64(n.dur)) } else { None },
                        ..Default::default()
                    });
                    self.last_meta = Some(meta);
                    self.last_state = None;
                }
                let state = (if n.playing { 2 } else { 1 }, n.pos as u64);
                let moved = self.last_state.map_or(true, |s| s.0 != state.0 || s.1.abs_diff(state.1) > 1);
                if moved || (n.playing && self.last_push.elapsed() > Duration::from_secs(1)) {
                    let progress = Some(MediaPosition(Duration::from_secs_f64(n.pos.max(0.0))));
                    let pb = if n.playing { MediaPlayback::Playing { progress } } else { MediaPlayback::Paused { progress } };
                    let _ = self.controls.set_playback(pb);
                    self.last_state = Some(state);
                    self.last_push = Instant::now();
                }
            }
            None => {
                if self.last_state != Some((0, 0)) {
                    let _ = self.controls.set_playback(MediaPlayback::Stopped);
                    self.last_state = Some((0, 0));
                    self.last_meta = None;
                }
            }
        }
    }
}
