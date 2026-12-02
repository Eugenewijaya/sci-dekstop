#![allow(dead_code)]

use chrono::{Datelike, Local, NaiveDate, Timelike, Weekday};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const SCHEMA_VERSION: &str = "mejaDigital.v2";

pub const WEEKDAY_KEYS: [&str; 6] = ["Senin", "Selasa", "Rabu", "Kamis", "Jumat", "Sabtu"];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct TodoItem {
    pub id: u64,
    pub text: String,
    pub done: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct StickyNote {
    pub id: u64,
    pub text: String,
    /// 0 = Kuning, 1 = Biru Muda, 2 = Hijau Lembut, 3 = Cream
    pub color_index: i32,
    pub x: f32,
    pub y: f32,
    /// Stable rotation in degrees (-3..=+3)
    pub rotation: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct PolaroidMeta {
    pub slot: usize,
    pub caption: String,
    /// Relative filename inside photos/ folder (e.g. "polaroid_1.jpg" or "polaroid_1.gif"), or None
    pub custom_photo: Option<String>,
    pub is_gif: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct ScheduleSlot {
    pub id: u64,
    pub start: String, // "HH:MM"
    pub end: String,   // "HH:MM"
    pub title: String,
    pub detail: String,
    pub is_break: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct DeadlineItem {
    pub id: u64,
    pub title: String,
    pub due_date: String, // "YYYY-MM-DD"
    pub done: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct AgendaEntry {
    pub id: u64,
    pub time: String, // "HH:MM"
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct QuoteItem {
    pub id: u64,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct CareItem {
    pub id: u64,
    pub name: String,
    pub cycle_days: i32,
    /// "YYYY-MM-DD" last completed date
    pub last_done: String,
}

impl Default for CareItem {
    fn default() -> Self {
        Self {
            id: 0,
            name: String::new(),
            cycle_days: 7,
            last_done: Local::now().format("%Y-%m-%d").to_string(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CareUrgency {
    Overdue = 0, // Merah: < 0 hari tersisa
    DueSoon = 1, // Kuning: 0 atau 1 hari tersisa (hari ini / besok)
    Safe = 2,    // Hijau: >= 2 hari tersisa
}

#[derive(Debug, Clone, PartialEq)]
pub struct CareStatus {
    pub item: CareItem,
    pub days_remaining: i64,
    pub urgency: CareUrgency,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct JournalEntry {
    /// 0=Tenang, 1=Semangat, 2=Bahagia, 3=Fokus, 4=Lelah
    pub mood: i32,
    pub gratitude: [String; 3],
    pub reflection: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct TimerStats {
    pub date: String,
    pub completed_sessions: i32,
    pub work_minutes: i32,
    pub short_break_minutes: i32,
    pub long_break_minutes: i32,
}

impl Default for TimerStats {
    fn default() -> Self {
        Self {
            date: Local::now().format("%Y-%m-%d").to_string(),
            completed_sessions: 0,
            work_minutes: 25,
            short_break_minutes: 5,
            long_break_minutes: 15,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct DockShortcut {
    pub id: u64,
    pub label: String,
    /// Path to .exe / file / folder, or http(s) URL
    pub target: String,
    /// Short 1-3 character badge text (e.g. "CH", "WA", "DOC")
    pub icon_badge: String,
    /// Cartoon badge color index (0..5)
    pub color_index: i32,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct WidgetVisibility {
    pub top_bar: bool,
    pub shelf: bool,
    pub todo: bool,
    pub sticky: bool,
    pub polaroid: bool,
    pub schedule: bool,
    pub calendar: bool,
    pub quote: bool,
    pub care: bool,
    pub timer: bool,
    pub journal: bool,
    pub sky: bool,
    #[serde(default = "default_true")]
    pub media: bool,
}

impl Default for WidgetVisibility {
    fn default() -> Self {
        Self {
            top_bar: true,
            shelf: true,
            todo: true,
            sticky: true,
            polaroid: true,
            schedule: true,
            calendar: true,
            quote: true,
            care: true,
            timer: true,
            journal: true,
            sky: true,
            media: true,
        }
    }
}

impl WidgetVisibility {
    pub fn set_by_key(&mut self, key: &str, visible: bool) -> bool {
        match key {
            "top_bar" => self.top_bar = visible,
            "shelf" => self.shelf = visible,
            "todo" => self.todo = visible,
            "sticky" => self.sticky = visible,
            "polaroid" => self.polaroid = visible,
            "schedule" => self.schedule = visible,
            "calendar" => self.calendar = visible,
            "quote" => self.quote = visible,
            "care" => self.care = visible,
            "timer" => self.timer = visible,
            "journal" => self.journal = visible,
            "sky" => self.sky = visible,
            "media" => self.media = visible,
            _ => return false,
        }
        true
    }

    pub fn show_all(&mut self) {
        *self = Self::default();
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct WidgetPos {
    pub x: f32,
    pub y: f32,
}

impl Default for WidgetPos {
    fn default() -> Self {
        Self { x: 0.0, y: 0.0 }
    }
}

/// Ordered widget catalog for Settings -> Susunan Jendela & Posisi
pub const WIDGET_LAYOUT_SPECS: &[(&str, &str)] = &[
    ("top_bar", "Bilah Atas (Tanggal & Jam)"),
    ("shelf", "Rak Pajangan Star Champs"),
    ("todo", "To-Do Clipboard"),
    ("media", "Media & Lirik (Now Playing)"),
    ("polaroid", "Foto Polaroid (3 Bingkai)"),
    ("schedule", "Jadwal Sesi & Tenggat"),
    ("calendar", "Kalender & Agenda"),
    ("quote", "Kartu Kutipan Motivasi"),
    ("care", "Alat & Ruang Terapi"),
    ("timer", "Fokus FM (Timer Sesi)"),
    ("journal", "Jurnal Observasi"),
    ("sky", "Jendela Langit"),
    ("sticky_btn", "Tombol + Sticky Note"),
    ("dock", "Cartoon Liquid-Glass Dock"),
];

/// Default stage coordinates (1600x960 logical canvas) matching Meja Digital v2.2/v2.3 layout
/// with clean 20px clearance above CartoonDock at the bottom of every column.
pub fn default_widget_pos(key: &str) -> WidgetPos {
    let (x, y) = match key {
        "top_bar" => (40.0, 26.0),
        "shelf" => (40.0, 88.0),
        "todo" => (40.0, 266.0),
        "media" => (40.0, 690.0),
        "sticky_btn" => (40.0, 908.0),
        "polaroid" => (450.0, 88.0),
        "schedule" => (450.0, 374.0),
        "calendar" => (935.0, 26.0),
        "quote" => (935.0, 612.0),
        "care" => (1113.0, 612.0),
        "timer" => (1300.0, 26.0),
        "journal" => (1308.0, 370.0),
        "sky" => (1300.0, 524.0),
        "dock" => (0.0, 0.0), // Offset (dx, dy) from bottom-center
        _ => (40.0, 40.0),
    };
    WidgetPos { x, y }
}

pub fn clamp_widget_pos(key: &str, x: f32, y: f32) -> WidgetPos {
    let def = default_widget_pos(key);
    let safe_x = if x.is_finite() { x } else { def.x };
    let safe_y = if y.is_finite() { y } else { def.y };
    if key == "dock" {
        WidgetPos {
            x: safe_x.clamp(-600.0, 600.0).round(),
            y: safe_y.clamp(-800.0, 16.0).round(),
        }
    } else {
        WidgetPos {
            x: safe_x.clamp(0.0, 1560.0).round(),
            y: safe_y.clamp(0.0, 920.0).round(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct UserSettings {
    pub center_name: String,
    /// Global UI scale factor (default 1.0, clamped 0.8..=1.25)
    pub ui_scale: f32,
    /// 0 = Kecil, 1 = Sedang, 2 = Besar
    pub dock_size: i32,
    /// 0 = Cream Ivory, 1 = Mustard Pegboard, 2 = Sky Pastel, 3 = Mint Lembut, 4 = Custom Image/GIF
    pub wallpaper_preset: i32,
    /// Filename inside data_dir (e.g. "wallpaper_custom.jpg" or "wallpaper_custom.gif")
    pub custom_wallpaper: Option<String>,
    pub wallpaper_is_gif: bool,
    pub show_pegboard_dots: bool,
    pub show_logo: bool,
    pub show_dock: bool,
    #[serde(default = "default_true")]
    pub auto_lyrics_online: bool,
    pub widget_vis: WidgetVisibility,
    #[serde(default)]
    pub widget_positions: BTreeMap<String, WidgetPos>,
}

impl Default for UserSettings {
    fn default() -> Self {
        Self {
            center_name: "STAR CHAMPS".to_string(),
            ui_scale: 1.0,
            dock_size: 1,
            wallpaper_preset: 0,
            custom_wallpaper: None,
            wallpaper_is_gif: false,
            show_pegboard_dots: true,
            show_logo: true,
            show_dock: true,
            auto_lyrics_online: true,
            widget_vis: WidgetVisibility::default(),
            widget_positions: BTreeMap::new(),
        }
    }
}

impl UserSettings {
    pub fn clamped_ui_scale(&self) -> f32 {
        if self.ui_scale.is_finite() {
            self.ui_scale.clamp(0.8, 1.25)
        } else {
            1.0
        }
    }

    pub fn get_widget_pos(&self, key: &str) -> WidgetPos {
        if let Some(pos) = self.widget_positions.get(key) {
            clamp_widget_pos(key, pos.x, pos.y)
        } else {
            default_widget_pos(key)
        }
    }

    pub fn set_widget_pos(&mut self, key: &str, x: f32, y: f32) -> WidgetPos {
        let clamped = clamp_widget_pos(key, x, y);
        self.widget_positions.insert(key.to_string(), clamped);
        clamped
    }

    pub fn nudge_widget_pos(&mut self, key: &str, dx: f32, dy: f32) -> WidgetPos {
        let cur = self.get_widget_pos(key);
        self.set_widget_pos(key, cur.x + dx, cur.y + dy)
    }

    pub fn reset_widget_pos(&mut self, key: &str) -> WidgetPos {
        self.widget_positions.remove(key);
        default_widget_pos(key)
    }

    pub fn reset_all_widget_positions(&mut self) {
        self.widget_positions.clear();
    }

    pub fn is_widget_visible(&self, key: &str) -> bool {
        match key {
            "top_bar" => self.widget_vis.top_bar,
            "shelf" => self.widget_vis.shelf,
            "todo" => self.widget_vis.todo,
            "sticky" | "sticky_btn" => self.widget_vis.sticky,
            "polaroid" => self.widget_vis.polaroid,
            "schedule" => self.widget_vis.schedule,
            "calendar" => self.widget_vis.calendar,
            "quote" => self.widget_vis.quote,
            "care" => self.widget_vis.care,
            "timer" => self.widget_vis.timer,
            "journal" => self.widget_vis.journal,
            "sky" => self.widget_vis.sky,
            "media" => self.widget_vis.media,
            "dock" => self.show_dock,
            _ => true,
        }
    }

    pub fn set_widget_visible(&mut self, key: &str, visible: bool) -> bool {
        match key {
            "dock" => {
                self.show_dock = visible;
                true
            }
            "sticky_btn" => {
                self.widget_vis.sticky = visible;
                true
            }
            _ => self.widget_vis.set_by_key(key, visible),
        }
    }
}

pub fn default_polaroids() -> Vec<PolaroidMeta> {
    vec![
        PolaroidMeta {
            slot: 1,
            caption: String::new(),
            custom_photo: None,
            is_gif: false,
        },
        PolaroidMeta {
            slot: 2,
            caption: String::new(),
            custom_photo: None,
            is_gif: false,
        },
        PolaroidMeta {
            slot: 3,
            caption: String::new(),
            custom_photo: None,
            is_gif: false,
        },
    ]
}

pub fn empty_weekly_schedule() -> BTreeMap<String, Vec<ScheduleSlot>> {
    let mut map = BTreeMap::new();
    for day in WEEKDAY_KEYS {
        map.insert(day.to_string(), Vec::new());
    }
    map
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct AppState {
    pub version: String,
    pub next_id: u64,
    pub todos: Vec<TodoItem>,
    pub sticky_notes: Vec<StickyNote>,
    pub polaroids: Vec<PolaroidMeta>,
    /// Keys: "Senin", "Selasa", "Rabu", "Kamis", "Jumat", "Sabtu"
    pub weekly_schedule: BTreeMap<String, Vec<ScheduleSlot>>,
    pub deadlines: Vec<DeadlineItem>,
    /// Key: "YYYY-MM-DD"
    pub calendar_agenda: BTreeMap<String, Vec<AgendaEntry>>,
    pub quotes: Vec<QuoteItem>,
    pub quote_index: usize,
    pub care_items: Vec<CareItem>,
    pub timer_stats: TimerStats,
    /// Key: "YYYY-MM-DD"
    pub journal_entries: BTreeMap<String, JournalEntry>,
    pub dock_shortcuts: Vec<DockShortcut>,
    pub settings: UserSettings,
    pub clickable_mode: bool,
    pub last_active_date: String,
}

impl Default for AppState {
    fn default() -> Self {
        Self::default_for_date(Local::now().date_naive())
    }
}

impl AppState {
    /// 100% clean, empty-by-default slate — zero pre-filled sample clutter.
    pub fn default_for_date(today: NaiveDate) -> Self {
        let today_str = today.format("%Y-%m-%d").to_string();
        Self {
            version: SCHEMA_VERSION.to_string(),
            next_id: 1,
            todos: Vec::new(),
            sticky_notes: Vec::new(),
            polaroids: default_polaroids(),
            weekly_schedule: empty_weekly_schedule(),
            deadlines: Vec::new(),
            calendar_agenda: BTreeMap::new(),
            quotes: Vec::new(),
            quote_index: 0,
            care_items: Vec::new(),
            timer_stats: TimerStats {
                date: today_str.clone(),
                completed_sessions: 0,
                work_minutes: 25,
                short_break_minutes: 5,
                long_break_minutes: 15,
            },
            journal_entries: BTreeMap::new(),
            dock_shortcuts: Vec::new(),
            settings: UserSettings::default(),
            clickable_mode: true,
            last_active_date: today_str,
        }
    }

    pub fn alloc_id(&mut self) -> u64 {
        self.next_id = self.next_id.saturating_add(1);
        self.next_id
    }

    /// Normalize structural invariants after deserializing partial/upgraded JSON
    /// WITHOUT ever resetting or injecting sample user content.
    pub fn normalize(&mut self) {
        self.version = SCHEMA_VERSION.to_string();

        // Ensure 3 polaroid slots exist without overwriting existing slots
        for slot_num in 1..=3 {
            if !self.polaroids.iter().any(|p| p.slot == slot_num) {
                self.polaroids.push(PolaroidMeta {
                    slot: slot_num,
                    caption: String::new(),
                    custom_photo: None,
                    is_gif: false,
                });
            }
        }
        self.polaroids.sort_by_key(|p| p.slot);
        self.polaroids.truncate(3);

        // Ensure the 6 weekday keys exist (empty vec if missing, never overwriting existing)
        for day in WEEKDAY_KEYS {
            self.weekly_schedule.entry(day.to_string()).or_default();
        }

        // Clamp numeric settings into valid bounds
        self.settings.ui_scale = self.settings.clamped_ui_scale();
        self.settings.dock_size = self.settings.dock_size.clamp(0, 2);
        self.settings.wallpaper_preset = self.settings.wallpaper_preset.clamp(0, 4);

        // Clamp any stored custom widget positions into safe stage bounds
        let clamped_positions: BTreeMap<String, WidgetPos> = self
            .settings
            .widget_positions
            .iter()
            .map(|(k, pos)| (k.clone(), clamp_widget_pos(k, pos.x, pos.y)))
            .collect();
        self.settings.widget_positions = clamped_positions;

        if self.timer_stats.work_minutes <= 0 {
            self.timer_stats.work_minutes = 25;
        }
        if self.timer_stats.short_break_minutes <= 0 {
            self.timer_stats.short_break_minutes = 5;
        }
        if self.timer_stats.long_break_minutes <= 0 {
            self.timer_stats.long_break_minutes = 15;
        }

        // Ensure next_id is always >= max existing id so future alloc_id() never collides
        let mut max_id = self.next_id;
        for x in &self.todos {
            max_id = max_id.max(x.id);
        }
        for x in &self.sticky_notes {
            max_id = max_id.max(x.id);
        }
        for slots in self.weekly_schedule.values() {
            for s in slots {
                max_id = max_id.max(s.id);
            }
        }
        for x in &self.deadlines {
            max_id = max_id.max(x.id);
        }
        for entries in self.calendar_agenda.values() {
            for a in entries {
                max_id = max_id.max(a.id);
            }
        }
        for x in &self.quotes {
            max_id = max_id.max(x.id);
        }
        for x in &self.care_items {
            max_id = max_id.max(x.id);
        }
        for x in &self.dock_shortcuts {
            max_id = max_id.max(x.id);
        }
        self.next_id = max_id.max(1);
    }

    /// Clears all user content lists back to an empty slate while preserving
    /// visual preferences.
    pub fn clear_all_content(&mut self) {
        self.todos.clear();
        self.sticky_notes.clear();
        self.polaroids = default_polaroids();
        self.weekly_schedule = empty_weekly_schedule();
        self.deadlines.clear();
        self.calendar_agenda.clear();
        self.quotes.clear();
        self.quote_index = 0;
        self.care_items.clear();
        self.journal_entries.clear();
        self.dock_shortcuts.clear();
        self.timer_stats.completed_sessions = 0;
    }

    /// Automatic day rollover at midnight without resetting user's to-do checks or content.
    pub fn rollover_if_needed(&mut self, today: NaiveDate) -> bool {
        let today_str = today.format("%Y-%m-%d").to_string();
        if self.last_active_date != today_str {
            self.last_active_date = today_str.clone();
            if self.timer_stats.date != today_str {
                self.timer_stats.date = today_str;
                self.timer_stats.completed_sessions = 0;
            }
            return true;
        }
        false
    }
}

/// Legacy constant kept only if referenced; v2 starts with `state.quotes` empty by default.
pub const EDUCATOR_QUOTES: &[&str] = &[];

pub fn greeting_for_hour(hour: u32) -> &'static str {
    match hour {
        5..=10 => "SELAMAT PAGI, STAR CHAMPS",
        11..=14 => "SELAMAT SIANG, STAR CHAMPS",
        15..=17 => "SELAMAT SORE, STAR CHAMPS",
        _ => "SELAMAT MALAM, STAR CHAMPS",
    }
}

pub fn greeting_for_hour_with_name(hour: u32, center_name: &str) -> String {
    let prefix = match hour {
        5..=10 => "SELAMAT PAGI",
        11..=14 => "SELAMAT SIANG",
        15..=17 => "SELAMAT SORE",
        _ => "SELAMAT MALAM",
    };
    let trimmed = center_name.trim();
    if trimmed.is_empty() {
        prefix.to_string()
    } else {
        format!("{}, {}", prefix, trimmed.to_uppercase())
    }
}

pub fn indonesian_weekday(wd: Weekday) -> &'static str {
    match wd {
        Weekday::Mon => "Senin",
        Weekday::Tue => "Selasa",
        Weekday::Wed => "Rabu",
        Weekday::Thu => "Kamis",
        Weekday::Fri => "Jumat",
        Weekday::Sat => "Sabtu",
        Weekday::Sun => "Minggu",
    }
}

pub fn indonesian_month(month: u32) -> &'static str {
    match month {
        1 => "Januari",
        2 => "Februari",
        3 => "Maret",
        4 => "April",
        5 => "Mei",
        6 => "Juni",
        7 => "Juli",
        8 => "Agustus",
        9 => "September",
        10 => "Oktober",
        11 => "November",
        12 => "Desember",
        _ => "Januari",
    }
}

pub fn format_indonesian_date(date: NaiveDate) -> String {
    format!(
        "{}, {} {} {}",
        indonesian_weekday(date.weekday()),
        date.day(),
        indonesian_month(date.month()),
        date.year()
    )
}

pub fn compute_care_statuses(items: &[CareItem], today: NaiveDate) -> Vec<CareStatus> {
    let mut list: Vec<CareStatus> = items
        .iter()
        .map(|item| {
            let last = NaiveDate::parse_from_str(&item.last_done, "%Y-%m-%d").unwrap_or(today);
            let cycle = item.cycle_days.max(1) as i64;
            let next_due = last + chrono::Duration::days(cycle);
            let days_remaining = (next_due - today).num_days();
            let urgency = if days_remaining < 0 {
                CareUrgency::Overdue
            } else if days_remaining <= 1 {
                CareUrgency::DueSoon
            } else {
                CareUrgency::Safe
            };
            CareStatus {
                item: item.clone(),
                days_remaining,
                urgency,
            }
        })
        .collect();

    list.sort_by(|a, b| {
        a.urgency
            .cmp(&b.urgency)
            .then_with(|| a.days_remaining.cmp(&b.days_remaining))
            .then_with(|| a.item.name.cmp(&b.item.name))
    });
    list
}

pub fn parse_hhmm_minutes(s: &str) -> Option<u32> {
    let mut parts = s.trim().split(':');
    let h: u32 = parts.next()?.parse().ok()?;
    let m: u32 = parts.next()?.parse().ok()?;
    if h < 24 && m < 60 {
        Some(h * 60 + m)
    } else {
        None
    }
}

pub fn is_slot_active(slot: &ScheduleSlot, now_minutes: u32) -> bool {
    if let (Some(start), Some(end)) = (
        parse_hhmm_minutes(&slot.start),
        parse_hhmm_minutes(&slot.end),
    ) {
        now_minutes >= start && now_minutes < end
    } else {
        false
    }
}

pub fn current_minutes_of_day() -> u32 {
    let now = Local::now();
    now.hour() * 60 + now.minute()
}

pub fn deadline_badge_text(due_date: &str, today: NaiveDate) -> (String, i32) {
    match NaiveDate::parse_from_str(due_date, "%Y-%m-%d") {
        Ok(due) => {
            let diff = (due - today).num_days();
            if diff < 0 {
                (format!("Lewat {}h", -diff), 2)
            } else if diff == 0 {
                ("Hari ini".into(), 1)
            } else if diff == 1 {
                ("Besok".into(), 1)
            } else {
                (format!("{} hari lagi", diff), 0)
            }
        }
        Err(_) => (due_date.to_string(), 0),
    }
}

/// Returns (phase: 0=Subuh, 1=Siang, 2=Senja, 3=Malam, progress 0.0..1.0, caption)
pub fn sky_state_for_time(hour: u32, minute: u32) -> (i32, f32, &'static str) {
    let total_min = (hour * 60 + minute) as f32;
    if (270.0..420.0).contains(&total_min) {
        let p = ((total_min - 270.0) / 150.0).clamp(0.0, 1.0);
        (0, p, "Fajar tenang menyapa center")
    } else if (420.0..990.0).contains(&total_min) {
        let p = ((total_min - 420.0) / 570.0).clamp(0.0, 1.0);
        (1, p, "Langit cerah, semangat mendampingi")
    } else if (990.0..1110.0).contains(&total_min) {
        let p = ((total_min - 990.0) / 120.0).clamp(0.0, 1.0);
        (2, p, "Senja hangat, waktunya refleksi")
    } else {
        let night_min = if total_min >= 1110.0 {
            total_min - 1110.0
        } else {
            total_min + 330.0
        };
        let p = (night_min / 600.0).clamp(0.0, 1.0);
        (3, p, "Malam damai, istirahat yang cukup")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_app_state_is_100_percent_empty() {
        let st = AppState::default();
        assert_eq!(st.version, "mejaDigital.v2");
        assert!(st.todos.is_empty());
        assert!(st.sticky_notes.is_empty());
        assert_eq!(st.weekly_schedule.len(), 6);
        for day in WEEKDAY_KEYS {
            assert!(
                st.weekly_schedule.get(day).unwrap().is_empty(),
                "Day {day} must be empty by default"
            );
        }
        assert!(st.deadlines.is_empty());
        assert!(st.calendar_agenda.is_empty());
        assert!(st.quotes.is_empty());
        assert!(st.care_items.is_empty());
        assert!(st.journal_entries.is_empty());
        assert!(st.dock_shortcuts.is_empty());
        assert_eq!(st.polaroids.len(), 3);
        for p in &st.polaroids {
            assert!(p.caption.is_empty());
            assert!(p.custom_photo.is_none());
            assert!(!p.is_gif);
        }
        assert_eq!(st.settings.center_name, "STAR CHAMPS");
        assert_eq!(st.settings.ui_scale, 1.0);
        assert_eq!(st.settings.dock_size, 1);
        assert!(st.settings.show_logo);
        assert!(st.settings.show_dock);
        assert!(st.settings.show_pegboard_dots);
        assert!(st.settings.auto_lyrics_online);
        assert!(st.settings.widget_vis.media);
    }

    #[test]
    fn test_v21_json_upgrades_to_v22_media_defaults_without_data_loss() {
        let v21_json = r#"{
            "version": "mejaDigital.v2",
            "next_id": 5,
            "todos": [{"id": 5, "text": "Tetap aman", "done": true}],
            "settings": {
                "center_name": "STAR CHAMPS JAKARTA",
                "widget_vis": {
                    "top_bar": true,
                    "shelf": true,
                    "todo": true,
                    "sticky": true,
                    "polaroid": false,
                    "schedule": true,
                    "calendar": true,
                    "quote": true,
                    "care": true,
                    "timer": true,
                    "journal": true,
                    "sky": false
                }
            }
        }"#;
        let mut parsed: AppState = serde_json::from_str(v21_json).expect("v2.1 state must load");
        parsed.normalize();
        assert_eq!(parsed.todos.len(), 1);
        assert_eq!(parsed.todos[0].text, "Tetap aman");
        assert_eq!(parsed.settings.center_name, "STAR CHAMPS JAKARTA");
        assert!(!parsed.settings.widget_vis.polaroid);
        assert!(!parsed.settings.widget_vis.sky);
        assert!(parsed.settings.widget_vis.media);
        assert!(parsed.settings.auto_lyrics_online);

        assert!(parsed.settings.widget_vis.set_by_key("media", false));
        assert!(!parsed.settings.widget_vis.media);
        assert!(parsed.settings.widget_vis.set_by_key("media", true));
        assert!(parsed.settings.widget_vis.media);
    }

    #[test]
    fn test_greeting_by_hour_and_custom_name() {
        assert_eq!(
            greeting_for_hour_with_name(7, "Star Champs"),
            "SELAMAT PAGI, STAR CHAMPS"
        );
        assert_eq!(
            greeting_for_hour_with_name(12, "Ruang Sensori"),
            "SELAMAT SIANG, RUANG SENSORI"
        );
        assert_eq!(greeting_for_hour_with_name(16, ""), "SELAMAT SORE");
        assert_eq!(
            greeting_for_hour_with_name(21, "Tim Terapi"),
            "SELAMAT MALAM, TIM TERAPI"
        );
    }

    #[test]
    fn test_partial_and_legacy_pet_json_deserializes_never_fails() {
        let partial = r#"{"todos":[{"id":42,"text":"Jaga data"}],"settings":{"ui_scale":9.9},"pet":{"enabled":true,"character":1,"gemini_api_key":"old"},"pet_config":{"enabled":true}}"#;
        let mut parsed: AppState = serde_json::from_str(partial).expect("must deserialize partial");
        parsed.normalize();
        assert_eq!(parsed.version, SCHEMA_VERSION);
        assert_eq!(parsed.todos.len(), 1);
        assert_eq!(parsed.todos[0].id, 42);
        assert_eq!(parsed.todos[0].text, "Jaga data");
        assert_eq!(parsed.settings.ui_scale, 1.25);
        assert!(parsed.next_id >= 42);
    }

    #[test]
    fn test_care_cycle_sorting_and_urgency() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 1).unwrap();
        let items = vec![
            CareItem {
                id: 1,
                name: "Aman".into(),
                cycle_days: 7,
                last_done: "2026-12-01".into(),
            },
            CareItem {
                id: 2,
                name: "Lewat".into(),
                cycle_days: 1,
                last_done: "2026-11-28".into(),
            },
            CareItem {
                id: 3,
                name: "Hari Ini".into(),
                cycle_days: 2,
                last_done: "2026-11-29".into(),
            },
            CareItem {
                id: 4,
                name: "Besok".into(),
                cycle_days: 3,
                last_done: "2026-11-29".into(),
            },
        ];

        let sorted = compute_care_statuses(&items, today);
        assert_eq!(sorted[0].item.name, "Lewat");
        assert_eq!(sorted[0].urgency, CareUrgency::Overdue);
        assert_eq!(sorted[0].days_remaining, -2);

        assert_eq!(sorted[1].item.name, "Hari Ini");
        assert_eq!(sorted[1].urgency, CareUrgency::DueSoon);
        assert_eq!(sorted[1].days_remaining, 0);

        assert_eq!(sorted[2].item.name, "Besok");
        assert_eq!(sorted[2].urgency, CareUrgency::DueSoon);
        assert_eq!(sorted[2].days_remaining, 1);

        assert_eq!(sorted[3].item.name, "Aman");
        assert_eq!(sorted[3].urgency, CareUrgency::Safe);
        assert_eq!(sorted[3].days_remaining, 7);
    }

    #[test]
    fn test_day_rollover_preserves_todos() {
        let day1 = NaiveDate::from_ymd_opt(2026, 12, 1).unwrap();
        let day2 = NaiveDate::from_ymd_opt(2026, 12, 2).unwrap();
        let mut state = AppState::default_for_date(day1);
        state.todos.push(TodoItem {
            id: 1,
            text: "Sesi pagi".into(),
            done: true,
        });
        state.timer_stats.completed_sessions = 4;

        let changed = state.rollover_if_needed(day2);
        assert!(changed);
        assert_eq!(state.last_active_date, "2026-12-02");
        assert!(
            state.todos[0].done,
            "To-do checkmarks must NOT be reset on rollover"
        );
        assert_eq!(state.timer_stats.completed_sessions, 0);
    }

    #[test]
    fn test_active_schedule_slot() {
        let slot = ScheduleSlot {
            id: 1,
            start: "09:00".into(),
            end: "10:00".into(),
            title: "Sensori".into(),
            detail: "A".into(),
            is_break: false,
        };
        assert!(is_slot_active(&slot, 9 * 60 + 30));
        assert!(!is_slot_active(&slot, 10 * 60));
        assert!(!is_slot_active(&slot, 8 * 60 + 59));
    }

    #[test]
    fn test_widget_positions_set_nudge_reset_and_clamp() {
        let mut settings = UserSettings::default();
        assert!(settings.widget_positions.is_empty());

        // Default positions match exact v2.2/v2.3 stage coordinates
        assert_eq!(settings.get_widget_pos("todo"), WidgetPos { x: 40.0, y: 266.0 });
        assert_eq!(settings.get_widget_pos("polaroid"), WidgetPos { x: 450.0, y: 88.0 });
        assert_eq!(settings.get_widget_pos("dock"), WidgetPos { x: 0.0, y: 0.0 });

        // Set + clamp out-of-bounds normal widget
        let p = settings.set_widget_pos("todo", -50.0, 2000.0);
        assert_eq!(p, WidgetPos { x: 0.0, y: 920.0 });
        assert_eq!(settings.get_widget_pos("todo"), WidgetPos { x: 0.0, y: 920.0 });

        // Set + clamp dock offset
        let dp = settings.set_widget_pos("dock", 999.0, -999.0);
        assert_eq!(dp, WidgetPos { x: 600.0, y: -800.0 });
        let dp_nan = settings.set_widget_pos("dock", f32::NAN, f32::INFINITY);
        assert_eq!(dp_nan, WidgetPos { x: 0.0, y: 0.0 });

        // Nudge +/-16px
        let nudged = settings.nudge_widget_pos("polaroid", 16.0, -16.0);
        assert_eq!(nudged, WidgetPos { x: 466.0, y: 72.0 });
        let nudged2 = settings.nudge_widget_pos("polaroid", -32.0, 16.0);
        assert_eq!(nudged2, WidgetPos { x: 434.0, y: 88.0 });

        // Reset single widget restores default and removes override
        let restored = settings.reset_widget_pos("polaroid");
        assert_eq!(restored, default_widget_pos("polaroid"));
        assert!(!settings.widget_positions.contains_key("polaroid"));
        assert!(settings.widget_positions.contains_key("todo"));

        // Reset all positions clears all overrides
        settings.reset_all_widget_positions();
        assert!(settings.widget_positions.is_empty());
        assert_eq!(settings.get_widget_pos("todo"), default_widget_pos("todo"));
    }

    #[test]
    fn test_widget_positions_json_roundtrip_and_v22_upgrade() {
        // Legacy v2.2 JSON without widget_positions upgrades seamlessly
        let v22_json = r#"{
            "version": "mejaDigital.v2",
            "next_id": 9,
            "todos": [{"id": 9, "text": "Laporan terapi", "done": false}],
            "settings": {
                "center_name": "STAR CHAMPS BANDUNG",
                "auto_lyrics_online": false
            }
        }"#;
        let mut state: AppState = serde_json::from_str(v22_json).expect("v2.2 json must load");
        state.normalize();
        assert_eq!(state.todos.len(), 1);
        assert_eq!(state.todos[0].text, "Laporan terapi");
        assert!(!state.settings.auto_lyrics_online);
        assert!(state.settings.widget_positions.is_empty());
        assert_eq!(state.settings.get_widget_pos("media"), WidgetPos { x: 40.0, y: 690.0 });

        // Customize widget positions and verify serde JSON roundtrip
        state.settings.set_widget_pos("polaroid", 520.0, 112.0);
        state.settings.set_widget_pos("dock", -120.0, -32.0);
        let serialized = serde_json::to_string_pretty(&state).expect("must serialize");
        let mut roundtripped: AppState =
            serde_json::from_str(&serialized).expect("must deserialize");
        roundtripped.normalize();

        assert_eq!(roundtripped.todos, state.todos);
        assert_eq!(
            roundtripped.settings.get_widget_pos("polaroid"),
            WidgetPos { x: 520.0, y: 112.0 }
        );
        assert_eq!(
            roundtripped.settings.get_widget_pos("dock"),
            WidgetPos { x: -120.0, y: -32.0 }
        );
        assert_eq!(
            roundtripped.settings.get_widget_pos("schedule"),
            default_widget_pos("schedule")
        );
    }

    #[test]
    fn test_widget_visibility_unified_keys() {
        let mut settings = UserSettings::default();
        assert!(settings.is_widget_visible("dock"));
        assert!(settings.is_widget_visible("sticky_btn"));
        assert!(settings.is_widget_visible("top_bar"));

        assert!(settings.set_widget_visible("dock", false));
        assert!(!settings.show_dock);
        assert!(!settings.is_widget_visible("dock"));

        assert!(settings.set_widget_visible("sticky_btn", false));
        assert!(!settings.widget_vis.sticky);
        assert!(!settings.is_widget_visible("sticky_btn"));

        assert!(settings.set_widget_visible("top_bar", false));
        assert!(!settings.widget_vis.top_bar);
        assert!(!settings.is_widget_visible("top_bar"));

        assert!(!settings.set_widget_visible("unknown_widget", false));
    }
}
