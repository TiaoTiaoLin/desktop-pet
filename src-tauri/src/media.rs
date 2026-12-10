//! What's playing: Windows' media controls (the same ones the volume flyout
//! shows) tell us the song and whether it's playing, for any player that
//! supports them (Spotify, browsers, most music apps). Mochi dances while
//! music plays and offers play/pause/skip in its hover bar. Read locally only.

use std::thread;
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::pet::{Cmd, PetHandle};

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct NowPlaying {
    pub title: String,
    pub artist: String,
    pub playing: bool,
}

impl NowPlaying {
    /// One line for Mochi's prompt.
    pub fn describe(&self) -> String {
        match (self.playing, self.artist.is_empty()) {
            (true, true) => format!("Your human is listening to \"{}\" right now.", self.title),
            (true, false) => format!("Your human is listening to \"{}\" by {} right now.", self.title, self.artist),
            _ => String::new(),
        }
    }
}

/// The latest state, for the prompt and for windows that open later.
#[derive(Default)]
pub struct Media(std::sync::Mutex<Option<NowPlaying>>);

impl Media {
    pub fn now(&self) -> Option<NowPlaying> {
        self.0.lock().ok().and_then(|n| n.clone())
    }
}

/// Watches the media controls once a second, for the life of the app.
pub fn spawn(app: AppHandle) {
    let _ = thread::Builder::new().name("media".into()).spawn(move || {
        let mut last: Option<Option<NowPlaying>> = None;
        loop {
            let now = platform::current();
            if last.as_ref() != Some(&now) {
                if let Ok(mut m) = app.state::<Media>().0.lock() {
                    *m = now.clone();
                }
                let playing = now.as_ref().is_some_and(|n| n.playing);
                let _ = app.state::<PetHandle>().tx.send(Cmd::Music(playing));
                let _ = app.emit("now-playing", &now);
                last = Some(now);
            }
            thread::sleep(Duration::from_secs(1));
        }
    });
}

/// "play_pause", "next" or "previous".
pub fn control(action: &str) -> Result<(), String> {
    platform::control(action)
}

#[cfg(windows)]
mod platform {
    use windows::Media::Control::{
        GlobalSystemMediaTransportControlsSessionManager as Manager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
    };
    use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize};

    use super::NowPlaying;

    fn init() {
        unsafe {
            let _ = RoInitialize(RO_INIT_MULTITHREADED);
        }
    }

    pub fn current() -> Option<NowPlaying> {
        init();
        let read = || -> windows::core::Result<NowPlaying> {
            let session = Manager::RequestAsync()?.get()?.GetCurrentSession()?;
            let props = session.TryGetMediaPropertiesAsync()?.get()?;
            let status = session.GetPlaybackInfo()?.PlaybackStatus()?;
            Ok(NowPlaying {
                title: props.Title()?.to_string_lossy(),
                artist: props.Artist()?.to_string_lossy(),
                playing: status == Status::Playing,
            })
        };
        read().ok().filter(|n| !n.title.trim().is_empty())
    }

    pub fn control(action: &str) -> Result<(), String> {
        init();
        let run = || -> windows::core::Result<bool> {
            let session = Manager::RequestAsync()?.get()?.GetCurrentSession()?;
            let op = match action {
                "play_pause" => session.TryTogglePlayPauseAsync()?,
                "next" => session.TrySkipNextAsync()?,
                "previous" => session.TrySkipPreviousAsync()?,
                _ => return Ok(false),
            };
            op.get()
        };
        match run() {
            Ok(true) => Ok(()),
            Ok(false) => Err("The player didn't accept that".into()),
            Err(e) => Err(format!("No player to control ({e})")),
        }
    }
}

#[cfg(not(windows))]
mod platform {
    use super::NowPlaying;

    pub fn current() -> Option<NowPlaying> {
        None
    }

    pub fn control(_: &str) -> Result<(), String> {
        Err("Not supported here".into())
    }
}
