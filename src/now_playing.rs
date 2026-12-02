#![allow(dead_code)]

use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

/// Live media playback snapshot sourced from Windows GSMTC.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NowPlayingSnapshot {
    pub active: bool,
    pub is_playing: bool,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub source_app: String,
    pub position_ms: i64,
    pub duration_ms: i64,
    pub sampled_at_epoch_ms: i64,
}

/// Transport control commands dispatched to the active Windows GSMTC session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaCommand {
    TogglePlayPause,
    Next,
    Previous,
}

impl NowPlayingSnapshot {
    /// Smoothly interpolates playback position in milliseconds based on elapsed wall-clock
    /// time when `is_playing == true`, clamped to `0..=duration_ms` when `duration_ms > 0`.
    pub fn estimated_position_ms(&self, now_epoch_ms: i64) -> i64 {
        let base = self.position_ms.max(0);
        let estimated = if self.active && self.is_playing {
            let elapsed = now_epoch_ms.saturating_sub(self.sampled_at_epoch_ms).max(0);
            base.saturating_add(elapsed)
        } else {
            base
        };

        if self.duration_ms > 0 {
            estimated.clamp(0, self.duration_ms)
        } else {
            estimated.max(0)
        }
    }

    /// Returns normalized playback progress in `0.0..=1.0`.
    pub fn progress(&self, now_epoch_ms: i64) -> f32 {
        if !self.active || self.duration_ms <= 0 {
            return 0.0;
        }
        let pos = self.estimated_position_ms(now_epoch_ms);
        (pos as f32 / self.duration_ms as f32).clamp(0.0, 1.0)
    }

    /// Returns formatted `"MM:SS / MM:SS"` (or `"MM:SS"` when duration is unknown).
    pub fn time_text(&self, now_epoch_ms: i64) -> String {
        if !self.active {
            return "00:00 / 00:00".to_string();
        }
        let pos_str = format_time_mmss(self.estimated_position_ms(now_epoch_ms));
        if self.duration_ms > 0 {
            format!("{} / {}", pos_str, format_time_mmss(self.duration_ms))
        } else {
            pos_str
        }
    }

    /// Returns track duration rounded to whole seconds when known.
    pub fn duration_secs(&self) -> Option<i64> {
        if self.duration_ms > 0 {
            Some((self.duration_ms + 500) / 1000)
        } else {
            None
        }
    }

    /// Returns normalized `(title, artist)` identity if an active track has a non-empty title.
    pub fn track_identity(&self) -> Option<(String, String)> {
        let title = self.title.trim();
        if !self.active || title.is_empty() {
            return None;
        }
        Some((title.to_string(), self.artist.trim().to_string()))
    }
}

/// Returns current UNIX epoch time in milliseconds.
pub fn current_epoch_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Formats milliseconds as `MM:SS` (clamped at zero).
pub fn format_time_mmss(ms: i64) -> String {
    let total_secs = (ms.max(0)) / 1000;
    let mins = total_secs / 60;
    let secs = total_secs % 60;
    format!("{:02}:{:02}", mins, secs)
}

/// Converts a raw Windows AUMID (e.g. `SpotifyAB.SpotifyMusic_...` or `msedge.exe`)
/// into a compact, readable source pill label.
pub fn format_friendly_source_app(aumid: &str) -> String {
    let trimmed = aumid.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.contains("spotify") {
        return "Spotify".to_string();
    }
    if lower.contains("youtube") || lower.contains("ytmusic") || lower.contains("pear-desktop") {
        return "YouTube Music".to_string();
    }
    if lower.contains("chrome") {
        return "Chrome".to_string();
    }
    if lower.contains("msedge") || lower.contains("microsoftedge") || lower.contains("edge") {
        return "Edge".to_string();
    }
    if lower.contains("firefox") {
        return "Firefox".to_string();
    }
    if lower.contains("brave") {
        return "Brave".to_string();
    }
    if lower.contains("opera") {
        return "Opera".to_string();
    }
    if lower.contains("vivaldi") {
        return "Vivaldi".to_string();
    }
    if lower.contains("applemusic") || lower.contains("itunes") {
        return "Apple Music".to_string();
    }
    if lower.contains("tidal") {
        return "TIDAL".to_string();
    }
    if lower.contains("vlc") {
        return "VLC".to_string();
    }
    if lower.contains("foobar") {
        return "foobar2000".to_string();
    }
    if lower.contains("zunemusic") || lower.contains("music.ui") || lower.contains("wmplayer") {
        return "Media Player".to_string();
    }

    // Fallback: strip path, UWP package prefix before '!', and '.exe' suffix
    let tail = trimmed.rsplit(['\\', '/', '!']).next().unwrap_or(trimmed);
    let no_ext = tail
        .strip_suffix(".exe")
        .or_else(|| tail.strip_suffix(".EXE"))
        .unwrap_or(tail);
    let compact = no_ext.rsplit('.').next().unwrap_or(no_ext).trim();
    if compact.is_empty() {
        "Pemutar".to_string()
    } else {
        let mut chars = compact.chars();
        match chars.next() {
            Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
            None => "Pemutar".to_string(),
        }
    }
}

/// Spawns the background media monitoring & transport control service.
///
/// On Windows, connects to WinRT `GlobalSystemMediaTransportControlsSessionManager`,
/// polls the active session every 1 second, and immediately dispatches `MediaCommand`s.
pub fn spawn_now_playing_service() -> (Arc<Mutex<NowPlayingSnapshot>>, Sender<MediaCommand>) {
    let snapshot = Arc::new(Mutex::new(NowPlayingSnapshot::default()));
    let (tx, rx) = mpsc::channel::<MediaCommand>();

    #[cfg(target_os = "windows")]
    {
        let shared = Arc::clone(&snapshot);
        let _ = std::thread::Builder::new()
            .name("meja-digital-gsmtc".into())
            .spawn(move || {
                windows_impl::run_gsmtc_loop(shared, rx);
            });
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = rx;
    }

    (snapshot, tx)
}

#[cfg(target_os = "windows")]
mod windows_impl {
    use super::*;
    use std::sync::mpsc::{Receiver, RecvTimeoutError};
    use std::time::Duration;
    use windows::Media::Control::{
        GlobalSystemMediaTransportControlsSession,
        GlobalSystemMediaTransportControlsSessionManager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus,
    };
    use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};

    /// Ticks (100ns) between Windows FILETIME epoch (1601-01-01) and UNIX epoch (1970-01-01).
    const WINDOWS_TO_UNIX_EPOCH_TICKS: i64 = 116_444_736_000_000_000;

    /// Sanity cap (6 hours) for extrapolating GSMTC `LastUpdatedTime` deltas.
    const MAX_TIMELINE_DELTA_MS: i64 = 6 * 3_600 * 1_000;

    struct ComGuard(bool);

    impl Drop for ComGuard {
        fn drop(&mut self) {
            if self.0 {
                unsafe {
                    CoUninitialize();
                }
            }
        }
    }

    pub(super) fn run_gsmtc_loop(
        shared: Arc<Mutex<NowPlayingSnapshot>>,
        rx: Receiver<MediaCommand>,
    ) {
        let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let _com_guard = ComGuard(hr.is_ok());

        let mut manager: Option<GlobalSystemMediaTransportControlsSessionManager> = None;

        loop {
            if manager.is_none() {
                manager = request_session_manager();
            }

            let next_snapshot = match manager.as_ref() {
                Some(mgr) => match sample_manager(mgr) {
                    Ok(snap) => snap,
                    Err(_) => {
                        // Drop cached manager if WinRT reports a broken RPC/session handle
                        manager = None;
                        NowPlayingSnapshot::default()
                    }
                },
                None => NowPlayingSnapshot::default(),
            };

            if let Ok(mut guard) = shared.lock() {
                *guard = next_snapshot;
            }

            match rx.recv_timeout(Duration::from_secs(1)) {
                Ok(cmd) => {
                    if manager.is_none() {
                        manager = request_session_manager();
                    }
                    if let Some(mgr) = manager.as_ref() {
                        execute_command(mgr, cmd);
                        // Drain any immediately queued commands without waiting a full second
                        while let Ok(extra_cmd) = rx.try_recv() {
                            execute_command(mgr, extra_cmd);
                        }
                    }
                    // Give the target media player a brief moment to update GSMTC state
                    std::thread::sleep(Duration::from_millis(120));
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
    }

    fn request_session_manager() -> Option<GlobalSystemMediaTransportControlsSessionManager> {
        let op = GlobalSystemMediaTransportControlsSessionManager::RequestAsync().ok()?;
        op.join().ok()
    }

    fn pick_best_session(
        manager: &GlobalSystemMediaTransportControlsSessionManager,
    ) -> Option<GlobalSystemMediaTransportControlsSession> {
        if let Ok(current) = manager.GetCurrentSession() {
            if is_usable_session(&current) {
                return Some(current);
            }
        }

        let sessions = manager.GetSessions().ok()?;
        let count = sessions.Size().ok()?;
        let mut fallback_paused: Option<GlobalSystemMediaTransportControlsSession> = None;

        for idx in 0..count {
            let Ok(session) = sessions.GetAt(idx) else {
                continue;
            };
            let status = session
                .GetPlaybackInfo()
                .and_then(|info| info.PlaybackStatus())
                .unwrap_or(GlobalSystemMediaTransportControlsSessionPlaybackStatus::Closed);

            if status == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing
                && is_usable_session(&session)
            {
                return Some(session);
            }
            if status != GlobalSystemMediaTransportControlsSessionPlaybackStatus::Closed
                && fallback_paused.is_none()
                && is_usable_session(&session)
            {
                fallback_paused = Some(session);
            }
        }

        fallback_paused
    }

    fn is_usable_session(session: &GlobalSystemMediaTransportControlsSession) -> bool {
        let status = session
            .GetPlaybackInfo()
            .and_then(|info| info.PlaybackStatus())
            .unwrap_or(GlobalSystemMediaTransportControlsSessionPlaybackStatus::Closed);
        if status == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Closed {
            return false;
        }
        if let Ok(op) = session.TryGetMediaPropertiesAsync() {
            if let Ok(props) = op.join() {
                let title = props.Title().map(|s| s.to_string_lossy()).unwrap_or_default();
                let artist = props
                    .Artist()
                    .map(|s| s.to_string_lossy())
                    .unwrap_or_default();
                if !title.trim().is_empty() || !artist.trim().is_empty() {
                    return true;
                }
            }
        }
        false
    }

    fn sample_manager(
        manager: &GlobalSystemMediaTransportControlsSessionManager,
    ) -> windows::core::Result<NowPlayingSnapshot> {
        let Some(session) = pick_best_session(manager) else {
            return Ok(NowPlayingSnapshot::default());
        };

        let playback_status = session
            .GetPlaybackInfo()
            .and_then(|info| info.PlaybackStatus())
            .unwrap_or(GlobalSystemMediaTransportControlsSessionPlaybackStatus::Closed);

        if playback_status == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Closed {
            return Ok(NowPlayingSnapshot::default());
        }

        let is_playing =
            playback_status == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;

        let (title, artist, album) = match session
            .TryGetMediaPropertiesAsync()
            .and_then(|op| op.join())
        {
            Ok(props) => (
                props
                    .Title()
                    .map(|s| s.to_string_lossy().trim().to_string())
                    .unwrap_or_default(),
                props
                    .Artist()
                    .map(|s| s.to_string_lossy().trim().to_string())
                    .unwrap_or_default(),
                props
                    .AlbumTitle()
                    .map(|s| s.to_string_lossy().trim().to_string())
                    .unwrap_or_default(),
            ),
            Err(_) => (String::new(), String::new(), String::new()),
        };

        if title.is_empty() && artist.is_empty() {
            return Ok(NowPlayingSnapshot::default());
        }

        let source_app = session
            .SourceAppUserModelId()
            .map(|s| format_friendly_source_app(&s.to_string_lossy()))
            .unwrap_or_default();

        let now_ms = current_epoch_ms();
        let mut position_ms = 0i64;
        let mut duration_ms = 0i64;

        if let Ok(tl) = session.GetTimelineProperties() {
            let start_ms = tl.StartTime().map(|t| t.Duration / 10_000).unwrap_or(0);
            let end_ms = tl.EndTime().map(|t| t.Duration / 10_000).unwrap_or(0);
            let raw_pos_ms = tl.Position().map(|t| t.Duration / 10_000).unwrap_or(0);

            duration_ms = (end_ms - start_ms).max(0);
            position_ms = (raw_pos_ms - start_ms).max(0);

            if is_playing {
                if let Ok(last_updated) = tl.LastUpdatedTime() {
                    if last_updated.UniversalTime > WINDOWS_TO_UNIX_EPOCH_TICKS {
                        let updated_epoch_ms =
                            (last_updated.UniversalTime - WINDOWS_TO_UNIX_EPOCH_TICKS) / 10_000;
                        let delta = now_ms - updated_epoch_ms;
                        if (0..=MAX_TIMELINE_DELTA_MS).contains(&delta) {
                            position_ms = position_ms.saturating_add(delta);
                        }
                    }
                }
            }

            if duration_ms > 0 {
                position_ms = position_ms.clamp(0, duration_ms);
            }
        }

        Ok(NowPlayingSnapshot {
            active: true,
            is_playing,
            title,
            artist,
            album,
            source_app,
            position_ms,
            duration_ms,
            sampled_at_epoch_ms: now_ms,
        })
    }

    fn execute_command(
        manager: &GlobalSystemMediaTransportControlsSessionManager,
        cmd: MediaCommand,
    ) {
        let session = manager
            .GetCurrentSession()
            .ok()
            .or_else(|| pick_best_session(manager));

        let Some(session) = session else {
            return;
        };

        let _ = match cmd {
            MediaCommand::TogglePlayPause => {
                session.TryTogglePlayPauseAsync().and_then(|op| op.join())
            }
            MediaCommand::Next => session.TrySkipNextAsync().and_then(|op| op.join()),
            MediaCommand::Previous => session.TrySkipPreviousAsync().and_then(|op| op.join()),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_estimated_position_interpolates_when_playing() {
        let snap = NowPlayingSnapshot {
            active: true,
            is_playing: true,
            title: "Hati-Hati di Jalan".into(),
            artist: "Tulus".into(),
            album: "Manusia".into(),
            source_app: "Spotify".into(),
            position_ms: 30_000,
            duration_ms: 240_000,
            sampled_at_epoch_ms: 1_000_000,
        };

        assert_eq!(snap.estimated_position_ms(1_000_000), 30_000);
        assert_eq!(snap.estimated_position_ms(1_005_500), 35_500);
        // Clock skew backward must not reduce position below sampled value
        assert_eq!(snap.estimated_position_ms(999_000), 30_000);
        // Clamp at track duration
        assert_eq!(snap.estimated_position_ms(1_500_000), 240_000);
    }

    #[test]
    fn test_estimated_position_stays_fixed_when_paused_or_inactive() {
        let paused = NowPlayingSnapshot {
            active: true,
            is_playing: false,
            position_ms: 45_000,
            duration_ms: 180_000,
            sampled_at_epoch_ms: 1_000_000,
            ..Default::default()
        };
        assert_eq!(paused.estimated_position_ms(1_020_000), 45_000);

        let inactive = NowPlayingSnapshot {
            active: false,
            is_playing: true,
            position_ms: 12_000,
            duration_ms: 180_000,
            sampled_at_epoch_ms: 1_000_000,
            ..Default::default()
        };
        assert_eq!(inactive.estimated_position_ms(1_020_000), 12_000);
    }

    #[test]
    fn test_estimated_position_unknown_duration_does_not_clamp_to_zero() {
        let stream = NowPlayingSnapshot {
            active: true,
            is_playing: true,
            position_ms: 10_000,
            duration_ms: 0,
            sampled_at_epoch_ms: 500_000,
            ..Default::default()
        };
        assert_eq!(stream.estimated_position_ms(507_250), 17_250);
        assert_eq!(stream.progress(507_250), 0.0);
        assert_eq!(stream.time_text(507_250), "00:17");
    }

    #[test]
    fn test_time_formatting_and_progress() {
        assert_eq!(format_time_mmss(0), "00:00");
        assert_eq!(format_time_mmss(-5_000), "00:00");
        assert_eq!(format_time_mmss(84_999), "01:24");
        assert_eq!(format_time_mmss(225_000), "03:45");

        let snap = NowPlayingSnapshot {
            active: true,
            is_playing: true,
            position_ms: 60_000,
            duration_ms: 240_000,
            sampled_at_epoch_ms: 1_000,
            ..Default::default()
        };
        assert!((snap.progress(61_000) - 0.5).abs() < 0.001);
        assert_eq!(snap.time_text(61_000), "02:00 / 04:00");
        assert_eq!(snap.duration_secs(), Some(240));
    }

    #[test]
    fn test_friendly_source_app_labels() {
        assert_eq!(
            format_friendly_source_app("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify"),
            "Spotify"
        );
        assert_eq!(format_friendly_source_app("chrome.exe"), "Chrome");
        assert_eq!(format_friendly_source_app("msedge.exe"), "Edge");
        assert_eq!(
            format_friendly_source_app("Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic"),
            "Media Player"
        );
        assert_eq!(format_friendly_source_app("vlc.exe"), "VLC");
        assert_eq!(format_friendly_source_app("MusicBee.exe"), "MusicBee");
    }
}
