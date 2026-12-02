#![allow(dead_code)]

use serde::{Deserialize, Serialize};
use std::fmt::Write as _;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

/// A single lyric line, optionally timestamped in milliseconds.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct LyricLine {
    pub time_ms: Option<i64>,
    pub text: String,
}

/// Parsed and cached lyrics for a track.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct TrackLyrics {
    pub title: String,
    pub artist: String,
    pub synced: bool,
    /// `"lrclib"`, `"cache"`, or `"manual"`
    pub source: String,
    pub lines: Vec<LyricLine>,
}

impl TrackLyrics {
    /// Human-readable Indonesian badge label matching `MediaPlayerWidget` & `LyricsModal`.
    pub fn status_badge(&self) -> &'static str {
        match self.source.as_str() {
            "manual" => "Manual",
            "cache" => "Cache Lokal",
            "lrclib" => {
                if self.synced {
                    "LRCLIB Sinkron"
                } else {
                    "LRCLIB"
                }
            }
            _ => {
                if self.synced {
                    "Lirik Sinkron"
                } else {
                    "Offline"
                }
            }
        }
    }
}

const LRCLIB_HOST: &str = "lrclib.net";
const LRCLIB_USER_AGENT: &str = "MejaDigital-StarChamps/2.2";

/// Parses LRC formatted lyrics into chronologically sorted `LyricLine`s.
///
/// - Supports `[mm:ss.xx]`, `[mm:ss.xxx]`, `[mm:ss.x]`, `[mm:ss:xx]`, and `[mm:ss]`.
/// - Supports multiple timestamps on a single line (e.g. `[00:12.50][01:02.50]Chorus`).
/// - Ignores LRC metadata tags (`[ar:]`, `[ti:]`, `[al:]`, `[offset:]`, `[by:]`, etc.).
/// - Falls back cleanly to plain lines (`time_ms: None`) when no timestamps exist.
pub fn parse_lrc(raw: &str) -> Vec<LyricLine> {
    let cleaned = raw.strip_prefix('\u{feff}').unwrap_or(raw);
    let mut synced_lines: Vec<LyricLine> = Vec::new();
    let mut plain_lines: Vec<LyricLine> = Vec::new();

    for raw_line in cleaned.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        if is_metadata_tag_line(line) {
            continue;
        }

        let (timestamps, remainder) = extract_leading_timestamps(line);
        if !timestamps.is_empty() {
            let text = remainder.trim();
            if !text.is_empty() {
                for ts in timestamps {
                    synced_lines.push(LyricLine {
                        time_ms: Some(ts),
                        text: text.to_string(),
                    });
                }
            }
        } else {
            plain_lines.push(LyricLine {
                time_ms: None,
                text: line.to_string(),
            });
        }
    }

    if !synced_lines.is_empty() {
        synced_lines.sort_by_key(|l| l.time_ms.unwrap_or(i64::MAX));
        synced_lines
    } else {
        plain_lines
    }
}

/// Returns `true` for LRC metadata lines like `[ti:Title]`, `[ar:Artist]`, `[offset:500]`.
fn is_metadata_tag_line(line: &str) -> bool {
    let bytes = line.as_bytes();
    if bytes.len() < 4 || bytes[0] != b'[' || bytes[bytes.len() - 1] != b']' {
        return false;
    }
    let inner = &line[1..line.len() - 1];
    // Multiple bracket blocks on one line are not a single metadata header
    if inner.contains(']') || inner.contains('[') {
        return false;
    }
    let Some((tag, _val)) = inner.split_once(':') else {
        return false;
    };
    let tag = tag.trim();
    !tag.is_empty() && tag.bytes().all(|b| b.is_ascii_alphabetic())
}

/// Extracts all leading `[mm:ss...]` timestamp tags from a line and returns `(timestamps_ms, rest)`.
fn extract_leading_timestamps(line: &str) -> (Vec<i64>, &str) {
    let mut timestamps = Vec::new();
    let mut rest = line;

    loop {
        let trimmed = rest.trim_start();
        if !trimmed.starts_with('[') {
            break;
        }
        let Some(close_idx) = trimmed.find(']') else {
            break;
        };
        let inside = &trimmed[1..close_idx];
        if let Some(ms) = parse_lrc_timestamp(inside) {
            timestamps.push(ms);
            rest = &trimmed[close_idx + 1..];
        } else {
            break;
        }
    }

    (timestamps, rest)
}

/// Parses `mm:ss`, `mm:ss.x`, `mm:ss.xx`, `mm:ss.xxx`, or `mm:ss:xx` into milliseconds.
fn parse_lrc_timestamp(token: &str) -> Option<i64> {
    let s = token.trim();
    let (min_part, sec_and_frac) = s.split_once(':')?;
    if min_part.is_empty() || !min_part.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let minutes: i64 = min_part.parse().ok()?;

    let (sec_part, frac_part) = if let Some((sec, frac)) = sec_and_frac.split_once('.') {
        (sec, Some(frac))
    } else if let Some((sec, frac)) = sec_and_frac.split_once(':') {
        (sec, Some(frac))
    } else {
        (sec_and_frac, None)
    };

    if sec_part.is_empty() || sec_part.len() > 2 || !sec_part.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let seconds: i64 = sec_part.parse().ok()?;
    if seconds >= 60 {
        return None;
    }

    let millis: i64 = match frac_part {
        None => 0,
        Some(f) => {
            if f.is_empty() || !f.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            match f.len() {
                1 => f.parse::<i64>().ok()? * 100,
                2 => f.parse::<i64>().ok()? * 10,
                3 => f.parse::<i64>().ok()?,
                _ => f[..3].parse::<i64>().ok()?,
            }
        }
    };

    Some(
        minutes
            .saturating_mul(60_000)
            .saturating_add(seconds.saturating_mul(1_000))
            .saturating_add(millis),
    )
}

/// Returns the active synced line index for `position_ms`, or `None` if empty,
/// unsynced, or before the first lyric timestamp.
pub fn active_line_index(lyrics: &TrackLyrics, position_ms: i64) -> Option<usize> {
    if !lyrics.synced || lyrics.lines.is_empty() {
        return None;
    }
    let mut best: Option<(i64, usize)> = None;
    for (idx, line) in lyrics.lines.iter().enumerate() {
        if let Some(t) = line.time_ms {
            if t <= position_ms {
                match best {
                    Some((best_t, _)) if t < best_t => {}
                    _ => best = Some((t, idx)),
                }
            }
        }
    }
    best.map(|(_, idx)| idx)
}

/// Returns `(prev_line, current_line, next_line)` ready for the compact 3-line widget display.
pub fn lyrics_triplet(lyrics: &TrackLyrics, position_ms: i64) -> (String, String, String) {
    if lyrics.lines.is_empty() {
        return (String::new(), String::new(), String::new());
    }
    if lyrics.synced {
        if let Some(idx) = active_line_index(lyrics, position_ms) {
            let prev = idx
                .checked_sub(1)
                .and_then(|i| lyrics.lines.get(i))
                .map(|l| l.text.clone())
                .unwrap_or_default();
            let curr = lyrics.lines[idx].text.clone();
            let next = lyrics
                .lines
                .get(idx + 1)
                .map(|l| l.text.clone())
                .unwrap_or_default();
            (prev, curr, next)
        } else {
            // Instrumental intro before first timestamp
            let upcoming = lyrics
                .lines
                .first()
                .map(|l| l.text.clone())
                .unwrap_or_default();
            (String::new(), "...".to_string(), upcoming)
        }
    } else {
        let curr = lyrics
            .lines
            .first()
            .map(|l| l.text.clone())
            .unwrap_or_default();
        let next = lyrics
            .lines
            .get(1)
            .map(|l| l.text.clone())
            .unwrap_or_default();
        (String::new(), curr, next)
    }
}

/// Formats an optional lyric timestamp as `MM:SS` (or empty string if unsynced).
pub fn format_time_label(time_ms: Option<i64>) -> String {
    match time_ms {
        Some(ms) => {
            let total_secs = ms.max(0) / 1000;
            format!("{:02}:{:02}", total_secs / 60, total_secs % 60)
        }
        None => String::new(),
    }
}

/// Serializes `TrackLyrics` back into LRC (if synced) or plain text (if unsynced)
/// for editing in the manual lyrics editor.
pub fn format_lyrics_as_text(lyrics: &TrackLyrics) -> String {
    let mut out = String::new();
    for (i, line) in lyrics.lines.iter().enumerate() {
        if i > 0 {
            out.push('\n');
        }
        if let Some(ms) = line.time_ms {
            let clamped = ms.max(0);
            let mins = clamped / 60_000;
            let secs = (clamped % 60_000) / 1000;
            let centis = (clamped % 1000) / 10;
            let _ = write!(&mut out, "[{:02}:{:02}.{:02}]{}", mins, secs, centis, line.text);
        } else {
            out.push_str(&line.text);
        }
    }
    out
}

/// Returns `<base_dir>/lyrics_cache`.
pub fn lyrics_cache_dir(base_dir: &Path) -> PathBuf {
    base_dir.join("lyrics_cache")
}

/// Builds a deterministic, Windows-safe cache filename key (without `.json`) for `(title, artist)`.
/// Includes an FNV-1a hash suffix so Unicode-only titles never collide.
pub fn cache_key(title: &str, artist: &str) -> String {
    let norm_artist = artist.trim().to_lowercase();
    let norm_title = title.trim().to_lowercase();
    let combined = format!("{}|{}", norm_artist, norm_title);
    let hash = fnv1a_64(combined.as_bytes());

    let slug_artist = sanitize_slug(&norm_artist, 32);
    let slug_title = sanitize_slug(&norm_title, 48);

    match (slug_artist.is_empty(), slug_title.is_empty()) {
        (false, false) => format!("{}__{}_{:012x}", slug_artist, slug_title, hash & 0xFFFF_FFFF_FFFF),
        (true, false) => format!("track__{}_{:012x}", slug_title, hash & 0xFFFF_FFFF_FFFF),
        (false, true) => format!("{}__{:012x}", slug_artist, hash & 0xFFFF_FFFF_FFFF),
        (true, true) => format!("track_{:012x}", hash & 0xFFFF_FFFF_FFFF),
    }
}

fn sanitize_slug(input: &str, max_len: usize) -> String {
    let mut out = String::new();
    let mut prev_sep = false;
    for ch in input.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_sep = false;
        } else if !out.is_empty() && !prev_sep {
            out.push('_');
            prev_sep = true;
        }
        if out.len() >= max_len {
            break;
        }
    }
    while out.ends_with('_') {
        out.pop();
    }
    out
}

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

fn cache_file_path(base_dir: &Path, title: &str, artist: &str) -> PathBuf {
    lyrics_cache_dir(base_dir).join(format!("{}.json", cache_key(title, artist)))
}

/// Loads cached lyrics for `(title, artist)` from `<base_dir>/lyrics_cache/<key>.json`.
pub fn load_cached_lyrics(base_dir: &Path, title: &str, artist: &str) -> Option<TrackLyrics> {
    let path = cache_file_path(base_dir, title, artist);
    let raw = fs::read_to_string(path).ok()?;
    let mut parsed: TrackLyrics = serde_json::from_str(&raw).ok()?;
    if parsed.lines.is_empty() {
        return None;
    }
    // Distinguish locally cached LRCLIB hits from manual edits
    if parsed.source != "manual" {
        parsed.source = "cache".to_string();
    }
    Some(parsed)
}

/// Saves `TrackLyrics` atomically into `<base_dir>/lyrics_cache/<key>.json`.
pub fn save_cached_lyrics(base_dir: &Path, lyrics: &TrackLyrics) -> std::io::Result<PathBuf> {
    let dir = lyrics_cache_dir(base_dir);
    fs::create_dir_all(&dir)?;
    let final_path = cache_file_path(base_dir, &lyrics.title, &lyrics.artist);
    let tmp_path = final_path.with_extension("json.tmp");

    let json = serde_json::to_string_pretty(lyrics)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;

    {
        let mut f = File::create(&tmp_path)?;
        f.write_all(json.as_bytes())?;
        f.flush()?;
    }

    if fs::rename(&tmp_path, &final_path).is_err() {
        fs::copy(&tmp_path, &final_path)?;
        let _ = fs::remove_file(&tmp_path);
    }

    Ok(final_path)
}

/// Parses user-edited LRC or plain lyrics text and stores it in local cache as `source: "manual"`.
pub fn save_custom_lyrics(
    base_dir: &Path,
    title: &str,
    artist: &str,
    raw_text: &str,
) -> std::io::Result<TrackLyrics> {
    let lines = parse_lrc(raw_text);
    let synced = lines.iter().any(|l| l.time_ms.is_some());
    let lyrics = TrackLyrics {
        title: title.trim().to_string(),
        artist: artist.trim().to_string(),
        synced,
        source: "manual".to_string(),
        lines,
    };
    save_cached_lyrics(base_dir, &lyrics)?;
    Ok(lyrics)
}

/// Checks local cache first; if not cached and `allow_online == true`, queries LRCLIB on a
/// background thread, caches the result locally, and invokes `on_done`.
pub fn fetch_lyrics_async(
    base_dir: PathBuf,
    title: String,
    artist: String,
    duration_secs: Option<i64>,
    allow_online: bool,
    on_done: impl FnOnce(Result<TrackLyrics, String>) + Send + 'static,
) {
    search_lyrics_async(
        base_dir,
        title,
        artist,
        duration_secs,
        allow_online,
        false,
        on_done,
    );
}

/// Same as `fetch_lyrics_async`, with `force_online` to bypass local cache (useful for
/// explicit user-triggered search in `LyricsModal`).
pub fn search_lyrics_async(
    base_dir: PathBuf,
    title: String,
    artist: String,
    duration_secs: Option<i64>,
    allow_online: bool,
    force_online: bool,
    on_done: impl FnOnce(Result<TrackLyrics, String>) + Send + 'static,
) {
    let _ = std::thread::Builder::new()
        .name("meja-digital-lyrics".into())
        .spawn(move || {
            let result = fetch_lyrics_blocking(
                &base_dir,
                &title,
                &artist,
                duration_secs,
                allow_online,
                force_online,
            );
            on_done(result);
        });
}

/// Synchronous lyrics resolution: cache first (unless `force_online`), then LRCLIB HTTPS GET.
pub fn fetch_lyrics_blocking(
    base_dir: &Path,
    title: &str,
    artist: &str,
    duration_secs: Option<i64>,
    allow_online: bool,
    force_online: bool,
) -> Result<TrackLyrics, String> {
    let orig_title = title.trim();
    let orig_artist = artist.trim();
    if orig_title.is_empty() && orig_artist.is_empty() {
        return Err("Judul lagu kosong".to_string());
    }

    if !force_online {
        if let Some(cached) = load_cached_lyrics(base_dir, orig_title, orig_artist) {
            return Ok(cached);
        }
    }

    if !allow_online {
        return Err("Lirik belum ada di cache lokal (mode offline aktif)".to_string());
    }

    let (clean_title, clean_artist) = clean_query_terms(orig_title, orig_artist);

    // 1. Exact endpoint: GET /api/get?artist_name=...&track_name=...
    if !clean_title.is_empty() && !clean_artist.is_empty() {
        let mut path = format!(
            "/api/get?artist_name={}&track_name={}",
            url_encode(&clean_artist),
            url_encode(&clean_title)
        );
        if let Some(d) = duration_secs {
            if d > 0 {
                let _ = write!(&mut path, "&duration={}", d);
            }
        }

        if let Ok((200, body)) = http_get_lrclib(&path) {
            if let Ok(rec) = serde_json::from_str::<LrcLibRecord>(&body) {
                if let Some(lyrics) = record_to_track_lyrics(&rec, orig_title, orig_artist) {
                    let _ = save_cached_lyrics(base_dir, &lyrics);
                    return Ok(lyrics);
                }
            }
        }
    }

    // 2. Search fallback: GET /api/search?q=...
    let combined_query = if clean_artist.is_empty() {
        clean_title.clone()
    } else if clean_title.is_empty() {
        clean_artist.clone()
    } else {
        format!("{} {}", clean_artist, clean_title)
    };

    let search_path = format!("/api/search?q={}", url_encode(&combined_query));
    let mut last_err: Option<String> = None;

    match http_get_lrclib(&search_path) {
        Ok((200, body)) => {
            if let Ok(records) = serde_json::from_str::<Vec<LrcLibRecord>>(&body) {
                if let Some(best) =
                    pick_best_lrclib_match(&records, &clean_title, &clean_artist, duration_secs)
                {
                    if let Some(lyrics) = record_to_track_lyrics(best, orig_title, orig_artist) {
                        let _ = save_cached_lyrics(base_dir, &lyrics);
                        return Ok(lyrics);
                    }
                }
            }
        }
        Ok((status, _)) => {
            last_err = Some(format!("LRCLIB mengembalikan HTTP {}", status));
        }
        Err(e) => {
            last_err = Some(e);
        }
    }

    // 3. Secondary title-only search fallback (helpful when browser reports channel name as artist)
    if !clean_artist.is_empty() && !clean_title.is_empty() && last_err.is_none() {
        let title_only_path = format!("/api/search?q={}", url_encode(&clean_title));
        if let Ok((200, body)) = http_get_lrclib(&title_only_path) {
            if let Ok(records) = serde_json::from_str::<Vec<LrcLibRecord>>(&body) {
                if let Some(best) =
                    pick_best_lrclib_match(&records, &clean_title, &clean_artist, duration_secs)
                {
                    if let Some(lyrics) = record_to_track_lyrics(best, orig_title, orig_artist) {
                        let _ = save_cached_lyrics(base_dir, &lyrics);
                        return Ok(lyrics);
                    }
                }
            }
        }
    }

    Err(last_err.unwrap_or_else(|| "Lirik tidak ditemukan di LRCLIB".to_string()))
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LrcLibRecord {
    #[serde(default)]
    track_name: Option<String>,
    #[serde(default)]
    artist_name: Option<String>,
    #[serde(default)]
    duration: Option<f64>,
    #[serde(default)]
    instrumental: Option<bool>,
    #[serde(default)]
    plain_lyrics: Option<String>,
    #[serde(default)]
    synced_lyrics: Option<String>,
}

fn record_to_track_lyrics(
    rec: &LrcLibRecord,
    orig_title: &str,
    orig_artist: &str,
) -> Option<TrackLyrics> {
    let synced_raw = rec
        .synced_lyrics
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let plain_raw = rec
        .plain_lyrics
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let (lines, synced) = if let Some(raw) = synced_raw {
        let parsed = parse_lrc(raw);
        if !parsed.is_empty() {
            let has_ts = parsed.iter().any(|l| l.time_ms.is_some());
            (parsed, has_ts)
        } else if let Some(p_raw) = plain_raw {
            (parse_lrc(p_raw), false)
        } else {
            return None;
        }
    } else if let Some(p_raw) = plain_raw {
        let parsed = parse_lrc(p_raw);
        if parsed.is_empty() {
            return None;
        }
        (parsed, false)
    } else {
        return None;
    };

    let final_title = if !orig_title.is_empty() {
        orig_title.to_string()
    } else {
        rec.track_name.clone().unwrap_or_default()
    };
    let final_artist = if !orig_artist.is_empty() {
        orig_artist.to_string()
    } else {
        rec.artist_name.clone().unwrap_or_default()
    };

    Some(TrackLyrics {
        title: final_title,
        artist: final_artist,
        synced,
        source: "lrclib".to_string(),
        lines,
    })
}

fn pick_best_lrclib_match<'a>(
    records: &'a [LrcLibRecord],
    clean_title: &str,
    clean_artist: &str,
    duration_secs: Option<i64>,
) -> Option<&'a LrcLibRecord> {
    let title_lc = clean_title.to_lowercase();
    let artist_lc = clean_artist.to_lowercase();

    records
        .iter()
        .filter(|r| {
            let has_synced = r
                .synced_lyrics
                .as_deref()
                .map(|s| !s.trim().is_empty())
                .unwrap_or(false);
            let has_plain = r
                .plain_lyrics
                .as_deref()
                .map(|s| !s.trim().is_empty())
                .unwrap_or(false);
            has_synced || has_plain
        })
        .max_by_key(|r| {
            let mut score: i64 = 0;

            let has_synced = r
                .synced_lyrics
                .as_deref()
                .map(|s| !s.trim().is_empty())
                .unwrap_or(false);
            if has_synced {
                score += 1_000;
            }
            if r.instrumental == Some(true) {
                score -= 200;
            }

            if let (Some(target_d), Some(rec_d)) = (duration_secs, r.duration) {
                if target_d > 0 && rec_d.is_finite() {
                    let diff = (rec_d.round() as i64 - target_d).abs();
                    if diff <= 2 {
                        score += 300;
                    } else if diff <= 8 {
                        score += 180;
                    } else if diff <= 20 {
                        score += 80;
                    } else {
                        score -= diff.min(120);
                    }
                }
            }

            if let Some(rt) = r.track_name.as_deref() {
                let rt_lc = rt.to_lowercase();
                if !title_lc.is_empty() {
                    if rt_lc == title_lc {
                        score += 200;
                    } else if rt_lc.contains(&title_lc) || title_lc.contains(&rt_lc) {
                        score += 100;
                    }
                }
            }

            if let Some(ra) = r.artist_name.as_deref() {
                let ra_lc = ra.to_lowercase();
                if !artist_lc.is_empty() {
                    if ra_lc == artist_lc {
                        score += 160;
                    } else if ra_lc.contains(&artist_lc) || artist_lc.contains(&ra_lc) {
                        score += 80;
                    }
                }
            }

            score
        })
}

/// Cleans browser/YouTube noise from `(title, artist)` strictly for search queries.
fn clean_query_terms(title: &str, artist: &str) -> (String, String) {
    let mut clean_artist = artist
        .trim()
        .strip_suffix(" - Topic")
        .or_else(|| artist.trim().strip_suffix(" - topic"))
        .unwrap_or(artist.trim())
        .trim()
        .to_string();

    let mut clean_title = strip_video_noise(title.trim());

    // If browser reported a generic source as artist and title is "Artist - Song", split it
    let artist_is_generic = clean_artist.is_empty()
        || matches!(
            clean_artist.to_ascii_lowercase().as_str(),
            "youtube" | "youtube music" | "chrome" | "edge" | "firefox" | "brave"
        );
    if artist_is_generic {
        if let Some((left, right)) = clean_title.split_once(" - ") {
            let l = left.trim();
            let r = right.trim();
            if !l.is_empty() && !r.is_empty() {
                clean_artist = l.to_string();
                clean_title = r.to_string();
            }
        }
    }

    (clean_title, clean_artist)
}

fn strip_video_noise(input: &str) -> String {
    let mut s = input.to_string();
    // Remove trailing "| Official Video" style suffix
    if let Some((before, after)) = s.split_once('|') {
        let after_lc = after.to_ascii_lowercase();
        if after_lc.contains("official")
            || after_lc.contains("lyric")
            || after_lc.contains("video")
            || after_lc.contains("audio")
            || after_lc.contains("mv")
        {
            s = before.trim().to_string();
        }
    }

    // Strip common bracketed/parenthesized YouTube tags
    const NOISE_KEYWORDS: [&str; 9] = [
        "official",
        "music video",
        "lyric",
        "audio",
        "visualizer",
        "mv",
        "m/v",
        "4k",
        "hd",
    ];
    for (open, close) in [('(', ')'), ('[', ']')] {
        let mut out = String::with_capacity(s.len());
        let mut rest = s.as_str();
        while let Some(start) = rest.find(open) {
            out.push_str(&rest[..start]);
            let after_open = &rest[start + open.len_utf8()..];
            if let Some(end) = after_open.find(close) {
                let inside = &after_open[..end];
                let inside_lc = inside.to_ascii_lowercase();
                let is_noise = NOISE_KEYWORDS.iter().any(|kw| inside_lc.contains(kw));
                if !is_noise {
                    out.push(open);
                    out.push_str(inside);
                    out.push(close);
                }
                rest = &after_open[end + close.len_utf8()..];
            } else {
                out.push_str(&rest[start..]);
                rest = "";
                break;
            }
        }
        out.push_str(rest);
        s = out;
    }

    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// RFC 3986 percent-encoder for HTTPS query parameters (zero external crates).
pub fn url_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for &b in input.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            _ => {
                let _ = write!(&mut out, "%{:02X}", b);
            }
        }
    }
    out
}

#[cfg(target_os = "windows")]
fn http_get_lrclib(path_and_query: &str) -> Result<(u32, String), String> {
    use std::ffi::c_void;
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Foundation::GetLastError;
    use windows_sys::Win32::Networking::WinHttp::{
        WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest,
        WinHttpQueryDataAvailable, WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse,
        WinHttpSendRequest, WinHttpSetTimeouts, INTERNET_DEFAULT_HTTPS_PORT,
        WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
        WINHTTP_FLAG_SECURE, WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
    };

    struct WinHttpHandle(*mut c_void);

    impl Drop for WinHttpHandle {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    WinHttpCloseHandle(self.0);
                }
            }
        }
    }

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    let agent_w = to_wide(LRCLIB_USER_AGENT);
    let session_raw = unsafe {
        let h = WinHttpOpen(
            agent_w.as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            null(),
            null(),
            0,
        );
        if h.is_null() {
            WinHttpOpen(
                agent_w.as_ptr(),
                WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
                null(),
                null(),
                0,
            )
        } else {
            h
        }
    };
    if session_raw.is_null() {
        return Err(format!("WinHttpOpen gagal (kode {})", unsafe {
            GetLastError()
        }));
    }
    let session = WinHttpHandle(session_raw);

    unsafe {
        WinHttpSetTimeouts(session.0, 6_000, 6_000, 6_000, 10_000);
    }

    let host_w = to_wide(LRCLIB_HOST);
    let connect_raw = unsafe {
        WinHttpConnect(
            session.0,
            host_w.as_ptr(),
            INTERNET_DEFAULT_HTTPS_PORT,
            0,
        )
    };
    if connect_raw.is_null() {
        return Err(format!("WinHttpConnect gagal (kode {})", unsafe {
            GetLastError()
        }));
    }
    let connect = WinHttpHandle(connect_raw);

    let verb_w = to_wide("GET");
    let path_w = to_wide(path_and_query);
    let request_raw = unsafe {
        WinHttpOpenRequest(
            connect.0,
            verb_w.as_ptr(),
            path_w.as_ptr(),
            null(),
            null(),
            null(),
            WINHTTP_FLAG_SECURE,
        )
    };
    if request_raw.is_null() {
        return Err(format!("WinHttpOpenRequest gagal (kode {})", unsafe {
            GetLastError()
        }));
    }
    let request = WinHttpHandle(request_raw);

    let headers_w = to_wide("Accept: application/json\r\n");
    let headers_len = (headers_w.len().saturating_sub(1)) as u32;

    if unsafe {
        WinHttpSendRequest(
            request.0,
            headers_w.as_ptr(),
            headers_len,
            null(),
            0,
            0,
            0,
        )
    } == 0
    {
        return Err(format!("WinHttpSendRequest gagal (kode {})", unsafe {
            GetLastError()
        }));
    }

    if unsafe { WinHttpReceiveResponse(request.0, null_mut()) } == 0 {
        return Err(format!("WinHttpReceiveResponse gagal (kode {})", unsafe {
            GetLastError()
        }));
    }

    let mut status_code: u32 = 0;
    let mut status_len: u32 = std::mem::size_of::<u32>() as u32;
    let _ = unsafe {
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            null(),
            &mut status_code as *mut u32 as *mut c_void,
            &mut status_len,
            null_mut(),
        )
    };

    const MAX_BODY_BYTES: usize = 2 * 1024 * 1024;
    let mut body: Vec<u8> = Vec::new();
    loop {
        let mut available: u32 = 0;
        if unsafe { WinHttpQueryDataAvailable(request.0, &mut available) } == 0 {
            return Err(format!(
                "WinHttpQueryDataAvailable gagal (kode {})",
                unsafe { GetLastError() }
            ));
        }
        if available == 0 {
            break;
        }

        let to_read = (available as usize).min(64 * 1024);
        if body.len().saturating_add(to_read) > MAX_BODY_BYTES {
            return Err("Respons LRCLIB melebihi batas 2 MB".to_string());
        }

        let mut chunk = vec![0u8; to_read];
        let mut read_bytes: u32 = 0;
        if unsafe {
            WinHttpReadData(
                request.0,
                chunk.as_mut_ptr() as *mut c_void,
                to_read as u32,
                &mut read_bytes,
            )
        } == 0
        {
            return Err(format!("WinHttpReadData gagal (kode {})", unsafe {
                GetLastError()
            }));
        }
        if read_bytes == 0 {
            break;
        }
        body.extend_from_slice(&chunk[..read_bytes as usize]);
    }

    let text = String::from_utf8_lossy(&body).into_owned();
    Ok((status_code, text))
}

#[cfg(not(target_os = "windows"))]
fn http_get_lrclib(_path_and_query: &str) -> Result<(u32, String), String> {
    Err("Pengambilan lirik online LRCLIB (WinHTTP) hanya tersedia di Windows".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    fn temp_lyrics_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("meja_digital_lyrics_test_{}_{}", tag, nanos))
    }

    #[test]
    fn test_parse_lrc_multi_tag_formats_and_sorting() {
        let raw = "\u{feff}[ti:Hati-Hati di Jalan]\n\
                   [ar:Tulus]\n\
                   [offset:250]\n\
                   [01:02.50][00:12.50]Chorus bersama\n\
                   [00:17.250]Baris milidetik\n\
                   [00:22]Baris tanpa pecahan\n\
                   [00:05.5]Baris awal\n\
                   [00:30.00]   \n";

        let lines = parse_lrc(raw);
        assert_eq!(lines.len(), 5);
        assert_eq!(lines[0], LyricLine { time_ms: Some(5_500), text: "Baris awal".into() });
        assert_eq!(lines[1], LyricLine { time_ms: Some(12_500), text: "Chorus bersama".into() });
        assert_eq!(lines[2], LyricLine { time_ms: Some(17_250), text: "Baris milidetik".into() });
        assert_eq!(lines[3], LyricLine { time_ms: Some(22_000), text: "Baris tanpa pecahan".into() });
        assert_eq!(lines[4], LyricLine { time_ms: Some(62_500), text: "Chorus bersama".into() });
    }

    #[test]
    fn test_parse_lrc_plain_text_fallback() {
        let raw = "[ti:Lagu Polos]\n\
                   [ar:Star Champs]\n\
                   Baris pertama tanpa waktu\n\
                   \n\
                   [Chorus]\n\
                   Baris kedua polos\n";

        let lines = parse_lrc(raw);
        assert_eq!(lines.len(), 3);
        assert!(lines.iter().all(|l| l.time_ms.is_none()));
        assert_eq!(lines[0].text, "Baris pertama tanpa waktu");
        assert_eq!(lines[1].text, "[Chorus]");
        assert_eq!(lines[2].text, "Baris kedua polos");
    }

    #[test]
    fn test_active_line_index_and_triplet() {
        let synced = TrackLyrics {
            title: "Test".into(),
            artist: "Artist".into(),
            synced: true,
            source: "lrclib".into(),
            lines: parse_lrc("[00:10.00]Satu\n[00:20.00]Dua\n[00:30.00]Tiga"),
        };

        assert_eq!(active_line_index(&synced, 5_000), None);
        assert_eq!(active_line_index(&synced, 10_000), Some(0));
        assert_eq!(active_line_index(&synced, 19_999), Some(0));
        assert_eq!(active_line_index(&synced, 20_000), Some(1));
        assert_eq!(active_line_index(&synced, 99_000), Some(2));

        assert_eq!(
            lyrics_triplet(&synced, 5_000),
            (String::new(), "...".into(), "Satu".into())
        );
        assert_eq!(
            lyrics_triplet(&synced, 25_000),
            ("Satu".into(), "Dua".into(), "Tiga".into())
        );

        let unsynced = TrackLyrics {
            title: "Plain".into(),
            artist: "Artist".into(),
            synced: false,
            source: "manual".into(),
            lines: parse_lrc("Baris A\nBaris B"),
        };
        assert_eq!(active_line_index(&unsynced, 15_000), None);
        assert_eq!(
            lyrics_triplet(&unsynced, 15_000),
            (String::new(), "Baris A".into(), "Baris B".into())
        );
    }

    #[test]
    fn test_cache_roundtrip_and_custom_manual_lyrics() {
        let dir = temp_lyrics_dir("roundtrip");

        // 1. Save custom synced lyrics -> source == "manual"
        let saved = save_custom_lyrics(
            &dir,
            "Hati-Hati di Jalan",
            "Tulus",
            "[00:10.00]Perjalanan\n[00:15.50]Membawamu",
        )
        .expect("custom lyrics must save");
        assert!(saved.synced);
        assert_eq!(saved.source, "manual");
        assert_eq!(saved.lines.len(), 2);

        // 2. Reload from cache -> preserves manual source & lines
        let loaded =
            load_cached_lyrics(&dir, "Hati-Hati di Jalan", "Tulus").expect("must hit cache");
        assert_eq!(loaded, saved);

        // 3. Offline fetch_lyrics_async hits cache immediately with allow_online = false
        let (tx, rx) = mpsc::channel();
        fetch_lyrics_async(
            dir.clone(),
            "Hati-Hati di Jalan".into(),
            "Tulus".into(),
            Some(240),
            false,
            move |res| {
                let _ = tx.send(res);
            },
        );
        let fetched = rx
            .recv_timeout(Duration::from_secs(3))
            .expect("callback must fire")
            .expect("cached lyrics must succeed offline");
        assert_eq!(fetched.source, "manual");
        assert_eq!(fetched.lines.len(), 2);

        // 4. LRCLIB cached record returns source == "cache" on reload
        let lrclib_sample = TrackLyrics {
            title: "Yellow".into(),
            artist: "Coldplay".into(),
            synced: true,
            source: "lrclib".into(),
            lines: parse_lrc("[00:35.00]Look at the stars"),
        };
        save_cached_lyrics(&dir, &lrclib_sample).expect("must write lrclib cache");
        let reloaded_lrc = load_cached_lyrics(&dir, "Yellow", "Coldplay").expect("must load");
        assert_eq!(reloaded_lrc.source, "cache");
        assert_eq!(reloaded_lrc.lines[0].text, "Look at the stars");

        // 5. Unicode-only titles get distinct collision-free keys
        assert_ne!(cache_key("夜に駆ける", "YOASOBI"), cache_key("群青", "YOASOBI"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_lrclib_best_match_prefers_synced_and_closest_duration() {
        let json = r#"[
            {
                "trackName": "Yellow",
                "artistName": "Coldplay",
                "duration": 267.0,
                "instrumental": false,
                "plainLyrics": "Look at the stars",
                "syncedLyrics": null
            },
            {
                "trackName": "Yellow (Live)",
                "artistName": "Coldplay",
                "duration": 340.0,
                "instrumental": false,
                "plainLyrics": "Look at the stars",
                "syncedLyrics": "[00:40.00]Look at the stars"
            },
            {
                "trackName": "Yellow",
                "artistName": "Coldplay",
                "duration": 269.0,
                "instrumental": false,
                "plainLyrics": "Look at the stars",
                "syncedLyrics": "[00:35.00]Look at the stars"
            }
        ]"#;

        let records: Vec<LrcLibRecord> = serde_json::from_str(json).unwrap();
        let best = pick_best_lrclib_match(&records, "Yellow", "Coldplay", Some(268)).unwrap();
        assert_eq!(best.duration, Some(269.0));
        assert_eq!(
            best.synced_lyrics.as_deref(),
            Some("[00:35.00]Look at the stars")
        );
    }

    #[test]
    fn test_clean_query_terms_and_url_encode() {
        let (t, a) = clean_query_terms("Tulus - Hati-Hati di Jalan (Official Music Video)", "YouTube");
        assert_eq!(a, "Tulus");
        assert_eq!(t, "Hati-Hati di Jalan");

        let (t2, a2) = clean_query_terms("Yellow [Official Audio] | Coldplay", "Coldplay - Topic");
        assert_eq!(a2, "Coldplay");
        assert_eq!(t2, "Yellow | Coldplay");

        assert_eq!(url_encode("Hati-Hati di Jalan"), "Hati-Hati%20di%20Jalan");
        assert_eq!(url_encode("A&B=C+D"), "A%26B%3DC%2BD");
    }
}
