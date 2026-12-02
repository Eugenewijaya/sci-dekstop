#![allow(dead_code)]

use crate::state::{AppState, SCHEMA_VERSION};
use chrono::Local;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, SyncSender};
use std::thread;
use std::time::{Duration, Instant};

/// Primary persistent data directory: `%LOCALAPPDATA%\MejaDigital\data` on Windows.
/// Completely immune to OneDrive `Documents` sync locks and installer upgrades!
pub fn data_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        if !local.is_empty() {
            return PathBuf::from(local).join("MejaDigital").join("data");
        }
    }

    if let Some(base_dirs) = directories::BaseDirs::new() {
        return base_dirs.data_local_dir().join("MejaDigital").join("data");
    }

    PathBuf::from(".").join("MejaDigital").join("data")
}

pub fn photos_dir() -> PathBuf {
    data_dir().join("photos")
}

pub fn state_file_path() -> PathBuf {
    data_dir().join("state.json")
}

pub fn ensure_data_dirs(base: &Path) -> std::io::Result<()> {
    fs::create_dir_all(base)?;
    fs::create_dir_all(base.join("photos"))?;
    Ok(())
}

/// Load state from `%LOCALAPPDATA%\MejaDigital\data\state.json`:
/// - If `state.json` exists and has `version == "mejaDigital.v2"` (or valid partial JSON),
///   load it faithfully — NEVER reset user data!
/// - If `state.json` does not exist yet, initialize a fresh `AppState::default()`
///   (`mejaDigital.v2` clean empty slate) and write it immediately.
pub fn load_state_from_dir(base: &Path) -> AppState {
    let _ = ensure_data_dirs(base);
    let path = base.join("state.json");

    if !path.exists() {
        // Recover from leftover `state.json.tmp` if power died mid-rename
        let tmp_path = base.join("state.json.tmp");
        if tmp_path.exists() {
            if let Some(recovered) = try_parse_state_file(&tmp_path) {
                let _ = write_state_atomic(base, &recovered);
                return recovered;
            }
        }

        let default_state = AppState::default();
        let _ = write_state_atomic(base, &default_state);
        return default_state;
    }

    let raw = match fs::read_to_string(&path) {
        Ok(content) => content,
        Err(_) => {
            backup_corrupt_file(&path);
            if let Some(good) = try_parse_state_file(&base.join("state.json.last_good")) {
                let _ = write_state_atomic(base, &good);
                return good;
            }
            let default_state = AppState::default();
            let _ = write_state_atomic(base, &default_state);
            return default_state;
        }
    };

    match serde_json::from_str::<serde_json::Value>(&raw) {
        Ok(val) => {
            let file_version = val
                .get("version")
                .and_then(|v| v.as_str())
                .unwrap_or("legacy");

            let needs_migration = file_version != SCHEMA_VERSION;
            if needs_migration {
                backup_corrupt_file(&path);
            }

            match serde_json::from_value::<AppState>(val) {
                Ok(mut parsed) => {
                    parsed.normalize();
                    if needs_migration {
                        let _ = write_state_atomic(base, &parsed);
                    }
                    parsed
                }
                Err(_) => {
                    backup_corrupt_file(&path);
                    if let Some(good) = try_parse_state_file(&base.join("state.json.last_good")) {
                        let _ = write_state_atomic(base, &good);
                        return good;
                    }
                    let default_state = AppState::default();
                    let _ = write_state_atomic(base, &default_state);
                    default_state
                }
            }
        }
        Err(_) => {
            backup_corrupt_file(&path);
            if let Some(good) = try_parse_state_file(&base.join("state.json.last_good")) {
                let _ = write_state_atomic(base, &good);
                return good;
            }
            let default_state = AppState::default();
            let _ = write_state_atomic(base, &default_state);
            default_state
        }
    }
}

fn try_parse_state_file(path: &Path) -> Option<AppState> {
    if !path.exists() {
        return None;
    }
    let raw = fs::read_to_string(path).ok()?;
    let mut parsed: AppState = serde_json::from_str(&raw).ok()?;
    parsed.normalize();
    Some(parsed)
}

fn backup_corrupt_file(path: &Path) {
    if !path.exists() {
        return;
    }
    let bak = path.with_extension("json.bak");
    let _ = fs::copy(path, &bak);

    let dated_name = format!("state_{}.json.bak", Local::now().format("%Y-%m-%d"));
    let dated_path = path.with_file_name(dated_name);
    if !dated_path.exists() {
        let _ = fs::copy(path, dated_path);
    }
}

#[cfg(target_os = "windows")]
fn replace_file_win32(tmp_path: &Path, final_path: &Path) -> std::io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{
        MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
    };

    let src_wide: Vec<u16> = tmp_path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let dst_wide: Vec<u16> = final_path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    for attempt in 0..5 {
        let ok = unsafe {
            MoveFileExW(
                src_wide.as_ptr(),
                dst_wide.as_ptr(),
                MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
            )
        };
        if ok != 0 {
            return Ok(());
        }
        if attempt < 4 {
            thread::sleep(Duration::from_millis(40));
        }
    }

    // Fallback `fs::copy` so transient AV/indexer locks NEVER cause silent write loss
    fs::copy(tmp_path, final_path)?;
    let _ = fs::remove_file(tmp_path);
    Ok(())
}

/// Write to `state.json.tmp`, `sync_all()`, then atomically replace `state.json`
/// via Win32 `MoveFileExW(MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH)`
/// (with 5x 40ms retry + `fs::copy` fallback).
pub fn write_state_atomic(base: &Path, state: &AppState) -> std::io::Result<()> {
    ensure_data_dirs(base)?;
    let tmp_path = base.join("state.json.tmp");
    let final_path = base.join("state.json");

    let mut normalized = state.clone();
    if normalized.version.is_empty() {
        normalized.version = SCHEMA_VERSION.to_string();
    }

    let json = serde_json::to_string_pretty(&normalized)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;

    {
        let mut f = File::create(&tmp_path)?;
        f.write_all(json.as_bytes())?;
        f.flush()?;
        f.sync_all()?;
    }

    #[cfg(target_os = "windows")]
    {
        replace_file_win32(&tmp_path, &final_path)?;
    }

    #[cfg(not(target_os = "windows"))]
    {
        if fs::rename(&tmp_path, &final_path).is_err() {
            fs::copy(&tmp_path, &final_path)?;
            let _ = fs::remove_file(&tmp_path);
        }
    }

    // Maintain a known-good shadow copy for emergency recovery
    let last_good = base.join("state.json.last_good");
    let _ = fs::copy(&final_path, &last_good);

    Ok(())
}

/// Zero-reset persistence coordinator supporting BOTH:
/// - `save_now(&state)`: synchronous immediate write (cancelling any stale pending debounce)
/// - `schedule_save(state)`: 250ms debounced background write for rapid keystrokes
/// - `flush_blocking(&state)`: synchronous acked flush before process exit
pub struct DebouncedSaver {
    base_dir: PathBuf,
    tx: Sender<SaveMsg>,
}

enum SaveMsg {
    Debounce(AppState),
    SyncWrite(AppState, SyncSender<std::io::Result<()>>),
    AsyncFlush(AppState),
}

impl DebouncedSaver {
    pub fn spawn(base_dir: PathBuf) -> Self {
        let (tx, rx): (Sender<SaveMsg>, Receiver<SaveMsg>) = mpsc::channel();
        let worker_dir = base_dir.clone();

        thread::Builder::new()
            .name("meja-digital-saver".into())
            .spawn(move || {
                let debounce = Duration::from_millis(250);
                let mut pending: Option<(AppState, Instant)> = None;

                loop {
                    let msg = if let Some((_, deadline)) = pending {
                        let now = Instant::now();
                        let wait = deadline.saturating_duration_since(now);
                        if wait.is_zero() {
                            if let Some((st, _)) = pending.take() {
                                if let Err(e) = write_state_atomic(&worker_dir, &st) {
                                    eprintln!("MejaDigital debounced write error: {e}");
                                }
                            }
                            continue;
                        }
                        match rx.recv_timeout(wait) {
                            Ok(m) => Some(m),
                            Err(RecvTimeoutError::Timeout) => {
                                if let Some((st, _)) = pending.take() {
                                    if let Err(e) = write_state_atomic(&worker_dir, &st) {
                                        eprintln!("MejaDigital debounced write error: {e}");
                                    }
                                }
                                continue;
                            }
                            Err(RecvTimeoutError::Disconnected) => {
                                if let Some((st, _)) = pending.take() {
                                    let _ = write_state_atomic(&worker_dir, &st);
                                }
                                break;
                            }
                        }
                    } else {
                        match rx.recv() {
                            Ok(m) => Some(m),
                            Err(_) => break,
                        }
                    };

                    if let Some(m) = msg {
                        match m {
                            SaveMsg::Debounce(st) => {
                                pending = Some((st, Instant::now() + debounce));
                            }
                            SaveMsg::SyncWrite(st, ack) => {
                                // Discard any older debounced snapshot so it can NEVER overwrite `st`!
                                pending = None;
                                let res = write_state_atomic(&worker_dir, &st);
                                if let Err(ref e) = res {
                                    eprintln!("MejaDigital sync write error: {e}");
                                }
                                let _ = ack.send(res);
                            }
                            SaveMsg::AsyncFlush(st) => {
                                pending = None;
                                if let Err(e) = write_state_atomic(&worker_dir, &st) {
                                    eprintln!("MejaDigital async flush error: {e}");
                                }
                            }
                        }
                    }
                }
            })
            .expect("Failed to spawn MejaDigital saver thread");

        Self { base_dir, tx }
    }

    /// Synchronous immediate write for discrete user actions (add/edit/delete/toggle/settings).
    pub fn save_now(&self, state: &AppState) {
        let _ = self.try_save_now(state);
    }

    /// Fallible variant of `save_now` returning any underlying I/O error.
    pub fn try_save_now(&self, state: &AppState) -> std::io::Result<()> {
        let (ack_tx, ack_rx) = mpsc::sync_channel(1);
        if self
            .tx
            .send(SaveMsg::SyncWrite(state.clone(), ack_tx))
            .is_ok()
        {
            if let Ok(res) = ack_rx.recv_timeout(Duration::from_secs(5)) {
                return res;
            }
        }
        // Fallback direct write if worker thread closed or timed out
        write_state_atomic(&self.base_dir, state)
    }

    /// Debounced background save (250ms) for rapid keystrokes (`edited` callbacks).
    pub fn schedule_save(&self, state: AppState) {
        if self.tx.send(SaveMsg::Debounce(state.clone())).is_err() {
            let _ = write_state_atomic(&self.base_dir, &state);
        }
    }

    /// Synchronous blocking flush via ack channel before process exit (`Keluar`).
    pub fn flush_blocking(&self, state: &AppState) {
        let _ = self.try_save_now(state);
    }

    /// Legacy async flush alias kept for compatibility.
    pub fn flush_now(&self, state: AppState) {
        self.flush_blocking(&state);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{
        AgendaEntry, CareItem, DeadlineItem, DockShortcut, JournalEntry, QuoteItem, ScheduleSlot,
        StickyNote, TodoItem,
    };
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_test_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("meja_digital_v2_test_{}_{}", tag, nanos))
    }

    #[test]
    fn test_fresh_dir_starts_empty_v2_and_writes_immediately() {
        let dir = temp_test_dir("fresh_empty");
        let state = load_state_from_dir(&dir);
        assert_eq!(state.version, SCHEMA_VERSION);
        assert!(state.todos.is_empty());
        assert!(state.quotes.is_empty());
        assert!(state.dock_shortcuts.is_empty());
        assert!(state.care_items.is_empty());
        assert!(dir.join("state.json").exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_full_v2_roundtrip_across_restarts_never_resets() {
        let dir = temp_test_dir("full_roundtrip");
        let saver = DebouncedSaver::spawn(dir.clone());

        let mut st = load_state_from_dir(&dir);
        let id1 = st.alloc_id();
        st.todos.push(TodoItem {
            id: id1,
            text: "Siapkan ruang sensori pagi".into(),
            done: true,
        });
        let id2 = st.alloc_id();
        st.sticky_notes.push(StickyNote {
            id: id2,
            text: "Catatan tempel penting".into(),
            color_index: 2,
            x: 120.5,
            y: 340.0,
            rotation: -2,
        });
        let id3 = st.alloc_id();
        st.quotes.push(QuoteItem {
            id: id3,
            text: "Setiap langkah kecil sangat berarti.".into(),
        });
        let id4 = st.alloc_id();
        st.dock_shortcuts.push(DockShortcut {
            id: id4,
            label: "Browser".into(),
            target: "https://starchamps.id".into(),
            icon_badge: "SC".into(),
            color_index: 1,
        });
        let id5 = st.alloc_id();
        st.weekly_schedule
            .get_mut("Senin")
            .unwrap()
            .push(ScheduleSlot {
                id: id5,
                start: "09:00".into(),
                end: "10:00".into(),
                title: "Terapi Wicara".into(),
                detail: "Ruang 1".into(),
                is_break: false,
            });
        let id6 = st.alloc_id();
        st.deadlines.push(DeadlineItem {
            id: id6,
            title: "Evaluasi IEP".into(),
            due_date: "2026-12-20".into(),
            done: false,
        });
        let id7 = st.alloc_id();
        st.calendar_agenda.insert(
            "2026-12-02".into(),
            vec![AgendaEntry {
                id: id7,
                time: "14:00".into(),
                text: "Konsultasi orang tua".into(),
            }],
        );
        let id8 = st.alloc_id();
        st.care_items.push(CareItem {
            id: id8,
            name: "Sterilisasi matras".into(),
            cycle_days: 3,
            last_done: "2026-12-01".into(),
        });
        st.journal_entries.insert(
            "2026-12-02".into(),
            JournalEntry {
                mood: 2,
                gratitude: ["Fokus".into(), "Ceria".into(), "Tenang".into()],
                reflection: "Sesi berjalan lancar.".into(),
            },
        );
        st.polaroids[0].caption = "Momen Bintang".into();
        st.polaroids[0].custom_photo = Some("polaroid_1.gif".into());
        st.polaroids[0].is_gif = true;

        st.settings.center_name = "STAR CHAMPS BANDUNG".into();
        st.settings.ui_scale = 1.15;
        st.settings.dock_size = 2;
        st.settings.wallpaper_preset = 4;
        st.settings.custom_wallpaper = Some("wallpaper_custom.gif".into());
        st.settings.wallpaper_is_gif = true;
        st.settings.widget_vis.sky = false;

        saver.save_now(&st);

        // Simulate multiple app restarts
        for _ in 0..3 {
            let reloaded = load_state_from_dir(&dir);
            assert_eq!(reloaded, st);
        }

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_save_now_cancels_stale_pending_debounce() {
        let dir = temp_test_dir("debounce_order");
        let saver = DebouncedSaver::spawn(dir.clone());

        let mut stale = AppState::default();
        stale.settings.center_name = "STALE TYPING".into();
        saver.schedule_save(stale);

        let mut fresh = AppState::default();
        fresh.settings.center_name = "FINAL SAVED".into();
        fresh.todos.push(TodoItem {
            id: 10,
            text: "Harus tersimpan".into(),
            done: false,
        });
        saver.save_now(&fresh);

        // Wait past the 250ms debounce window to ensure stale snapshot NEVER overwrites fresh!
        thread::sleep(Duration::from_millis(340));

        let loaded = load_state_from_dir(&dir);
        assert_eq!(loaded.settings.center_name, "FINAL SAVED");
        assert_eq!(loaded.todos.len(), 1);
        assert_eq!(loaded.todos[0].text, "Harus tersimpan");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_debounced_save_and_flush_blocking() {
        let dir = temp_test_dir("debounce_flush");
        let saver = DebouncedSaver::spawn(dir.clone());

        let mut st = AppState::default();
        st.quotes.push(QuoteItem {
            id: 1,
            text: "Kutipan ketik cepat".into(),
        });
        saver.schedule_save(st.clone());
        thread::sleep(Duration::from_millis(330));

        let loaded = load_state_from_dir(&dir);
        assert_eq!(loaded.quotes.len(), 1);

        st.quotes.push(QuoteItem {
            id: 2,
            text: "Sebelum keluar".into(),
        });
        saver.flush_blocking(&st);

        let loaded2 = load_state_from_dir(&dir);
        assert_eq!(loaded2.quotes.len(), 2);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_corrupt_json_creates_bak_and_recovers_last_good() {
        let dir = temp_test_dir("corrupt_recover");
        ensure_data_dirs(&dir).unwrap();

        let mut good = AppState::default();
        good.todos.push(TodoItem {
            id: 7,
            text: "Data aman".into(),
            done: true,
        });
        write_state_atomic(&dir, &good).unwrap();

        // Corrupt primary state.json
        fs::write(dir.join("state.json"), "{ broken json !!!").unwrap();

        let recovered = load_state_from_dir(&dir);
        assert!(dir.join("state.json.bak").exists());
        assert_eq!(recovered.todos.len(), 1);
        assert_eq!(recovered.todos[0].text, "Data aman");

        let _ = fs::remove_dir_all(&dir);
    }
}
