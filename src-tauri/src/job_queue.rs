use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use anyhow::Result;
use serde::Serialize;
use tauri::{AppHandle, Emitter};
use tokio::sync::{broadcast, mpsc, Semaphore};

use crate::app_settings::{SaveMode, MAX_CONCURRENT_JOBS_CAP};
use crate::audio::{write_audio, write_downloaded_audio, AudioFormat};
use crate::commands::{derive_title, GenerateReq};
use crate::db::{Generation, GenerationUsage, STATUS_CANCELLED, STATUS_DONE, STATUS_FAILED};
use crate::google::TtsRequest;
use crate::minimax::{
    model_from_id, resolve_minimax_options, MinimaxClonedVoice, MinimaxGenerateParams,
    DEFAULT_MINIMAX_LANGUAGE,
};
use crate::minimax_subtitles::{
    format_srt, merge_subwords_to_words, parse_minimax_subtitles_with_duration,
};
use crate::state::AppState;
use crate::voicebox::{
    hub_phase_for_vb_status, is_allowed_pl_engine, parse_voicebox_model, VoiceBoxGenerateOutcome,
};

fn finalize_generation_done(
    state: &Arc<AppState>,
    id: &str,
    is_ephemeral: bool,
    file_path: &str,
    format: &str,
    duration_ms: Option<i64>,
    generation_ms: Option<i64>,
    title: &str,
    usage: Option<&GenerationUsage>,
) -> Result<(), String> {
    if is_ephemeral {
        state
            .ephemeral
            .finalize_done(
                id,
                file_path,
                format,
                duration_ms,
                generation_ms,
                Some(title),
                usage,
            )
            .ok_or_else(|| "ephemeral finalize failed".to_string())?;
        Ok(())
    } else {
        state
            .db
            .finalize_done(
                id,
                file_path,
                format,
                duration_ms,
                generation_ms,
                Some(title),
                usage,
            )
            .map_err(|e| format!("{e}"))
    }
}

#[derive(Clone, Serialize)]
pub struct JobPhaseEvent {
    pub job_id: String,
    pub phase: &'static str,
    pub elapsed_ms: u128,
    pub chars: usize,
}

#[derive(Clone, Serialize)]
pub struct JobUpdateEvent {
    pub job_id: String,
    pub status: String,
    pub error: Option<String>,
}

pub struct JobQueue {
    tx: mpsc::UnboundedSender<String>,
    semaphore: Arc<Semaphore>,
    cancelled: Mutex<HashSet<String>>,
    updates: broadcast::Sender<JobUpdateEvent>,
    current_permits: Mutex<u32>,
}

impl JobQueue {
    pub fn start(state: Arc<AppState>, app: AppHandle, max_concurrent: u32) -> Arc<Self> {
        let max = max_concurrent.max(1).min(MAX_CONCURRENT_JOBS_CAP) as usize;
        let semaphore = Arc::new(Semaphore::new(max));
        let (tx, mut rx) = mpsc::unbounded_channel::<String>();
        let (updates, _) = broadcast::channel(64);
        let queue = Arc::new(Self {
            tx,
            semaphore: semaphore.clone(),
            cancelled: Mutex::new(HashSet::new()),
            updates,
            current_permits: Mutex::new(max as u32),
        });

        let queue_for_loop = queue.clone();
        let state_for_loop = state.clone();
        let app_for_loop = app.clone();
        tauri::async_runtime::spawn(async move {
            while let Some(id) = rx.recv().await {
                let permit = match queue_for_loop.semaphore.clone().acquire_owned().await {
                    Ok(p) => p,
                    Err(_) => break,
                };
                let queue = queue_for_loop.clone();
                let state = state_for_loop.clone();
                let app = app_for_loop.clone();
                tauri::async_runtime::spawn(async move {
                    let _permit = permit;
                    queue.run_job(state, app, &id).await;
                });
            }
        });

        queue
    }

    pub fn subscribe(&self) -> broadcast::Receiver<JobUpdateEvent> {
        self.updates.subscribe()
    }

    /// Enqueue a previously-persisted row id (status must already be 'queued' in DB).
    pub fn enqueue(&self, id: String) -> Result<()> {
        self.tx
            .send(id)
            .map_err(|e| anyhow::anyhow!("queue closed: {e}"))
    }

    pub fn request_cancel(&self, id: &str) {
        self.cancelled.lock().unwrap().insert(id.to_string());
    }

    fn take_cancel(&self, id: &str) -> bool {
        self.cancelled.lock().unwrap().remove(id)
    }

    fn is_cancel_requested(&self, id: &str) -> bool {
        self.cancelled.lock().unwrap().contains(id)
    }

    /// Adjust semaphore permits to reflect new concurrency setting at runtime.
    pub fn set_max_concurrent(&self, max_concurrent: u32) {
        let new = max_concurrent.max(1).min(MAX_CONCURRENT_JOBS_CAP);
        let mut cur = self.current_permits.lock().unwrap();
        if new > *cur {
            self.semaphore.add_permits((new - *cur) as usize);
        } else if new < *cur {
            // Acquire-and-forget the difference so future workers see fewer permits.
            let need = (*cur - new) as u32;
            let sem = self.semaphore.clone();
            tauri::async_runtime::spawn(async move {
                if let Ok(permit) = sem.acquire_many_owned(need).await {
                    permit.forget();
                }
            });
        }
        *cur = new;
    }

    async fn run_job(self: Arc<Self>, state: Arc<AppState>, app: AppHandle, id: &str) {
        if self.take_cancel(id) {
            self.handle_cancel(&state, &app, id);
            return;
        }
        let row = match state.resolve_generation(id) {
            Ok(Some(g)) => g,
            _ => return,
        };
        let is_ephemeral = state.is_ephemeral(id);
        let req_json = match row.request_json.clone() {
            Some(s) => s,
            None => {
                self.finalize_failed(&state, &app, id, "missing request_json", is_ephemeral);
                return;
            }
        };
        let req: GenerateReq = match serde_json::from_str(&req_json) {
            Ok(r) => r,
            Err(e) => {
                self.finalize_failed(
                    &state,
                    &app,
                    id,
                    &format!("bad request_json: {e}"),
                    is_ephemeral,
                );
                return;
            }
        };
        if is_ephemeral {
            if !state.ephemeral.mark_running(id) {
                return;
            }
        } else if let Err(e) = state.db.mark_running(id) {
            self.finalize_failed(&state, &app, id, &format!("db: {e}"), is_ephemeral);
            return;
        }
        let _ = self.broadcast_status(id, "running", None);
        let _ = app.emit(
            "job:running",
            JobUpdateEvent {
                job_id: id.to_string(),
                status: "running".to_string(),
                error: None,
            },
        );

        if let Err(e) = self
            .execute(&state, &app, id, &row, req, is_ephemeral)
            .await
        {
            self.finalize_failed(&state, &app, id, &e, is_ephemeral);
        }
    }

    async fn execute(
        &self,
        state: &Arc<AppState>,
        app: &AppHandle,
        id: &str,
        row: &Generation,
        req: GenerateReq,
        is_ephemeral: bool,
    ) -> Result<(), String> {
        let started = Instant::now();
        let chars = req.text.chars().count();

        self.emit_phase(app, id, started, "preparing", chars);
        if req.text.trim().is_empty() {
            return Err("text is empty".into());
        }
        let fmt = AudioFormat::from_str(&req.format).ok_or_else(|| "unknown format".to_string())?;
        if self.take_cancel(id) {
            self.handle_cancel(state, app, id);
            return Ok(());
        }

        let synth_text = req
            .summary_text
            .as_ref()
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .map(String::from)
            .or_else(|| {
                req.filtered_text
                    .as_ref()
                    .map(|s| s.trim())
                    .filter(|s| !s.is_empty())
                    .map(String::from)
            })
            .unwrap_or_else(|| req.text.clone());
        let synth_char_count = synth_text.chars().count() as i64;

        // Provider jest walidowany w `enqueue_request` (commands.rs). Tu już tylko
        // fallback: gdyby ktoś ominął walidację (np. job z poprzedniej wersji
        // odczytany z kolejki po restarcie), użyj cursor_integration.provider
        // zamiast cichego "google". (2026-09-01)
        let provider = req
            .provider
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_ascii_lowercase)
            .unwrap_or_else(|| {
                state
                    .settings
                    .read()
                    .ok()
                    .map(|s| s.cursor_integration.provider.trim().to_ascii_lowercase())
                    .unwrap_or_else(|| "minimax".to_string())
            });

        // Voice Box emits vb_* phases from status poll; other providers stay on "requesting".
        if provider != "voicebox" {
            self.emit_phase(app, id, started, "requesting", chars);
        }

        if provider == "voicebox" {
            let profile_id = req
                .profile_id
                .as_deref()
                .unwrap_or(&req.voice)
                .trim()
                .to_string();
            if profile_id.is_empty() {
                return Err("Voice Box profile is required".into());
            }
            let language = req
                .language
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or("pl");

            let parsed = parse_voicebox_model(&req.model);
            let raw_engine = req
                .engine
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .or_else(|| parsed.as_ref().map(|(e, _)| e.clone()))
                .unwrap_or_else(|| "chatterbox".to_string());
            let (engine_owned, size_from_engine) = match raw_engine.as_str() {
                "tada-1b" => ("tada".to_string(), Some("1B".to_string())),
                "tada-3b-ml" | "tada-3b" => ("tada".to_string(), Some("3B".to_string())),
                other => (other.to_string(), None),
            };
            if !is_allowed_pl_engine(&engine_owned) {
                return Err(format!(
                    "Silnik Voice Box „{engine_owned}” nie jest wspierany w TTS Hub. \
                     Użyj Chatterbox lub TADA (klon PL)."
                ));
            }
            let model_size_owned: Option<String> = if engine_owned == "tada" {
                parsed
                    .as_ref()
                    .and_then(|(_, size)| size.clone())
                    .or(size_from_engine)
                    .or_else(|| Some("1B".to_string()))
            } else {
                None
            };
            let instruct = req
                .style
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty());

            let queue = self;
            let job_id = id.to_string();
            let app_for_phase = app.clone();
            let started_at = started;
            let chars_n = chars;

            let outcome = state
                .voicebox
                .generate_audio_tracked(
                    crate::voicebox::VoiceBoxGenerateParams {
                        profile_id: &profile_id,
                        text: &synth_text,
                        language,
                        engine: Some(engine_owned.as_str()),
                        model_size: model_size_owned.as_deref(),
                        instruct,
                        personality: req.personality,
                    },
                    |vb_status| {
                        if let Some(phase) = hub_phase_for_vb_status(vb_status) {
                            queue.emit_phase(&app_for_phase, &job_id, started_at, phase, chars_n);
                        }
                    },
                    || queue.is_cancel_requested(&job_id),
                )
                .await
                .map_err(|e| format!("{e}"))?;

            match outcome {
                VoiceBoxGenerateOutcome::Cancelled => {
                    let _ = self.take_cancel(id);
                    self.handle_cancel(state, app, id);
                    return Ok(());
                }
                VoiceBoxGenerateOutcome::Ready(audio) => {
                    if self.take_cancel(id) {
                        self.handle_cancel(state, app, id);
                        return Ok(());
                    }

                    self.emit_phase(app, id, started, "writing", chars);
                    let temp_dir: PathBuf = {
                        let paths = state.paths.read().map_err(|e| format!("{e}"))?;
                        paths.temp.clone()
                    };
                    let source_fmt =
                        AudioFormat::from_str(&audio.format).unwrap_or(AudioFormat::Wav);
                    let written =
                        write_downloaded_audio(&audio.bytes, source_fmt, &temp_dir, id, fmt)
                            .map_err(|e| format!("{e}"))?;

                    let title_src = req.summary_text.as_deref().unwrap_or(&req.text);
                    let title = derive_title(title_src);
                    let file_path = written.path.to_string_lossy().to_string();
                    let usage = GenerationUsage {
                        provider: Some("voicebox".to_string()),
                        input_chars: Some(synth_char_count),
                        prompt_tokens: None,
                        output_tokens: None,
                        total_tokens: None,
                    };
                    finalize_generation_done(
                        state,
                        id,
                        is_ephemeral,
                        &file_path,
                        written.format.ext(),
                        audio.duration_ms,
                        Some(started.elapsed().as_millis() as i64),
                        &title,
                        Some(&usage),
                    )?;
                }
            }
        } else if provider == "minimax" {
            let voice_id = req.voice.trim().to_string();
            if voice_id.is_empty() {
                return Err("Minimax voice_id is required".into());
            }
            // get_voice omits inactive clones; synthesis must validate the voice ID.
            let model = model_from_id(&req.model).to_string();
            let (mut minimax_options, preset_vol) = {
                let settings = state.settings.read().map_err(|e| format!("{e}"))?;
                let opts = resolve_minimax_options(
                    req.minimax_options.clone(),
                    Some(&settings.minimax_provider_settings.default_synthesis),
                    req.minimax_speed,
                    req.minimax_vol,
                    req.minimax_pitch,
                    req.language.as_deref().or(Some(DEFAULT_MINIMAX_LANGUAGE)),
                );
                let pv = opts.voice.vol;
                (opts, pv)
            };
            minimax_options.voice.vol = {
                let settings = state.settings.read().map_err(|e| format!("{e}"))?;
                MinimaxClonedVoice::effective_minimax_vol(
                    &settings.minimax_cloned_voices,
                    &voice_id,
                    preset_vol,
                )
            };
            // Word timings for WhatsApp MP4 karaoke (no Whisper).
            minimax_options.subtitle_enable = true;
            minimax_options.subtitle_type = crate::minimax_options::MinimaxSubtitleType::Word;
            let audio = state
                .minimax
                .generate_audio(MinimaxGenerateParams {
                    model: &model,
                    text: &synth_text,
                    voice_id: &voice_id,
                    hub_format: &req.format,
                    options: &minimax_options,
                })
                .await
                .map_err(|e| format!("{e}"))?;

            if self.take_cancel(id) {
                self.handle_cancel(state, app, id);
                return Ok(());
            }

            self.emit_phase(app, id, started, "writing", chars);
            let temp_dir: PathBuf = {
                let paths = state.paths.read().map_err(|e| format!("{e}"))?;
                paths.temp.clone()
            };
            let source_fmt = AudioFormat::from_str(&audio.format).unwrap_or(AudioFormat::Mp3);
            let written = write_downloaded_audio(&audio.bytes, source_fmt, &temp_dir, id, fmt)
                .map_err(|e| format!("{e}"))?;

            if let Some(sub) = &audio.subtitle_bytes {
                let sub_path = temp_dir.join(format!("{id}_subtitles.json"));
                let _ = std::fs::write(&sub_path, sub);

                // Subtitle granularity is opted-in via `req.subtitle_granularity`:
                // - "off"     → no SRT sidecar at all (JSON only).
                // - "phoneme" → keep raw per-token stream (karaoke-friendly).
                // - "word" or None (default) → merge into whole-word cues.
                //
                // We always write the JSON sidecar — it is the raw input that
                // downstream consumers (avatar/MP4, future re-exporters) read
                // from. Only the SRT format-on-disk is granular.
                let granularity = req
                    .subtitle_granularity
                    .as_deref()
                    .map(str::trim)
                    .map(str::to_ascii_lowercase);
                let write_srt = match granularity.as_deref() {
                    Some("off") => false,
                    _ => true,
                };

                if write_srt {
                    // Also write a sibling .srt sidecar so the Composer UI
                    // "Zapisz SRT" button has something to grab without going
                    // through the JSON→SRT converter on the hot path. We
                    // measure duration via ffprobe so per-word timings line
                    // up with the actual audio. Any failure here is
                    // non-fatal: the JSON sidecar is still authoritative and
                    // `format_srt()` can be regenerated later from JSON.
                    if let Ok(duration_ms) =
                        crate::video_export::probe_audio_duration_ms(&written.path)
                    {
                        let parsed = parse_minimax_subtitles_with_duration(sub, Some(duration_ms));
                        if let Ok(words) = parsed {
                            // Whole-word merge is the default. Phoneme mode
                            // (or any unrecognised value besides "off")
                            // skips merge and emits each raw sub-token verbatim.
                            let merge_words = match granularity.as_deref() {
                                Some("phoneme") => false,
                                _ => true,
                            };
                            let words = if merge_words {
                                merge_subwords_to_words(&words)
                            } else {
                                words
                            };
                            let srt_path = temp_dir.join(format!("{id}_subtitles.srt"));
                            let _ = std::fs::write(&srt_path, format_srt(&words));
                        }
                    }
                }

                // Mark the row so the UI can skip its own filesystem probe.
                // The flag is purely advisory — the sidecar on disk remains
                // the source of truth — but it powers the "Czasy słów" toggle
                // and the "Zapisz SRT/JSON" button enablement in history.
                // When granularity="off" we still flip the flag (JSON exists),
                // so the UI knows JSON is fetchable even when SRT is not.
                let _ = state.db.set_generation_has_subtitles(id, true);
            }

            let title_src = req.summary_text.as_deref().unwrap_or(&req.text);
            let title = derive_title(title_src);
            let file_path = written.path.to_string_lossy().to_string();
            let usage = GenerationUsage {
                provider: Some("minimax".to_string()),
                input_chars: Some(synth_char_count),
                prompt_tokens: None,
                output_tokens: None,
                total_tokens: None,
            };
            finalize_generation_done(
                state,
                id,
                is_ephemeral,
                &file_path,
                written.format.ext(),
                None,
                Some(started.elapsed().as_millis() as i64),
                &title,
                Some(&usage),
            )?;
        } else if provider == "elevenlabs" {
            let voice_id = req.voice.trim();
            let model_id = req.model.trim();
            let audio = state
                .elevenlabs
                .generate(
                    voice_id,
                    model_id,
                    &synth_text,
                    req.elevenlabs_options.clone(),
                )
                .await
                .map_err(|e| format!("{e:#}"))?;
            if self.take_cancel(id) {
                self.handle_cancel(state, app, id);
                return Ok(());
            }
            self.emit_phase(app, id, started, "writing", chars);
            let temp_dir = state.paths.read().map_err(|e| format!("{e}"))?.temp.clone();
            let written = write_downloaded_audio(&audio, AudioFormat::Wav, &temp_dir, id, fmt)
                .map_err(|e| format!("{e}"))?;
            let title_src = req.summary_text.as_deref().unwrap_or(&req.text);
            let title = derive_title(title_src);
            let file_path = written.path.to_string_lossy().to_string();
            let usage = GenerationUsage {
                provider: Some("elevenlabs".to_string()),
                input_chars: Some(synth_char_count),
                prompt_tokens: None,
                output_tokens: None,
                total_tokens: None,
            };
            finalize_generation_done(
                state,
                id,
                is_ephemeral,
                &file_path,
                written.format.ext(),
                None,
                Some(started.elapsed().as_millis() as i64),
                &title,
                Some(&usage),
            )?;
        } else if provider == "paradee" {
            let temp_dir: PathBuf = {
                let paths = state.paths.read().map_err(|e| format!("{e}"))?;
                paths.temp.clone()
            };
            let source_path = temp_dir.join(format!("{id}_paradee.wav"));
            let bytes = crate::paradee::synthesize(
                synth_text.clone(),
                req.voice.clone(),
                req.minimax_speed.unwrap_or(1.0),
                &source_path,
            )
            .await
            .map_err(|e| format!("{e:#}"))?;
            if self.take_cancel(id) {
                let _ = std::fs::remove_file(&source_path);
                self.handle_cancel(state, app, id);
                return Ok(());
            }
            self.emit_phase(app, id, started, "writing", chars);
            let written = write_downloaded_audio(&bytes, AudioFormat::Wav, &temp_dir, id, fmt)
                .map_err(|e| format!("{e}"))?;
            let duration_ms = hound::WavReader::new(std::io::Cursor::new(&bytes))
                .ok()
                .map(|wav| (wav.duration() as u64 * 1000) / wav.spec().sample_rate as u64);
            let _ = std::fs::remove_file(&source_path);
            let title_src = req.summary_text.as_deref().unwrap_or(&req.text);
            let title = derive_title(title_src);
            let file_path = written.path.to_string_lossy().to_string();
            let usage = GenerationUsage {
                provider: Some("paradee".to_string()),
                input_chars: Some(synth_char_count),
                prompt_tokens: None,
                output_tokens: None,
                total_tokens: None,
            };
            finalize_generation_done(
                state,
                id,
                is_ephemeral,
                &file_path,
                written.format.ext(),
                duration_ms.map(|v| v as i64),
                Some(started.elapsed().as_millis() as i64),
                &title,
                Some(&usage),
            )?;
        } else {
            let tts_req = TtsRequest {
                model: req.model.clone(),
                text: synth_text,
                voice: req.voice.clone(),
                style: req.style.clone(),
                multi_speaker: req.multi_speaker.clone(),
            };

            let tts_result = state
                .tts
                .synthesize(&tts_req)
                .await
                .map_err(|e| format!("{e}"))?;

            if self.take_cancel(id) {
                self.handle_cancel(state, app, id);
                return Ok(());
            }

            self.emit_phase(app, id, started, "decoding", chars);
            let stem = id.to_string();
            self.emit_phase(app, id, started, "writing", chars);
            let temp_dir: PathBuf = {
                let paths = state.paths.read().map_err(|e| format!("{e}"))?;
                paths.temp.clone()
            };
            let written =
                write_audio(&tts_result, &temp_dir, &stem, fmt).map_err(|e| format!("{e}"))?;

            let title_src = req.summary_text.as_deref().unwrap_or(&req.text);
            let title = derive_title(title_src);
            let file_path = written.path.to_string_lossy().to_string();
            let usage = GenerationUsage {
                provider: Some("google".to_string()),
                input_chars: Some(synth_char_count),
                prompt_tokens: tts_result
                    .token_usage
                    .as_ref()
                    .and_then(|u| u.prompt_tokens),
                output_tokens: tts_result
                    .token_usage
                    .as_ref()
                    .and_then(|u| u.output_tokens),
                total_tokens: tts_result.token_usage.as_ref().and_then(|u| u.total_tokens),
            };
            finalize_generation_done(
                state,
                id,
                is_ephemeral,
                &file_path,
                fmt.ext(),
                Some(written.duration_ms as i64),
                Some(started.elapsed().as_millis() as i64),
                &title,
                Some(&usage),
            )?;
        }

        self.emit_phase(app, id, started, "done", chars);
        let _ = self.broadcast_status(id, STATUS_DONE, None);

        let row_after = if is_ephemeral {
            state.ephemeral.get(id).unwrap_or_else(|| row.clone())
        } else {
            state
                .db
                .get(id)
                .ok()
                .flatten()
                .unwrap_or_else(|| row.clone())
        };
        let archive_fmt = {
            let s = state.settings.read().map_err(|e| format!("{e}"))?;
            AudioFormat::from_str(&s.save_format).unwrap_or(AudioFormat::Wav)
        };
        let auto_archive = !is_ephemeral
            && state
                .settings
                .read()
                .map(|s| s.save_mode == SaveMode::Auto)
                .unwrap_or(false);
        let final_gen = if is_ephemeral {
            row_after.clone()
        } else if row_after.folder_id.is_some() {
            match crate::commands::do_archive(
                state,
                id.to_string(),
                archive_fmt,
                row_after.folder_id.clone(),
            ) {
                Ok(g) => g,
                Err(_) => row_after.clone(),
            }
        } else if auto_archive {
            match crate::commands::do_archive(state, id.to_string(), archive_fmt, None) {
                Ok(g) => g,
                Err(_) => row_after.clone(),
            }
        } else {
            row_after
        };

        if req.autoplay {
            let _ = app.emit("generation:ready", &final_gen);
        }
        let _ = app.emit("job:done", &final_gen);

        if !is_ephemeral && !auto_archive {
            let _ = state.apply_temp_retention();
        }

        Ok(())
    }

    fn handle_cancel(&self, state: &Arc<AppState>, app: &AppHandle, id: &str) {
        let is_ephemeral = state.is_ephemeral(id);
        if is_ephemeral {
            if let Some(g) = state.ephemeral.get(id) {
                if !g.file_path.is_empty() {
                    let _ = std::fs::remove_file(&g.file_path);
                }
            }
            let _ = state.ephemeral.remove(id);
        } else if let Ok(Some(g)) = state.db.get(id) {
            if !g.file_path.is_empty() {
                let _ = std::fs::remove_file(&g.file_path);
            }
            let _ = state.db.update_status(id, STATUS_CANCELLED, None);
        }
        let _ = self.broadcast_status(id, STATUS_CANCELLED, None);
        let _ = app.emit(
            "job:cancelled",
            JobUpdateEvent {
                job_id: id.to_string(),
                status: STATUS_CANCELLED.to_string(),
                error: None,
            },
        );
    }

    fn finalize_failed(
        &self,
        state: &Arc<AppState>,
        app: &AppHandle,
        id: &str,
        error: &str,
        is_ephemeral: bool,
    ) {
        if is_ephemeral {
            let _ = state
                .ephemeral
                .update_status(id, STATUS_FAILED, Some(error));
        } else {
            let _ = state.db.update_status(id, STATUS_FAILED, Some(error));
        }
        let _ = self.broadcast_status(id, STATUS_FAILED, Some(error.to_string()));
        let _ = app.emit(
            "job:error",
            JobUpdateEvent {
                job_id: id.to_string(),
                status: STATUS_FAILED.to_string(),
                error: Some(error.to_string()),
            },
        );
    }

    fn broadcast_status(
        &self,
        id: &str,
        status: &str,
        error: Option<String>,
    ) -> Result<(), broadcast::error::SendError<JobUpdateEvent>> {
        self.updates
            .send(JobUpdateEvent {
                job_id: id.to_string(),
                status: status.to_string(),
                error,
            })
            .map(|_| ())
    }

    fn emit_phase(
        &self,
        app: &AppHandle,
        id: &str,
        started: Instant,
        phase: &'static str,
        chars: usize,
    ) {
        let _ = app.emit(
            "job:phase",
            JobPhaseEvent {
                job_id: id.to_string(),
                phase,
                elapsed_ms: started.elapsed().as_millis(),
                chars,
            },
        );
    }
}
