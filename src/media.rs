use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::Duration;
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus,
};
use windows::Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED};

#[derive(Debug, Clone, Default)]
pub struct MediaInfo {
    pub has_session: bool,
    pub title: String,
    pub artist: String,
    pub is_playing: bool,
    pub position_sec: f64,
    pub duration_sec: f64,
}

#[derive(Debug, Clone, Copy)]
pub enum MediaCmd {
    PlayPause,
    Next,
    Prev,
}

pub struct MediaController {
    state: Arc<Mutex<MediaInfo>>,
    tx: mpsc::Sender<MediaCmd>,
}

impl MediaController {
    pub fn new() -> Self {
        let state = Arc::new(Mutex::new(MediaInfo::default()));
        let state_bg = Arc::clone(&state);
        let (tx, rx) = mpsc::channel::<MediaCmd>();

        thread::spawn(move || unsafe {
            let _ = RoInitialize(RO_INIT_MULTITHREADED);
            let mut manager: Option<GlobalSystemMediaTransportControlsSessionManager> = None;

            loop {
                if manager.is_none() {
                    if let Ok(op) = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
                    {
                        manager = op.get().ok();
                    }
                }

                // Process queued playback commands before refreshing info.
                while let Ok(cmd) = rx.try_recv() {
                    if let Some(ref mgr) = manager {
                        if let Ok(session) = mgr.GetCurrentSession() {
                            match cmd {
                                MediaCmd::PlayPause => {
                                    if let Ok(op) = session.TryTogglePlayPauseAsync() {
                                        let _ = op.get();
                                    }
                                }
                                MediaCmd::Next => {
                                    if let Ok(op) = session.TrySkipNextAsync() {
                                        let _ = op.get();
                                    }
                                }
                                MediaCmd::Prev => {
                                    if let Ok(op) = session.TrySkipPreviousAsync() {
                                        let _ = op.get();
                                    }
                                }
                            }
                        }
                    }
                }

                let next_info = query_current(&manager);
                if let Ok(mut guard) = state_bg.lock() {
                    *guard = next_info;
                }

                match rx.recv_timeout(Duration::from_millis(850)) {
                    Ok(cmd) => {
                        if let Some(ref mgr) = manager {
                            if let Ok(session) = mgr.GetCurrentSession() {
                                match cmd {
                                    MediaCmd::PlayPause => {
                                        if let Ok(op) = session.TryTogglePlayPauseAsync() {
                                            let _ = op.get();
                                        }
                                    }
                                    MediaCmd::Next => {
                                        if let Ok(op) = session.TrySkipNextAsync() {
                                            let _ = op.get();
                                        }
                                    }
                                    MediaCmd::Prev => {
                                        if let Ok(op) = session.TrySkipPreviousAsync() {
                                            let _ = op.get();
                                        }
                                    }
                                }
                            }
                        }
                    }
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                }
            }

            RoUninitialize();
        });

        Self { state, tx }
    }

    pub fn snapshot(&self) -> Option<MediaInfo> {
        self.state.try_lock().ok().map(|g| g.clone())
    }

    pub fn send(&self, cmd: MediaCmd) {
        let _ = self.tx.send(cmd);
    }
}

fn query_current(
    manager: &Option<GlobalSystemMediaTransportControlsSessionManager>,
) -> MediaInfo {
    let Some(ref mgr) = manager else {
        return MediaInfo::default();
    };
    let Ok(session) = mgr.GetCurrentSession() else {
        return MediaInfo::default();
    };

    let is_playing = session
        .GetPlaybackInfo()
        .and_then(|pi| pi.PlaybackStatus())
        .map(|st| st == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing)
        .unwrap_or(false);

    let (title, artist) = session
        .TryGetMediaPropertiesAsync()
        .ok()
        .and_then(|op| op.get().ok())
        .map(|props| {
            let t = props.Title().map(|s| s.to_string_lossy()).unwrap_or_default();
            let a = props.Artist().map(|s| s.to_string_lossy()).unwrap_or_default();
            (t, a)
        })
        .unwrap_or_default();

    if title.is_empty() && artist.is_empty() {
        return MediaInfo::default();
    }

    let (position_sec, duration_sec) = session
        .GetTimelineProperties()
        .ok()
        .map(|tl| {
            let start = tl.StartTime().map(|d| d.Duration).unwrap_or(0);
            let end = tl.EndTime().map(|d| d.Duration).unwrap_or(0);
            let pos = tl.Position().map(|d| d.Duration).unwrap_or(0);
            let dur = ((end - start).max(0) as f64) / 10_000_000.0;
            let cur = (((pos - start).max(0) as f64) / 10_000_000.0).min(dur);
            (cur, dur)
        })
        .unwrap_or((0.0, 0.0));

    MediaInfo {
        has_session: true,
        title,
        artist,
        is_playing,
        position_sec,
        duration_sec,
    }
}
