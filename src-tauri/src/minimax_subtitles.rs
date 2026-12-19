use std::path::Path;

use anyhow::{anyhow, Context, Result};
use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimedWord {
    pub text: String,
    pub start_ms: u64,
    pub end_ms: u64,
}

/// Parse MiniMax `subtitle_file` JSON (ms timestamps, sentence or word granularity).
pub fn parse_minimax_subtitles(bytes: &[u8]) -> Result<Vec<TimedWord>> {
    parse_minimax_subtitles_with_duration(bytes, None)
}

pub fn parse_minimax_subtitles_with_duration(
    bytes: &[u8],
    audio_duration_ms: Option<u64>,
) -> Result<Vec<TimedWord>> {
    let root: Value = serde_json::from_slice(bytes).context("parse subtitle json")?;
    let mut words = Vec::new();
    collect_words_from_value(&root, &mut words);
    if words.is_empty() {
        return Err(anyhow!("subtitle json contained no timed words"));
    }
    words.sort_by_key(|w| w.start_ms);
    if let Some(dur) = audio_duration_ms {
        normalize_timestamp_units(&mut words, dur);
    }
    normalize_word_timings(&mut words);
    Ok(words)
}

/// MiniMax may return seconds (floats) or milliseconds — align to audio length.
pub fn normalize_timestamp_units(words: &mut [TimedWord], audio_duration_ms: u64) {
    if words.is_empty() || audio_duration_ms < 200 {
        return;
    }
    let max_end = words.iter().map(|w| w.end_ms).max().unwrap_or(0);
    if max_end == 0 {
        return;
    }
    // Values like 0–12 with 8s audio → seconds stored as integers.
    if max_end < audio_duration_ms / 4 && max_end <= 600 {
        let scaled_max = max_end.saturating_mul(1000);
        if scaled_max <= audio_duration_ms.saturating_add(audio_duration_ms / 2) {
            for w in words.iter_mut() {
                w.start_ms = w.start_ms.saturating_mul(1000);
                w.end_ms = w.end_ms.saturating_mul(1000);
            }
        }
    }
}

fn collect_words_from_value(value: &Value, out: &mut Vec<TimedWord>) {
    match value {
        Value::Array(items) => {
            for item in items {
                push_segment_words(item, out);
            }
        }
        Value::Object(map) => {
            for key in [
                "words",
                "word_list",
                "timestamped_words",
                "subtitles",
                "sentences",
                "sentence_list",
                "items",
                "data",
                "segments",
                "subtitle",
                "result",
            ] {
                if let Some(arr) = map.get(key).and_then(|v| v.as_array()) {
                    for item in arr {
                        push_segment_words(item, out);
                    }
                    if !out.is_empty() {
                        return;
                    }
                }
            }
            // Some API responses wrap JSON as a string.
            for key in ["subtitle", "data", "content"] {
                if let Some(s) = map.get(key).and_then(|v| v.as_str()) {
                    if let Ok(inner) = serde_json::from_str::<Value>(s) {
                        collect_words_from_value(&inner, out);
                        if !out.is_empty() {
                            return;
                        }
                    }
                }
            }
            push_segment_words(value, out);
        }
        _ => {}
    }
}

fn push_segment_words(segment: &Value, out: &mut Vec<TimedWord>) {
    if let Some(nested) = segment
        .get("words")
        .or_else(|| segment.get("word_list"))
        .or_else(|| segment.get("timestamped_words"))
        .and_then(|v| v.as_array())
    {
        for word in nested {
            if let Some(tw) = word_from_object(word) {
                out.push(tw);
            }
        }
        return;
    }

    if let Some(text) = text_field(segment) {
        if let Some((start, end)) = timing_pair(segment) {
            out.push(TimedWord {
                text,
                start_ms: start,
                end_ms: end.max(start + 1),
            });
        }
    }
}

fn word_from_object(obj: &Value) -> Option<TimedWord> {
    let text = token_text_field(obj)?;
    let (start, end) = timing_pair(obj)?;
    Some(TimedWord {
        text,
        start_ms: start,
        end_ms: end.max(start + 1),
    })
}

/// MiniMax uses whitespace-only timed tokens as word boundaries. They must
/// survive parsing so `merge_subwords_to_words` can close the current word.
fn token_text_field(obj: &Value) -> Option<String> {
    for key in ["word", "text", "content", "token", "value"] {
        if let Some(s) = obj.get(key).and_then(|v| v.as_str()) {
            if !s.is_empty() {
                return Some(s.to_string());
            }
        }
    }
    None
}

fn text_field(obj: &Value) -> Option<String> {
    for key in ["word", "text", "content", "token", "value"] {
        if let Some(s) = obj.get(key).and_then(|v| v.as_str()) {
            let trimmed = s.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }
    None
}

fn timing_pair(obj: &Value) -> Option<(u64, u64)> {
    let start = read_time_ms(
        obj,
        &[
            "time_begin",
            "timeBegin",
            "timestamp_begin",
            "timestampBegin",
            "start_time",
            "startTime",
            "start_ms",
            "startMs",
            "begin_time",
            "beginTime",
            "begin",
            "start",
            "from",
        ],
    )?;
    let end = read_time_ms(
        obj,
        &[
            "time_end",
            "timeEnd",
            "timestamp_end",
            "timestampEnd",
            "end_time",
            "endTime",
            "end_ms",
            "endMs",
            "finish_time",
            "finishTime",
            "end",
            "to",
        ],
    )
    .unwrap_or(start);
    Some((start, end))
}

fn read_time_ms(obj: &Value, keys: &[&str]) -> Option<u64> {
    for key in keys {
        if let Some(v) = obj.get(*key) {
            if let Some(ms) = value_to_ms(v) {
                return Some(ms);
            }
        }
    }
    None
}

fn value_to_ms(v: &Value) -> Option<u64> {
    match v {
        Value::Number(n) => {
            let raw = n.as_f64()?;
            if raw < 0.0 {
                return None;
            }
            // MiniMax `subtitle_file` JSON always carries ms.
            //
            // Historical bug: the parser used to treat any non-integer f64
            // below 3600 as seconds and multiply by 1000. This was wrong:
            // MiniMax serializes *all* numbers as JSON floats — including
            // sub-millisecond values like 42.666666666666664 ms (a fraction of
            // one frame at 24fps). Per-token ms-vs-seconds is not decidable
            // without an audio_duration reference, so the heuristic now lives
            // only in `normalize_timestamp_units` (where it has the context).
            Some(raw.round() as u64)
        }
        Value::String(s) => {
            let trimmed = s.trim();
            if trimmed.is_empty() {
                return None;
            }
            if trimmed.contains(':') {
                parse_clock_ms(trimmed)
            } else if let Ok(v) = trimmed.parse::<f64>() {
                value_to_ms(&Value::from(v))
            } else {
                None
            }
        }
        _ => None,
    }
}

fn parse_clock_ms(clock: &str) -> Option<u64> {
    let parts: Vec<&str> = clock.split(':').collect();
    if parts.len() != 3 {
        return None;
    }
    let hours: u64 = parts[0].parse().ok()?;
    let minutes: u64 = parts[1].parse().ok()?;
    let seconds: f64 = parts[2].replace(',', ".").parse().ok()?;
    Some(hours * 3_600_000 + minutes * 60_000 + (seconds * 1000.0).round() as u64)
}

fn normalize_word_timings(words: &mut [TimedWord]) {
    for w in words.iter_mut() {
        if w.end_ms <= w.start_ms {
            w.end_ms = w.start_ms + 80;
        }
    }
}

/// Convert MiniMax words/sentences to SRT (one cue per word) for ffmpeg `-vf subtitles=`.
///
/// Returns the body (UTF-8, CRLF line endings, BOM-free) so it can also be reused
/// without touching the filesystem.
pub fn format_srt(words: &[TimedWord]) -> String {
    let mut out = String::new();
    for (idx, word) in words.iter().enumerate() {
        let start = word.start_ms;
        let end = word.end_ms.max(start + 1);
        out.push_str(&format!("{}\n", idx + 1));
        out.push_str(&format!(
            "{} --> {}\n",
            ms_to_srt_time(start),
            ms_to_srt_time(end),
        ));
        let line = srt_normalize(&word.text);
        if line.is_empty() {
            out.push_str("\u{00A0}\n\n");
        } else {
            out.push_str(&line);
            out.push_str("\n\n");
        }
    }
    out
}

fn ms_to_srt_time(ms: u64) -> String {
    let total = ms;
    let hours = total / 3_600_000;
    let minutes = (total / 60_000) % 60;
    let seconds = (total / 1_000) % 60;
    let millis = total % 1_000;
    format!("{:02}:{:02}:{:02},{:03}", hours, minutes, seconds, millis)
}

fn srt_normalize(text: &str) -> String {
    text.replace('\r', " ")
        .replace('\n', " ")
        .trim()
        .to_string()
}

/// Group consecutive non-whitespace MiniMax sub-word tokens (phonemes,
/// individual letters, syllables) into whole-word `TimedWord` entries.
///
/// MiniMax's `subtitle_file` JSON for the `Word` granularity mode actually
/// ships per-phoneme tokens in `timestamped_words`, not whole words. Eg.
/// "Słuchajcie," comes in as: `S` `ł` `u` `cha` `j` `c` `ie` `,`, with each
/// token carrying its own `time_begin` / `time_end`. Whitespace-only tokens
/// (literal `" "`) are emitted between words and serve as boundary markers.
///
/// This function walks the token stream and merges adjacent non-whitespace
/// tokens into a single `TimedWord` whose text is the concatenation of the
/// sub-tokens and whose [start_ms, end_ms] span the merged range. Empty
/// sub-words (cues that are pure whitespace) are dropped.
///
/// The output preserves the original order and is suitable as input to
/// [`format_srt`] / [`write_karaoke_ass_with_layout`] for true word-level
/// subtitles (or word-level karaoke effects via `\kf`).
pub fn merge_subwords_to_words(words: &[TimedWord]) -> Vec<TimedWord> {
    let mut out: Vec<TimedWord> = Vec::new();
    let mut current_text = String::new();
    let mut current_start: Option<u64> = None;
    let mut current_end: Option<u64> = None;

    for w in words {
        let text_trimmed = w.text.trim();
        if text_trimmed.is_empty() {
            // Whitespace (or empty) token: closes any current word.
            if let (Some(start), Some(_)) = (current_start, current_end) {
                let text = current_text.trim().to_string();
                if !text.is_empty() {
                    let end = current_end.unwrap_or(start);
                    out.push(TimedWord {
                        text,
                        start_ms: start,
                        end_ms: end.max(start + 1),
                    });
                }
            }
            current_text.clear();
            current_start = None;
            current_end = None;
            continue;
        }
        if current_start.is_none() {
            current_start = Some(w.start_ms);
        }
        current_text.push_str(&w.text);
        current_end = Some(w.end_ms.max(current_start.unwrap_or(0)));
    }

    // Flush a trailing word that has no trailing whitespace.
    if let Some(start) = current_start {
        let text = current_text.trim().to_string();
        if !text.is_empty() {
            let end = current_end.unwrap_or(start);
            out.push(TimedWord {
                text,
                start_ms: start,
                end_ms: end.max(start + 1),
            });
        }
    }
    out
}

/// Apply provider timings to the exact text that was sent to TTS.
///
/// MiniMax subtitle JSON is treated only as a timing track. Its text may be
/// split into phonemes, normalized by the provider, or otherwise differ from
/// the generation text. The returned words always come from `source_text`;
/// their boundaries are projected onto the timed provider text by character
/// position, preserving pauses between adjacent MiniMax cues.
pub fn apply_timings_to_source_text(
    source_text: &str,
    timing_words: &[TimedWord],
) -> Vec<TimedWord> {
    let source_words: Vec<String> = source_text
        .split_whitespace()
        .map(str::trim)
        .filter(|word| !word.is_empty())
        .map(str::to_string)
        .collect();
    let timed: Vec<(&TimedWord, usize)> = timing_words
        .iter()
        .filter_map(|word| {
            let units = visible_char_count(&word.text);
            (units > 0).then_some((word, units))
        })
        .collect();
    if source_words.is_empty() || timed.is_empty() {
        return Vec::new();
    }

    let source_units: Vec<usize> = source_words
        .iter()
        .map(|word| visible_char_count(word).max(1))
        .collect();
    let total_source_units = source_units.iter().sum::<usize>().max(1);
    let total_timing_units = timed.iter().map(|(_, units)| *units).sum::<usize>().max(1);
    let mut source_cursor = 0usize;

    source_words
        .into_iter()
        .zip(source_units)
        .map(|(text, units)| {
            let start_ms = time_at_source_boundary(
                &timed,
                source_cursor,
                total_source_units,
                total_timing_units,
                BoundarySide::Start,
            );
            source_cursor += units;
            let end_ms = time_at_source_boundary(
                &timed,
                source_cursor,
                total_source_units,
                total_timing_units,
                BoundarySide::End,
            )
            .max(start_ms + 1);
            TimedWord {
                text,
                start_ms,
                end_ms,
            }
        })
        .collect()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum BoundarySide {
    Start,
    End,
}

fn visible_char_count(text: &str) -> usize {
    text.chars().filter(|c| !c.is_whitespace()).count()
}

fn time_at_source_boundary(
    timed: &[(&TimedWord, usize)],
    source_offset: usize,
    total_source_units: usize,
    total_timing_units: usize,
    side: BoundarySide,
) -> u64 {
    if source_offset == 0 {
        return timed[0].0.start_ms;
    }
    if source_offset >= total_source_units {
        return timed.last().map(|(word, _)| word.end_ms).unwrap_or(0);
    }

    let target = source_offset as f64 * total_timing_units as f64 / total_source_units as f64;
    let mut cursor = 0usize;
    for (word, units) in timed {
        let next = cursor + *units;
        let contains = target < next as f64 || (side == BoundarySide::End && target <= next as f64);
        if contains {
            let fraction = ((target - cursor as f64) / *units as f64).clamp(0.0, 1.0);
            let duration = word.end_ms.saturating_sub(word.start_ms) as f64;
            return word.start_ms + (duration * fraction).round() as u64;
        }
        cursor = next;
    }

    timed.last().map(|(word, _)| word.end_ms).unwrap_or(0)
}

/// Evenly distribute words across audio duration when MiniMax subtitles are missing.
pub fn estimate_word_timings_from_text(text: &str, duration_ms: u64) -> Vec<TimedWord> {
    let parts: Vec<String> = text
        .split_whitespace()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect();
    if parts.is_empty() || duration_ms == 0 {
        return Vec::new();
    }
    let total_chars: usize = parts.iter().map(|p| p.len()).sum::<usize>().max(1);
    let mut cursor = 0u64;
    let mut out = Vec::with_capacity(parts.len());
    for (i, part) in parts.iter().enumerate() {
        let share = part.len();
        let word_dur = if i + 1 == parts.len() {
            duration_ms.saturating_sub(cursor)
        } else {
            (duration_ms * share as u64) / total_chars as u64
        }
        .max(60);
        out.push(TimedWord {
            text: part.clone(),
            start_ms: cursor,
            end_ms: cursor + word_dur,
        });
        cursor += word_dur;
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KaraokeScrollMode {
    /// One line at a time, word fill (`\\kf`) — original WhatsApp karaoke.
    Classic,
    /// Active line in the center; neighbors faded; discrete scroll by one line.
    LineFocus,
    /// Tight wrapped block, justified gaps, continuous upward scroll.
    Smooth,
}

impl KaraokeScrollMode {
    pub fn parse(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "line-focus" | "line_focus" | "line" => Self::LineFocus,
            "smooth" | "smooth-justify" | "justify" => Self::Smooth,
            _ => Self::Classic,
        }
    }
}

/// Layout for karaoke ASS (clip rect is PlayRes pixels).
#[derive(Debug, Clone)]
pub struct KaraokeAssLayout {
    pub play_res_x: u32,
    pub play_res_y: u32,
    pub font_size: u32,
    pub font_name: String,
    pub primary_color: String,
    pub highlight_color: String,
    pub background_color: String,
    pub background_opacity: f32,
    pub outline: u32,
    pub highlight_mode: String,
    pub margin_v: u32,
    pub clip: Option<(u32, u32, u32, u32)>,
    pub scroll_mode: KaraokeScrollMode,
    pub audio_end_ms: Option<u64>,
}

#[cfg(test)]
impl KaraokeAssLayout {
    pub fn classic(play_res_x: u32, play_res_y: u32, font_size: u32, margin_v: u32) -> Self {
        Self {
            play_res_x,
            play_res_y,
            font_size,
            font_name: subtitle_font_name().to_string(),
            primary_color: "#A8B0C0".to_string(),
            highlight_color: "#FFD700".to_string(),
            background_color: "#000000".to_string(),
            background_opacity: 0.55,
            outline: 3,
            highlight_mode: "smooth".to_string(),
            margin_v,
            clip: None,
            scroll_mode: KaraokeScrollMode::Classic,
            audio_end_ms: None,
        }
    }
}

/// Build karaoke ASS — full line with gold fill per word (`\kf`), below the cover art.
#[cfg(test)]
pub fn write_karaoke_ass(words: &[TimedWord], dest: &Path, video_height: u32) -> Result<()> {
    write_karaoke_ass_styled(
        words,
        dest,
        video_height,
        720,
        40,
        62u32.min(video_height.saturating_sub(120)),
    )
}

#[cfg(test)]
pub fn write_karaoke_ass_styled(
    words: &[TimedWord],
    dest: &Path,
    video_height: u32,
    play_res_x: u32,
    font_size: u32,
    margin_v: u32,
) -> Result<()> {
    write_karaoke_ass_with_layout(
        words,
        dest,
        &KaraokeAssLayout::classic(play_res_x, video_height, font_size, margin_v),
    )
}

pub fn write_karaoke_ass_with_layout(
    words: &[TimedWord],
    dest: &Path,
    layout: &KaraokeAssLayout,
) -> Result<()> {
    let font = layout.font_name.trim();
    let font = if font.is_empty() {
        subtitle_font_name()
    } else {
        font
    };
    let font_size = layout.font_size.max(12);
    let primary_color = ass_color(&layout.primary_color, 1.0);
    let highlight_color = ass_color(&layout.highlight_color, 1.0);
    let background_color = ass_color(&layout.background_color, layout.background_opacity);
    let margin_v = layout.margin_v.min(layout.play_res_y.saturating_sub(80));
    let alignment = match layout.scroll_mode {
        KaraokeScrollMode::Classic => 2,
        _ => 5,
    };
    let events = match layout.scroll_mode {
        KaraokeScrollMode::Classic => classic_events(words, layout),
        KaraokeScrollMode::LineFocus => line_focus_events(words, layout),
        KaraokeScrollMode::Smooth => smooth_events(words, layout),
    };

    let script = format!(
        "[Script Info]\n\
         ScriptType: v4.00+\n\
         PlayResX: {}\n\
         PlayResY: {}\n\
         WrapStyle: 0\n\
         ScaledBorderAndShadow: yes\n\
         \n\
         [V4+ Styles]\n\
         Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\n\
         Style: Karaoke,{font},{font_size},{primary_color},{highlight_color},&H101010,{background_color},0,0,0,0,100,100,0,0,3,{},0,{alignment},40,40,{margin_v},1\n\
         \n\
         [Events]\n\
         Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n\
         {events}",
        layout.play_res_x, layout.play_res_y, layout.outline,
    );

    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).context("create ass dir")?;
    }
    std::fs::write(dest, script).context("write ass subtitles")?;
    Ok(())
}

fn classic_events(words: &[TimedWord], layout: &KaraokeAssLayout) -> String {
    let lines = group_words_into_lines(words, 34, 8);
    let mut events = String::new();
    for line in lines {
        if line.is_empty() {
            continue;
        }
        let (start_ms, end_ms) = line_span(&line);
        events.push_str(&format!(
            "Dialogue: 0,{},{},Karaoke,,0,0,0,,{}\n",
            ms_to_ass_time(start_ms),
            ms_to_ass_time(end_ms.max(start_ms + 40)),
            karaoke_fill_text(&line, false, 0, &layout.highlight_mode),
        ));
    }
    events
}

fn line_focus_events(words: &[TimedWord], layout: &KaraokeAssLayout) -> String {
    let (clip_x, clip_y, clip_w, clip_h) = layout.clip.unwrap_or((
        40,
        layout.play_res_y.saturating_sub(200),
        layout.play_res_x.saturating_sub(80),
        200,
    ));
    let max_chars = max_chars_for_width(clip_w, layout.font_size);
    let lines = group_words_into_lines(words, max_chars, 10);
    if lines.is_empty() {
        return String::new();
    }

    let fs = layout.font_size.max(12);
    let line_h = ((fs as f32) * 1.55).round().max(fs as f32 + 8.0);
    let radius = visible_radius(clip_h, line_h);
    let cx = clip_x + clip_w / 2;
    let center_y = clip_y + clip_h / 2;
    let clip = clip_tag(clip_x, clip_y, clip_w, clip_h);
    let mut events = String::new();

    for (i, line) in lines.iter().enumerate() {
        if line.is_empty() {
            continue;
        }
        let start_ms = line[0].start_ms;
        let end_ms = lines
            .get(i + 1)
            .and_then(|next| next.first())
            .map(|w| w.start_ms)
            .unwrap_or_else(|| line_span(line).1);
        let end_ms = end_ms
            .max(start_ms + 80)
            .min(layout.audio_end_ms.unwrap_or(u64::MAX).max(start_ms + 80));
        let hold = end_ms.saturating_sub(start_ms);
        let move_ms = if i == 0 {
            0
        } else {
            220u64.min(hold / 4).max(80)
        };

        for d in -(radius as i32)..=(radius as i32) {
            let idx = i as i32 + d;
            if idx < 0 || idx as usize >= lines.len() {
                continue;
            }
            let neighbor = &lines[idx as usize];
            let y_to = (center_y as f32 + d as f32 * line_h).round() as i32;
            let y_from = if move_ms == 0 {
                y_to
            } else {
                (center_y as f32 + (d + 1) as f32 * line_h).round() as i32
            };
            let dist = d.unsigned_abs();
            let is_active = d == 0;
            let alpha = match dist {
                0 => "00",
                1 => "70",
                _ => "B4",
            };
            let neighbor_fs = if is_active {
                fs
            } else {
                ((fs as f32) * 0.84).round() as u32
            };
            let pos = if move_ms == 0 || y_from == y_to {
                format!("\\pos({cx},{y_to})")
            } else {
                format!("\\move({cx},{y_from},{cx},{y_to},0,{move_ms})")
            };
            let bold = if is_active { "\\b1" } else { "\\b0" };
            let color = if is_active {
                "\\c&H00FFFFFF&"
            } else {
                "\\c&H00C0C8D0&"
            };
            let text = if is_active {
                karaoke_fill_text(neighbor, false, 0, &layout.highlight_mode)
            } else {
                plain_line_text(neighbor, false, 0)
            };
            let layer = if is_active { 2 } else { 0 };
            events.push_str(&format!(
                "Dialogue: {layer},{},{},Karaoke,,0,0,0,,{{{pos}{clip}\\an5\\fs{neighbor_fs}{bold}{color}\\alpha&H{alpha}&}}{text}\n",
                ms_to_ass_time(start_ms),
                ms_to_ass_time(end_ms),
            ));
        }
    }
    events
}

fn smooth_events(words: &[TimedWord], layout: &KaraokeAssLayout) -> String {
    let (clip_x, clip_y, clip_w, clip_h) = layout.clip.unwrap_or((
        40,
        layout.play_res_y.saturating_sub(220),
        layout.play_res_x.saturating_sub(80),
        220,
    ));
    let max_chars = max_chars_for_width(clip_w, layout.font_size);
    let lines = group_words_into_lines(words, max_chars, 14);
    if lines.is_empty() {
        return String::new();
    }

    let fs = layout.font_size.max(12);
    let line_h = ((fs as f32) * 1.18).round().max(fs as f32 + 2.0);
    let n = lines.len() as f32;
    let content_h = n * line_h;
    let view_h = clip_h as f32;
    let scroll = if content_h > view_h {
        content_h - view_h + line_h
    } else {
        0.0
    };
    let y0 = if scroll <= 0.0 {
        clip_y as f32 + (view_h - content_h).max(0.0) / 2.0
    } else {
        clip_y as f32 + 4.0
    };
    let duration_ms = layout
        .audio_end_ms
        .or_else(|| lines.last().and_then(|l| l.last().map(|w| w.end_ms)))
        .unwrap_or(1000)
        .max(200);
    let cx = clip_x + clip_w / 2;
    let clip = clip_tag(clip_x, clip_y, clip_w, clip_h);
    let mut events = String::new();

    for (i, line) in lines.iter().enumerate() {
        if line.is_empty() {
            continue;
        }
        let is_last = i + 1 == lines.len();
        let y_start = y0 + i as f32 * line_h + line_h / 2.0;
        let y_end = y_start - scroll;
        let y1 = y_start.round() as i32;
        let y2 = y_end.round() as i32;
        let dim_text = plain_line_text(line, !is_last, max_chars)
            .trim_end()
            .to_string();
        let move_full = if scroll <= 0.5 {
            format!("\\pos({cx},{y1})")
        } else {
            format!("\\move({cx},{y1},{cx},{y2})")
        };
        events.push_str(&format!(
            "Dialogue: 0,{},{},Karaoke,,0,0,0,,{{{move_full}{clip}\\an5\\fs{fs}\\c&H00B0B8C4&\\alpha&H78&}}{}\n",
            ms_to_ass_time(0),
            ms_to_ass_time(duration_ms),
            dim_text,
        ));

        let (line_start, line_end) = line_span(line);
        let line_end = line_end.max(line_start + 40).min(duration_ms);
        let p0 = (line_start as f32) / (duration_ms as f32);
        let p1 = (line_end as f32) / (duration_ms as f32);
        let hy1 = (y_start - scroll * p0).round() as i32;
        let hy2 = (y_start - scroll * p1).round() as i32;
        let highlight_move = if (hy1 - hy2).abs() < 1 {
            format!("\\pos({cx},{hy1})")
        } else {
            format!("\\move({cx},{hy1},{cx},{hy2})")
        };
        let karaoke = karaoke_fill_text(line, !is_last, max_chars, &layout.highlight_mode);
        events.push_str(&format!(
            "Dialogue: 1,{},{},Karaoke,,0,0,0,,{{{highlight_move}{clip}\\an5\\fs{fs}\\b1\\c&H00FFFFFF&\\alpha&H00&}}{karaoke}\n",
            ms_to_ass_time(line_start),
            ms_to_ass_time(line_end),
        ));
    }
    events
}

fn visible_radius(clip_h: u32, line_h: f32) -> u32 {
    if line_h <= 1.0 {
        return 1;
    }
    let fit = (clip_h as f32 / line_h).floor() as i32;
    if fit >= 5 {
        2
    } else if fit >= 3 {
        1
    } else {
        0
    }
}

fn max_chars_for_width(width: u32, font_size: u32) -> usize {
    let char_w = (font_size as f32 * 0.52).max(7.0);
    let usable = width.saturating_sub(28) as f32;
    ((usable / char_w) as usize).clamp(12, 72)
}

fn clip_tag(x: u32, y: u32, w: u32, h: u32) -> String {
    format!(
        "\\clip({},{},{},{})",
        x,
        y,
        x.saturating_add(w),
        y.saturating_add(h)
    )
}

fn line_span(line: &[TimedWord]) -> (u64, u64) {
    let start = line.first().map(|w| w.start_ms).unwrap_or(0);
    let end = line.last().map(|w| w.end_ms).unwrap_or(start);
    (start, end.max(start + 40))
}

fn karaoke_fill_text(
    line: &[TimedWord],
    justify: bool,
    target_chars: usize,
    highlight_mode: &str,
) -> String {
    let gaps = justify_gap_spaces(line, justify, target_chars);
    let mut out = String::new();
    for (i, word) in line.iter().enumerate() {
        let dur_cs = ((word.end_ms.saturating_sub(word.start_ms)).max(40) / 10) as i64;
        let tag = if highlight_mode.eq_ignore_ascii_case("word") {
            "k"
        } else {
            "kf"
        };
        out.push_str(&format!("{{\\{tag}{dur_cs}}}{}", ass_escape(&word.text)));
        if i + 1 < line.len() {
            let spaces = gaps.get(i).copied().unwrap_or(1).max(1);
            out.push_str(&" ".repeat(spaces));
        }
    }
    out
}

fn ass_color(value: &str, opacity: f32) -> String {
    let raw = value.trim().trim_start_matches('#');
    let expanded = if raw.len() == 3 {
        raw.chars().flat_map(|c| [c, c]).collect::<String>()
    } else {
        raw.to_string()
    };
    let parsed = u32::from_str_radix(expanded.get(..6).unwrap_or("000000"), 16).unwrap_or(0);
    let r = (parsed >> 16) & 0xff;
    let g = (parsed >> 8) & 0xff;
    let b = parsed & 0xff;
    let alpha = ((1.0 - opacity.clamp(0.0, 1.0)) * 255.0).round() as u32;
    format!("&H{alpha:02X}{b:02X}{g:02X}{r:02X}")
}

fn plain_line_text(line: &[TimedWord], justify: bool, target_chars: usize) -> String {
    let gaps = justify_gap_spaces(line, justify, target_chars);
    let mut out = String::new();
    for (i, word) in line.iter().enumerate() {
        out.push_str(&ass_escape(&word.text));
        if i + 1 < line.len() {
            let spaces = gaps.get(i).copied().unwrap_or(1).max(1);
            out.push_str(&" ".repeat(spaces));
        }
    }
    out
}

fn justify_gap_spaces(line: &[TimedWord], justify: bool, target_chars: usize) -> Vec<usize> {
    if line.len() <= 1 {
        return Vec::new();
    }
    let n_gaps = line.len() - 1;
    let mut gaps = vec![1usize; n_gaps];
    if !justify || target_chars == 0 {
        return gaps;
    }
    let content: usize = line.iter().map(|w| w.text.chars().count()).sum();
    let min_len = content + n_gaps;
    if target_chars <= min_len {
        return gaps;
    }
    let extra = target_chars - min_len;
    let base = extra / n_gaps;
    let rem = extra % n_gaps;
    for (i, gap) in gaps.iter_mut().enumerate() {
        *gap = 1 + base + usize::from(i < rem);
    }
    gaps
}

fn group_words_into_lines(
    words: &[TimedWord],
    max_chars: usize,
    max_words: usize,
) -> Vec<Vec<TimedWord>> {
    let mut lines: Vec<Vec<TimedWord>> = Vec::new();
    let mut current: Vec<TimedWord> = Vec::new();
    let mut char_count = 0usize;

    for word in words {
        if word.text.trim().is_empty() {
            continue;
        }
        let add = word.text.chars().count() + usize::from(!current.is_empty());
        if !current.is_empty() && (char_count + add > max_chars || current.len() >= max_words) {
            lines.push(current);
            current = Vec::new();
            char_count = 0;
        }
        char_count += word.text.chars().count() + usize::from(!current.is_empty());
        current.push(word.clone());
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

fn ms_to_ass_time(ms: u64) -> String {
    let cs = ms / 10;
    let s = cs / 100;
    let minutes = s / 60;
    let hours = minutes / 60;
    format!(
        "{}:{:02}:{:02}.{:02}",
        hours,
        minutes % 60,
        s % 60,
        cs % 100
    )
}

fn ass_escape(input: &str) -> String {
    input
        .replace('\\', "\\\\")
        .replace('{', "\\{")
        .replace('}', "\\}")
}

fn subtitle_font_name() -> &'static str {
    #[cfg(windows)]
    {
        "Segoe UI Semibold"
    }
    #[cfg(target_os = "macos")]
    {
        "SF Pro Display Semibold"
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        "DejaVu Sans"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_word_level_payload() {
        let json = r#"[
            {
                "text": "Hello world",
                "time_begin": 0,
                "time_end": 1200,
                "words": [
                    {"word": "Hello", "time_begin": 0, "time_end": 520},
                    {"word": "world", "time_begin": 520, "time_end": 1200}
                ]
            }
        ]"#;
        let words = parse_minimax_subtitles(json.as_bytes()).unwrap();
        assert_eq!(words.len(), 2);
        assert_eq!(words[0].text, "Hello");
        assert_eq!(words[1].start_ms, 520);
    }

    #[test]
    fn parses_sentence_level_payload() {
        let json = r#"[
            {"text": "Pierwsze zdanie.", "time_begin": 0, "time_end": 1800},
            {"text": "Drugie zdanie.", "time_begin": 1800, "time_end": 3400}
        ]"#;
        let words = parse_minimax_subtitles(json.as_bytes()).unwrap();
        assert_eq!(words.len(), 2);
        assert_eq!(words[1].text, "Drugie zdanie.");
    }

    #[test]
    fn preserves_whitespace_tokens_as_word_boundaries() {
        let json = r#"{
            "timestamped_words": [
                {"word": "Cz", "time_begin": 43, "time_end": 120},
                {"word": "eść,", "time_begin": 120, "time_end": 360},
                {"word": " ", "time_begin": 360, "time_end": 400},
                {"word": "z", "time_begin": 400, "time_end": 470},
                {"word": " ", "time_begin": 470, "time_end": 500},
                {"word": "przyjemnością", "time_begin": 500, "time_end": 1100}
            ]
        }"#;

        let tokens = parse_minimax_subtitles(json.as_bytes()).unwrap();
        assert_eq!(tokens[2].text, " ");

        let words = merge_subwords_to_words(&tokens);
        assert_eq!(
            words
                .iter()
                .map(|word| (word.text.as_str(), word.start_ms, word.end_ms))
                .collect::<Vec<_>>(),
            [
                ("Cześć,", 43, 360),
                ("z", 400, 470),
                ("przyjemnością", 500, 1100),
            ]
        );
    }

    #[test]
    fn writes_ass_file() {
        let words = vec![
            TimedWord {
                text: "Cześć".into(),
                start_ms: 0,
                end_ms: 400,
            },
            TimedWord {
                text: "świecie".into(),
                start_ms: 400,
                end_ms: 900,
            },
        ];
        let dir = std::env::temp_dir().join(format!("tts_hub_ass_test_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("test.ass");
        write_karaoke_ass(&words, &path, 720).unwrap();
        let body = std::fs::read_to_string(&path).unwrap();
        assert!(body.contains("Dialogue:"));
        assert!(body.contains("\\kf"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn normalizes_second_timestamps() {
        let json = r#"[{"text": "Hello", "time_begin": 0, "time_end": 2}]"#;
        let words = parse_minimax_subtitles_with_duration(json.as_bytes(), Some(2500)).unwrap();
        assert_eq!(words[0].end_ms, 2000);
    }

    #[test]
    fn applies_phoneme_timings_to_original_generation_text() {
        let timings = vec![
            TimedWord {
                text: "Cz".into(),
                start_ms: 0,
                end_ms: 100,
            },
            TimedWord {
                text: "eść".into(),
                start_ms: 100,
                end_ms: 300,
            },
            TimedWord {
                text: ",".into(),
                start_ms: 300,
                end_ms: 340,
            },
            TimedWord {
                text: "świ".into(),
                start_ms: 500,
                end_ms: 650,
            },
            TimedWord {
                text: "ecie!".into(),
                start_ms: 650,
                end_ms: 900,
            },
        ];

        let words = apply_timings_to_source_text("Cześć, świecie!", &timings);

        assert_eq!(
            words
                .iter()
                .map(|word| word.text.as_str())
                .collect::<Vec<_>>(),
            ["Cześć,", "świecie!"]
        );
        assert_eq!((words[0].start_ms, words[0].end_ms), (0, 340));
        assert_eq!((words[1].start_ms, words[1].end_ms), (500, 900));
    }

    #[test]
    fn provider_text_never_replaces_original_karaoke_text() {
        let timings = vec![TimedWord {
            text: "tekst-zwrócony-przez-provider".into(),
            start_ms: 120,
            end_ms: 1120,
        }];

        let words = apply_timings_to_source_text("Oryginalny tekst TTS.", &timings);

        assert_eq!(
            words
                .iter()
                .map(|word| word.text.as_str())
                .collect::<Vec<_>>(),
            ["Oryginalny", "tekst", "TTS."]
        );
        assert_eq!(words.first().map(|word| word.start_ms), Some(120));
        assert_eq!(words.last().map(|word| word.end_ms), Some(1120));
        assert!(words
            .windows(2)
            .all(|pair| pair[0].end_ms <= pair[1].start_ms));
    }

    fn sample_words() -> Vec<TimedWord> {
        (0..12)
            .map(|i| TimedWord {
                text: format!("słowo{i}"),
                start_ms: i * 400,
                end_ms: i * 400 + 380,
            })
            .collect()
    }

    #[test]
    fn writes_line_focus_ass_with_clip_and_move() {
        let dir = std::env::temp_dir().join(format!("tts_hub_ass_focus_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("focus.ass");
        let layout = KaraokeAssLayout {
            clip: Some((40, 900, 640, 280)),
            scroll_mode: KaraokeScrollMode::LineFocus,
            audio_end_ms: Some(5000),
            ..KaraokeAssLayout::classic(720, 1280, 42, 80)
        };
        write_karaoke_ass_with_layout(&sample_words(), &path, &layout).unwrap();
        let body = std::fs::read_to_string(&path).unwrap();
        assert!(body.contains("\\clip("), "{body}");
        assert!(body.contains("\\an5"), "{body}");
        assert!(body.contains("\\kf"), "{body}");
        assert!(body.contains("Dialogue: 2,"), "{body}");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn writes_smooth_ass_with_move_and_justify() {
        let dir = std::env::temp_dir().join(format!("tts_hub_ass_smooth_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("smooth.ass");
        let layout = KaraokeAssLayout {
            clip: Some((40, 880, 640, 320)),
            scroll_mode: KaraokeScrollMode::Smooth,
            audio_end_ms: Some(5000),
            ..KaraokeAssLayout::classic(720, 1280, 36, 80)
        };
        write_karaoke_ass_with_layout(&sample_words(), &path, &layout).unwrap();
        let body = std::fs::read_to_string(&path).unwrap();
        assert!(
            body.contains("\\move(") || body.contains("\\pos("),
            "{body}"
        );
        assert!(body.contains("\\clip("), "{body}");
        assert!(body.contains("\\kf"), "{body}");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn justify_spreads_extra_spaces() {
        let line = vec![
            TimedWord {
                text: "Ala".into(),
                start_ms: 0,
                end_ms: 100,
            },
            TimedWord {
                text: "ma".into(),
                start_ms: 100,
                end_ms: 200,
            },
            TimedWord {
                text: "kota".into(),
                start_ms: 200,
                end_ms: 300,
            },
        ];
        let gaps = justify_gap_spaces(&line, true, 20);
        assert_eq!(gaps.len(), 2);
        assert_eq!(
            gaps.iter().sum::<usize>(),
            20 - ("Ala".len() + "ma".len() + "kota".len())
        );
        let plain = plain_line_text(&line, true, 20);
        assert_eq!(plain.chars().count(), 20);
    }

    #[test]
    fn scroll_mode_parse() {
        assert_eq!(
            KaraokeScrollMode::parse("line-focus"),
            KaraokeScrollMode::LineFocus
        );
        assert_eq!(
            KaraokeScrollMode::parse("smooth"),
            KaraokeScrollMode::Smooth
        );
        assert_eq!(KaraokeScrollMode::parse(""), KaraokeScrollMode::Classic);
    }
}
