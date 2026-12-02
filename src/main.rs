#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod lyrics;
mod media;
mod now_playing;
mod platform;
mod state;
mod storage;
mod tray;

use chrono::{Datelike, Local, NaiveDate, Timelike};
use slint::{ComponentHandle, Image, Model, ModelRc, SharedString, Timer, TimerMode, VecModel};
use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use lyrics::TrackLyrics;
use media::DecodedGif;
use now_playing::{MediaCommand, NowPlayingSnapshot};
use state::{
    compute_care_statuses, current_minutes_of_day, deadline_badge_text, format_indonesian_date,
    greeting_for_hour_with_name, indonesian_month, indonesian_weekday, is_slot_active,
    sky_state_for_time, AgendaEntry, AppState, CareItem, CareUrgency, DeadlineItem, DockShortcut,
    QuoteItem, ScheduleSlot, StickyNote, TodoItem, WIDGET_LAYOUT_SPECS,
};
use storage::{data_dir, ensure_data_dirs, load_state_from_dir, photos_dir, DebouncedSaver};
use tray::{TrayAction, TrayController};

slint::include_modules!();

const MOOD_LABELS: [&str; 5] = ["Tenang", "Semangat", "Bahagia", "Fokus", "Lelah"];
const PRESET_LABELS: [&str; 3] = ["SESI TERAPI", "JEDA SINGKAT", "ISTIRAHAT"];

/// Lyrics result handed from the background lyrics thread back to the UI thread.
struct LyricsDelivery {
    /// Request sequence; stale results (track changed meanwhile) are dropped.
    seq: u64,
    /// For manual searches with corrected terms: re-cache the result under the playing track.
    bind_to: Option<(String, String)>,
    /// `true` when triggered explicitly from the Lyrics modal (shows toasts on failure).
    manual: bool,
    result: Result<TrackLyrics, String>,
}

thread_local! {
    /// UI-thread pump draining `LyricsDelivery` messages (set once in `main`).
    static LYRICS_PUMP: RefCell<Option<Rc<dyn Fn()>>> = const { RefCell::new(None) };
}

fn run_lyrics_pump() {
    let pump = LYRICS_PUMP.with(|p| p.borrow().clone());
    if let Some(f) = pump {
        f();
    }
}

fn read_snapshot(shared: &Arc<Mutex<NowPlayingSnapshot>>) -> NowPlayingSnapshot {
    shared.lock().map(|g| g.clone()).unwrap_or_default()
}

struct GifSlotRuntime {
    gif: DecodedGif,
    current_frame: usize,
    elapsed_ms: u32,
}

impl GifSlotRuntime {
    fn new(gif: DecodedGif) -> Self {
        Self {
            gif,
            current_frame: 0,
            elapsed_ms: 0,
        }
    }

    /// Advances elapsed time by `tick_ms`. Returns `Some(Image)` only when frame changes.
    fn advance(&mut self, tick_ms: u32) -> Option<Image> {
        if self.gif.len() <= 1 {
            return None;
        }
        self.elapsed_ms = self.elapsed_ms.saturating_add(tick_ms);
        let target = self.gif.delay_ms(self.current_frame);
        if self.elapsed_ms >= target {
            self.elapsed_ms = self.elapsed_ms.saturating_sub(target);
            self.current_frame = (self.current_frame + 1) % self.gif.len();
            return self.gif.frame_to_slint_image(self.current_frame);
        }
        None
    }
}

struct FocusTimerRuntime {
    preset_index: i32,
    remaining_secs: i64,
    running: bool,
    end_epoch_secs: Option<i64>,
}

impl FocusTimerRuntime {
    fn new(work_minutes: i32) -> Self {
        Self {
            preset_index: 0,
            remaining_secs: (work_minutes.max(1) as i64) * 60,
            running: false,
            end_epoch_secs: None,
        }
    }

    fn now_epoch() -> i64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0)
    }

    fn current_remaining(&mut self) -> (i64, bool) {
        if self.running {
            if let Some(end) = self.end_epoch_secs {
                let diff = end - Self::now_epoch();
                if diff <= 0 {
                    self.running = false;
                    self.end_epoch_secs = None;
                    self.remaining_secs = 0;
                    return (0, true);
                }
                self.remaining_secs = diff;
                return (diff, false);
            }
        }
        (self.remaining_secs.max(0), false)
    }

    fn formatted(&self) -> String {
        let secs = self.remaining_secs.max(0);
        let m = secs / 60;
        let s = secs % 60;
        format!("{:02}:{:02}", m, s)
    }
}

struct AppController {
    base_dir: PathBuf,
    state: AppState,
    saver: DebouncedSaver,
    cal_year: i32,
    cal_month: u32,
    selected_agenda_date: NaiveDate,
    journal_date: NaiveDate,
    schedule_modal_day: String,
    timer: FocusTimerRuntime,
    toast_hide_at_epoch: Option<i64>,
    clickable_mode: bool,
    polaroid_gifs: [Option<GifSlotRuntime>; 3],
    wallpaper_gif: Option<GifSlotRuntime>,
    // === Media Player & Synced Lyrics runtime ===
    lyrics_tx: mpsc::Sender<LyricsDelivery>,
    lyrics: Option<TrackLyrics>,
    lyrics_key: Option<(String, String)>,
    lyrics_seq: u64,
    lyrics_active_idx: Option<usize>,
    lyrics_model: Rc<VecModel<LyricRow>>,
    media_snapshot: NowPlayingSnapshot,
}

impl AppController {
    fn new(
        base_dir: PathBuf,
        state: AppState,
        saver: DebouncedSaver,
        lyrics_tx: mpsc::Sender<LyricsDelivery>,
    ) -> Self {
        let today = Local::now().date_naive();
        let work_min = state.timer_stats.work_minutes;
        let clickable = state.clickable_mode;
        let today_wd = indonesian_weekday(today.weekday());
        let modal_day = if today_wd == "Minggu" {
            "Senin".to_string()
        } else {
            today_wd.to_string()
        };

        Self {
            base_dir,
            state,
            saver,
            cal_year: today.year(),
            cal_month: today.month(),
            selected_agenda_date: today,
            journal_date: today,
            schedule_modal_day: modal_day,
            timer: FocusTimerRuntime::new(work_min),
            toast_hide_at_epoch: None,
            clickable_mode: clickable,
            polaroid_gifs: [None, None, None],
            wallpaper_gif: None,
            lyrics_tx,
            lyrics: None,
            lyrics_key: None,
            lyrics_seq: 0,
            lyrics_active_idx: None,
            lyrics_model: Rc::new(VecModel::default()),
            media_snapshot: NowPlayingSnapshot::default(),
        }
    }

    // === Media Player & Synced Lyrics ===

    /// Applies the latest GSMTC snapshot (called from the existing 1s timer — no extra timer).
    fn apply_now_playing(&mut self, ui: &MainWindow, snap: NowPlayingSnapshot) {
        let now_ms = now_playing::current_epoch_ms();
        ui.set_media_active(snap.active);
        ui.set_media_playing(snap.active && snap.is_playing);
        ui.set_media_title(SharedString::from(snap.title.trim()));
        ui.set_media_artist(SharedString::from(snap.artist.trim()));
        ui.set_media_source(SharedString::from(snap.source_app.as_str()));
        ui.set_media_progress(snap.progress(now_ms));
        ui.set_media_time_text(SharedString::from(snap.time_text(now_ms)));

        let identity = snap.track_identity();
        let duration = snap.duration_secs();
        self.media_snapshot = snap;

        if identity != self.lyrics_key {
            match identity {
                Some((title, artist)) => {
                    if !ui.get_lyrics_modal_open() {
                        ui.set_lyrics_search_title(SharedString::from(title.as_str()));
                        ui.set_lyrics_search_artist(SharedString::from(artist.as_str()));
                        ui.set_lyrics_raw_text(SharedString::new());
                    }
                    self.lyrics_key = Some((title.clone(), artist.clone()));
                    let allow = self.state.settings.auto_lyrics_online;
                    self.request_lyrics(ui, title, artist, duration, allow, false, None, false);
                }
                None => {
                    self.lyrics_key = None;
                    // Invalidate any in-flight request for the previous track
                    self.lyrics_seq = self.lyrics_seq.wrapping_add(1);
                    ui.set_lyrics_loading(false);
                    if !ui.get_lyrics_modal_open() {
                        ui.set_lyrics_raw_text(SharedString::new());
                    }
                    self.set_lyrics(ui, None, "");
                }
            }
        }

        self.sync_lyric_position(ui, now_ms);
    }

    #[allow(clippy::too_many_arguments)]
    fn request_lyrics(
        &mut self,
        ui: &MainWindow,
        title: String,
        artist: String,
        duration_secs: Option<i64>,
        allow_online: bool,
        force_online: bool,
        bind_to: Option<(String, String)>,
        manual: bool,
    ) {
        self.lyrics_seq = self.lyrics_seq.wrapping_add(1);
        let seq = self.lyrics_seq;
        if !manual {
            // New track: clear previous lyrics. Manual search keeps current lyrics until a hit.
            self.set_lyrics(ui, None, "");
        }
        ui.set_lyrics_loading(true);

        let tx = self.lyrics_tx.clone();
        let on_done = move |result| {
            let delivered = tx
                .send(LyricsDelivery {
                    seq,
                    bind_to,
                    manual,
                    result,
                })
                .is_ok();
            if delivered {
                let _ = slint::invoke_from_event_loop(run_lyrics_pump);
            }
        };

        if force_online {
            lyrics::search_lyrics_async(
                self.base_dir.clone(),
                title,
                artist,
                duration_secs,
                allow_online,
                true,
                on_done,
            );
        } else {
            lyrics::fetch_lyrics_async(
                self.base_dir.clone(),
                title,
                artist,
                duration_secs,
                allow_online,
                on_done,
            );
        }
    }

    fn deliver_lyrics(&mut self, ui: &MainWindow, d: LyricsDelivery) {
        if d.seq != self.lyrics_seq {
            return; // stale (track changed or newer request issued)
        }
        ui.set_lyrics_loading(false);
        match d.result {
            Ok(mut found) => {
                if let Some((t, a)) = d.bind_to {
                    if lyrics::cache_key(&t, &a) != lyrics::cache_key(&found.title, &found.artist) {
                        found.title = t;
                        found.artist = a;
                        let _ = lyrics::save_cached_lyrics(&self.base_dir, &found);
                    }
                }
                let status = found.status_badge();
                if ui.get_lyrics_modal_open() {
                    ui.set_lyrics_raw_text(SharedString::from(lyrics::format_lyrics_as_text(
                        &found,
                    )));
                }
                self.set_lyrics(ui, Some(found), status);
                if d.manual {
                    self.show_toast(ui, "Lirik ditemukan & disimpan di cache lokal.");
                }
            }
            Err(err) => {
                if self.lyrics.is_none() {
                    let status = if self.state.settings.auto_lyrics_online {
                        "Tidak Ditemukan"
                    } else {
                        "Offline"
                    };
                    self.set_lyrics(ui, None, status);
                }
                if d.manual {
                    self.show_toast(ui, &format!("Lirik tidak ditemukan: {err}"));
                }
            }
        }
    }

    fn set_lyrics(&mut self, ui: &MainWindow, lyr: Option<TrackLyrics>, status: &str) {
        let rows: Vec<LyricRow> = lyr
            .as_ref()
            .map(|l| {
                l.lines
                    .iter()
                    .map(|line| LyricRow {
                        text: SharedString::from(line.text.as_str()),
                        time_label: SharedString::from(lyrics::format_time_label(line.time_ms)),
                        is_active: false,
                    })
                    .collect()
            })
            .unwrap_or_default();
        self.lyrics_model.set_vec(rows);
        self.lyrics_active_idx = None;
        self.lyrics = lyr;
        ui.set_lyrics_status(SharedString::from(status));
        self.sync_lyric_position(ui, now_playing::current_epoch_ms());
    }

    /// Updates the 3-line widget window + active highlight in the modal list.
    fn sync_lyric_position(&mut self, ui: &MainWindow, now_ms: i64) {
        let pos = self.media_snapshot.estimated_position_ms(now_ms);
        let (prev, curr, next, idx) = match self.lyrics.as_ref() {
            Some(lyr) => {
                let (p, c, n) = lyrics::lyrics_triplet(lyr, pos);
                (p, c, n, lyrics::active_line_index(lyr, pos))
            }
            None => (String::new(), String::new(), String::new(), None),
        };
        ui.set_lyric_prev(SharedString::from(prev));
        ui.set_lyric_current(SharedString::from(curr));
        ui.set_lyric_next(SharedString::from(next));

        if idx != self.lyrics_active_idx {
            if let Some(old) = self.lyrics_active_idx {
                if let Some(mut row) = self.lyrics_model.row_data(old) {
                    row.is_active = false;
                    self.lyrics_model.set_row_data(old, row);
                }
            }
            if let Some(new_idx) = idx {
                if let Some(mut row) = self.lyrics_model.row_data(new_idx) {
                    row.is_active = true;
                    self.lyrics_model.set_row_data(new_idx, row);
                }
            }
            self.lyrics_active_idx = idx;
        }
    }

    /// Synchronous immediate save for discrete user changes (zero-reset guarantee).
    fn save_now(&self) {
        self.saver.save_now(&self.state);
    }

    /// 250ms debounced save for rapid keystrokes (`edited` callbacks).
    fn schedule_save(&self) {
        self.saver.schedule_save(self.state.clone());
    }

    fn show_toast(&mut self, ui: &MainWindow, msg: &str) {
        ui.set_toast_message(SharedString::from(msg));
        ui.set_toast_shown(true);
        self.toast_hide_at_epoch = Some(FocusTimerRuntime::now_epoch() + 3);
    }

    fn has_active_gifs(&self) -> bool {
        let wall_active =
            self.state.settings.wallpaper_preset == 4 && self.wallpaper_gif.is_some();
        let pol_active = self.polaroid_gifs.iter().any(|g| g.is_some());
        wall_active || pol_active
    }

    fn sync_gif_timer_state(&self, gif_timer: &Timer) {
        if self.has_active_gifs() {
            if !gif_timer.running() {
                gif_timer.restart();
            }
        } else if gif_timer.running() {
            gif_timer.stop();
        }
    }

    fn sync_all_ui(&mut self, ui: &MainWindow) {
        self.sync_clock_and_greeting(ui);
        self.sync_sky(ui);
        self.sync_settings_ui(ui);
        self.sync_visibility_ui(ui);
        self.sync_widget_positions_ui(ui);
        self.sync_wallpaper_ui(ui);
        self.sync_dock_ui(ui);
        self.sync_todos(ui);
        self.sync_stickies(ui);
        self.sync_polaroids(ui);
        self.sync_schedule_and_deadlines(ui);
        self.sync_schedule_modal(ui);
        self.sync_calendar(ui);
        self.sync_quotes(ui);
        self.sync_care(ui);
        self.sync_timer_ui(ui);
        self.sync_journal_ui(ui);
    }

    fn sync_clock_and_greeting(&self, ui: &MainWindow) {
        let now = Local::now();
        ui.set_date_text(SharedString::from(format_indonesian_date(now.date_naive())));
        ui.set_clock_text(SharedString::from(now.format("%H:%M:%S").to_string()));
        ui.set_greeting_text(SharedString::from(greeting_for_hour_with_name(
            now.hour(),
            &self.state.settings.center_name,
        )));
    }

    fn sync_sky(&self, ui: &MainWindow) {
        let now = Local::now();
        let (phase, progress, caption) = sky_state_for_time(now.hour(), now.minute());
        ui.set_sky_phase(phase);
        ui.set_sky_progress(progress);
        ui.set_sky_caption(SharedString::from(caption));
    }

    fn sync_settings_ui(&self, ui: &MainWindow) {
        ui.set_center_name(SharedString::from(&self.state.settings.center_name));
        ui.set_show_logo(self.state.settings.show_logo);
        ui.set_user_ui_scale(self.state.settings.clamped_ui_scale());
        ui.set_wallpaper_preset(self.state.settings.wallpaper_preset.clamp(0, 4));
        ui.set_show_pegboard_dots(self.state.settings.show_pegboard_dots);
        ui.set_show_dock(self.state.settings.show_dock);
        ui.set_dock_size(self.state.settings.dock_size.clamp(0, 2));
        ui.set_data_dir_path(SharedString::from(self.base_dir.display().to_string()));
        ui.set_auto_lyrics_online(self.state.settings.auto_lyrics_online);
    }

    fn sync_visibility_ui(&self, ui: &MainWindow) {
        let v = &self.state.settings.widget_vis;
        ui.set_vis_top_bar(v.top_bar);
        ui.set_vis_shelf(v.shelf);
        ui.set_vis_todo(v.todo);
        ui.set_vis_sticky(v.sticky);
        ui.set_vis_polaroid(v.polaroid);
        ui.set_vis_schedule(v.schedule);
        ui.set_vis_calendar(v.calendar);
        ui.set_vis_quote(v.quote);
        ui.set_vis_care(v.care);
        ui.set_vis_timer(v.timer);
        ui.set_vis_journal(v.journal);
        ui.set_vis_sky(v.sky);
        ui.set_vis_media(v.media);
    }

    fn sync_layout_rows_ui(&self, ui: &MainWindow) {
        let rows: Vec<WidgetLayoutRow> = WIDGET_LAYOUT_SPECS
            .iter()
            .map(|(key, label)| {
                let pos = self.state.settings.get_widget_pos(key);
                WidgetLayoutRow {
                    key: SharedString::from(*key),
                    label: SharedString::from(*label),
                    visible: self.state.settings.is_widget_visible(key),
                    x: pos.x.round() as i32,
                    y: pos.y.round() as i32,
                }
            })
            .collect();
        ui.set_widget_layout_rows(ModelRc::new(VecModel::from(rows)));
    }

    fn sync_widget_positions_ui(&self, ui: &MainWindow) {
        let s = &self.state.settings;
        let p = s.get_widget_pos("top_bar");
        ui.set_pos_top_bar_x(p.x);
        ui.set_pos_top_bar_y(p.y);

        let p = s.get_widget_pos("shelf");
        ui.set_pos_shelf_x(p.x);
        ui.set_pos_shelf_y(p.y);

        let p = s.get_widget_pos("todo");
        ui.set_pos_todo_x(p.x);
        ui.set_pos_todo_y(p.y);

        let p = s.get_widget_pos("media");
        ui.set_pos_media_x(p.x);
        ui.set_pos_media_y(p.y);

        let p = s.get_widget_pos("sticky_btn");
        ui.set_pos_sticky_btn_x(p.x);
        ui.set_pos_sticky_btn_y(p.y);

        let p = s.get_widget_pos("polaroid");
        ui.set_pos_polaroid_x(p.x);
        ui.set_pos_polaroid_y(p.y);

        let p = s.get_widget_pos("schedule");
        ui.set_pos_schedule_x(p.x);
        ui.set_pos_schedule_y(p.y);

        let p = s.get_widget_pos("calendar");
        ui.set_pos_calendar_x(p.x);
        ui.set_pos_calendar_y(p.y);

        let p = s.get_widget_pos("quote");
        ui.set_pos_quote_x(p.x);
        ui.set_pos_quote_y(p.y);

        let p = s.get_widget_pos("care");
        ui.set_pos_care_x(p.x);
        ui.set_pos_care_y(p.y);

        let p = s.get_widget_pos("timer");
        ui.set_pos_timer_x(p.x);
        ui.set_pos_timer_y(p.y);

        let p = s.get_widget_pos("journal");
        ui.set_pos_journal_x(p.x);
        ui.set_pos_journal_y(p.y);

        let p = s.get_widget_pos("sky");
        ui.set_pos_sky_x(p.x);
        ui.set_pos_sky_y(p.y);

        let p = s.get_widget_pos("dock");
        ui.set_pos_dock_x(p.x);
        ui.set_pos_dock_y(p.y);

        self.sync_layout_rows_ui(ui);
    }

    fn sync_wallpaper_ui(&mut self, ui: &MainWindow) {
        self.wallpaper_gif = None;
        let mut has_custom = false;
        let mut is_gif = false;
        let mut img = Image::default();

        if let Some(ref fname) = self.state.settings.custom_wallpaper {
            let path = self.base_dir.join(fname);
            if path.exists() {
                if self.state.settings.wallpaper_is_gif || media::is_gif_path(&path) {
                    if let Ok(decoded) = media::decode_wallpaper_gif(&path) {
                        if let Some(first) = decoded.frame_to_slint_image(0) {
                            has_custom = true;
                            is_gif = decoded.len() > 1;
                            img = first;
                            if decoded.len() > 1 {
                                self.wallpaper_gif = Some(GifSlotRuntime::new(decoded));
                            }
                        }
                    }
                } else if let Some(loaded) = media::load_slint_photo(&path) {
                    has_custom = true;
                    is_gif = false;
                    img = loaded;
                }
            }
        }

        ui.set_wallpaper_preset(self.state.settings.wallpaper_preset.clamp(0, 4));
        ui.set_has_custom_wallpaper(has_custom);
        ui.set_wallpaper_is_gif(has_custom && is_gif);
        ui.set_custom_wallpaper_image(img);
    }

    fn sync_dock_ui(&self, ui: &MainWindow) {
        ui.set_show_dock(self.state.settings.show_dock);
        ui.set_dock_size(self.state.settings.dock_size.clamp(0, 2));
        let rows: Vec<DockItemData> = self
            .state
            .dock_shortcuts
            .iter()
            .map(|sc| DockItemData {
                id: sc.id as i32,
                label: SharedString::from(&sc.label),
                target: SharedString::from(&sc.target),
                icon_badge: SharedString::from(&sc.icon_badge),
                color_index: sc.color_index.clamp(0, 5),
            })
            .collect();
        ui.set_dock_shortcuts(ModelRc::new(VecModel::from(rows)));
    }

    fn sync_todos(&self, ui: &MainWindow) {
        let rows: Vec<TodoRow> = self
            .state
            .todos
            .iter()
            .map(|t| TodoRow {
                id: t.id as i32,
                text: SharedString::from(&t.text),
                done: t.done,
            })
            .collect();
        let done_count = self.state.todos.iter().filter(|t| t.done).count() as i32;
        ui.set_todo_done_count(done_count);
        ui.set_todo_total_count(self.state.todos.len() as i32);
        ui.set_todos(ModelRc::new(VecModel::from(rows)));
    }

    fn sync_stickies(&self, ui: &MainWindow) {
        let notes: Vec<StickyNoteData> = self
            .state
            .sticky_notes
            .iter()
            .map(|n| StickyNoteData {
                id: n.id as i32,
                text: SharedString::from(&n.text),
                color_index: n.color_index,
                x: n.x,
                y: n.y,
                rotation: n.rotation,
            })
            .collect();
        ui.set_sticky_notes(ModelRc::new(VecModel::from(notes)));
    }

    fn build_polaroid_slot(&mut self, idx: usize) -> PolaroidData {
        self.polaroid_gifs[idx] = None;
        let pdir = photos_dir();
        let meta = self.state.polaroids.get(idx).cloned();
        let slot = (idx + 1) as i32;
        let caption = meta.as_ref().map(|m| m.caption.as_str()).unwrap_or("");
        let mut has_custom = false;
        let mut is_gif = false;
        let mut photo = Image::default();

        if let Some(m) = meta.as_ref() {
            if let Some(ref fname) = m.custom_photo {
                let path = pdir.join(fname);
                if path.exists() {
                    if m.is_gif || media::is_gif_path(&path) {
                        if let Ok(decoded) = media::decode_polaroid_gif(&path) {
                            if let Some(first) = decoded.frame_to_slint_image(0) {
                                has_custom = true;
                                is_gif = decoded.len() > 1;
                                photo = first;
                                if decoded.len() > 1 {
                                    self.polaroid_gifs[idx] = Some(GifSlotRuntime::new(decoded));
                                }
                            }
                        }
                    } else if let Some(loaded) = media::load_slint_photo(&path) {
                        has_custom = true;
                        is_gif = false;
                        photo = loaded;
                    }
                }
            }
        }

        PolaroidData {
            slot,
            caption: SharedString::from(caption),
            has_custom,
            is_gif,
            photo,
        }
    }

    fn sync_polaroids(&mut self, ui: &MainWindow) {
        let p1 = self.build_polaroid_slot(0);
        let p2 = self.build_polaroid_slot(1);
        let p3 = self.build_polaroid_slot(2);
        ui.set_polaroid_1(p1);
        ui.set_polaroid_2(p2);
        ui.set_polaroid_3(p3);
    }

    fn update_polaroid_frame_only(&self, ui: &MainWindow, idx: usize, new_img: Image) {
        let meta = self.state.polaroids.get(idx);
        let caption = meta.map(|m| m.caption.as_str()).unwrap_or("");
        let data = PolaroidData {
            slot: (idx + 1) as i32,
            caption: SharedString::from(caption),
            has_custom: true,
            is_gif: true,
            photo: new_img,
        };
        match idx {
            0 => ui.set_polaroid_1(data),
            1 => ui.set_polaroid_2(data),
            _ => ui.set_polaroid_3(data),
        }
    }

    fn sync_schedule_and_deadlines(&self, ui: &MainWindow) {
        let today = Local::now().date_naive();
        let day_name = indonesian_weekday(today.weekday());
        let now_min = current_minutes_of_day();

        ui.set_today_day_name(SharedString::from(day_name));

        let mut slots_out = Vec::new();
        if let Some(list) = self.state.weekly_schedule.get(day_name) {
            for s in list {
                slots_out.push(ScheduleSlotData {
                    id: s.id as i32,
                    start: SharedString::from(&s.start),
                    end: SharedString::from(&s.end),
                    title: SharedString::from(&s.title),
                    detail: SharedString::from(&s.detail),
                    is_break: s.is_break,
                    is_active: is_slot_active(s, now_min),
                });
            }
        }
        ui.set_today_slots(ModelRc::new(VecModel::from(slots_out)));

        let mut dls: Vec<DeadlineData> = self
            .state
            .deadlines
            .iter()
            .map(|d| {
                let (badge, urgency) = deadline_badge_text(&d.due_date, today);
                DeadlineData {
                    id: d.id as i32,
                    title: SharedString::from(&d.title),
                    due_date: SharedString::from(&d.due_date),
                    badge: SharedString::from(badge),
                    urgency,
                    done: d.done,
                }
            })
            .collect();
        dls.sort_by(|a, b| a.done.cmp(&b.done).then_with(|| a.due_date.cmp(&b.due_date)));
        ui.set_deadlines(ModelRc::new(VecModel::from(dls)));
    }

    fn sync_schedule_modal(&self, ui: &MainWindow) {
        ui.set_schedule_modal_day(SharedString::from(&self.schedule_modal_day));
        let mut slots_out = Vec::new();
        if let Some(list) = self.state.weekly_schedule.get(&self.schedule_modal_day) {
            for s in list {
                slots_out.push(ScheduleSlotData {
                    id: s.id as i32,
                    start: SharedString::from(&s.start),
                    end: SharedString::from(&s.end),
                    title: SharedString::from(&s.title),
                    detail: SharedString::from(&s.detail),
                    is_break: s.is_break,
                    is_active: false,
                });
            }
        }
        ui.set_schedule_modal_slots(ModelRc::new(VecModel::from(slots_out)));
    }

    fn sync_calendar(&self, ui: &MainWindow) {
        let today = Local::now().date_naive();
        let selected_key = self.selected_agenda_date.format("%Y-%m-%d").to_string();

        let title = format!(
            "{} {}",
            indonesian_month(self.cal_month).to_uppercase(),
            self.cal_year
        );
        ui.set_calendar_month_title(SharedString::from(title));

        let first = NaiveDate::from_ymd_opt(self.cal_year, self.cal_month, 1).unwrap_or(today);
        let lead = first.weekday().num_days_from_monday() as i64;
        let start_date = first - chrono::Duration::days(lead);

        let mut cells = Vec::with_capacity(42);
        for i in 0..42 {
            let d = start_date + chrono::Duration::days(i);
            let key = d.format("%Y-%m-%d").to_string();
            let in_month = d.month() == self.cal_month && d.year() == self.cal_year;
            let has_agenda = self
                .state
                .calendar_agenda
                .get(&key)
                .map(|v| !v.is_empty())
                .unwrap_or(false);

            cells.push(CalendarCell {
                day: d.day() as i32,
                date_key: SharedString::from(&key),
                in_month,
                is_today: d == today,
                is_selected: key == selected_key,
                has_agenda,
            });
        }
        ui.set_calendar_cells(ModelRc::new(VecModel::from(cells)));

        let sel_label = format!(
            "{}, {} {}",
            indonesian_weekday(self.selected_agenda_date.weekday()),
            self.selected_agenda_date.day(),
            indonesian_month(self.selected_agenda_date.month())
        );
        ui.set_selected_agenda_date_label(SharedString::from(sel_label));

        let mut rows: Vec<AgendaRow> = self
            .state
            .calendar_agenda
            .get(&selected_key)
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .map(|a| AgendaRow {
                id: a.id as i32,
                time: SharedString::from(a.time),
                text: SharedString::from(a.text),
            })
            .collect();
        rows.sort_by(|a, b| a.time.cmp(&b.time));
        ui.set_selected_date_agendas(ModelRc::new(VecModel::from(rows)));
    }

    fn sync_quote_card_only(&self, ui: &MainWindow) {
        let total = self.state.quotes.len();
        if total == 0 {
            ui.set_quote_text(SharedString::from(""));
            ui.set_quote_num(0);
            ui.set_quote_total(0);
        } else {
            let idx = self.state.quote_index % total;
            ui.set_quote_text(SharedString::from(&self.state.quotes[idx].text));
            ui.set_quote_num((idx + 1) as i32);
            ui.set_quote_total(total as i32);
        }
    }

    fn sync_quotes(&self, ui: &MainWindow) {
        self.sync_quote_card_only(ui);
        let rows: Vec<QuoteRow> = self
            .state
            .quotes
            .iter()
            .map(|q| QuoteRow {
                id: q.id as i32,
                text: SharedString::from(&q.text),
            })
            .collect();
        ui.set_quotes_list(ModelRc::new(VecModel::from(rows)));
    }

    fn sync_care(&self, ui: &MainWindow) {
        let today = Local::now().date_naive();
        if self.state.care_items.is_empty() {
            ui.set_care_summary_text(SharedString::from("Belum diatur"));
            ui.set_care_summary_urgency(2);
            ui.set_care_items(ModelRc::new(VecModel::from(Vec::<CareItemData>::new())));
            return;
        }

        let statuses = compute_care_statuses(&self.state.care_items, today);
        let overdue_count = statuses
            .iter()
            .filter(|s| s.urgency == CareUrgency::Overdue)
            .count();
        let soon_count = statuses
            .iter()
            .filter(|s| s.urgency == CareUrgency::DueSoon)
            .count();

        if overdue_count > 0 {
            ui.set_care_summary_text(SharedString::from(format!(
                "{} jadwal lewat",
                overdue_count
            )));
            ui.set_care_summary_urgency(0);
        } else if soon_count > 0 {
            ui.set_care_summary_text(SharedString::from(format!("{} segera", soon_count)));
            ui.set_care_summary_urgency(1);
        } else {
            ui.set_care_summary_text(SharedString::from("Semua siap"));
            ui.set_care_summary_urgency(2);
        }

        let ui_items: Vec<CareItemData> = statuses
            .into_iter()
            .map(|st| {
                let status_text = if st.days_remaining < 0 {
                    format!("-{}h", -st.days_remaining)
                } else if st.days_remaining == 0 {
                    "HARI INI".to_string()
                } else if st.days_remaining == 1 {
                    "BESOK".to_string()
                } else {
                    format!("+{}h", st.days_remaining)
                };
                CareItemData {
                    id: st.item.id as i32,
                    name: SharedString::from(st.item.name),
                    cycle_days: st.item.cycle_days,
                    last_done: SharedString::from(st.item.last_done),
                    days_remaining: st.days_remaining as i32,
                    status_text: SharedString::from(status_text),
                    urgency: st.urgency as i32,
                }
            })
            .collect();
        ui.set_care_items(ModelRc::new(VecModel::from(ui_items)));
    }

    fn sync_timer_ui(&self, ui: &MainWindow) {
        ui.set_timer_display(SharedString::from(self.timer.formatted()));
        let label = PRESET_LABELS
            .get(self.timer.preset_index as usize)
            .copied()
            .unwrap_or("SESI TERAPI");
        ui.set_timer_mode_label(SharedString::from(label));
        ui.set_timer_active_preset(self.timer.preset_index);
        ui.set_timer_running(self.timer.running);
        ui.set_timer_sessions_done(self.state.timer_stats.completed_sessions);
    }

    fn preset_minutes(&self, idx: i32) -> i32 {
        match idx {
            0 => self.state.timer_stats.work_minutes,
            1 => self.state.timer_stats.short_break_minutes,
            _ => self.state.timer_stats.long_break_minutes,
        }
    }

    fn sync_journal_ui(&self, ui: &MainWindow) {
        let today = Local::now().date_naive();
        let today_key = today.format("%Y-%m-%d").to_string();

        let cover_date = format!(
            "{} {} {}",
            today.day(),
            indonesian_month(today.month()),
            today.year()
        );
        ui.set_journal_cover_date(SharedString::from(cover_date));
        let today_mood = self
            .state
            .journal_entries
            .get(&today_key)
            .map(|e| e.mood.clamp(0, 4))
            .unwrap_or(0);
        ui.set_journal_cover_mood(today_mood);
        ui.set_journal_cover_mood_label(SharedString::from(MOOD_LABELS[today_mood as usize]));

        let active_date = if self.journal_date > today {
            today
        } else {
            self.journal_date
        };
        let active_key = active_date.format("%Y-%m-%d").to_string();
        let entry = self
            .state
            .journal_entries
            .get(&active_key)
            .cloned()
            .unwrap_or_default();

        ui.set_journal_active_date_label(SharedString::from(format_indonesian_date(active_date)));
        ui.set_journal_can_go_next(active_date < today);
        ui.set_journal_mood_index(entry.mood.clamp(0, 4));
        ui.set_journal_grat_1(SharedString::from(&entry.gratitude[0]));
        ui.set_journal_grat_2(SharedString::from(&entry.gratitude[1]));
        ui.set_journal_grat_3(SharedString::from(&entry.gratitude[2]));
        ui.set_journal_reflection(SharedString::from(&entry.reflection));

        let mini_label = format!(
            "{} {}",
            indonesian_month(active_date.month()),
            active_date.year()
        );
        ui.set_journal_mini_month_label(SharedString::from(mini_label));

        let first =
            NaiveDate::from_ymd_opt(active_date.year(), active_date.month(), 1).unwrap_or(today);
        let lead = first.weekday().num_days_from_monday() as i64;
        let start = first - chrono::Duration::days(lead);

        let mut mini_cells = Vec::with_capacity(42);
        for i in 0..42 {
            let d = start + chrono::Duration::days(i);
            let dk = d.format("%Y-%m-%d").to_string();
            let in_month = d.month() == active_date.month() && d.year() == active_date.year();
            let has_entry = self
                .state
                .journal_entries
                .get(&dk)
                .map(|e| {
                    !e.reflection.trim().is_empty()
                        || e.gratitude.iter().any(|g| !g.trim().is_empty())
                })
                .unwrap_or(false);

            mini_cells.push(MiniCalCell {
                day: d.day() as i32,
                date_key: SharedString::from(&dk),
                in_month,
                is_selected: d == active_date,
                is_future: d > today,
                has_entry,
            });
        }
        ui.set_journal_mini_cells(ModelRc::new(VecModel::from(mini_cells)));
    }
}

fn derive_badge_from_label(label: &str) -> String {
    let alnum: Vec<char> = label
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect();
    if alnum.is_empty() {
        "APP".to_string()
    } else {
        alnum
            .into_iter()
            .take(3)
            .collect::<String>()
            .to_ascii_uppercase()
    }
}

fn derive_label_from_path(path: &Path) -> String {
    path.file_stem()
        .or_else(|| path.file_name())
        .and_then(|s| s.to_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Pintasan".to_string())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Force pure CPU software renderer (no GPU context overhead, < 100 MB RAM budget)
    let _ = slint::BackendSelector::new()
        .renderer_name("software".into())
        .select();

    let base_dir = data_dir();
    let initial_state = load_state_from_dir(&base_dir);
    let saver = DebouncedSaver::spawn(base_dir.clone());

    let ui = MainWindow::new()?;

    let work_area = platform::get_primary_work_area();
    ui.set_top_inset(work_area.top_inset);
    ui.set_bottom_inset(work_area.bottom_inset);

    let initial_clickable = initial_state.clickable_mode;

    // === Media Player: Windows GSMTC Now Playing background service + lyrics channel ===
    let (np_snapshot, np_cmd_tx) = now_playing::spawn_now_playing_service();
    let (lyrics_tx, lyrics_rx) = mpsc::channel::<LyricsDelivery>();

    let ctrl = Rc::new(RefCell::new(AppController::new(
        base_dir.clone(),
        initial_state,
        saver,
        lyrics_tx,
    )));
    ctrl.borrow_mut().sync_all_ui(&ui);
    ui.set_lyrics_lines(ModelRc::from(ctrl.borrow().lyrics_model.clone()));

    // Lyrics results arrive from background threads -> drained on the UI thread
    {
        let c = ctrl.clone();
        let u = ui.as_weak();
        let pump: Rc<dyn Fn()> = Rc::new(move || {
            let Some(ui) = u.upgrade() else { return };
            while let Ok(delivery) = lyrics_rx.try_recv() {
                c.borrow_mut().deliver_lyrics(&ui, delivery);
            }
        });
        LYRICS_PUMP.with(|p| *p.borrow_mut() = Some(pump));
    }

    // Show MainWindow first so native HWND exists, then anchor strictly as desktop wallpaper
    ui.show()?;
    let applied_area = platform::apply_window_mode(ui.window(), initial_clickable, true);
    ui.set_top_inset(applied_area.top_inset);
    ui.set_bottom_inset(applied_area.bottom_inset);

    // Re-apply WorkArea bounds once after winit enters event loop
    {
        let u = ui.as_weak();
        let c = ctrl.clone();
        Timer::single_shot(Duration::from_millis(90), move || {
            if let Some(ui) = u.upgrade() {
                let clickable = c.borrow().clickable_mode;
                let area = platform::apply_window_mode(ui.window(), clickable, true);
                ui.set_top_inset(area.top_inset);
                ui.set_bottom_inset(area.bottom_inset);
            }
        });
    }

    ctrl.borrow_mut()
        .show_toast(&ui, "Meja Digital v2.3 siap. Atur posisi & tampilan lewat Pengaturan atau system tray.");

    // === Animated GIF Timer (100ms, runs ONLY when at least one GIF is active!) ===
    let gif_timer = Rc::new(Timer::default());
    {
        let c = ctrl.clone();
        let u = ui.as_weak();
        let gt = gif_timer.clone();
        gif_timer.start(TimerMode::Repeated, Duration::from_millis(100), move || {
            let Some(ui) = u.upgrade() else { return };
            let mut ctrl = c.borrow_mut();
            if !ctrl.has_active_gifs() {
                gt.stop();
                return;
            }
            if ctrl.state.settings.wallpaper_preset == 4 {
                if let Some(ref mut wg) = ctrl.wallpaper_gif {
                    if let Some(img) = wg.advance(100) {
                        ui.set_custom_wallpaper_image(img);
                    }
                }
            }
            for idx in 0..3 {
                let next_img = ctrl.polaroid_gifs[idx]
                    .as_mut()
                    .and_then(|g| g.advance(100));
                if let Some(img) = next_img {
                    ctrl.update_polaroid_frame_only(&ui, idx, img);
                }
            }
        });
        if !ctrl.borrow().has_active_gifs() {
            gif_timer.stop();
        }
    }

    // === System Tray Integration (Event-Driven, 6 Menu Items) ===
    let tray_ctrl_slot: Rc<RefCell<Option<TrayController>>> = Rc::new(RefCell::new(None));
    let (tray_tx, tray_rx) = std::sync::mpsc::channel::<TrayAction>();
    let tray_rx = Rc::new(RefCell::new(tray_rx));

    let ui_wake = ui.as_weak();
    let tray_controller = TrayController::new(initial_clickable, move |action| {
        let _ = tray_tx.send(action);
        let ui_inner = ui_wake.clone();
        let _ = slint::invoke_from_event_loop(move || {
            let _ = ui_inner.upgrade();
        });
    });

    match tray_controller {
        Ok(tc) => {
            *tray_ctrl_slot.borrow_mut() = Some(tc);
        }
        Err(err) => {
            eprintln!("Tray warning: {err}");
        }
    }

    let tray_timer = Timer::default();
    {
        let rx = tray_rx.clone();
        let ctrl_c = ctrl.clone();
        let tray_slot = tray_ctrl_slot.clone();
        let ui_w = ui.as_weak();
        let gt = gif_timer.clone();
        let data_folder = base_dir.clone();

        tray_timer.start(TimerMode::Repeated, Duration::from_millis(250), move || {
            while let Ok(action) = rx.borrow().try_recv() {
                let Some(ui) = ui_w.upgrade() else { return };
                match action {
                    TrayAction::OpenSettings => {
                        platform::ensure_wallpaper_not_minimized(ui.window());
                        ui.set_layout_edit_mode(false);
                        let ctrl = ctrl_c.borrow();
                        ctrl.sync_settings_ui(&ui);
                        ctrl.sync_visibility_ui(&ui);
                        ctrl.sync_widget_positions_ui(&ui);
                        ui.set_settings_modal_open(true);
                    }
                    TrayAction::ToggleClickable => {
                        let new_mode = {
                            let mut c = ctrl_c.borrow_mut();
                            c.clickable_mode = !c.clickable_mode;
                            c.state.clickable_mode = c.clickable_mode;
                            c.save_now();
                            c.clickable_mode
                        };
                        if let Some(ref tc) = *tray_slot.borrow() {
                            tc.clickable_item.set_checked(new_mode);
                        }
                        let area = platform::apply_window_mode(ui.window(), new_mode, new_mode);
                        ui.set_top_inset(area.top_inset);
                        ui.set_bottom_inset(area.bottom_inset);
                        let msg = if new_mode {
                            "Mode Bisa Diklik aktif - klik & ketik siap digunakan."
                        } else {
                            "Mode Wallpaper aktif - klik menembus ke desktop."
                        };
                        ctrl_c.borrow_mut().show_toast(&ui, msg);
                    }
                    TrayAction::ReloadView => {
                        let reloaded = load_state_from_dir(&data_folder);
                        let mode = {
                            let mut c = ctrl_c.borrow_mut();
                            c.state = reloaded;
                            c.clickable_mode = c.state.clickable_mode;
                            c.sync_all_ui(&ui);
                            c.sync_gif_timer_state(&gt);
                            c.clickable_mode
                        };
                        if let Some(ref tc) = *tray_slot.borrow() {
                            tc.clickable_item.set_checked(mode);
                        }
                        let area = platform::apply_window_mode(ui.window(), mode, mode);
                        ui.set_top_inset(area.top_inset);
                        ui.set_bottom_inset(area.bottom_inset);
                        ctrl_c
                            .borrow_mut()
                            .show_toast(&ui, "Tampilan & data lokal dimuat ulang.");
                    }
                    TrayAction::OpenDataFolder => {
                        let _ = ensure_data_dirs(&data_folder);
                        let _ = open::that(&data_folder);
                    }
                    TrayAction::ToggleAutoLaunch => {
                        let enabled = if let Some(ref tc) = *tray_slot.borrow() {
                            tc.toggle_autolaunch()
                        } else {
                            false
                        };
                        let msg = if enabled {
                            "Auto-launch saat Windows menyala diaktifkan."
                        } else {
                            "Auto-launch saat Windows menyala dimatikan."
                        };
                        ctrl_c.borrow_mut().show_toast(&ui, msg);
                    }
                    TrayAction::Quit => {
                        {
                            let c = ctrl_c.borrow();
                            c.saver.flush_blocking(&c.state);
                        }
                        let _ = slint::quit_event_loop();
                    }
                }
            }
        });
    }

    // === Wire Widget 3: To-Do Callbacks ===
    {
        let c = ctrl.clone();
        let u = ui.as_weak();
        ui.on_toggle_todo(move |id| {
            if let Some(ui) = u.upgrade() {
                let mut ctrl = c.borrow_mut();
                if let Some(t) = ctrl.state.todos.iter_mut().find(|x| x.id == id as u64) {
                    t.done = !t.done;
                }
                ctrl.sync_todos(&ui);
                ctrl.save_now();
            }
        });
    }
    {
        let c = ctrl.clone();
        let u = ui.as_weak();
        ui.on_delete_todo(move |id| {
            if let Some(ui) = u.upgrade() {
                let mut ctrl = c.borrow_mut();
                ctrl.state.todos.retain(|x| x.id != id as u64);
                ctrl.sync_todos(&ui);
                ctrl.save_now();
            }
        });
    }
    {
        let c = ctrl.clone();
        let u = ui.as_weak();
        ui.on_add_todo(move |text| {
            let trimmed = text.trim();
            if trimmed.is_empty() {
                return;
            }
            if let Some(ui) = u.upgrade() {
                let mut ctrl = c.borrow_mut();
                let id = ctrl.state.alloc_id();
                ctrl.state.todos.push(TodoItem {
                    id,
                    text: trimmed.to_string(),
                    done: false,
                });
                ctrl.sync_todos(&ui);
                ctrl.save_now();
            }
        });
    }

    // === Wire Widget 4: Sticky Notes Callbacks ===
    {
        let c = ctrl.clone();
        let u = ui.as_weak();
        ui.on_add_sticky_note(move || {
            if let Some(ui) = u.upgrade() {
                let mut ctrl = c.borrow_mut();
                let count = ctrl.state.sticky_notes.len();
                let id = ctrl.state.alloc_id();
                let color_index = (count % 4) as i32;
                let rotations = [-3, 2, -1, 3, -2, 1];
                let rotation = rotations[count % rotations.len()];
                let offset = ((count % 5) as f32) * 24.0;

                ctrl.state.sticky_notes.push(StickyNote {
                    id,
                    text: String::new(),
                    color_index,
                    x: (44.0 + offset).min(240.0),
                    y: (700.0 + (count % 3) as f32 * 16.0).min(740.0),
                    rotation,
                });
                ctrl.sync_stickies(&ui);
                ctrl.save_now();
            }
        });
    }
    {
        let c = ctrl.clone();
        let u = ui.as_weak();
        ui.on_move_sticky_note(move |id, nx, ny| {
            if let Some(ui) = u.upgrade() {
                let mut ctrl = c.borrow_mut();
                if let Some(n) = ctrl.state.sticky_notes.iter_mut().find(|x| x.id == id as u64) {
                    n.x = nx;
                    n.y = ny;
                }
                ctrl.sync_stickies(&ui);
                ctrl.save_now();
            }
        });
    }
    {
        let c = ctrl.clone();
        ui.on_edit_sticky_note(move |id, text| {
            let mut ctrl = c.borrow_mut();
            if let Some(n) = ctrl.state.sticky_notes.iter_mut().find(|x| x.id == id as u64) {
                n.text = text.to_string();
            }
            ctrl.schedule_save();
        });
    }
    {
        let c = ctrl.clone();
        let u = ui.as_weak();
        ui.on_delete_sticky_note(move |id| {
            if let Some(ui) = u.upgrade() {
                let mut ctrl = c.borrow_mut();
                ctrl.state.sticky_notes.retain(|x| x.id != id as u64);
                ctrl.sync_stickies(&ui);
                ctrl.save_now();
            }
        });
    }

    // === Wire Widget 5: Polaroids (Static + Animated GIF) ===
    {
        let c = ctrl.clone();
        let u = ui.as_weak();
        let gt = gif_timer.clone();
        ui.on_pick_polaroid_photo(move |slot| {
            let picked = rfd::FileDialog::new()
                .set_title("Pilih Foto atau GIF Polaroid")
                .add_filter("Gambar & GIF", &["jpg", "jpeg", "png", "webp", "bmp", "gif"])
                .pick_file();

            if let Some(path) = picked {
                let slot_usize = slot as usize;
                let pdir = photos_dir();
                match media::process_and_save_polaroid(&path, &pdir, slot_usize) {
                    Ok((fname, _dest, is_gif)) => {
                        if let Some(ui) = u.upgrade() {
                            let mut ctrl = c.borrow_mut();
                            if let Some(meta) = ctrl
                                .state
                                .polaroids
                                .iter_mut()
                                .find(|p| p.slot == slot_usize)
                            {
                                meta.custom_photo = Some(fname);
                                meta.is_gif = is_gif;
                            }
                            ctrl.sync_polaroids(&ui);
                            ctrl.sync_gif_timer_state(&gt);
                            ctrl.save_now();
                            let msg = if is_gif {
                                "GIF animasi Polaroid berhasil dipasang (hemat RAM)."
                            } else {
                                "Foto Polaroid diperbarui & dikompresi hemat RAM (480px)."
                            };
                            ctrl.show_toast(&ui, msg);
                        }
                    }
                    Err(err) => {
                        if let Some(ui) = u.upgrade() {
                            ctrl_show_error(&c, &ui, &err);
                        }
                    }
                }
            }
        });
    }
    {
        let c = ctrl.clone();
        let u = ui.as_weak();
        let gt = gif_timer.clone();
        ui.on_clear_polaroid_photo(move |slot| {
            if let Some(ui) = u.upgrade() {
                let slot_usize = slot as usize;
                let pdir = photos_dir();
                let mut ctrl = c.borrow_mut();
                if let Some(meta) = ctrl
                    .state
                    .polaroids
                    .iter_mut()
                    .find(|p| p.slot == slot_usize)
                {
                    if let Some(fname) = meta.custom_photo.take() {
                        let _ = fs::remove_file(pdir.join(fname));
                    }
                    meta.is_gif = false;
                }
                ctrl.sync_polaroids(&ui);
                ctrl.sync_gif_timer_state(&gt);
                ctrl.save_now();
                ctrl.show_toast(&ui, "Foto Polaroid dikembalikan ke bingkai bawaan.");
            }
        });
    }
    {
        let c = ctrl.clone();
        ui.on_edit_polaroid_caption(move |slot, txt| {
            let mut ctrl = c.borrow_mut();
            if let Some(meta) = ctrl
                .state
                .polaroids
                .iter_mut()
                .find(|p| p.slot == slot as usize)
            {
                meta.caption = txt.to_string();
            }
            ctrl.schedule_save();
        });
    }

    // === Wire Widget 6: Schedule & Deadlines + Schedule Modal ===
    {
        let c = ctrl.clone();
        let u = ui.as_weak();
        ui.on_open_schedule_modal(move || {
            if let Some(ui) = u.upgrade() {
                c.borrow().sync_schedule_modal(&ui);
                ui.set_schedule_modal_open(true);
            }
        });
    }
    {
        let c = ctrl.clone();
        let u = ui.as_weak();
        ui.on_schedule_modal_select_day(move |day| {
            if let Some(ui) = u.upgrade() {
                let mut ctrl = c.borrow_mut();
                ctrl.schedule_modal_day = day.to_string();
                ctrl.sync_schedule_modal(&ui);
            }
        });
    }
    {
        let c = ctrl.clone();
        let u = ui.as_weak();
        ui.on_schedule_modal_add_slot(move |day, start, end, title, detail, is_break| {
            let trimmed_title = title.trim();
            if trimmed_title.is_empty() {
                return;
            }
            if let Some(ui) = u.upgrade() {
                let mut ctrl = c.borrow_mut();
                let id = ctrl.state.alloc_id();
                let entry = ctrl
                    .state
                    .weekly_schedule
                    .entry(day.to_string())
                    .or_default();
                entry.push(ScheduleSlot {
                    id,
                    start: start.trim().to_string(),
                    end: end.trim().to_string(),
                    title: trimmed_title.to_string(),
                    detail: detail.trim().to_string(),
                    is_break,
                });
                entry.sort_by(|a, b| a.start.cmp(&b.start));
                ctrl.sync_schedule_modal(&ui);
                ctrl.sync_schedule_and_deadlines(&ui);
                ctrl.save_now();
                ctrl.show_toast(&ui, "Jadwal sesi terapi disimpan lokal.");
            }
        });
    }
    {
        let c = ctrl.clone();
        let u = ui.as_weak();
        ui.on_schedule_modal_delete_slot(move |day, id| {
            if let Some(ui) = u.upgrade() {
                let mut ctrl = c.borrow_mut();
                if let Some(list) = ctrl.state.weekly_schedule.get_mut(day.as_str()) {
                    list.retain(|s| s.id != id as u64);
                }
                ctrl.sync_schedule_modal(&ui);
                ctrl.sync_schedule_and_deadlines(&ui);
                ctrl.save_now();
            }
        });
    }
    {
        let c = ctrl.clone();
        let u = ui.as_weak();
        ui.on_toggle_deadline(move |id| {
            if let Some(ui) = u.upgrade() {
                let mut ctrl = c.borrow_mut();
                if let Some(d) = ctrl.state.deadlines.iter_mut().find(|x| x.id == id as u64) {
                    d.done = !d.done;
                }
                ctrl.sync_schedule_and_deadlines(&ui);
                ctrl.save_now();
            }
        });
    }
    {
        let c = ctrl.clone();
        let u = ui.as_weak();
        ui.on_delete_deadline(move |id| {
            if let Some(ui) = u.upgrade() {
                let mut ctrl = c.borrow_mut();
                ctrl.state.deadlines.retain(|x| x.id != id as u64);
                ctrl.sync_schedule_and_deadlines(&ui);
                ctrl.save_now();
            }
        });
    }
    {
        let c = ctrl.clone();
        let u = ui.as_weak();
        ui.on_add_deadline(move |title, due| {
            let trimmed = title.trim();
            if trimmed.is_empty() {
                return;
            }
            if let Some(ui) = u.upgrade() {
                let mut ctrl = c.borrow_mut();
                let id = ctrl.state.alloc_id();
                let due_str = if NaiveDate::parse_from_str(due.trim(), "%Y-%m-%d").is_ok() {
                    due.trim().to_string()
                } else {
                    (Local::now().date_naive() + chrono::Duration::days(3))
                        .format("%Y-%m-%d")
                        .to_string()
                };
                ctrl.state.deadlines.push(DeadlineItem {
                    id,
                    title: trimmed.to_string(),
                    due_date: due_str,
                    done: false,
                });
                ctrl.sync_schedule_and_deadlines(&ui);
                ctrl.save_now();
            }
        });
    }

    // === Wire Widget 7: Calendar & Agenda ===
    {
        let c = ctrl.clone();
        let u = ui.as_weak();
        ui.on_calendar_prev_month(move || {
            if let Some(ui) = u.upgrade() {
                let mut ctrl = c.borrow_mut();
                if ctrl.cal_month == 1 {
                    ctrl.cal_month = 12;
                    ctrl.cal_year -= 1;
                } else {
                    ctrl.cal_month -= 1;
                }
                ctrl.sync_calendar(&ui);
            }
        });
    }
    {
        let c = ctrl.clone();
        let u = ui.as_weak();
        ui.on_calendar_next_month(move || {
            if let Some(ui) = u.upgrade() {
                let mut ctrl = c.borrow_mut();
                if ctrl.cal_month == 12 {
                    ctrl.cal_month = 1;
                    ctrl.cal_year += 1;
                } else {
                    ctrl.cal_month += 1;
                }
                ctrl.sync_calendar(&ui);
            }
        });
    }
    {
        let c = ctrl.clone();
        let u = ui.as_weak();
        ui.on_calendar_select_date(move |dk| {
            if let Ok(parsed) = NaiveDate::parse_from_str(dk.as_str(), "%Y-%m-%d") {
                if let Some(ui) = u.upgrade() {
                    let mut ctrl = c.borrow_mut();
                    ctrl.selected_agenda_date = parsed;
                    ctrl.cal_year = parsed.year();
                    ctrl.cal_month = parsed.month();
                    ctrl.sync_calendar(&ui);
                }
            }
        });
    }
    {
        let c = ctrl.clone();
        let u = ui.as_weak();
        ui.on_add_agenda(move |tm, tx| {
            let trimmed = tx.trim();
            if trimmed.is_empty() {
                return;
            }
            if let Some(ui) = u.upgrade() {
                let mut ctrl = c.borrow_mut();
                let id = ctrl.state.alloc_id();
                let key = ctrl.selected_agenda_date.format("%Y-%m-%d").to_string();
                let time_str = if tm.trim().is_empty() {
                    "09:00".to_string()
                } else {
                    tm.trim().to_string()
                };
                ctrl.state
                    .calendar_agenda
                    .entry(key)
                    .or_default()
                    .push(AgendaEntry {
                        id,
                        time: time_str,
                        text: trimmed.to_string(),
                    });
                ctrl.sync_calendar(&ui);
                ctrl.save_now();
            }
        });
    }
    {
        let c = ctrl.clone();
        let u = ui.as_weak();
        ui.on_delete_agenda(move |id| {
            if let Some(ui) = u.upgrade() {
                let mut ctrl = c.borrow_mut();
                let key = ctrl.selected_agenda_date.format("%Y-%m-%d").to_string();
                if let Some(list) = ctrl.state.calendar_agenda.get_mut(&key) {
                    list.retain(|a| a.id != id as u64);
                }
                ctrl.sync_calendar(&ui);
                ctrl.save_now();
            }
        });
    }

    // === Wire Widget 8 & Quotes Modal: Editable Motivation Quotes ===
    {
        let c = ctrl.clone();
        let u = ui.as_weak();
        ui.on_next_quote(move || {
            if let Some(ui) = u.upgrade() {
                let mut ctrl = c.borrow_mut();
                if !ctrl.state.quotes.is_empty() {
                    ctrl.state.quote_index = (ctrl.state.quote_index + 1) % ctrl.state.quotes.len();
                    ctrl.sync_quote_card_only(&ui);
                    ctrl.save_now();
                }
            }
        });
    }
    {
        let c = ctrl.clone();
        let u = ui.as_weak();
        ui.on_open_quotes_modal(move || {
            if let Some(ui) = u.upgrade() {
                c.borrow().sync_quotes(&ui);
            }
        });
    }
    {
        let c = ctrl.clone();
        let u = ui.as_weak();
        ui.on_add_quote(move |txt| {
            let trimmed = txt.trim();
            if trimmed.is_empty() {
                return;
            }
            if let Some(ui) = u.upgrade() {
                let mut ctrl = c.borrow_mut();
                let id = ctrl.state.alloc_id();
                ctrl.state.quotes.push(QuoteItem {
                    id,
                    text: trimmed.to_string(),
                });
                ctrl.state.quote_index = ctrl.state.quotes.len().saturating_sub(1);
                ctrl.sync_quotes(&ui);
                ctrl.save_now();
                ctrl.show_toast(&ui, "Kutipan motivasi baru tersimpan.");
            }
        });
    }
    {
        let c = ctrl.clone();
        let u = ui.as_weak();
        ui.on_edit_quote(move |id, txt| {
            let mut ctrl = c.borrow_mut();
            if let Some(q) = ctrl.state.quotes.iter_mut().find(|q| q.id == id as u64) {
                q.text = txt.to_string();
            }
            // Update active card text without rebuilding quotes_list so inline TextInput keeps cursor focus!
            if let Some(ui) = u.upgrade() {
                ctrl.sync_quote_card_only(&ui);
            }
            ctrl.schedule_save();
        });
    }
    {
        let c = ctrl.clone();
        let u = ui.as_weak();
        ui.on_delete_quote(move |id| {
            if let Some(ui) = u.upgrade() {
                let mut ctrl = c.borrow_mut();
                ctrl.state.quotes.retain(|q| q.id != id as u64);
                if ctrl.state.quotes.is_empty() {
                    ctrl.state.quote_index = 0;
                } else {
                    ctrl.state.quote_index %= ctrl.state.quotes.len();
                }
                ctrl.sync_quotes(&ui);
                ctrl.save_now();
            }
        });
    }

    // === Wire Widget 9 & Modal 2: Hygiene / Therapy Equipment Care ===
    {
        let c = ctrl.clone();
        let u = ui.as_weak();
        ui.on_mark_care_done(move |id| {
            if let Some(ui) = u.upgrade() {
                let mut ctrl = c.borrow_mut();
                let today_str = Local::now().date_naive().format("%Y-%m-%d").to_string();
                if let Some(item) = ctrl.state.care_items.iter_mut().find(|x| x.id == id as u64) {
                    item.last_done = today_str;
                }
                ctrl.sync_care(&ui);
                ctrl.save_now();
                ctrl.show_toast(&ui, "Checklist perawatan ditandai selesai hari ini.");
            }
        });
    }
    {
        let c = ctrl.clone();
        let u = ui.as_weak();
        ui.on_add_care_item(move |name, cycle| {
            let trimmed = name.trim();
            if trimmed.is_empty() {
                return;
            }
            if let Some(ui) = u.upgrade() {
                let mut ctrl = c.borrow_mut();
                let id = ctrl.state.alloc_id();
                let today_str = Local::now().date_naive().format("%Y-%m-%d").to_string();
                ctrl.state.care_items.push(CareItem {
                    id,
                    name: trimmed.to_string(),
                    cycle_days: cycle.max(1),
                    last_done: today_str,
                });
                ctrl.sync_care(&ui);
                ctrl.save_now();
            }
        });
    }
    {
        let c = ctrl.clone();
        let u = ui.as_weak();
        ui.on_delete_care_item(move |id| {
            if let Some(ui) = u.upgrade() {
                let mut ctrl = c.borrow_mut();
                ctrl.state.care_items.retain(|x| x.id != id as u64);
                ctrl.sync_care(&ui);
                ctrl.save_now();
            }
        });
    }

    // === Wire Widget 10: Focus Timer (Fokus FM) ===
    {
        let c = ctrl.clone();
        let u = ui.as_weak();
        ui.on_timer_select_preset(move |idx| {
            if let Some(ui) = u.upgrade() {
                let mut ctrl = c.borrow_mut();
                let mins = ctrl.preset_minutes(idx);
                ctrl.timer.preset_index = idx;
                ctrl.timer.running = false;
                ctrl.timer.end_epoch_secs = None;
                ctrl.timer.remaining_secs = (mins.max(1) as i64) * 60;
                ctrl.sync_timer_ui(&ui);
            }
        });
    }
    {
        let c = ctrl.clone();
        let u = ui.as_weak();
        ui.on_timer_adjust_minutes(move |delta| {
            if let Some(ui) = u.upgrade() {
                let mut ctrl = c.borrow_mut();
                let idx = ctrl.timer.preset_index;
                match idx {
                    0 => {
                        ctrl.state.timer_stats.work_minutes =
                            (ctrl.state.timer_stats.work_minutes + delta).clamp(1, 90);
                    }
                    1 => {
                        ctrl.state.timer_stats.short_break_minutes =
                            (ctrl.state.timer_stats.short_break_minutes + delta).clamp(1, 30);
                    }
                    _ => {
                        ctrl.state.timer_stats.long_break_minutes =
                            (ctrl.state.timer_stats.long_break_minutes + delta).clamp(1, 60);
                    }
                }
                if !ctrl.timer.running {
                    let mins = ctrl.preset_minutes(idx);
                    ctrl.timer.remaining_secs = (mins as i64) * 60;
                }
                ctrl.sync_timer_ui(&ui);
                ctrl.save_now();
            }
        });
    }
    {
        let c = ctrl.clone();
        let u = ui.as_weak();
        ui.on_timer_toggle_start_pause(move || {
            if let Some(ui) = u.upgrade() {
                let mut ctrl = c.borrow_mut();
                if ctrl.timer.running {
                    let (rem, _) = ctrl.timer.current_remaining();
                    ctrl.timer.running = false;
                    ctrl.timer.end_epoch_secs = None;
                    ctrl.timer.remaining_secs = rem;
                } else {
                    if ctrl.timer.remaining_secs <= 0 {
                        let mins = ctrl.preset_minutes(ctrl.timer.preset_index);
                        ctrl.timer.remaining_secs = (mins as i64) * 60;
                    }
                    ctrl.timer.running = true;
                    ctrl.timer.end_epoch_secs =
                        Some(FocusTimerRuntime::now_epoch() + ctrl.timer.remaining_secs);
                }
                ctrl.sync_timer_ui(&ui);
            }
        });
    }
    {
        let c = ctrl.clone();
        let u = ui.as_weak();
        ui.on_timer_reset(move || {
            if let Some(ui) = u.upgrade() {
                let mut ctrl = c.borrow_mut();
                let mins = ctrl.preset_minutes(ctrl.timer.preset_index);
                ctrl.timer.running = false;
                ctrl.timer.end_epoch_secs = None;
                ctrl.timer.remaining_secs = (mins as i64) * 60;
                ctrl.sync_timer_ui(&ui);
            }
        });
    }
    {
        let c = ctrl.clone();
        let u = ui.as_weak();
        ui.on_timer_skip(move || {
            if let Some(ui) = u.upgrade() {
                let mut ctrl = c.borrow_mut();
                let next_idx = (ctrl.timer.preset_index + 1) % 3;
                let mins = ctrl.preset_minutes(next_idx);
                ctrl.timer.preset_index = next_idx;
                ctrl.timer.running = false;
                ctrl.timer.end_epoch_secs = None;
                ctrl.timer.remaining_secs = (mins as i64) * 60;
                ctrl.sync_timer_ui(&ui);
            }
        });
    }

    // === Wire Widget 11 & Modal 3: Journal ===
    {
        let c = ctrl.clone();
        let u = ui.as_weak();
        ui.on_open_journal_modal(move || {
            if let Some(ui) = u.upgrade() {
                let mut ctrl = c.borrow_mut();
                ctrl.journal_date = Local::now().date_naive();
                ctrl.sync_journal_ui(&ui);
                ui.set_journal_modal_open(true);
            }
        });
    }
    {
        let c = ctrl.clone();
        let u = ui.as_weak();
        ui.on_journal_prev_day(move || {
            if let Some(ui) = u.upgrade() {
                let mut ctrl = c.borrow_mut();
                ctrl.journal_date -= chrono::Duration::days(1);
                ctrl.sync_journal_ui(&ui);
            }
        });
    }
    {
        let c = ctrl.clone();
        let u = ui.as_weak();
        ui.on_journal_next_day(move || {
            if let Some(ui) = u.upgrade() {
                let mut ctrl = c.borrow_mut();
                let today = Local::now().date_naive();
                let next = ctrl.journal_date + chrono::Duration::days(1);
                if next <= today {
                    ctrl.journal_date = next;
                    ctrl.sync_journal_ui(&ui);
                }
            }
        });
    }
    {
        let c = ctrl.clone();
        let u = ui.as_weak();
        ui.on_journal_select_date(move |dk| {
            let today = Local::now().date_naive();
            if let Ok(parsed) = NaiveDate::parse_from_str(dk.as_str(), "%Y-%m-%d") {
                if parsed <= today {
                    if let Some(ui) = u.upgrade() {
                        let mut ctrl = c.borrow_mut();
                        ctrl.journal_date = parsed;
                        ctrl.sync_journal_ui(&ui);
                    }
                }
            }
        });
    }
    {
        let c = ctrl.clone();
        let u = ui.as_weak();
        ui.on_journal_set_mood(move |idx| {
            if let Some(ui) = u.upgrade() {
                let mut ctrl = c.borrow_mut();
                let key = ctrl.journal_date.format("%Y-%m-%d").to_string();
                let entry = ctrl.state.journal_entries.entry(key).or_default();
                entry.mood = idx.clamp(0, 4);
                ctrl.sync_journal_ui(&ui);
                ctrl.save_now();
            }
        });
    }
    {
        let c = ctrl.clone();
        ui.on_journal_update_gratitude(move |slot, txt| {
            let mut ctrl = c.borrow_mut();
            let key = ctrl.journal_date.format("%Y-%m-%d").to_string();
            let entry = ctrl.state.journal_entries.entry(key).or_default();
            if (0..3).contains(&slot) {
                entry.gratitude[slot as usize] = txt.to_string();
            }
            ctrl.schedule_save();
        });
    }
    {
        let c = ctrl.clone();
        ui.on_journal_update_reflection(move |txt| {
            let mut ctrl = c.borrow_mut();
            let key = ctrl.journal_date.format("%Y-%m-%d").to_string();
            let entry = ctrl.state.journal_entries.entry(key).or_default();
            entry.reflection = txt.to_string();
            ctrl.schedule_save();
        });
    }

    // === Wire Widget 14 & Shortcut Modal: Cartoon Liquid-Glass Dock ===
    {
        let c = ctrl.clone();
        let u = ui.as_weak();
        ui.on_open_shortcut_modal(move || {
            if let Some(ui) = u.upgrade() {
                c.borrow().sync_dock_ui(&ui);
            }
        });
    }
    {
        let u = ui.as_weak();
        ui.on_pick_shortcut_file(move || {
            if let Some(path) = rfd::FileDialog::new()
                .set_title("Pilih Aplikasi (.exe) atau File Pintasan")
                .pick_file()
            {
                if let Some(ui) = u.upgrade() {
                    let target_str = path.to_string_lossy().to_string();
                    ui.set_shortcut_draft_target(SharedString::from(&target_str));
                    if ui.get_shortcut_draft_label().trim().is_empty() {
                        let lbl = derive_label_from_path(&path);
                        ui.set_shortcut_draft_label(SharedString::from(&lbl));
                        if ui.get_shortcut_draft_badge().trim().is_empty() {
                            ui.set_shortcut_draft_badge(SharedString::from(
                                derive_badge_from_label(&lbl),
                            ));
                        }
                    }
                }
            }
        });
    }
    {
        let u = ui.as_weak();
        ui.on_pick_shortcut_folder(move || {
            if let Some(path) = rfd::FileDialog::new()
                .set_title("Pilih Folder Pintasan Dock")
                .pick_folder()
            {
                if let Some(ui) = u.upgrade() {
                    let target_str = path.to_string_lossy().to_string();
                    ui.set_shortcut_draft_target(SharedString::from(&target_str));
                    if ui.get_shortcut_draft_label().trim().is_empty() {
                        let lbl = derive_label_from_path(&path);
                        ui.set_shortcut_draft_label(SharedString::from(&lbl));
                        if ui.get_shortcut_draft_badge().trim().is_empty() {
                            ui.set_shortcut_draft_badge(SharedString::from(
                                derive_badge_from_label(&lbl),
                            ));
                        }
                    }
                }
            }
        });
    }
    {
        let c = ctrl.clone();
        let u = ui.as_weak();
        ui.on_add_dock_shortcut(move |label, target, badge, color_index| {
            let trimmed_target = target.trim();
            if trimmed_target.is_empty() {
                return;
            }
            if let Some(ui) = u.upgrade() {
                let mut ctrl = c.borrow_mut();
                let id = ctrl.state.alloc_id();
                let clean_label = if label.trim().is_empty() {
                    derive_label_from_path(Path::new(trimmed_target))
                } else {
                    label.trim().to_string()
                };
                let clean_badge = if badge.trim().is_empty() {
                    derive_badge_from_label(&clean_label)
                } else {
                    badge
                        .trim()
                        .chars()
                        .take(3)
                        .collect::<String>()
                        .to_ascii_uppercase()
                };
                ctrl.state.dock_shortcuts.push(DockShortcut {
                    id,
                    label: clean_label,
                    target: trimmed_target.to_string(),
                    icon_badge: clean_badge,
                    color_index: color_index.clamp(0, 5),
                });
                ctrl.sync_dock_ui(&ui);
                ctrl.save_now();
                ctrl.show_toast(&ui, "Pintasan ditambahkan ke Cartoon Liquid-Glass Dock.");
            }
        });
    }
    {
        let c = ctrl.clone();
        let u = ui.as_weak();
        ui.on_launch_dock_shortcut(move |id| {
            let found = {
                let ctrl = c.borrow();
                ctrl.state
                    .dock_shortcuts
                    .iter()
                    .find(|s| s.id == id as u64)
                    .cloned()
            };
            if let Some(sc) = found {
                match platform::launch_shortcut_target(&sc.target) {
                    Ok(()) => {
                        if let Some(ui) = u.upgrade() {
                            ctrl_show_error(&c, &ui, &format!("Membuka {}...", sc.label));
                        }
                    }
                    Err(err) => {
                        if let Some(ui) = u.upgrade() {
                            ctrl_show_error(&c, &ui, &err);
                        }
                    }
                }
            }
        });
    }
    {
        let c = ctrl.clone();
        let u = ui.as_weak();
        ui.on_delete_dock_shortcut(move |id| {
            if let Some(ui) = u.upgrade() {
                let mut ctrl = c.borrow_mut();
                ctrl.state.dock_shortcuts.retain(|s| s.id != id as u64);
                ctrl.sync_dock_ui(&ui);
                ctrl.save_now();
            }
        });
    }

    // === Wire Settings Modal Callbacks ===
    {
        let c = ctrl.clone();
        let u = ui.as_weak();
        ui.on_open_settings(move || {
            if let Some(ui) = u.upgrade() {
                ui.set_layout_edit_mode(false);
                let ctrl = c.borrow();
                ctrl.sync_settings_ui(&ui);
                ctrl.sync_visibility_ui(&ui);
                ctrl.sync_widget_positions_ui(&ui);
            }
        });
    }
    {
        let c = ctrl.clone();
        let u = ui.as_weak();
        ui.on_set_center_name(move |name| {
            let mut ctrl = c.borrow_mut();
            ctrl.state.settings.center_name = name.to_string();
            if let Some(ui) = u.upgrade() {
                let now = Local::now();
                ui.set_greeting_text(SharedString::from(greeting_for_hour_with_name(
                    now.hour(),
                    &ctrl.state.settings.center_name,
                )));
            }
            ctrl.schedule_save();
        });
    }
    {
        let c = ctrl.clone();
        let u = ui.as_weak();
        ui.on_toggle_show_logo(move |visible| {
            if let Some(ui) = u.upgrade() {
                let mut ctrl = c.borrow_mut();
                ctrl.state.settings.show_logo = visible;
                ui.set_show_logo(visible);
                ctrl.save_now();
            }
        });
    }
    {
        let c = ctrl.clone();
        let u = ui.as_weak();
        let gt = gif_timer.clone();
        ui.on_select_wallpaper_preset(move |preset| {
            if let Some(ui) = u.upgrade() {
                let mut ctrl = c.borrow_mut();
                ctrl.state.settings.wallpaper_preset = preset.clamp(0, 4);
                ui.set_wallpaper_preset(ctrl.state.settings.wallpaper_preset);
                ctrl.sync_gif_timer_state(&gt);
                ctrl.save_now();
            }
        });
    }
    {
        let c = ctrl.clone();
        let u = ui.as_weak();
        let gt = gif_timer.clone();
        ui.on_pick_custom_wallpaper(move || {
            let picked = rfd::FileDialog::new()
                .set_title("Pilih Gambar atau GIF Wallpaper Meja Digital")
                .add_filter("Gambar & GIF", &["jpg", "jpeg", "png", "webp", "bmp", "gif"])
                .pick_file();

            if let Some(path) = picked {
                let bdir = c.borrow().base_dir.clone();
                match media::process_and_save_wallpaper(&path, &bdir) {
                    Ok((fname, is_gif)) => {
                        if let Some(ui) = u.upgrade() {
                            let mut ctrl = c.borrow_mut();
                            ctrl.state.settings.custom_wallpaper = Some(fname);
                            ctrl.state.settings.wallpaper_is_gif = is_gif;
                            ctrl.state.settings.wallpaper_preset = 4;
                            ctrl.sync_wallpaper_ui(&ui);
                            ctrl.sync_gif_timer_state(&gt);
                            ctrl.save_now();
                            let msg = if is_gif {
                                "Wallpaper animasi GIF aktif & tersimpan lokal!"
                            } else {
                                "Wallpaper gambar kustom aktif & tersimpan lokal!"
                            };
                            ctrl.show_toast(&ui, msg);
                        }
                    }
                    Err(err) => {
                        if let Some(ui) = u.upgrade() {
                            ctrl_show_error(&c, &ui, &err);
                        }
                    }
                }
            }
        });
    }
    {
        let c = ctrl.clone();
        let u = ui.as_weak();
        let gt = gif_timer.clone();
        ui.on_clear_custom_wallpaper(move || {
            if let Some(ui) = u.upgrade() {
                let mut ctrl = c.borrow_mut();
                if let Some(fname) = ctrl.state.settings.custom_wallpaper.take() {
                    let _ = fs::remove_file(ctrl.base_dir.join(fname));
                }
                let _ = fs::remove_file(ctrl.base_dir.join("wallpaper_custom.jpg"));
                let _ = fs::remove_file(ctrl.base_dir.join("wallpaper_custom.gif"));
                ctrl.state.settings.wallpaper_is_gif = false;
                if ctrl.state.settings.wallpaper_preset == 4 {
                    ctrl.state.settings.wallpaper_preset = 0;
                }
                ctrl.sync_wallpaper_ui(&ui);
                ctrl.sync_gif_timer_state(&gt);
                ctrl.save_now();
                ctrl.show_toast(&ui, "Wallpaper kustom dihapus, kembali ke tema Cream Ivory.");
            }
        });
    }
    {
        let c = ctrl.clone();
        let u = ui.as_weak();
        ui.on_toggle_pegboard_dots(move |show| {
            if let Some(ui) = u.upgrade() {
                let mut ctrl = c.borrow_mut();
                ctrl.state.settings.show_pegboard_dots = show;
                ui.set_show_pegboard_dots(show);
                ctrl.save_now();
            }
        });
    }
    {
        let c = ctrl.clone();
        let u = ui.as_weak();
        ui.on_toggle_widget(move |key, visible| {
            if let Some(ui) = u.upgrade() {
                let mut ctrl = c.borrow_mut();
                if ctrl
                    .state
                    .settings
                    .set_widget_visible(key.as_str(), visible)
                {
                    ctrl.sync_visibility_ui(&ui);
                    ctrl.sync_dock_ui(&ui);
                    ctrl.sync_layout_rows_ui(&ui);
                    ctrl.save_now();
                }
            }
        });
    }
    {
        let c = ctrl.clone();
        let u = ui.as_weak();
        ui.on_show_all_widgets(move || {
            if let Some(ui) = u.upgrade() {
                let mut ctrl = c.borrow_mut();
                ctrl.state.settings.widget_vis.show_all();
                ctrl.state.settings.show_dock = true;
                ctrl.sync_visibility_ui(&ui);
                ctrl.sync_dock_ui(&ui);
                ctrl.sync_layout_rows_ui(&ui);
                ctrl.save_now();
                ctrl.show_toast(&ui, "Semua widget dan Dock ditampilkan kembali.");
            }
        });
    }
    {
        let c = ctrl.clone();
        let u = ui.as_weak();
        ui.on_move_widget(move |key, x, y| {
            if let Some(ui) = u.upgrade() {
                let mut ctrl = c.borrow_mut();
                ctrl.state.settings.set_widget_pos(key.as_str(), x, y);
                ctrl.sync_widget_positions_ui(&ui);
                ctrl.save_now();
            }
        });
    }
    {
        let c = ctrl.clone();
        let u = ui.as_weak();
        ui.on_nudge_widget_pos(move |key, dx, dy| {
            if let Some(ui) = u.upgrade() {
                let mut ctrl = c.borrow_mut();
                ctrl.state.settings.nudge_widget_pos(key.as_str(), dx, dy);
                ctrl.sync_widget_positions_ui(&ui);
                ctrl.save_now();
            }
        });
    }
    {
        let c = ctrl.clone();
        let u = ui.as_weak();
        ui.on_reset_widget_pos(move |key| {
            if let Some(ui) = u.upgrade() {
                let mut ctrl = c.borrow_mut();
                ctrl.state.settings.reset_widget_pos(key.as_str());
                ctrl.sync_widget_positions_ui(&ui);
                ctrl.save_now();
            }
        });
    }
    {
        let c = ctrl.clone();
        let u = ui.as_weak();
        ui.on_reset_all_positions(move || {
            if let Some(ui) = u.upgrade() {
                let mut ctrl = c.borrow_mut();
                ctrl.state.settings.reset_all_widget_positions();
                ctrl.sync_widget_positions_ui(&ui);
                ctrl.save_now();
                ctrl.show_toast(&ui, "Semua posisi widget dikembalikan ke susunan awal.");
            }
        });
    }
    {
        let c = ctrl.clone();
        let u = ui.as_weak();
        ui.on_set_ui_scale(move |scale| {
            if let Some(ui) = u.upgrade() {
                let mut ctrl = c.borrow_mut();
                ctrl.state.settings.ui_scale = if scale.is_finite() {
                    scale.clamp(0.8, 1.25)
                } else {
                    1.0
                };
                ui.set_user_ui_scale(ctrl.state.settings.ui_scale);
                ctrl.save_now();
            }
        });
    }
    {
        let c = ctrl.clone();
        let u = ui.as_weak();
        ui.on_toggle_show_dock(move |show| {
            if let Some(ui) = u.upgrade() {
                let mut ctrl = c.borrow_mut();
                ctrl.state.settings.show_dock = show;
                ui.set_show_dock(show);
                ctrl.sync_layout_rows_ui(&ui);
                ctrl.save_now();
            }
        });
    }
    {
        let c = ctrl.clone();
        let u = ui.as_weak();
        ui.on_set_dock_size(move |sz| {
            if let Some(ui) = u.upgrade() {
                let mut ctrl = c.borrow_mut();
                ctrl.state.settings.dock_size = sz.clamp(0, 2);
                ui.set_dock_size(ctrl.state.settings.dock_size);
                ctrl.save_now();
            }
        });
    }
    {
        let bdir = base_dir.clone();
        ui.on_open_data_folder(move || {
            let _ = ensure_data_dirs(&bdir);
            let _ = open::that(&bdir);
        });
    }
    {
        let c = ctrl.clone();
        let u = ui.as_weak();
        let gt = gif_timer.clone();
        ui.on_clear_all_content(move || {
            if let Some(ui) = u.upgrade() {
                let pdir = photos_dir();
                let mut ctrl = c.borrow_mut();
                for meta in &ctrl.state.polaroids {
                    if let Some(ref fname) = meta.custom_photo {
                        let _ = fs::remove_file(pdir.join(fname));
                    }
                }
                ctrl.state.clear_all_content();
                ctrl.sync_all_ui(&ui);
                ctrl.sync_gif_timer_state(&gt);
                ctrl.save_now();
                ctrl.show_toast(&ui, "Semua konten papan dikosongkan ke kondisi bersih.");
            }
        });
    }

    // === Wire Widget 15 & Lyrics Modal: Media Player + Synced Lyrics ===
    for (cmd, is_toggle) in [
        (MediaCommand::TogglePlayPause, true),
        (MediaCommand::Next, false),
        (MediaCommand::Previous, false),
    ] {
        let tx = np_cmd_tx.clone();
        let c = ctrl.clone();
        let u = ui.as_weak();
        let snap = np_snapshot.clone();
        let handler = move || {
            let Some(ui) = u.upgrade() else { return };
            if !ui.get_media_active() {
                c.borrow_mut().show_toast(
                    &ui,
                    "Putar lagu di Spotify, YouTube, atau pemutar musik terlebih dahulu.",
                );
                return;
            }
            if tx.send(cmd).is_err() {
                c.borrow_mut()
                    .show_toast(&ui, "Kontrol media Windows belum tersedia.");
                return;
            }
            if is_toggle {
                // Instant visual feedback; corrected by the re-sample below.
                ui.set_media_playing(!ui.get_media_playing());
            }
            // Event-driven re-sample shortly after the command (no extra repeating timer)
            let c2 = c.clone();
            let u2 = u.clone();
            let s2 = snap.clone();
            Timer::single_shot(Duration::from_millis(450), move || {
                if let Some(ui) = u2.upgrade() {
                    let snapshot = read_snapshot(&s2);
                    c2.borrow_mut().apply_now_playing(&ui, snapshot);
                }
            });
        };
        match cmd {
            MediaCommand::TogglePlayPause => ui.on_media_toggle_play(handler),
            MediaCommand::Next => ui.on_media_next(handler),
            MediaCommand::Previous => ui.on_media_prev(handler),
        }
    }
    {
        let c = ctrl.clone();
        let u = ui.as_weak();
        ui.on_open_lyrics_modal(move || {
            let Some(ui) = u.upgrade() else { return };
            let ctrl = c.borrow();
            if let Some(ref lyr) = ctrl.lyrics {
                ui.set_lyrics_raw_text(SharedString::from(lyrics::format_lyrics_as_text(lyr)));
            }
            if ui.get_lyrics_search_title().trim().is_empty() {
                if let Some((ref t, ref a)) = ctrl.lyrics_key {
                    ui.set_lyrics_search_title(SharedString::from(t.as_str()));
                    ui.set_lyrics_search_artist(SharedString::from(a.as_str()));
                }
            }
            ui.set_lyrics_modal_open(true);
        });
    }
    {
        let c = ctrl.clone();
        let u = ui.as_weak();
        ui.on_search_lyrics(move |title, artist| {
            let Some(ui) = u.upgrade() else { return };
            let t = title.trim().to_string();
            let a = artist.trim().to_string();
            let mut ctrl = c.borrow_mut();
            if t.is_empty() && a.is_empty() {
                ctrl.show_toast(&ui, "Isi judul lagu atau nama artis untuk mencari lirik.");
                return;
            }
            let allow = ctrl.state.settings.auto_lyrics_online;
            if !allow {
                ctrl.show_toast(
                    &ui,
                    "Mode offline: hanya mencari di cache lokal. Aktifkan Lirik Otomatis (LRCLIB) untuk online.",
                );
            }
            let bind = ctrl.lyrics_key.clone();
            let duration = match bind {
                Some((ref bt, _)) if bt.eq_ignore_ascii_case(&t) => {
                    ctrl.media_snapshot.duration_secs()
                }
                _ => None,
            };
            ctrl.request_lyrics(&ui, t, a, duration, allow, allow, bind, true);
        });
    }
    {
        let c = ctrl.clone();
        let u = ui.as_weak();
        ui.on_save_custom_lyrics(move |text| {
            let Some(ui) = u.upgrade() else { return };
            let mut ctrl = c.borrow_mut();
            let raw = text.to_string();
            if raw.trim().is_empty() {
                ctrl.show_toast(&ui, "Tempel atau ketik lirik terlebih dahulu.");
                return;
            }
            let target = ctrl.lyrics_key.clone().or_else(|| {
                let t = ui.get_lyrics_search_title().trim().to_string();
                if t.is_empty() {
                    None
                } else {
                    Some((t, ui.get_lyrics_search_artist().trim().to_string()))
                }
            });
            let Some((t, a)) = target else {
                ctrl.show_toast(
                    &ui,
                    "Isi judul lagu (atau putar lagunya) sebelum menyimpan lirik.",
                );
                return;
            };
            let bdir = ctrl.base_dir.clone();
            match lyrics::save_custom_lyrics(&bdir, &t, &a, &raw) {
                Ok(saved) => {
                    // Cancel any in-flight auto fetch so it can't overwrite the manual lyrics
                    ctrl.lyrics_seq = ctrl.lyrics_seq.wrapping_add(1);
                    ui.set_lyrics_loading(false);
                    ctrl.set_lyrics(&ui, Some(saved), "Manual");
                    ctrl.show_toast(&ui, "Lirik manual tersimpan di cache lokal.");
                }
                Err(err) => {
                    ctrl.show_toast(&ui, &format!("Gagal menyimpan lirik: {err}"));
                }
            }
        });
    }
    {
        let c = ctrl.clone();
        let u = ui.as_weak();
        ui.on_toggle_auto_lyrics(move |enabled| {
            let Some(ui) = u.upgrade() else { return };
            let mut ctrl = c.borrow_mut();
            ctrl.state.settings.auto_lyrics_online = enabled;
            ui.set_auto_lyrics_online(enabled);
            ctrl.save_now();
            if enabled && ctrl.lyrics.is_none() {
                if let Some((t, a)) = ctrl.lyrics_key.clone() {
                    let duration = ctrl.media_snapshot.duration_secs();
                    ctrl.request_lyrics(&ui, t, a, duration, true, false, None, false);
                }
            }
            let msg = if enabled {
                "Lirik Otomatis (LRCLIB) aktif - lirik di-cache lokal."
            } else {
                "Lirik Otomatis dimatikan - mode 100% offline (cache lokal saja)."
            };
            ctrl.show_toast(&ui, msg);
        });
    }

    // === Timer 1 Detik (Clock + Fokus FM + Toast Auto-Hide + Never-Minimize Guard + Media) ===
    let timer_1s = Timer::default();
    {
        let c = ctrl.clone();
        let u = ui.as_weak();
        let np = np_snapshot.clone();
        timer_1s.start(TimerMode::Repeated, Duration::from_secs(1), move || {
            let Some(ui) = u.upgrade() else { return };

            // Fallback drain for lyrics results (normally delivered instantly via event loop)
            run_lyrics_pump();

            // True desktop wallpaper persistence: Win+D / Win+M NEVER hides or minimizes Meja Digital!
            platform::ensure_wallpaper_not_minimized(ui.window());

            let now = Local::now();
            ui.set_clock_text(SharedString::from(now.format("%H:%M:%S").to_string()));

            let mut ctrl = c.borrow_mut();

            // Media Player: live GSMTC snapshot + interpolated synced lyrics
            ctrl.apply_now_playing(&ui, read_snapshot(&np));

            // Auto-hide toast after 3 seconds
            if let Some(hide_at) = ctrl.toast_hide_at_epoch {
                if FocusTimerRuntime::now_epoch() >= hide_at {
                    ui.set_toast_shown(false);
                    ctrl.toast_hide_at_epoch = None;
                }
            }

            // Wall-clock Fokus FM countdown (accurate across sleep/wake)
            if ctrl.timer.running {
                let (_rem, finished) = ctrl.timer.current_remaining();
                if finished {
                    media::play_gentle_chime();
                    if ctrl.timer.preset_index == 0 {
                        ctrl.state.timer_stats.completed_sessions += 1;
                        ctrl.save_now();
                    }
                    let next_idx = if ctrl.timer.preset_index == 0 { 1 } else { 0 };
                    let mins = ctrl.preset_minutes(next_idx);
                    ctrl.timer.preset_index = next_idx;
                    ctrl.timer.remaining_secs = (mins as i64) * 60;
                    ctrl.sync_timer_ui(&ui);
                    ctrl.show_toast(&ui, "Timer Fokus FM selesai! Waktunya transisi sesi.");
                } else {
                    ui.set_timer_display(SharedString::from(ctrl.timer.formatted()));
                }
            }
        });
    }

    // === Timer 1 Menit (Langit, Sorotan Jadwal Aktif, Pergantian Hari Otomatis) ===
    let timer_1m = Timer::default();
    {
        let c = ctrl.clone();
        let u = ui.as_weak();
        timer_1m.start(TimerMode::Repeated, Duration::from_secs(60), move || {
            let Some(ui) = u.upgrade() else { return };
            let today = Local::now().date_naive();
            let mut ctrl = c.borrow_mut();

            ctrl.sync_clock_and_greeting(&ui);
            ctrl.sync_sky(&ui);
            ctrl.sync_schedule_and_deadlines(&ui);

            if ctrl.state.rollover_if_needed(today) {
                ctrl.selected_agenda_date = today;
                ctrl.cal_year = today.year();
                ctrl.cal_month = today.month();
                ctrl.journal_date = today;
                ctrl.sync_calendar(&ui);
                ctrl.sync_care(&ui);
                ctrl.sync_timer_ui(&ui);
                ctrl.sync_journal_ui(&ui);
                ctrl.save_now();
            }
        });
    }

    // === Never Close Wallpaper: Alt+F4 / WM_CLOSE keeps MainWindow shown! ===
    // Only System Tray -> Keluar quits cleanly.
    ui.window()
        .on_close_requested(|| slint::CloseRequestResponse::KeepWindowShown);

    slint::run_event_loop_until_quit()?;

    // Ensure final state is flushed synchronously on exit
    {
        let c = ctrl.borrow();
        c.saver.flush_blocking(&c.state);
    }

    Ok(())
}

fn ctrl_show_error(ctrl: &Rc<RefCell<AppController>>, ui: &MainWindow, msg: &str) {
    ctrl.borrow_mut().show_toast(ui, msg);
}
