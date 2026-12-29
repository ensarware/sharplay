use std::{ffi::c_void, path::PathBuf, time::Duration};

use crossbeam_channel::Sender;
use souvlaki::{
    MediaControlEvent as Event, MediaControls, MediaMetadata, MediaPlayback, MediaPosition,
    PlatformConfig, SeekDirection,
};

use crate::audio::{Command, Snapshot};

pub struct Media {
    controls: MediaControls,
    track: Option<PathBuf>,
    playing: bool,
    second: u64,
}

impl Media {
    pub fn new(hwnd: Option<isize>, commands: Sender<Command>) -> Option<Self> {
        let config = PlatformConfig {
            dbus_name: "sharplay",
            display_name: crate::brand::NAME,
            hwnd: Some(hwnd? as *mut c_void),
        };
        let mut controls = MediaControls::new(config).ok()?;
        controls
            .attach(move |event| {
                let command = match event {
                    Event::Play => Command::Play,
                    Event::Pause => Command::Pause,
                    Event::Toggle => Command::Toggle,
                    Event::Next => Command::Next,
                    Event::Previous => Command::Previous,
                    Event::Stop => Command::Stop,
                    Event::SetPosition(MediaPosition(at)) => Command::Seek(at),
                    Event::Seek(SeekDirection::Forward) => Command::SeekBy(10.0),
                    Event::Seek(SeekDirection::Backward) => Command::SeekBy(-10.0),
                    _ => return,
                };
                let _ = commands.send(command);
            })
            .ok()?;
        Some(Self { controls, track: None, playing: false, second: 0 })
    }

    pub fn update(&mut self, state: &Snapshot) {
        let path = state.current.as_ref().map(|t| t.path.clone());
        let changed = path != self.track;
        if changed {
            if let Some(t) = &state.current {
                let _ = self.controls.set_metadata(MediaMetadata {
                    title: Some(&t.title),
                    artist: Some(&t.artist),
                    album: Some(&t.album),
                    cover_url: None,
                    duration: Some(Duration::from_secs_f64(t.duration_secs)),
                });
            }
        }
        let second = state.position.as_secs();
        if changed || state.playing != self.playing || second.abs_diff(self.second) >= 1 {
            let progress = Some(MediaPosition(state.position));
            let playback = match (&state.current, state.playing) {
                (None, _) => MediaPlayback::Stopped,
                (_, true) => MediaPlayback::Playing { progress },
                (_, false) => MediaPlayback::Paused { progress },
            };
            let _ = self.controls.set_playback(playback);
        }
        self.track = path;
        self.playing = state.playing;
        self.second = second;
    }
}
