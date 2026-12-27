use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_dialog::DialogExt;

use crate::app_settings::{
    AppSettings, CursorIntegration, PROVIDER_ELEVENLABS, PROVIDER_GOOGLE, PROVIDER_MINIMAX,
    PROVIDER_PARADEE, PROVIDER_VOICEBOX,
};
use crate::audio::{
    convert_audio_file, prepare_mp3_for_clipboard, AudioFormat, ClipboardAudioTags,
};
use crate::avatars::{self, AvatarInfo};
use crate::cursor_integration::{
    self, InstallReport, IntegrationStatus, McpIntegrationStatus, UninstallReport,
};
use crate::db::{
    Folder, FolderRule, FolderRuleInput, Generation, Tag, UsageSummary, STATUS_CANCELLED,
    STATUS_DONE, STATUS_INTERRUPTED, STATUS_PENDING_APPROVAL, STATUS_QUEUED, STATUS_REJECTED,
};
use crate::google::{GoogleTts, SpeakerConfig, TtsModelInfo, VOICES};
use crate::minimax::{
    MinimaxCloneOptions, MinimaxClonedVoice, MinimaxHealth, MinimaxLanguageInfo, MinimaxModelInfo,
    MinimaxPresetVoice, MinimaxSyncVoicesResult, MinimaxSynthesisOptions, MinimaxVoiceDesignResult,
};
use crate::minimax_subtitles::{
    format_srt, merge_subwords_to_words, parse_minimax_subtitles_with_duration, TimedWord,
};
use crate::paths::AppPaths;
use crate::paths::{rename_dir, slugify_name, unique_slug};
use crate::playback_toast_window;
use crate::quick_hotkeys;
use crate::quick_setup_window;
use crate::state::AppState;
use crate::text_filters::{self, TextFilterPreset};
use crate::toast_window;
use crate::voice_profiles::{
    apply_reroute_if_configured, find_voice_profile, generation_voice_avatar_keys,
};
use crate::voice_samples::{self, VoiceSampleInfo};
use crate::voicebox::{
    VoiceBoxAudioPayload, VoiceBoxHealth, VoiceBoxHistoryItem, VoiceBoxHistoryList,
    VoiceBoxHistoryQuery, VoiceBoxModelProgressEvent, VoiceBoxPlModelStatus, VoiceBoxProfile,
    VoiceBoxProfileCreate, VoiceBoxSample,
};

type AppArc = Arc<AppState>;

fn err(e: impl std::fmt::Display) -> String {
    format!("{e}")
}

fn read_paths(state: &AppArc) -> Result<std::sync::RwLockReadGuard<'_, AppPaths>, String> {
    state.paths.read().map_err(|e| err(e))
}

/// First sentence or line of TTS text, capped for history labels.
pub fn derive_title(text: &str) -> String {
    let text = text.trim();
    if text.is_empty() {
        return String::from("Bez tytułu");
    }
    let first_line = text.lines().next().unwrap_or(text).trim();
    let end = first_line
        .find(|c| c == '.' || c == '!' || c == '?')
        .map(|i| i + 1)
        .unwrap_or(first_line.len());
    let title = first_line[..end].trim();
    let title = if title.is_empty() { first_line } else { title };
    let chars: Vec<char> = title.chars().collect();
    if chars.len() > 80 {
        chars.into_iter().take(80).collect::<String>() + "…"
    } else {
        title.to_string()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GenerateReq {
    pub text: String,
    pub model: String,
    pub voice: String,
    pub style: Option<String>,
    pub format: String,
    pub multi_speaker: Option<Vec<SpeakerConfig>>,
    #[serde(default)]
    pub provider: Option<String>,
    #[serde(default)]
    pub profile_id: Option<String>,
    #[serde(default)]
    pub language: Option<String>,
    #[serde(default)]
    pub engine: Option<String>,
    #[serde(default)]
    pub personality: Option<bool>,
    #[serde(default)]
    pub autoplay: bool,
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub conversation_id: Option<String>,
    #[serde(default)]
    pub summary_text: Option<String>,
    #[serde(default)]
    pub filtered_text: Option<String>,
    #[serde(default)]
    pub filter_config: Option<TextFilterPreset>,
    #[serde(default)]
    pub minimax_speed: Option<f32>,
    #[serde(default)]
    pub minimax_vol: Option<f32>,
    #[serde(default)]
    pub minimax_pitch: Option<i32>,
    #[serde(default)]
    pub minimax_options: Option<MinimaxSynthesisOptions>,
    #[serde(default)]
    pub elevenlabs_options: Option<crate::elevenlabs::ElevenLabsSynthesisOptions>,
    /// Voice Box `/generate` extras (seed, chunking, normalize). Additive.
    #[serde(default)]
    pub voicebox_options: Option<crate::voicebox::VoiceBoxGenerationOptions>,
    // === chat-window extension (2026-06-06) — additive, optional ===
    /// Original user prompt that produced this assistant reply. Stored on
    /// the generation for context/replay. Does NOT affect TTS output.
    #[serde(default)]
    pub original_prompt: Option<String>,
    /// If set, the generation is also recorded in this chat session. The
    /// session is auto-created if it doesn't exist.
    #[serde(default)]
    pub chat_session_id: Option<String>,
    /// "assistant" (default) | "user" | "system". Used when adding a chat
    /// message tied to this generation.
    #[serde(default)]
    pub chat_role: Option<String>,
    // === origin attribution (2026-06-07) — additive, optional ===
    /// Identifies the external messenger / client that triggered this
    /// generation. Free-form kind (e.g. "telegram", "discord", "webhook",
    /// "cli"). Distinct from `chat_session_id`, which is for the
    /// in-TTShub Chat tab.
    #[serde(default)]
    pub origin: Option<GenerationOrigin>,
    // === voice-profile attribution (2026-06-09) — additive, optional ===
    /// Id of the saved `TtsVoiceProfile` used for this generation. Snapshot
    /// at enqueue time and persisted on both `generations.voice_profile_id`
    /// and (when `chat_session_id` is set) `chat_messages.voice_profile_id`.
    /// The history and chat UI render this as a badge (avatar + name).
    #[serde(default)]
    pub voice_profile_id: Option<String>,
    /// Optional human label for project/session context (badge in history; not the title).
    #[serde(default)]
    pub context_label: Option<String>,
    // === subtitle granularity (2026-09-09) — additive, optional ===
    /// Controls how the subtitle sidecar (and the SRT that gets written next
    /// to it) is generated. Free-form string so we can add new granularities
    /// (eg. `character`, `phoneme-batch`) without a schema change. Recognised
    /// values:
    /// - `"word"` (default when omitted or unknown) — merge MiniMax's per-phoneme
    ///   tokens into whole-word cues via `minimax_subtitles::merge_subwords_to_words`.
    ///   This is what the Composer modal "Czasy słów" expects.
    /// - `"phoneme"` — keep MiniMax's raw per-token stream verbatim; useful for
    ///   per-syllable karaoke fill (`\kf` gold-fill in the karaoke ASS export).
    /// - `"off"` — skip the SRT sidecar entirely. JSON sidecar is still
    ///   written so the rest of the pipeline (avatar, video render) keeps
    ///   working from the data it can still derive.
    /// Any other value (or `None`) falls back to `"word"`.
    #[serde(default)]
    pub subtitle_granularity: Option<String>,
}

/// Where a generation came from — populated by external callers (Telegram
/// bot, future Discord/WhatsApp bots, webhook handlers, CLI) when they
/// invoke `POST /generate`. The kind is free-form so new messengers do not
/// require a code change.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GenerationOrigin {
    /// Free-form kind, e.g. "telegram" | "discord" | "webhook" | "cli" | "desktop".
    pub kind: String,
    #[serde(default)]
    pub platform_id: Option<String>,
    #[serde(default)]
    pub user_id: Option<String>,
    #[serde(default)]
    pub user_name: Option<String>,
    #[serde(default)]
    pub thread_id: Option<String>,
}

fn resolve_filtered_text(mut req: GenerateReq) -> Result<GenerateReq, String> {
    let has_filtered = req
        .filtered_text
        .as_ref()
        .map(|s| !s.trim().is_empty())
        .unwrap_or(false);
    if has_filtered {
        return Ok(req);
    }
    if let Some(preset) = req.filter_config.clone() {
        let result = text_filters::apply_text_filters(&req.text, &preset);
        if result.output.trim().is_empty() {
            return Err("text is empty after filters".into());
        }
        req.filtered_text = Some(result.output);
    }
    Ok(req)
}

fn synth_text_for_title(req: &GenerateReq) -> &str {
    if let Some(s) = req.summary_text.as_deref() {
        if !s.trim().is_empty() {
            return s;
        }
    }
    if let Some(s) = req.filtered_text.as_deref() {
        if !s.trim().is_empty() {
            return s;
        }
    }
    &req.text
}

/// Persist a queued row + push to the worker pool. Returns the queued Generation row.
/// Used by both the Tauri command and the HTTP /generate endpoint.
pub fn enqueue_request(state: &AppArc, req: GenerateReq) -> Result<Generation, String> {
    let settings = state.settings.read().map_err(err)?.clone();
    let req = apply_reroute_if_configured(&settings, req);
    let req = resolve_filtered_text(req)?;
    if req.text.trim().is_empty() {
        return Err("text is empty".into());
    }
    if let Some(ft) = req.filtered_text.as_deref() {
        if ft.trim().is_empty() {
            return Err("text is empty after filters".into());
        }
    }
    AudioFormat::from_str(&req.format).ok_or_else(|| "unknown format".to_string())?;

    let id = uuid::Uuid::new_v4().to_string();
    let now_ms = chrono::Utc::now().timestamp_millis();
    let title = derive_title(synth_text_for_title(&req));
    let source = req
        .source
        .as_ref()
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "manual".to_string());
    let matched_folder_id = state.db.folder_rule_match(&source).map_err(err)?;
    let request_json = serde_json::to_string(&req).map_err(err)?;

    // === local per-provider usage counter (2026-06-07) ===
    // Populate provider / char_count / estimated_tokens at enqueue time so the
    // usage rollups in src-tauri/src/usage.rs are accurate even for jobs that
    // fail or are cancelled.
    //
    // Nie wolno po cichu wpadać na "google": jeśli request nie podał provider,
    // użyj `cursor_integration.provider` (domyślnie "minimax"). Dodatkowo
    // odrzucamy providerów spoza `enabled_providers` — inaczej model MiniMax
    // leciałby do Google Gemini i wracał z 404. (2026-09-01)
    let eff_provider = req
        .provider
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase)
        .unwrap_or_else(|| {
            settings
                .cursor_integration
                .provider
                .trim()
                .to_ascii_lowercase()
        });

    let allowed_providers = [
        PROVIDER_GOOGLE,
        PROVIDER_VOICEBOX,
        PROVIDER_MINIMAX,
        PROVIDER_PARADEE,
        PROVIDER_ELEVENLABS,
    ];
    if !allowed_providers.contains(&eff_provider.as_str()) {
        return Err(format!(
            "unknown provider '{eff_provider}' (allowed: {PROVIDER_GOOGLE}, {PROVIDER_VOICEBOX}, {PROVIDER_MINIMAX}, {PROVIDER_PARADEE}, {PROVIDER_ELEVENLABS})"
        ));
    }
    if !settings.is_provider_enabled(&eff_provider) {
        let available: Vec<String> = settings.enabled_provider_set().into_iter().collect();
        return Err(format!(
            "provider '{eff_provider}' is not configured (Quick Setup wyłączył tego providera); available: [{}]",
            available.join(", ")
        ));
    }
    let char_count: i64 = req.text.chars().count() as i64;
    let estimated_tokens: i64 = (char_count + 2) / 3;

    let safe_mode = settings.safe_mode;
    let privacy_mode = settings.privacy_mode.clone();
    let is_incognito = privacy_mode == crate::app_settings::PRIVACY_MODE_INCOGNITO;
    let is_private = privacy_mode == crate::app_settings::PRIVACY_MODE_PRIVATE;
    let initial_status = if safe_mode && !is_incognito {
        STATUS_PENDING_APPROVAL
    } else {
        STATUS_QUEUED
    };

    let gen = Generation {
        id: id.clone(),
        created_at: now_ms,
        text: req.text.clone(),
        title: Some(title),
        model: req.model.clone(),
        voice: req.voice.clone(),
        style: req.style.clone(),
        format: req.format.to_lowercase(),
        duration_ms: None,
        generation_ms: None,
        file_path: String::new(),
        is_archived: false,
        session_id: state.session_id.clone(),
        source,
        conversation_id: req.conversation_id.clone(),
        summary_text: req.summary_text.clone(),
        status: initial_status.to_string(),
        error: None,
        attempts: 0,
        updated_at: now_ms,
        request_json: Some(request_json),
        provider: Some(eff_provider),
        input_chars: None,
        prompt_tokens: None,
        output_tokens: None,
        total_tokens: None,
        folder_id: if is_incognito {
            None
        } else {
            matched_folder_id
        },
        ui_color: if is_private {
            Some(crate::app_settings::PRIVATE_UI_COLOR.to_string())
        } else {
            None
        },
        tag_ids: None,
        original_prompt: req.original_prompt.clone(),
        chat_session_id: None, // set after chat message is created below
        chat_message_id: None,
        char_count,
        estimated_tokens,
        // === origin attribution (2026-06-07) — additive ===
        // Populated from req.origin so external callers (Telegram bot, future
        // Discord/WhatsApp bots) can audit which messenger triggered which
        // generation. NULL for desktop-originated generations that did not
        // pass an origin block.
        origin_kind: req.origin.as_ref().map(|o| o.kind.clone()),
        origin_platform_id: req.origin.as_ref().and_then(|o| o.platform_id.clone()),
        origin_user_id: req.origin.as_ref().and_then(|o| o.user_id.clone()),
        origin_user_name: req.origin.as_ref().and_then(|o| o.user_name.clone()),
        origin_thread_id: req.origin.as_ref().and_then(|o| o.thread_id.clone()),
        // === voice-profile attribution (2026-06-09) — additive ===
        // Snapshotted from the request so it survives profile renames and
        // deletions. NULL when the caller did not specify a saved profile
        // (one-off TTS, legacy callers, external messengers that don't know
        // about voice profiles).
        voice_profile_id: req.voice_profile_id.clone(),
        context_label: req
            .context_label
            .as_ref()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty()),
        is_private,
        has_subtitles: false,
    };

    if is_incognito {
        state.ephemeral.insert(gen.clone());
        if initial_status == STATUS_QUEUED {
            let queue = state
                .job_queue()
                .ok_or_else(|| "job queue not initialized".to_string())?;
            queue.enqueue(id.clone()).map_err(err)?;
        } else {
            emit_pending_approval(state, &gen);
        }
        return Ok(gen);
    }

    // === chat-window extension (2026-06-06) ===
    // If chat_session_id is provided, auto-create the session if it doesn't
    // exist, then insert a user message (with original_prompt) and an
    // assistant message (with `text`, generation_id=NULL for now). The
    // assistant message will be back-linked to this generation after we
    // enqueue, and the message's `generation_id` will be patched once the
    // job completes (TODO: job done event hook).
    if let Some(sid) = req.chat_session_id.as_deref() {
        let conn = state.db.conn();
        // Auto-create the session if it doesn't exist (silently — this is
        // the "auto-detection" feature). Source defaults to "unknown" if
        // not derivable from the request.
        if crate::chat::db::get_session(&conn, sid)
            .map_err(err)?
            .is_none()
        {
            let source_name = req.source.clone().unwrap_or_else(|| "unknown".to_string());
            crate::chat::db::create_session(&conn, &source_name, None, None).map_err(err)?;
        }
        // User message: the original prompt that produced this reply.
        if let Some(prompt) = req.original_prompt.as_deref() {
            crate::chat::db::add_message(&conn, sid, "user", prompt, None, None).map_err(err)?;
        }
        // Assistant message: the text being synthesized. generation_id is
        // back-filled when the job finishes; for now we link via the gen
        // row's chat_message_id so the message knows its own ID. The
        // voice_profile_id is snapshotted now (before we move req) so the
        // bubble can render the badge even before the audio is ready.
        let assistant_msg = crate::chat::db::add_message(
            &conn,
            sid,
            "assistant",
            &req.text,
            None,
            req.voice_profile_id.as_deref(),
        )
        .map_err(err)?;
        drop(conn);
        // Stash the resolved session+message IDs on the generation row.
        let mut gen = gen;
        gen.chat_session_id = Some(sid.to_string());
        gen.chat_message_id = Some(assistant_msg.id.clone());
        state.db.insert(&gen).map_err(err)?;
        // Back-link the assistant message to this generation id.
        // We do this with a direct UPDATE because we already created the
        // message with generation_id=NULL.
        let conn2 = state.db.conn();
        let _ = conn2.execute(
            "UPDATE chat_messages SET generation_id = ?1 WHERE id = ?2",
            rusqlite::params![gen.id, assistant_msg.id],
        );
        if initial_status == STATUS_QUEUED {
            let queue = state
                .job_queue()
                .ok_or_else(|| "job queue not initialized".to_string())?;
            queue.enqueue(gen.id.clone()).map_err(err)?;
        } else {
            emit_pending_approval(state, &gen);
        }
        return Ok(gen);
    }
    state.db.insert(&gen).map_err(err)?;

    if initial_status == STATUS_QUEUED {
        let queue = state
            .job_queue()
            .ok_or_else(|| "job queue not initialized".to_string())?;
        queue.enqueue(id.clone()).map_err(err)?;
    } else {
        emit_pending_approval(state, &gen);
    }
    Ok(gen)
}

fn emit_pending_approval(state: &AppArc, gen: &Generation) {
    if let Some(app) = state.app_handle.get() {
        let _ = app.emit("job:pending_approval", gen);
    }
}

fn emit_safe_mode_changed(state: &AppArc, enabled: bool) {
    if let Some(app) = state.app_handle.get() {
        let _ = app.emit("safe_mode:changed", enabled);
    }
}

fn emit_privacy_mode_changed(state: &AppArc, mode: &str) {
    if let Some(app) = state.app_handle.get() {
        let _ = app.emit("privacy_mode:changed", mode);
    }
}

#[derive(Debug, Serialize)]
pub struct BulkApprovalResult {
    pub approved: usize,
    pub rejected: usize,
    pub skipped: usize,
}

pub(crate) fn approve_generation_ids(
    state: &AppArc,
    ids: &[String],
) -> Result<BulkApprovalResult, String> {
    let queue = state
        .job_queue()
        .ok_or_else(|| "job queue not initialized".to_string())?;
    let mut approved = 0usize;
    let mut skipped = 0usize;
    for id in ids {
        let row = match state.db.get(id).map_err(err)? {
            Some(g) => g,
            None => {
                skipped += 1;
                continue;
            }
        };
        if row.status != STATUS_PENDING_APPROVAL {
            skipped += 1;
            continue;
        }
        state.db.mark_queued(id).map_err(err)?;
        queue.enqueue(id.clone()).map_err(err)?;
        approved += 1;
    }
    Ok(BulkApprovalResult {
        approved,
        rejected: 0,
        skipped,
    })
}

pub(crate) fn reject_generation_ids(
    state: &AppArc,
    ids: &[String],
) -> Result<BulkApprovalResult, String> {
    let mut rejected = 0usize;
    let mut skipped = 0usize;
    for id in ids {
        let row = match state.db.get(id).map_err(err)? {
            Some(g) => g,
            None => {
                skipped += 1;
                continue;
            }
        };
        if row.status != STATUS_PENDING_APPROVAL {
            skipped += 1;
            continue;
        }
        state
            .db
            .update_status(id, STATUS_REJECTED, None)
            .map_err(err)?;
        rejected += 1;
    }
    Ok(BulkApprovalResult {
        approved: 0,
        rejected,
        skipped,
    })
}

#[tauri::command]
pub fn set_safe_mode(enabled: bool, state: State<'_, AppArc>) -> Result<bool, String> {
    {
        let mut settings = state.settings.write().map_err(err)?;
        settings.safe_mode = enabled;
        settings.normalize();
    }
    state.persist_settings().map_err(err)?;
    emit_safe_mode_changed(state.inner(), enabled);
    Ok(enabled)
}

#[tauri::command]
pub fn set_privacy_mode(mode: String, state: State<'_, AppArc>) -> Result<String, String> {
    let prev = {
        let mut settings = state.settings.write().map_err(err)?;
        let prev = settings.privacy_mode.clone();
        settings.privacy_mode = mode;
        settings.normalize();
        let next = settings.privacy_mode.clone();
        (prev, next)
    };
    if prev.0 == crate::app_settings::PRIVACY_MODE_INCOGNITO
        && prev.1 != crate::app_settings::PRIVACY_MODE_INCOGNITO
    {
        let _ = state.inner().purge_ephemeral_generations();
    }
    state.persist_settings().map_err(err)?;
    emit_privacy_mode_changed(state.inner(), &prev.1);
    Ok(prev.1)
}

#[tauri::command]
pub fn cycle_privacy_mode(state: State<'_, AppArc>) -> Result<String, String> {
    let (prev, next) = {
        let mut settings = state.settings.write().map_err(err)?;
        let prev = settings.privacy_mode.clone();
        let next = match settings.privacy_mode.as_str() {
            crate::app_settings::PRIVACY_MODE_PRIVATE => {
                crate::app_settings::PRIVACY_MODE_INCOGNITO.to_string()
            }
            crate::app_settings::PRIVACY_MODE_INCOGNITO => {
                crate::app_settings::PRIVACY_MODE_NORMAL.to_string()
            }
            _ => crate::app_settings::PRIVACY_MODE_PRIVATE.to_string(),
        };
        settings.privacy_mode = next.clone();
        settings.normalize();
        (prev, settings.privacy_mode.clone())
    };
    if prev == crate::app_settings::PRIVACY_MODE_INCOGNITO
        && next != crate::app_settings::PRIVACY_MODE_INCOGNITO
    {
        let _ = state.inner().purge_ephemeral_generations();
    }
    state.persist_settings().map_err(err)?;
    emit_privacy_mode_changed(state.inner(), &next);
    Ok(next)
}

#[tauri::command]
pub fn approve_generations(
    ids: Vec<String>,
    state: State<'_, AppArc>,
) -> Result<BulkApprovalResult, String> {
    approve_generation_ids(state.inner(), &ids)
}

#[tauri::command]
pub fn reject_generations(
    ids: Vec<String>,
    state: State<'_, AppArc>,
) -> Result<BulkApprovalResult, String> {
    reject_generation_ids(state.inner(), &ids)
}

#[tauri::command]
pub async fn generate(req: GenerateReq, state: State<'_, AppArc>) -> Result<Generation, String> {
    let state = state.inner().clone();
    enqueue_request(&state, req)
}

#[tauri::command]
pub fn get_token_usage(state: State<'_, AppArc>) -> Result<UsageSummary, String> {
    state.db.usage_summary(&state.session_id).map_err(err)
}

fn attach_tag_ids(db: &crate::db::Db, gens: &mut [Generation]) -> Result<(), String> {
    let ids: Vec<String> = gens.iter().map(|g| g.id.clone()).collect();
    let map = db.generation_tags_for_ids(&ids).map_err(err)?;
    for g in gens.iter_mut() {
        let tids = map.get(&g.id).cloned().unwrap_or_default();
        g.tag_ids = if tids.is_empty() { None } else { Some(tids) };
    }
    Ok(())
}

#[tauri::command]
pub fn list_history(
    scope: String,
    folder_id: Option<String>,
    state: State<'_, AppArc>,
) -> Result<Vec<Generation>, String> {
    match scope.as_str() {
        "session" => {
            let mut gens = state.db.list_temp_history().map_err(err)?;
            attach_tag_ids(&state.db, &mut gens)?;
            Ok(gens)
        }
        "cursor" => state
            .db
            .list_cursor_feed(&state.session_id, 30)
            .map_err(err),
        "bots" => state.db.list_bots_feed(50).map_err(err),
        "archive" => {
            let mut gens = match folder_id.as_deref() {
                Some("__all__") | None => state.db.list_archive().map_err(err)?,
                Some("__none__") => state.db.list_generations_in_folder(None).map_err(err)?,
                Some(fid) => state
                    .db
                    .list_generations_in_folder(Some(fid))
                    .map_err(err)?,
            };
            attach_tag_ids(&state.db, &mut gens)?;
            Ok(gens)
        }
        _ => Err("invalid scope".into()),
    }
}

/// List generations filtered by `origin_kind` (free-form, e.g. "telegram",
/// "discord", "webhook", "cli"). Distinct from the in-TTShub Chat tab:
/// origin covers external messengers that POSTed to /generate. New in
/// 2026-06-07 alongside the origin attribution columns.
#[tauri::command]
pub fn list_generations_for_origin(
    origin_kind: String,
    limit: Option<i64>,
    state: State<'_, AppArc>,
) -> Result<Vec<Generation>, String> {
    let lim = limit.unwrap_or(100).clamp(1, 1000);
    let trimmed = origin_kind.trim();
    if trimmed.is_empty() {
        return Err("origin_kind is empty".into());
    }
    state.db.list_by_origin_kind(trimmed, lim).map_err(err)
}

/// scope: "active" (queued+running) | "interrupted" | "failed" | "pending_approval" | "all".
#[tauri::command]
pub fn list_jobs(scope: String, state: State<'_, AppArc>) -> Result<Vec<Generation>, String> {
    let statuses: &[&str] = match scope.as_str() {
        "active" => &["queued", "running"],
        "interrupted" => &["interrupted"],
        "failed" => &["failed"],
        "pending_approval" => &[STATUS_PENDING_APPROVAL],
        "all" => &[
            "queued",
            "running",
            "interrupted",
            "failed",
            "cancelled",
            STATUS_PENDING_APPROVAL,
            STATUS_REJECTED,
        ],
        _ => return Err("invalid scope".into()),
    };
    let mut db_rows = state.db.list_by_statuses(statuses).map_err(err)?;
    let mut ephemeral_rows = state.ephemeral.list_by_statuses(statuses);
    db_rows.append(&mut ephemeral_rows);
    Ok(db_rows)
}

#[tauri::command]
pub fn cancel_job(id: String, state: State<'_, AppArc>) -> Result<(), String> {
    let ephemeral = state.is_ephemeral(&id);
    let row = if ephemeral {
        state.ephemeral.get(&id)
    } else {
        state.db.get(&id).map_err(err)?
    }
    .ok_or_else(|| "not found".to_string())?;
    match row.status.as_str() {
        "queued" => {
            if let Some(q) = state.job_queue() {
                q.request_cancel(&id);
            }
            if ephemeral {
                state.ephemeral.update_status(&id, STATUS_CANCELLED, None);
                if let Some(g) = state.ephemeral.remove(&id) {
                    if !g.file_path.is_empty() {
                        let _ = std::fs::remove_file(&g.file_path);
                    }
                }
            } else {
                state
                    .db
                    .update_status(&id, STATUS_CANCELLED, None)
                    .map_err(err)?;
            }
            Ok(())
        }
        "running" => {
            if let Some(q) = state.job_queue() {
                q.request_cancel(&id);
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

#[tauri::command]
pub fn resume_job(id: String, state: State<'_, AppArc>) -> Result<Generation, String> {
    let row = state
        .db
        .get(&id)
        .map_err(err)?
        .ok_or_else(|| "not found".to_string())?;
    if row.request_json.is_none() {
        return Err("cannot resume: missing original request".into());
    }
    if !matches!(row.status.as_str(), "interrupted" | "failed" | "cancelled") {
        return Err(format!("cannot resume from status '{}'", row.status));
    }
    state.db.mark_queued(&id).map_err(err)?;
    let queue = state
        .job_queue()
        .ok_or_else(|| "job queue not initialized".to_string())?;
    queue.enqueue(id.clone()).map_err(err)?;
    state
        .db
        .get(&id)
        .map_err(err)?
        .ok_or_else(|| "not found".into())
}

#[tauri::command]
pub fn discard_job(id: String, state: State<'_, AppArc>) -> Result<(), String> {
    if let Some(g) = state.db.get(&id).map_err(err)? {
        if !g.file_path.is_empty() && g.status != STATUS_DONE {
            let _ = std::fs::remove_file(&g.file_path);
        }
    }
    state.db.delete(&id).map_err(err)
}

#[tauri::command]
pub fn resume_all_interrupted(state: State<'_, AppArc>) -> Result<Vec<Generation>, String> {
    let rows = state
        .db
        .list_by_statuses(&[STATUS_INTERRUPTED])
        .map_err(err)?;
    let queue = state
        .job_queue()
        .ok_or_else(|| "job queue not initialized".to_string())?;
    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        if row.request_json.is_none() {
            continue;
        }
        state.db.mark_queued(&row.id).map_err(err)?;
        queue.enqueue(row.id.clone()).map_err(err)?;
        if let Ok(Some(g)) = state.db.get(&row.id) {
            out.push(g);
        }
    }
    Ok(out)
}

#[tauri::command]
pub fn discard_all_interrupted(state: State<'_, AppArc>) -> Result<usize, String> {
    let rows = state
        .db
        .list_by_statuses(&[STATUS_INTERRUPTED])
        .map_err(err)?;
    let n = rows.len();
    for row in rows {
        if !row.file_path.is_empty() {
            let _ = std::fs::remove_file(&row.file_path);
        }
        let _ = state.db.delete(&row.id);
    }
    Ok(n)
}

#[tauri::command]
pub fn update_generation_title(
    id: String,
    title: String,
    state: State<'_, AppArc>,
) -> Result<Generation, String> {
    let mut g = state
        .db
        .get(&id)
        .map_err(err)?
        .ok_or_else(|| "not found".to_string())?;
    let trimmed = title.trim();
    let stored = if trimmed.is_empty() {
        derive_title(&g.text)
    } else {
        trimmed.to_string()
    };
    state.db.update_title(&id, &stored).map_err(err)?;
    g.title = Some(stored);
    Ok(g)
}

#[tauri::command]
pub fn update_generation_ui_color(
    id: String,
    ui_color: Option<String>,
    state: State<'_, AppArc>,
) -> Result<Generation, String> {
    if let Some(ref c) = ui_color {
        let t = c.trim();
        if t.is_empty() {
            return Err("kolor nie może być pusty".into());
        }
        if !t.starts_with('#') || (t.len() != 7 && t.len() != 4) {
            return Err("kolor musi być w formacie #RGB lub #RRGGBB".into());
        }
        for ch in t.chars().skip(1) {
            if !ch.is_ascii_hexdigit() {
                return Err("nieprawidłowy kolor hex".into());
            }
        }
    }
    state
        .db
        .update_ui_color(&id, ui_color.as_deref())
        .map_err(err)?;
    let mut g = state
        .db
        .get(&id)
        .map_err(err)?
        .ok_or_else(|| "not found".to_string())?;
    g.ui_color = ui_color;
    Ok(g)
}

#[tauri::command]
pub fn archive_generation(
    id: String,
    format: String,
    state: State<'_, AppArc>,
) -> Result<Generation, String> {
    let target = AudioFormat::from_str(&format).ok_or_else(|| "unknown format".to_string())?;
    do_archive(&state, id, target, None)
}

/// Move or copy audio into archive. `folder_id`: `None` = root archive; `Some` = subfolder.
pub fn do_archive(
    state: &AppArc,
    id: String,
    target: AudioFormat,
    folder_id: Option<String>,
) -> Result<Generation, String> {
    let id = id.as_str();
    let mut g = state
        .db
        .get(id)
        .map_err(err)?
        .ok_or_else(|| "not found".to_string())?;
    let src = PathBuf::from(&g.file_path);
    if !src.is_file() {
        return Err("source audio file missing".into());
    }
    let paths = read_paths(state)?;
    let dst_dir = if let Some(ref fid) = folder_id {
        let folder = state
            .db
            .folder_by_id(fid)
            .map_err(err)?
            .ok_or_else(|| "folder not found".to_string())?;
        let dir = paths.folder_dir(&folder);
        std::fs::create_dir_all(&dir).map_err(err)?;
        dir
    } else {
        std::fs::create_dir_all(&paths.archive).map_err(err)?;
        paths.archive.clone()
    };
    let dst = dst_dir.join(format!("{id}.{}", target.ext()));
    drop(paths);

    let current = AudioFormat::from_str(&g.format).unwrap_or(AudioFormat::Wav);
    if g.is_archived && src == dst {
        state
            .db
            .update_archived(
                id,
                true,
                &dst.to_string_lossy(),
                &target.ext().to_string(),
                folder_id.as_deref(),
            )
            .map_err(err)?;
        g.folder_id = folder_id;
        return Ok(g);
    }
    if dst.exists() {
        let _ = std::fs::remove_file(&dst);
    }
    if current == target {
        if g.is_archived {
            std::fs::rename(&src, &dst).map_err(err)?;
        } else {
            std::fs::copy(&src, &dst).map_err(err)?;
            let _ = std::fs::remove_file(&src);
        }
    } else {
        convert_audio_file(&src, &dst, target).map_err(err)?;
        if g.is_archived {
            let _ = std::fs::remove_file(&src);
        } else {
            let _ = std::fs::remove_file(&src);
        }
    }

    let dst_str = dst.to_string_lossy().to_string();
    let format_str = target.ext().to_string();
    state
        .db
        .update_archived(id, true, &dst_str, &format_str, folder_id.as_deref())
        .map_err(err)?;
    g.is_archived = true;
    g.file_path = dst_str;
    g.format = format_str;
    g.folder_id = folder_id;
    Ok(g)
}

pub fn list_folders_impl(state: &AppArc) -> Result<Vec<Folder>, String> {
    state.db.folder_list().map_err(err)
}

#[tauri::command]
pub fn list_folders(state: State<'_, AppArc>) -> Result<Vec<Folder>, String> {
    list_folders_impl(state.inner())
}

pub fn create_folder_impl(
    state: &AppArc,
    name: String,
    color: Option<String>,
) -> Result<Folder, String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err("folder name is empty".into());
    }
    let base_slug = slugify_name(trimmed);
    let existing = state.db.folder_slugs().map_err(err)?;
    let slug = unique_slug(&base_slug, &existing);
    let now = chrono::Utc::now().timestamp_millis();
    let sort_order = state.db.folder_max_sort_order().map_err(err)? + 1;
    let folder = Folder {
        id: uuid::Uuid::new_v4().to_string(),
        name: trimmed.to_string(),
        slug: slug.clone(),
        color: color.filter(|c| !c.trim().is_empty()),
        sort_order,
        created_at: now,
    };
    state.db.folder_insert(&folder).map_err(err)?;
    let paths = read_paths(state)?;
    std::fs::create_dir_all(paths.folder_dir(&folder)).map_err(err)?;
    Ok(folder)
}

#[tauri::command]
pub fn create_folder(
    name: String,
    color: Option<String>,
    state: State<'_, AppArc>,
) -> Result<Folder, String> {
    create_folder_impl(state.inner(), name, color)
}

pub fn rename_folder_impl(state: &AppArc, id: String, new_name: String) -> Result<Folder, String> {
    let trimmed = new_name.trim();
    if trimmed.is_empty() {
        return Err("folder name is empty".into());
    }
    let folder = state
        .db
        .folder_by_id(&id)
        .map_err(err)?
        .ok_or_else(|| "folder not found".to_string())?;
    let base_slug = slugify_name(trimmed);
    let existing: Vec<String> = state
        .db
        .folder_slugs()
        .map_err(err)?
        .into_iter()
        .filter(|s| s != &folder.slug)
        .collect();
    let new_slug = unique_slug(&base_slug, &existing);
    let paths = read_paths(state)?;
    let old_dir = paths.folder_dir(&folder);
    let new_folder = Folder {
        name: trimmed.to_string(),
        slug: new_slug.clone(),
        ..folder.clone()
    };
    let new_dir = paths.folder_dir(&new_folder);
    if old_dir != new_dir {
        rename_dir(&old_dir, &new_dir).map_err(err)?;
        let gen_paths = state.db.generation_paths_for_folder(&id).map_err(err)?;
        for (gid, old_path) in gen_paths {
            let old_pb = PathBuf::from(&old_path);
            if let Ok(rel) = old_pb.strip_prefix(&old_dir) {
                let new_path = new_dir.join(rel);
                if old_pb != new_path {
                    let _ = std::fs::rename(&old_pb, &new_path);
                    if let Ok(Some(g)) = state.db.get(&gid) {
                        let new_path_str = new_path.to_string_lossy().to_string();
                        state
                            .db
                            .update_archived(
                                &gid,
                                g.is_archived,
                                &new_path_str,
                                &g.format,
                                g.folder_id.as_deref(),
                            )
                            .map_err(err)?;
                    }
                }
            }
        }
    }
    state
        .db
        .folder_update_meta(&id, trimmed, &new_slug, folder.color.as_deref())
        .map_err(err)?;
    state
        .db
        .folder_by_id(&id)
        .map_err(err)?
        .ok_or_else(|| "folder not found".into())
}

#[tauri::command]
pub fn rename_folder(
    id: String,
    new_name: String,
    state: State<'_, AppArc>,
) -> Result<Folder, String> {
    rename_folder_impl(state.inner(), id, new_name)
}

pub fn delete_folder_impl(state: &AppArc, id: String, mode: String) -> Result<(), String> {
    let folder = state
        .db
        .folder_by_id(&id)
        .map_err(err)?
        .ok_or_else(|| "folder not found".to_string())?;
    let paths = read_paths(state)?;
    let folder_dir = paths.folder_dir(&folder);

    match mode.as_str() {
        "unassign" => {
            let gens = state.db.generation_paths_for_folder(&id).map_err(err)?;
            for (gid, file_path) in gens {
                if let Ok(Some(g)) = state.db.get(&gid) {
                    if g.status != STATUS_DONE {
                        continue;
                    }
                    let target = AudioFormat::from_str(&g.format).unwrap_or(AudioFormat::Wav);
                    let _ = do_archive(&state, gid.clone(), target, None);
                } else if !file_path.is_empty() {
                    let src = PathBuf::from(&file_path);
                    if src.is_file() {
                        let dst = paths.archive.join(
                            src.file_name()
                                .unwrap_or_else(|| std::ffi::OsStr::new("audio.wav")),
                        );
                        let _ = std::fs::rename(&src, &dst);
                    }
                }
            }
            state.db.unassign_folder_generations(&id).map_err(err)?;
        }
        "delete_items" => {
            let gens = state.db.generation_paths_for_folder(&id).map_err(err)?;
            for (gid, file_path) in gens {
                if !file_path.is_empty() {
                    let _ = std::fs::remove_file(&file_path);
                }
                let _ = state.db.delete(&gid);
            }
        }
        _ => return Err("mode must be unassign or delete_items".into()),
    }

    let _ = std::fs::remove_dir_all(&folder_dir);
    state.db.folder_delete(&id).map_err(err)?;
    Ok(())
}

#[tauri::command]
pub fn delete_folder(id: String, mode: String, state: State<'_, AppArc>) -> Result<(), String> {
    delete_folder_impl(state.inner(), id, mode)
}

pub fn list_tags_impl(state: &AppArc) -> Result<Vec<Tag>, String> {
    state.db.tag_list().map_err(err)
}

#[tauri::command]
pub fn list_tags(state: State<'_, AppArc>) -> Result<Vec<Tag>, String> {
    list_tags_impl(state.inner())
}

pub fn create_tag_impl(state: &AppArc, name: String, color: Option<String>) -> Result<Tag, String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err("tag name is empty".into());
    }
    let base_slug = slugify_name(trimmed);
    let existing = state.db.tag_slugs().map_err(err)?;
    let slug = unique_slug(&base_slug, &existing);
    let now = chrono::Utc::now().timestamp_millis();
    let sort_order = state.db.tag_max_sort_order().map_err(err)? + 1;
    let tag = Tag {
        id: uuid::Uuid::new_v4().to_string(),
        name: trimmed.to_string(),
        slug,
        color: color.filter(|c| !c.trim().is_empty()),
        sort_order,
        created_at: now,
    };
    state.db.tag_insert(&tag).map_err(err)?;
    Ok(tag)
}

#[tauri::command]
pub fn create_tag(
    name: String,
    color: Option<String>,
    state: State<'_, AppArc>,
) -> Result<Tag, String> {
    create_tag_impl(state.inner(), name, color)
}

pub fn rename_tag_impl(state: &AppArc, id: String, new_name: String) -> Result<Tag, String> {
    let trimmed = new_name.trim();
    if trimmed.is_empty() {
        return Err("tag name is empty".into());
    }
    let tag = state
        .db
        .tag_by_id(&id)
        .map_err(err)?
        .ok_or_else(|| "tag not found".to_string())?;
    let base_slug = slugify_name(trimmed);
    let existing: Vec<String> = state
        .db
        .tag_slugs()
        .map_err(err)?
        .into_iter()
        .filter(|s| s != &tag.slug)
        .collect();
    let new_slug = unique_slug(&base_slug, &existing);
    state
        .db
        .tag_update_meta(&id, trimmed, &new_slug, tag.color.as_deref())
        .map_err(err)?;
    state
        .db
        .tag_by_id(&id)
        .map_err(err)?
        .ok_or_else(|| "tag not found".into())
}

#[tauri::command]
pub fn rename_tag(id: String, new_name: String, state: State<'_, AppArc>) -> Result<Tag, String> {
    rename_tag_impl(state.inner(), id, new_name)
}

pub fn delete_tag_impl(state: &AppArc, id: String) -> Result<(), String> {
    if state.db.tag_by_id(&id).map_err(err)?.is_none() {
        return Err("tag not found".into());
    }
    state.db.tag_delete(&id).map_err(err)?;
    Ok(())
}

#[tauri::command]
pub fn delete_tag(id: String, state: State<'_, AppArc>) -> Result<(), String> {
    delete_tag_impl(state.inner(), id)
}

pub fn set_generation_tags_impl(
    state: &AppArc,
    generation_id: String,
    tag_ids: Vec<String>,
) -> Result<Generation, String> {
    let mut g = state
        .db
        .get(&generation_id)
        .map_err(err)?
        .ok_or_else(|| "not found".to_string())?;
    if !g.is_archived {
        return Err("tags can only be assigned to archived generations".into());
    }
    for tid in &tag_ids {
        if state.db.tag_by_id(tid).map_err(err)?.is_none() {
            return Err(format!("tag not found: {tid}"));
        }
    }
    state
        .db
        .set_generation_tags(&generation_id, &tag_ids)
        .map_err(err)?;
    g.tag_ids = if tag_ids.is_empty() {
        None
    } else {
        Some(tag_ids)
    };
    Ok(g)
}

#[tauri::command]
pub fn set_generation_tags(
    generation_id: String,
    tag_ids: Vec<String>,
    state: State<'_, AppArc>,
) -> Result<Generation, String> {
    set_generation_tags_impl(state.inner(), generation_id, tag_ids)
}

pub fn move_to_folder_impl(
    state: &AppArc,
    generation_id: String,
    folder_id: Option<String>,
) -> Result<Generation, String> {
    let g = state
        .db
        .get(&generation_id)
        .map_err(err)?
        .ok_or_else(|| "not found".to_string())?;
    if g.status != STATUS_DONE {
        return Err("can only move completed generations".into());
    }
    let target = AudioFormat::from_str(&g.format).unwrap_or(AudioFormat::Wav);
    do_archive(state, generation_id, target, folder_id)
}

#[tauri::command]
pub fn move_to_folder(
    generation_id: String,
    folder_id: Option<String>,
    state: State<'_, AppArc>,
) -> Result<Generation, String> {
    move_to_folder_impl(state.inner(), generation_id, folder_id)
}

pub fn list_folder_rules_impl(state: &AppArc) -> Result<Vec<FolderRule>, String> {
    state.db.folder_rules_list().map_err(err)
}

#[tauri::command]
pub fn list_folder_rules(state: State<'_, AppArc>) -> Result<Vec<FolderRule>, String> {
    list_folder_rules_impl(state.inner())
}

pub fn upsert_folder_rule_impl(
    state: &AppArc,
    rule: FolderRuleInput,
) -> Result<FolderRule, String> {
    if state
        .db
        .folder_by_id(&rule.folder_id)
        .map_err(err)?
        .is_none()
    {
        return Err("folder not found".into());
    }
    let match_source = rule.match_source.trim().to_lowercase();
    if match_source.is_empty() {
        return Err("match_source is empty".into());
    }
    let now = chrono::Utc::now().timestamp_millis();
    let stored = FolderRule {
        id: rule
            .id
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| uuid::Uuid::new_v4().to_string()),
        folder_id: rule.folder_id,
        match_source,
        priority: rule.priority,
        enabled: rule.enabled,
        created_at: now,
    };
    state.db.folder_rule_upsert(&stored).map_err(err)?;
    Ok(stored)
}

#[tauri::command]
pub fn upsert_folder_rule(
    rule: FolderRuleInput,
    state: State<'_, AppArc>,
) -> Result<FolderRule, String> {
    upsert_folder_rule_impl(state.inner(), rule)
}

pub fn delete_folder_rule_impl(state: &AppArc, id: String) -> Result<(), String> {
    state.db.folder_rule_delete(&id).map_err(err)
}

#[tauri::command]
pub fn delete_folder_rule(id: String, state: State<'_, AppArc>) -> Result<(), String> {
    delete_folder_rule_impl(state.inner(), id)
}

#[tauri::command]
pub fn delete_generation(id: String, state: State<'_, AppArc>) -> Result<(), String> {
    if let Some(g) = state.db.get(&id).map_err(err)? {
        let _ = std::fs::remove_file(&g.file_path);
        remove_clipboard_cache(&state, &g.id);
    }
    state.db.delete(&id).map_err(err)?;
    state.apply_temp_retention().map_err(err)
}

#[tauri::command]
pub fn read_text_file(path: String) -> Result<String, String> {
    std::fs::read_to_string(&path).map_err(err)
}

#[tauri::command]
pub fn write_text_file(path: String, content: String) -> Result<(), String> {
    std::fs::write(&path, content).map_err(err)
}

#[tauri::command]
pub fn export_generation_to_path(
    id: String,
    dest_path: String,
    state: State<'_, AppArc>,
) -> Result<(), String> {
    let g = state
        .db
        .get(&id)
        .map_err(err)?
        .ok_or_else(|| "not found".to_string())?;
    if g.file_path.trim().is_empty() {
        return Err("brak pliku audio dla tej generacji".into());
    }
    let src = PathBuf::from(&g.file_path);
    if !src.is_file() {
        return Err("plik źródłowy nie istnieje".into());
    }
    let dest = PathBuf::from(&dest_path);
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(err)?;
    }

    let target = dest
        .extension()
        .and_then(|e| e.to_str())
        .and_then(AudioFormat::from_str);

    match target {
        Some(AudioFormat::Mp3) => {
            prepare_generation_mp3_with_metadata(&state, &g, &src, &dest)?;
        }
        Some(fmt) => {
            let current = AudioFormat::from_str(&g.format).unwrap_or(AudioFormat::Wav);
            if current == fmt && src != dest {
                std::fs::copy(&src, &dest).map_err(err)?;
            } else {
                convert_audio_file(&src, &dest, fmt).map_err(err)?;
            }
        }
        None => {
            std::fs::copy(&src, &dest).map_err(err)?;
        }
    }
    Ok(())
}

fn resolve_template_id(state: &AppArc, explicit: Option<String>) -> Result<String, String> {
    if let Some(id) = explicit.filter(|s| !s.trim().is_empty()) {
        return Ok(id);
    }
    let settings = state.settings.read().map_err(|e| err(e))?;
    Ok(crate::video_template::default_template_id(&settings))
}

#[tauri::command]
pub async fn export_generation_mp4_to_path(
    id: String,
    dest_path: String,
    template_id: Option<String>,
    app: AppHandle,
    state: State<'_, AppArc>,
) -> Result<(), String> {
    let g = resolve_generation_or_err(state.inner(), &id)?;
    let _ = app.emit(
        "mp4-export-progress",
        crate::video_export::Mp4ExportProgress {
            id: id.clone(),
            phase: "start".into(),
            percent: 0.0,
            message: "Przygotowuję MP4…".into(),
            eta_ms: None,
        },
    );
    let app_progress = app.clone();
    let progress: Arc<dyn Fn(crate::video_export::Mp4ExportProgress) + Send + Sync> =
        Arc::new(move |p| {
            let _ = app_progress.emit("mp4-export-progress", &p);
        });
    let token = crate::video_export::begin_mp4_export(&id);
    let token_for_render = token.clone();
    let state_arc = state.inner().clone();
    let export_id = id.clone();
    let resolve_video = crate::video_export::bundled_video_resolver(&app);
    let src = tauri::async_runtime::spawn_blocking(move || {
        resolve_share_mp4_path(
            &state_arc,
            &g,
            Some(progress),
            template_id,
            Some(&resolve_video),
            Some(token_for_render),
        )
    })
    .await
    .map_err(err)?;
    crate::video_export::finish_mp4_export(&export_id, &token);
    let src = src?;
    let dest = PathBuf::from(&dest_path);
    if src == dest {
        return Ok(());
    }
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(err)?;
    }
    let _ = std::fs::copy(&src, &dest).map_err(err)?;
    let _ = app.emit(
        "mp4-export-progress",
        crate::video_export::Mp4ExportProgress {
            id,
            phase: "done".into(),
            percent: 1.0,
            message: "Zapisano MP4 na dysku".into(),
            eta_ms: Some(0),
        },
    );
    Ok(())
}

#[tauri::command]
pub fn cancel_generation_mp4_export(id: String) -> bool {
    crate::video_export::cancel_mp4_export(&id)
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct SubtitleWord {
    pub text: String,
    pub start_ms: u64,
    pub end_ms: u64,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct SubtitlePayload {
    pub words: Vec<SubtitleWord>,
    pub source_text: String,
    pub duration_ms: u64,
}

fn load_generation_subtitles(state: &AppArc, id: &str) -> Result<Option<SubtitlePayload>, String> {
    let Some(path) = generation_subtitles_path(state, id) else {
        return Ok(None);
    };
    let bytes = std::fs::read(&path).map_err(err)?;
    let g = state.db.get(id).map_err(err)?;
    let audio_duration_ms = g
        .as_ref()
        .and_then(|row| row.duration_ms)
        .filter(|v| *v > 0)
        .map(|v| v as u64);
    let words = parse_minimax_subtitles_with_duration(&bytes, audio_duration_ms).map_err(err)?;
    // MiniMax's `Word` granularity ships per-phoneme sub-tokens in
    // `timestamped_words`; the worker-level SRT sidecar merge happens
    // separately. The SubtitlesModal UI consumes `getGenerationSubtitles`
    // and previously received the raw sub-token stream, which read as
    // letter-split text ("C ze ś , z"). Merge here too so the modal
    // shows whole words. Idempotent if upstream already merged.
    let words = merge_subwords_to_words(&words);
    let source_text = g
        .as_ref()
        .map(|row| row.text.trim().to_string())
        .unwrap_or_default();
    let duration_ms = words
        .last()
        .map(|w| w.end_ms)
        .unwrap_or(0)
        .max(audio_duration_ms.unwrap_or(0));
    let words = words
        .into_iter()
        .map(|w: TimedWord| SubtitleWord {
            text: w.text,
            start_ms: w.start_ms,
            end_ms: w.end_ms,
        })
        .collect();
    Ok(Some(SubtitlePayload {
        words,
        source_text,
        duration_ms,
    }))
}

#[tauri::command]
pub fn get_generation_subtitles(
    id: String,
    state: State<'_, AppArc>,
) -> Result<Option<SubtitlePayload>, String> {
    load_generation_subtitles(state.inner(), &id)
}

#[tauri::command]
pub fn export_generation_subtitles(
    id: String,
    dest_path: String,
    format: String,
    state: State<'_, AppArc>,
) -> Result<(), String> {
    let payload = load_generation_subtitles(state.inner(), &id)?
        .ok_or_else(|| "brak pliku napisów dla tej generacji".to_string())?;
    let dest = PathBuf::from(&dest_path);
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(err)?;
    }
    let body = match format.as_str() {
        "srt" => format_srt(
            &payload
                .words
                .iter()
                .map(|w| TimedWord {
                    text: w.text.clone(),
                    start_ms: w.start_ms,
                    end_ms: w.end_ms,
                })
                .collect::<Vec<_>>(),
        ),
        "json" => serde_json::to_string_pretty(&payload.words).map_err(err)?,
        other => return Err(format!("nieobsługiwany format napisów: {other}")),
    };
    std::fs::write(&dest, body).map_err(err)?;
    Ok(())
}

fn resolve_generation_or_err(state: &AppArc, id: &str) -> Result<Generation, String> {
    state
        .resolve_generation(id)
        .map_err(err)?
        .ok_or_else(|| "not found".to_string())
}

/// For private generations, copy to a clearly named temp file before sharing via clipboard.
fn clipboard_share_path(state: &AppArc, src: &Path, gen: &Generation) -> Result<PathBuf, String> {
    if !gen.is_private {
        return Ok(src.to_path_buf());
    }
    let paths = read_paths(state)?;
    let share_dir = paths.temp.join("clipboard_share");
    std::fs::create_dir_all(&share_dir).map_err(err)?;
    let stem = src.file_name().and_then(|s| s.to_str()).unwrap_or("plik");
    let dst = share_dir.join(format!("PRYWATNE_{stem}"));
    if dst != src {
        let _ = std::fs::copy(src, &dst).map_err(err)?;
    }
    Ok(dst)
}

#[tauri::command]
pub async fn copy_generation_mp4_to_clipboard(
    id: String,
    template_id: Option<String>,
    app: AppHandle,
    state: State<'_, AppArc>,
) -> Result<(), String> {
    use crate::video_export::Mp4ExportProgress;

    let g = resolve_generation_or_err(state.inner(), &id)?;

    let _ = app.emit(
        "mp4-export-progress",
        Mp4ExportProgress {
            id: id.clone(),
            phase: "start".to_string(),
            percent: 0.0,
            message: "Przygotowuję MP4…".to_string(),
            eta_ms: None,
        },
    );

    let app_progress = app.clone();
    let progress: Arc<dyn Fn(Mp4ExportProgress) + Send + Sync> = Arc::new(move |p| {
        let _ = app_progress.emit("mp4-export-progress", &p);
    });

    let resolve_video = crate::video_export::bundled_video_resolver(&app);

    let state_arc = state.inner().clone();
    let gen = g.clone();
    let tpl_id = template_id.clone();
    let resolve_video_for_blocking = resolve_video.clone();
    let token = crate::video_export::begin_mp4_export(&id);
    let token_for_render = token.clone();
    let export_id = id.clone();
    let path = tauri::async_runtime::spawn_blocking(move || {
        resolve_share_mp4_path(
            &state_arc,
            &gen,
            Some(progress),
            tpl_id,
            Some(&resolve_video_for_blocking),
            Some(token_for_render),
        )
    })
    .await
    .map_err(|e| format!("{e}"))?;
    crate::video_export::finish_mp4_export(&export_id, &token);
    let path = path?;

    let clip_path = clipboard_share_path(state.inner(), &path, &g)?;
    let mut clipboard = arboard::Clipboard::new().map_err(|e| format!("schowek: {e}"))?;
    clipboard
        .set()
        .file_list(&[clip_path.as_path()])
        .map_err(|e| format!("kopiowanie do schowka: {e}"))?;

    let is_ephemeral = state.is_ephemeral(&id);
    let auto_archive = state
        .settings
        .read()
        .map(|s| s.auto_archive_mp4_on_clipboard)
        .unwrap_or(true);
    if auto_archive && !is_ephemeral {
        let tpl = resolve_template_id(state.inner(), template_id)?;
        let _ = maybe_archive_mp4(state.inner(), &g, &path, &tpl, "clipboard");
    }

    let _ = app.emit(
        "mp4-export-progress",
        Mp4ExportProgress {
            id,
            phase: "done".to_string(),
            percent: 1.0,
            message: "Skopiowano MP4 do schowka".to_string(),
            eta_ms: Some(0),
        },
    );
    Ok(())
}

fn mp4_title_lines(state: &AppArc, gen: &Generation) -> Vec<String> {
    use crate::video_export::wrap_title_lines;
    let tags = clipboard_tags_for_generation(state, gen);
    let overlay = if tags.artist == "TTS Hub" {
        tags.title
    } else {
        format!("{} — {}", tags.title, tags.artist)
    };
    wrap_title_lines(&overlay, 3)
}

fn mp4_footer_line(state: &AppArc, gen: &Generation) -> String {
    let tags = clipboard_tags_for_generation(state, gen);
    let voice = if tags.artist.is_empty() {
        gen.voice.clone()
    } else {
        tags.artist
    };
    let model = short_model_label(&gen.model);
    let duration = gen
        .duration_ms
        .map(format_duration_short)
        .unwrap_or_else(|| "—".to_string());
    format!("{voice} · {model} · {duration} · TTS Hub")
}

fn expand_footer_template(template_str: &str, state: &AppArc, gen: &Generation) -> String {
    let tags = clipboard_tags_for_generation(state, gen);
    let voice = if tags.artist.is_empty() {
        gen.voice.clone()
    } else {
        tags.artist
    };
    let title = tags.title;
    let model = short_model_label(&gen.model);
    let duration = gen
        .duration_ms
        .map(format_duration_short)
        .unwrap_or_else(|| "—".to_string());
    let date = {
        let secs = gen.created_at.max(0) as i64;
        if secs > 0 {
            format!("{}", secs)
        } else {
            "—".to_string()
        }
    };
    template_str
        .replace("{{voice}}", &voice)
        .replace("{{model}}", &model)
        .replace("{{duration}}", &duration)
        .replace("{{title}}", &title)
        .replace("{{date}}", &date)
}

fn short_model_label(model: &str) -> String {
    let trimmed = model.trim();
    if trimmed.is_empty() {
        return "TTS".to_string();
    }
    trimmed
        .rsplit('/')
        .next()
        .unwrap_or(trimmed)
        .replace("speech-", "")
}

fn format_duration_short(ms: i64) -> String {
    let total = ms.max(0) as u64;
    let s = total / 1000;
    let m = s / 60;
    let sec = s % 60;
    if m > 0 {
        format!("{m}:{sec:02}")
    } else {
        format!("0:{sec:02}")
    }
}

pub fn generation_subtitles_path(state: &AppArc, id: &str) -> Option<PathBuf> {
    let paths = read_paths(state).ok()?;
    // Prefer the live sidecar under temp/ (still in queue / just finished).
    // Fall back to archive/ so the Composer "Czasy słów" modal keeps showing
    // subtitles after the user has archived the generation.
    let temp = paths.temp.join(format!("{id}_subtitles.json"));
    if temp.is_file() {
        return Some(temp);
    }
    paths
        .archive
        .join(format!("{id}_subtitles.json"))
        .is_file()
        .then(|| paths.archive.join(format!("{id}_subtitles.json")))
}

fn karaoke_source_text(gen: &Generation) -> String {
    gen.text.trim().to_string()
}

fn wants_karaoke_export(
    gen: &Generation,
    subtitle_json: &Option<PathBuf>,
    template_karaoke: bool,
) -> bool {
    if !template_karaoke {
        return false;
    }
    subtitle_json.as_ref().map(|p| p.is_file()).unwrap_or(false)
        || !karaoke_source_text(gen).is_empty()
}

fn generation_request_profile_id(gen: &Generation) -> Option<String> {
    let raw = gen.request_json.as_deref()?;
    serde_json::from_str::<GenerateReq>(raw)
        .ok()?
        .profile_id
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn render_share_mp4(
    state: &AppArc,
    gen: &Generation,
    dst: &Path,
    progress: Option<Arc<dyn Fn(crate::video_export::Mp4ExportProgress) + Send + Sync>>,
    cancel: Option<Arc<std::sync::atomic::AtomicBool>>,
    template: &crate::video_template::VideoTemplate,
    resolve_video: Option<&crate::video_export::VideoPathResolver>,
) -> Result<(), String> {
    use crate::avatar_layer::{pre_render_avatar_overlay, AvatarRenderOptions};
    use crate::video_export::{
        apply_template_to_opts, export_still_video_with_audio, ShareVideoExportOptions,
    };
    use crate::video_template::VideoLayer;

    if gen.file_path.trim().is_empty() {
        return Err("brak pliku audio dla tej generacji".into());
    }
    let audio = PathBuf::from(&gen.file_path);
    if !audio.is_file() {
        return Err("plik audio nie istnieje".into());
    }

    // Detect the visible CoverLayer once. When its mode is
    // `animated_avatar` we will (a) require an avatar JPG for the voice,
    // (b) pre-render a silent overlay MP4 and feed it into the template
    // pipeline as the cover source, and (c) clear the static cover rect
    // so ffmpeg doesn't double-up with the profile image.
    let cover_layer_mode = template.layers.iter().find_map(|l| match l {
        VideoLayer::Cover {
            visible: true,
            mode,
            ..
        } => Some(mode.as_str()),
        _ => None,
    });
    let wants_animated_cover = cover_layer_mode == Some("animated_avatar");

    let mut animated_overlay_path: Option<PathBuf> = None;
    if wants_animated_cover {
        let paths = read_paths(state)?;
        let provider = gen.provider.as_deref().unwrap_or("google");
        let voice_id = gen.voice.trim();
        let avatar_path = crate::avatars::voice_avatar_path(&paths, provider, voice_id);
        if !avatar_path.is_file() {
            return Err(format!(
                "brak awatara dla głosu {} — wgraj awatar profilu, aby użyć okładki Animowany awatar",
                voice_id
            ));
        }

        // Per-layer mouthYRatio + mouthPhysics override the voice profile
        // defaults so the user can tune the cover locally without losing
        // the per-voice setting.
        let (mouth_y_ratio, mouth_physics) = template
            .layers
            .iter()
            .find_map(|l| match l {
                VideoLayer::Cover {
                    visible: true,
                    mouth_y_ratio,
                    mouth_physics,
                    ..
                } => Some((*mouth_y_ratio, mouth_physics.clone())),
                _ => None,
            })
            .unwrap_or((0.0_f32, None));

        // Per-template override beats per-voice profile, which beats default.
        // `0.0` in the template layer is the sentinel "use the profile default".
        let mouth_y_ratio = if mouth_y_ratio > 0.0 {
            mouth_y_ratio.clamp(0.1, 0.9)
        } else {
            state
                .settings
                .read()
                .map(|s| {
                    s.voice_profiles
                        .iter()
                        .find(|p| {
                            p.provider.eq_ignore_ascii_case(provider) && p.voice.trim() == voice_id
                        })
                        .map(|p| p.mouth_y_ratio)
                        .unwrap_or(0.55)
                })
                .unwrap_or(0.55)
                .clamp(0.1, 0.9)
        };

        let overlay_dest = paths
            .archive
            .join("avatar_overlay")
            .join(format!("{}_{}.mp4", &gen.id, &template.id));
        if let Some(parent) = overlay_dest.parent() {
            let _ = std::fs::create_dir_all(parent);
        }

        let overlay_opts = AvatarRenderOptions {
            mouth_y_ratio,
            mouth_physics,
            // The overlay itself is silent and un-subtitled; the parent
            // template adds karaoke + audio.
            subtitle_mode: crate::avatar_layer::AvatarExportMode::NoSubs,
            background: None,
            ..Default::default()
        };
        pre_render_avatar_overlay(
            gen,
            &avatar_path,
            generation_subtitles_path(state, &gen.id).as_deref(),
            &overlay_dest,
            &overlay_opts,
        )
        .map_err(err)?;
        animated_overlay_path = Some(overlay_dest);
    }

    let cover = clipboard_cover_art(state, gen).unwrap_or_else(|| {
        let cache_dir = read_paths(state)
            .map(|p| p.temp.join("clipboard_cache"))
            .unwrap_or_else(|_| PathBuf::from("."));
        ensure_default_clipboard_cover(&cache_dir).unwrap_or_else(|_| PathBuf::new())
    });
    if !cover.is_file() {
        return Err("nie udało się przygotować okładki wideo".into());
    }

    let subtitle_json = generation_subtitles_path(state, &gen.id);
    let uses_karaoke =
        wants_karaoke_export(gen, &subtitle_json, template.karaoke_layer().is_some());

    let footer_tpl = template
        .layers
        .iter()
        .find_map(|l| {
            if let VideoLayer::Footer {
                template: ft,
                visible: true,
                ..
            } = l
            {
                Some(ft.as_str())
            } else {
                None
            }
        })
        .unwrap_or("{{voice}} · {{model}} · {{duration}} · TTS Hub");

    let mut opts = ShareVideoExportOptions {
        title_lines: if uses_karaoke {
            Vec::new()
        } else {
            mp4_title_lines(state, gen)
        },
        subtitle_json: subtitle_json.clone(),
        karaoke_text: if uses_karaoke {
            Some(karaoke_source_text(gen))
        } else {
            None
        },
        footer_line: Some(expand_footer_template(footer_tpl, state, gen)),
        watermark_text: "TTS Hub".to_string(),
        watermark_logo: ensure_default_clipboard_cover(
            &read_paths(state)
                .map(|p| p.temp.join("clipboard_cache"))
                .unwrap_or_else(|_| PathBuf::from(".")),
        )
        .ok(),
        export_id: Some(gen.id.clone()),
        progress: progress.clone(),
        cancel,
        ..Default::default()
    };
    apply_template_to_opts(
        &mut opts,
        template,
        resolve_video,
        animated_overlay_path.as_deref(),
    )?;

    export_still_video_with_audio(&audio, &cover, dst, &opts).map_err(err)?;
    Ok(())
}

fn maybe_archive_mp4(
    state: &AppArc,
    gen: &Generation,
    src: &Path,
    template_id: &str,
    source: &str,
) -> Result<(), String> {
    use crate::video_commands::{insert_archived_export, new_video_export_record};
    use crate::video_export::probe_audio_duration_ms;
    use crate::video_library::{archive_mp4_copy, build_render_hash, generate_thumbnail};

    let paths = read_paths(state)?;
    let export_id = crate::video_library::new_export_id();
    let archived = archive_mp4_copy(src, &paths.archive, &export_id).map_err(err)?;
    let thumb_path = paths
        .archive
        .join("videos")
        .join(format!("{export_id}.jpg"));
    let _ = generate_thumbnail(&archived, &thumb_path);
    let thumb = if thumb_path.is_file() {
        Some(thumb_path)
    } else {
        None
    };

    let src_mtime = file_mtime_ms(&PathBuf::from(&gen.file_path)).unwrap_or(0);
    let sub_mtime = generation_subtitles_path(state, &gen.id).and_then(|p| file_mtime_ms(&p));
    let hash = build_render_hash(template_id, &gen.id, src_mtime, sub_mtime);
    let duration_ms = probe_audio_duration_ms(&PathBuf::from(&gen.file_path))
        .ok()
        .map(|v| v as i64);

    let title = gen
        .title
        .clone()
        .filter(|t| !t.trim().is_empty())
        .or_else(|| Some(derive_title(&gen.text)));

    let record = new_video_export_record(
        &gen.id,
        template_id,
        archived,
        thumb,
        duration_ms,
        &hash,
        source,
        title,
        gen.is_private,
    );
    insert_archived_export(state, &record)
}

fn resolve_share_mp4_path(
    state: &AppArc,
    gen: &Generation,
    progress: Option<Arc<dyn Fn(crate::video_export::Mp4ExportProgress) + Send + Sync>>,
    template_id: Option<String>,
    resolve_video: Option<&crate::video_export::VideoPathResolver>,
    cancel: Option<Arc<std::sync::atomic::AtomicBool>>,
) -> Result<PathBuf, String> {
    if gen.file_path.trim().is_empty() {
        return Err("brak pliku audio dla tej generacji".into());
    }
    let src = PathBuf::from(&gen.file_path);
    if !src.is_file() {
        return Err("plik audio nie istnieje".into());
    }

    let template_id = resolve_template_id(state, template_id)?;
    let template = {
        let paths = read_paths(state)?;
        crate::video_template::load_template_by_id(&paths.root, &template_id).map_err(err)?
    };
    let cache_base = clipboard_cache_dir(state)?.join(&gen.id).join(&template_id);
    std::fs::create_dir_all(&cache_base).map_err(err)?;
    let dst = cache_base.join(format!(
        "{}.mp4",
        sanitize_clipboard_filename(&clipboard_display_stem(gen))
    ));
    let meta_path = cache_base.join("video.meta.json");
    let subtitle_json = generation_subtitles_path(state, &gen.id);
    let uses_karaoke =
        wants_karaoke_export(gen, &subtitle_json, template.karaoke_layer().is_some());
    let title_lines = if uses_karaoke {
        Vec::new()
    } else {
        mp4_title_lines(state, gen)
    };

    let cache_meta = VideoCacheMeta {
        src_mtime_ms: file_mtime_ms(&src).unwrap_or(0),
        cover_mtime_ms: clipboard_cover_art(state, gen).and_then(|p| file_mtime_ms(&p)),
        subtitle_mtime_ms: subtitle_json.as_ref().and_then(|p| file_mtime_ms(p)),
        karaoke: uses_karaoke,
        karaoke_version: KARAOKE_CACHE_VERSION,
        template_id: template_id.clone(),
        template_fingerprint: template_render_fingerprint(&template),
        footer_line: mp4_footer_line(state, gen),
        title_lines: title_lines.clone(),
        updated_at: gen.updated_at,
    };

    if dst.is_file() && video_cache_is_valid(&meta_path, &cache_meta, &src) {
        if let Some(cb) = progress.as_ref() {
            cb(crate::video_export::Mp4ExportProgress {
                id: gen.id.clone(),
                phase: "done".to_string(),
                percent: 1.0,
                message: "MP4 z pamięci podręcznej".to_string(),
                eta_ms: Some(0),
            });
        }
        return Ok(dst);
    }

    if dst.is_file() {
        let _ = std::fs::remove_file(&dst);
    }

    render_share_mp4(state, gen, &dst, progress, cancel, &template, resolve_video)?;
    let meta_json = serde_json::to_string_pretty(&cache_meta).map_err(err)?;
    std::fs::write(&meta_path, meta_json).map_err(err)?;
    Ok(dst)
}

#[derive(Debug, Serialize, Deserialize, PartialEq)]
struct VideoCacheMeta {
    src_mtime_ms: u128,
    cover_mtime_ms: Option<u128>,
    subtitle_mtime_ms: Option<u128>,
    karaoke: bool,
    /// Bump when karaoke render logic changes to invalidate stale cache.
    karaoke_version: u32,
    template_id: String,
    /// Canvas + karaoke settings — invalidates cache when scroll mode / tło się zmieni.
    #[serde(default)]
    template_fingerprint: String,
    footer_line: String,
    title_lines: Vec<String>,
    updated_at: i64,
}

const KARAOKE_CACHE_VERSION: u32 = 12;

fn template_render_fingerprint(template: &crate::video_template::VideoTemplate) -> String {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    let mut hasher = DefaultHasher::new();
    if let Ok(bytes) = serde_json::to_vec(template) {
        bytes.hash(&mut hasher);
    }
    format!("{:x}", hasher.finish())
}

fn video_cache_is_valid(meta_path: &Path, meta: &VideoCacheMeta, src: &Path) -> bool {
    if !meta_path.is_file() {
        return false;
    }
    let Ok(raw) = std::fs::read_to_string(meta_path) else {
        return false;
    };
    let Ok(stored) = serde_json::from_str::<VideoCacheMeta>(&raw) else {
        return false;
    };
    stored == *meta && file_mtime_ms(src) == Some(meta.src_mtime_ms)
}

fn clipboard_cache_dir(state: &AppArc) -> Result<PathBuf, String> {
    let paths = read_paths(state)?;
    Ok(paths.temp.join("clipboard_cache"))
}

fn remove_clipboard_cache(state: &AppArc, id: &str) {
    if let Ok(base) = clipboard_cache_dir(state) {
        let gen_dir = base.join(id);
        if gen_dir.is_dir() {
            let _ = std::fs::remove_dir_all(&gen_dir);
        }
        for ext in ["mp3", "ogg", "wav", "meta.json", "video.meta.json"] {
            let _ = std::fs::remove_file(base.join(format!("{id}.{ext}")));
        }
        let _ = std::fs::remove_file(base.join(format!("{id}_share.mp4")));
    }
}

fn sanitize_clipboard_filename(input: &str) -> String {
    let mut out = String::new();
    for c in input.trim().chars() {
        if c.is_control() || matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') {
            continue;
        }
        out.push(c);
    }
    let trimmed = out.trim();
    if trimmed.is_empty() {
        "TTS Hub".to_string()
    } else {
        let chars: Vec<char> = trimmed.chars().collect();
        if chars.len() > 72 {
            chars.into_iter().take(72).collect::<String>() + "…"
        } else {
            trimmed.to_string()
        }
    }
}

fn clipboard_display_stem(gen: &Generation) -> String {
    let title = gen
        .title
        .as_deref()
        .filter(|t| !t.trim().is_empty())
        .map(sanitize_clipboard_filename)
        .unwrap_or_else(|| sanitize_clipboard_filename(&derive_title(&gen.text)));
    let artist = clipboard_artist_label(gen);
    if artist == "TTS Hub" {
        title
    } else {
        format!("{title} — {artist}")
    }
}

fn clipboard_artist_label(gen: &Generation) -> String {
    gen.voice.trim().to_string()
}

fn clipboard_tags_for_generation(state: &AppArc, gen: &Generation) -> ClipboardAudioTags {
    let title = gen
        .title
        .as_deref()
        .filter(|t| !t.trim().is_empty())
        .map(str::trim)
        .map(str::to_string)
        .unwrap_or_else(|| derive_title(&gen.text));

    if let Some(pid) = gen.voice_profile_id.as_deref() {
        if let Ok(settings) = state.settings.read() {
            if let Some(profile) = find_voice_profile(&settings.voice_profiles, Some(pid)) {
                return ClipboardAudioTags::new(title, profile.name.clone());
            }
        }
    }
    let voice = clipboard_artist_label(gen);
    let artist = if voice.is_empty() {
        "TTS Hub".to_string()
    } else {
        voice
    };
    ClipboardAudioTags::new(title, artist)
}

fn clipboard_cover_art(state: &AppArc, gen: &Generation) -> Option<PathBuf> {
    let paths = read_paths(state).ok()?;
    if let Some(provider) = gen.provider.as_deref() {
        let profile = state.settings.read().ok().and_then(|settings| {
            find_voice_profile(&settings.voice_profiles, gen.voice_profile_id.as_deref()).cloned()
        });
        let request_profile_id = generation_request_profile_id(gen);
        let keys = generation_voice_avatar_keys(
            provider,
            &gen.voice,
            profile.as_ref(),
            request_profile_id.as_deref(),
        );
        for key in keys {
            let path = avatars::voice_avatar_path(&paths, provider, &key);
            if path.is_file() {
                return Some(path);
            }
        }
    }
    if let Some(kind) = gen.origin_kind.as_deref() {
        let path = avatars::origin_avatar_path(&paths, kind);
        if path.is_file() {
            return Some(path);
        }
    }
    ensure_default_clipboard_cover(&paths.temp.join("clipboard_cache")).ok()
}

fn ensure_default_clipboard_cover(cache_dir: &Path) -> Result<PathBuf, String> {
    std::fs::create_dir_all(cache_dir).map_err(err)?;
    let path = cache_dir.join("_default_cover.png");
    if !path.is_file() {
        std::fs::write(&path, include_bytes!("../icons/128x128.png")).map_err(err)?;
    }
    Ok(path)
}

#[derive(Debug, Serialize, Deserialize, PartialEq)]
struct ClipboardCacheMeta {
    src_mtime_ms: u128,
    cover_mtime_ms: Option<u128>,
    title: String,
    artist: String,
    updated_at: i64,
}

fn file_mtime_ms(path: &Path) -> Option<u128> {
    path.metadata()
        .ok()?
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .map(|d| d.as_millis())
}

fn clipboard_cache_is_valid(
    meta_path: &Path,
    meta: &ClipboardCacheMeta,
    src: &Path,
    cover: Option<&Path>,
) -> bool {
    if !meta_path.is_file() {
        return false;
    }
    let Ok(raw) = std::fs::read_to_string(meta_path) else {
        return false;
    };
    let Ok(stored) = serde_json::from_str::<ClipboardCacheMeta>(&raw) else {
        return false;
    };
    if stored != *meta {
        return false;
    }
    file_mtime_ms(src) == Some(meta.src_mtime_ms)
        && cover.map(file_mtime_ms).unwrap_or(None) == meta.cover_mtime_ms
}

/// Build clipboard-ready audio: MP3 with ID3 title/artist/album + cover art when possible.
fn resolve_clipboard_audio_path(
    state: &AppArc,
    gen: &Generation,
    target: AudioFormat,
) -> Result<PathBuf, String> {
    if gen.file_path.trim().is_empty() {
        return Err("brak pliku audio dla tej generacji".into());
    }
    let src = PathBuf::from(&gen.file_path);
    if !src.is_file() {
        return Err("plik audio nie istnieje".into());
    }

    if target != AudioFormat::Mp3 {
        let cache_dir = clipboard_cache_dir(state)?;
        std::fs::create_dir_all(&cache_dir).map_err(err)?;
        let cached = cache_dir.join(format!("{}.{}", gen.id, target.ext()));
        if cached.is_file() {
            let use_cache = match (
                src.metadata().and_then(|m| m.modified()),
                cached.metadata().and_then(|m| m.modified()),
            ) {
                (Ok(src_mtime), Ok(cache_mtime)) => cache_mtime >= src_mtime,
                _ => true,
            };
            if use_cache {
                return Ok(cached);
            }
            let _ = std::fs::remove_file(&cached);
        }
        convert_audio_file(&src, &cached, target).map_err(err)?;
        return Ok(cached);
    }

    let tags = clipboard_tags_for_generation(state, gen);
    let cover = clipboard_cover_art(state, gen);
    let cache_base = clipboard_cache_dir(state)?.join(&gen.id);
    std::fs::create_dir_all(&cache_base).map_err(err)?;
    let dst = cache_base.join(format!(
        "{}.mp3",
        sanitize_clipboard_filename(&clipboard_display_stem(gen))
    ));
    let meta_path = cache_base.join("meta.json");
    let cache_meta = ClipboardCacheMeta {
        src_mtime_ms: file_mtime_ms(&src).unwrap_or(0),
        cover_mtime_ms: cover.as_deref().and_then(file_mtime_ms),
        title: tags.title.clone(),
        artist: tags.artist.clone(),
        updated_at: gen.updated_at,
    };

    if dst.is_file() && clipboard_cache_is_valid(&meta_path, &cache_meta, &src, cover.as_deref()) {
        return Ok(dst);
    }

    if dst.is_file() {
        let _ = std::fs::remove_file(&dst);
    }

    prepare_generation_mp3_with_metadata(state, gen, &src, &dst)?;
    let meta_json = serde_json::to_string_pretty(&cache_meta).map_err(err)?;
    std::fs::write(&meta_path, meta_json).map_err(err)?;
    Ok(dst)
}

fn prepare_generation_mp3_with_metadata(
    state: &AppArc,
    gen: &Generation,
    src: &Path,
    dst: &Path,
) -> Result<(), String> {
    let tags = clipboard_tags_for_generation(state, gen);
    let cover = clipboard_cover_art(state, gen);
    prepare_mp3_for_clipboard(src, dst, &tags, cover.as_deref()).map_err(err)
}

#[tauri::command]
pub fn copy_generation_audio_to_clipboard(
    id: String,
    format: Option<String>,
    state: State<'_, AppArc>,
) -> Result<(), String> {
    let g = resolve_generation_or_err(state.inner(), &id)?;
    let target = format
        .as_deref()
        .and_then(AudioFormat::from_str)
        .unwrap_or(AudioFormat::Mp3);
    let path = resolve_clipboard_audio_path(&state, &g, target)?;
    let clip_path = clipboard_share_path(state.inner(), &path, &g)?;
    let mut clipboard = arboard::Clipboard::new().map_err(|e| format!("schowek: {e}"))?;
    clipboard
        .set()
        .file_list(&[clip_path.as_path()])
        .map_err(|e| format!("kopiowanie do schowka: {e}"))?;
    Ok(())
}

#[tauri::command]
pub fn reveal_in_explorer(path: String) -> Result<(), String> {
    reveal_path(&path)
}

#[tauri::command]
pub fn open_archive_folder(state: State<'_, AppArc>) -> Result<(), String> {
    let paths = read_paths(&state)?;
    open_folder(&paths.archive.to_string_lossy())
}

#[derive(Debug, Clone, Serialize)]
pub struct AppSettingsView {
    #[serde(flatten)]
    pub settings: AppSettings,
    pub effective_temp_path: String,
    pub effective_archive_path: String,
    pub env_api_key_available: bool,
    pub env_minimax_api_key_available: bool,
    pub env_elevenlabs_api_key_available: bool,
    pub effective_voicebox_url: String,
    pub env_voicebox_url: String,
    pub effective_minimax_configured: bool,
    pub effective_elevenlabs_configured: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProbeResult {
    pub ok: bool,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model_count: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub profile_count: Option<usize>,
}

#[tauri::command]
pub fn get_app_settings(state: State<'_, AppArc>) -> Result<AppSettingsView, String> {
    let settings = state.settings.read().map_err(err)?.clone();
    let paths = read_paths(&state)?;
    let effective_voicebox_url = settings.effective_voicebox_url(&state.env_voicebox_url);
    let effective_minimax_key = settings.effective_minimax_key(&state.env_minimax_key);
    let effective_elevenlabs_key = settings.effective_elevenlabs_key(&state.env_elevenlabs_key);
    Ok(AppSettingsView {
        settings,
        effective_temp_path: paths.temp.to_string_lossy().to_string(),
        effective_archive_path: paths.archive.to_string_lossy().to_string(),
        env_api_key_available: !state.env_google_key.trim().is_empty(),
        env_minimax_api_key_available: !state.env_minimax_key.trim().is_empty(),
        env_elevenlabs_api_key_available: !state.env_elevenlabs_key.trim().is_empty(),
        effective_voicebox_url,
        env_voicebox_url: state.env_voicebox_url.clone(),
        effective_minimax_configured: !effective_minimax_key.trim().is_empty(),
        effective_elevenlabs_configured: !effective_elevenlabs_key.trim().is_empty(),
    })
}

#[tauri::command]
pub fn set_app_settings(
    mut settings: AppSettings,
    state: State<'_, AppArc>,
    app: AppHandle,
) -> Result<AppSettingsView, String> {
    let paradee_was_enabled = state
        .settings
        .read()
        .map_err(err)?
        .is_provider_enabled(PROVIDER_PARADEE);
    settings.normalize();
    let paradee_enabled = settings.is_provider_enabled(PROVIDER_PARADEE);
    let has_paradee_profiles = settings
        .voice_profiles
        .iter()
        .any(|profile| profile.provider == PROVIDER_PARADEE);
    if paradee_enabled && (!paradee_was_enabled || !has_paradee_profiles) {
        seed_paradee_voice_profiles(&mut settings);
    }
    let prev_safe = state.settings.read().map_err(err)?.safe_mode;
    state.apply_and_save_settings(settings).map_err(err)?;
    let _ = app.emit_to("main", "app-settings-updated", ());
    let next_safe = state.settings.read().map_err(err)?.safe_mode;
    if prev_safe != next_safe {
        emit_safe_mode_changed(state.inner(), next_safe);
    }
    state.apply_temp_retention().map_err(err)?;
    quick_hotkeys::reload_from_settings(&app, state.inner())?;
    get_app_settings(state)
}

fn seed_paradee_voice_profiles(settings: &mut AppSettings) {
    const VOICES: &[(&str, &str)] = &[
        ("bf_isabella", "Isabella · kobieta · UK"),
        ("af_heart", "Heart · kobieta · USA"),
        ("am_puck", "Puck · mężczyzna · USA"),
        ("bm_fable", "Fable · mężczyzna · UK"),
    ];

    for (voice, name) in VOICES {
        if settings
            .voice_profiles
            .iter()
            .any(|profile| profile.provider == PROVIDER_PARADEE && profile.voice == *voice)
        {
            continue;
        }
        settings
            .voice_profiles
            .push(crate::voice_profiles::TtsVoiceProfile {
                id: format!("paradee-{voice}"),
                name: format!("{name} · Paradee"),
                provider: PROVIDER_PARADEE.to_string(),
                model: "paradee:1.2".to_string(),
                voice: (*voice).to_string(),
                ..crate::voice_profiles::TtsVoiceProfile::default()
            });
    }
    crate::voice_profiles::normalize_voice_profiles(&mut settings.voice_profiles);
}

#[tauri::command]
pub fn test_quick_hotkey_preset(
    preset_id: String,
    state: State<'_, AppArc>,
    app: AppHandle,
) -> Result<Generation, String> {
    quick_hotkeys::run_preset(&app, state.inner(), &preset_id)
}

#[tauri::command]
pub fn hide_quick_hotkey_toast(app: AppHandle) -> Result<(), String> {
    toast_window::hide(&app);
    Ok(())
}

#[tauri::command]
pub fn show_playback_toast(app: AppHandle) -> Result<(), String> {
    playback_toast_window::show(&app)
}

#[tauri::command]
pub fn hide_playback_toast(app: AppHandle) -> Result<(), String> {
    playback_toast_window::hide(&app);
    Ok(())
}

/// Remote playback control from the playback-toast webview (reliable when main is backgrounded).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaybackControlPayload {
    pub action: String,
    #[serde(default)]
    pub seconds: Option<f64>,
    #[serde(default)]
    pub volume: Option<f64>,
    #[serde(default)]
    pub enabled: Option<bool>,
    #[serde(default)]
    pub generation_id: Option<String>,
}

pub const PLAYBACK_CONTROL_EVENT: &str = "playback-control";
const MAIN_WINDOW_LABEL: &str = "main";

#[tauri::command]
pub fn playback_toast_control(app: AppHandle, req: PlaybackControlPayload) -> Result<(), String> {
    app.emit_to(MAIN_WINDOW_LABEL, PLAYBACK_CONTROL_EVENT, req)
        .map_err(|e| format!("playback control emit: {e}"))
}

#[tauri::command]
pub fn open_quick_setup_window(app: AppHandle) -> Result<(), String> {
    quick_setup_window::open(&app)
}

#[tauri::command]
pub fn close_quick_setup_window(app: AppHandle) -> Result<(), String> {
    quick_setup_window::close(&app);
    Ok(())
}

async fn pick_folder_dialog(app: &AppHandle) -> Result<Option<String>, String> {
    let (tx, rx) = tokio::sync::oneshot::channel::<Option<String>>();
    app.dialog().file().pick_folder(move |f| {
        let _ = tx.send(f.map(|p| p.to_string()));
    });
    rx.await.map_err(err)
}

#[tauri::command]
pub async fn pick_temp_folder(
    state: State<'_, AppArc>,
    app: AppHandle,
) -> Result<Option<String>, String> {
    let picked = pick_folder_dialog(&app).await?;
    if let Some(path) = picked.clone() {
        let mut settings = state.settings.read().map_err(err)?.clone();
        settings.temp_path = Some(path);
        state.apply_and_save_settings(settings).map_err(err)?;
    }
    Ok(picked)
}

#[tauri::command]
pub async fn pick_archive_folder_save(
    state: State<'_, AppArc>,
    app: AppHandle,
) -> Result<Option<String>, String> {
    pick_archive_folder_impl(state, app).await
}

#[tauri::command]
pub async fn pick_archive_folder(
    state: State<'_, AppArc>,
    app: AppHandle,
) -> Result<Option<String>, String> {
    pick_archive_folder_impl(state, app).await
}

async fn pick_archive_folder_impl(
    state: State<'_, AppArc>,
    app: AppHandle,
) -> Result<Option<String>, String> {
    let picked = pick_folder_dialog(&app).await?;
    if let Some(path) = picked.clone() {
        let mut settings = state.settings.read().map_err(err)?.clone();
        settings.archive_path = Some(path);
        state.apply_and_save_settings(settings).map_err(err)?;
    }
    Ok(picked)
}

#[tauri::command]
pub fn list_voices() -> Vec<String> {
    VOICES.iter().map(|s| s.to_string()).collect()
}

#[tauri::command]
pub async fn list_models(state: State<'_, AppArc>) -> Result<Vec<TtsModelInfo>, String> {
    state.tts.list_tts_models().await.map_err(err)
}

#[tauri::command]
pub async fn probe_google(api_key: String) -> Result<ProbeResult, String> {
    match GoogleTts::probe_api_key(&api_key).await {
        Ok(count) => Ok(ProbeResult {
            ok: true,
            message: format!("Połączenie OK — wykryto {count} modeli TTS."),
            model_count: Some(count),
            profile_count: None,
        }),
        Err(message) => Ok(ProbeResult {
            ok: false,
            message,
            model_count: None,
            profile_count: None,
        }),
    }
}

#[tauri::command]
pub async fn probe_voicebox(base_url: String) -> Result<ProbeResult, String> {
    let client = crate::voicebox::VoiceBoxClient::new(base_url);
    match client.health().await {
        Ok(h) => {
            let profiles = client.profiles().await.ok();
            let profile_count = profiles.as_ref().map(|p| p.len());
            let model_count = client.count_downloaded_tts_models().await.ok();
            let loaded_count = client.count_loaded_tts_models().await.ok();
            let gpu = h.gpu_type.clone().unwrap_or_else(|| {
                if h.gpu_available {
                    "GPU".into()
                } else {
                    "CPU".into()
                }
            });
            let mut parts = vec![
                format!("Voice Box OK — status: {}", h.status),
                format!("{gpu}"),
            ];
            if let Some(n) = profile_count {
                parts.push(format!("{n} profile(ów)"));
            }
            if let Some(n) = model_count {
                let loaded = loaded_count.unwrap_or(0);
                parts.push(format!("{n} model(i), {loaded} załadowanych"));
            }
            Ok(ProbeResult {
                ok: true,
                message: parts.join(" · "),
                model_count,
                profile_count,
            })
        }
        Err(e) => Ok(ProbeResult {
            ok: false,
            message: format!("{e:#}"),
            model_count: None,
            profile_count: None,
        }),
    }
}

#[tauri::command]
pub async fn probe_minimax(api_key: String) -> Result<ProbeResult, String> {
    let client = crate::minimax::MinimaxClient::new(api_key);
    match client.probe_connection().await {
        Ok(()) => Ok(ProbeResult {
            ok: true,
            message: "Połączenie WebSocket z MiniMax OK.".into(),
            model_count: None,
            profile_count: None,
        }),
        Err(e) => Ok(ProbeResult {
            ok: false,
            message: format!("{e:#}"),
            model_count: None,
            profile_count: None,
        }),
    }
}

#[tauri::command]
pub async fn probe_elevenlabs(api_key: String) -> Result<ProbeResult, String> {
    match crate::elevenlabs::ElevenLabsClient::new(api_key)
        .probe()
        .await
    {
        Ok(count) => Ok(ProbeResult {
            ok: true,
            message: format!("Połączenie ElevenLabs OK · {count} głosów"),
            model_count: None,
            profile_count: Some(count),
        }),
        Err(e) => Ok(ProbeResult {
            ok: false,
            message: format!("{e:#}"),
            model_count: None,
            profile_count: None,
        }),
    }
}

#[tauri::command]
pub async fn list_elevenlabs_models(
    state: State<'_, AppArc>,
) -> Result<Vec<crate::elevenlabs::ElevenLabsModel>, String> {
    state.elevenlabs.list_models().await.map_err(err)
}

#[tauri::command]
pub async fn list_elevenlabs_voices(
    state: State<'_, AppArc>,
) -> Result<Vec<crate::elevenlabs::ElevenLabsVoice>, String> {
    state.elevenlabs.list_voices().await.map_err(err)
}

#[tauri::command]
pub async fn voicebox_health(state: State<'_, AppArc>) -> Result<VoiceBoxHealth, String> {
    state.voicebox.health().await.map_err(err)
}

#[tauri::command]
pub async fn voicebox_server_status(
    state: State<'_, AppArc>,
    app: AppHandle,
) -> Result<crate::voicebox_server::VoiceboxServerStatus, String> {
    let mode = {
        let settings = state.settings.read().map_err(|e| e.to_string())?;
        crate::voicebox_server::VoiceboxServerMode::parse(&settings.voicebox_server_mode)
    };
    let mut status = crate::voicebox_server::probe_server(&state.voicebox, 2).await;
    status.mode = mode.as_str().to_string();
    if mode == crate::voicebox_server::VoiceboxServerMode::Bundled {
        status.bundled_spawn_ready = crate::voicebox_server::bundled_spawn_ready(Some(&app));
    }
    crate::voicebox_server::fill_install_flags(&mut status);
    if !status.reachable
        && status.dev_install_available
        && !status.dev_venv_ready
        && status.message.is_none()
    {
        status.message = Some(
            "Lokalny silnik nie jest zainstalowany (.venv). Użyj «Zainstaluj silnik lokalny»."
                .to_string(),
        );
    }
    Ok(status)
}

#[tauri::command]
pub async fn voicebox_server_start(
    state: State<'_, AppArc>,
    app: AppHandle,
) -> Result<crate::voicebox_server::VoiceboxServerStatus, String> {
    let mode = {
        let settings = state.settings.read().map_err(|e| e.to_string())?;
        crate::voicebox_server::VoiceboxServerMode::parse(&settings.voicebox_server_mode)
    };
    let data_dir = read_paths(&state)?.voicebox_data.clone();
    let mut status = crate::voicebox_server::ensure_running(
        &state.voicebox,
        &state.voicebox_server_child,
        Some(&app),
        &data_dir,
        mode,
        crate::voicebox_server::default_port(),
        &state.voicebox_server_log,
    )
    .await;
    crate::voicebox_server::fill_install_flags(&mut status);
    Ok(status)
}

#[tauri::command]
pub async fn voicebox_server_install(
    state: State<'_, AppArc>,
    app: AppHandle,
) -> Result<crate::voicebox_server::VoiceboxServerStatus, String> {
    let log = Arc::clone(&state.voicebox_server_log);
    let app_c = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        crate::voicebox_server::install_dev_backend(&log, Some(&app_c))
            .map_err(|e| format!("{e:#}"))
    })
    .await
    .map_err(|e| format!("install task join: {e}"))??;

    let mode = {
        let settings = state.settings.read().map_err(|e| e.to_string())?;
        crate::voicebox_server::VoiceboxServerMode::parse(&settings.voicebox_server_mode)
    };
    let mut status = crate::voicebox_server::probe_server(&state.voicebox, 1).await;
    status.mode = mode.as_str().to_string();
    if mode == crate::voicebox_server::VoiceboxServerMode::Bundled {
        status.bundled_spawn_ready = crate::voicebox_server::bundled_spawn_ready(Some(&app));
    }
    crate::voicebox_server::fill_install_flags(&mut status);
    status.message =
        Some("Instalacja silnika zakończona. Możesz uruchomić lokalny silnik.".to_string());
    Ok(status)
}

#[tauri::command]
pub async fn voicebox_server_stop(state: State<'_, AppArc>, app: AppHandle) -> Result<(), String> {
    crate::voicebox_server::stop_child(
        &state.voicebox_server_child,
        Some(&state.voicebox_server_log),
        Some(&app),
    );
    Ok(())
}

#[tauri::command]
pub async fn voicebox_server_log_snapshot(
    state: State<'_, AppArc>,
) -> Result<Vec<crate::voicebox_server::VoiceboxLogLine>, String> {
    Ok(state.voicebox_server_log.snapshot())
}

#[tauri::command]
pub async fn voicebox_server_log_clear(state: State<'_, AppArc>) -> Result<(), String> {
    state.voicebox_server_log.clear();
    Ok(())
}

#[tauri::command]
pub async fn list_voicebox_profiles(
    state: State<'_, AppArc>,
) -> Result<Vec<VoiceBoxProfile>, String> {
    state.voicebox.profiles().await.map_err(err)
}

#[tauri::command]
pub async fn list_voicebox_models(state: State<'_, AppArc>) -> Result<Vec<TtsModelInfo>, String> {
    state.voicebox.list_tts_models().await.map_err(err)
}

#[tauri::command]
pub async fn voicebox_list_pl_model_status(
    state: State<'_, AppArc>,
) -> Result<Vec<VoiceBoxPlModelStatus>, String> {
    state.voicebox.list_pl_model_statuses().await.map_err(err)
}

#[tauri::command]
pub async fn voicebox_download_model(
    model_name: String,
    app: AppHandle,
    state: State<'_, AppArc>,
) -> Result<(), String> {
    state
        .voicebox
        .download_model(&model_name)
        .await
        .map_err(err)?;

    let voicebox = state.voicebox.clone();
    let name = model_name.clone();
    tokio::spawn(async move {
        let mut last_progress: f64 = 0.0;
        for _ in 0..600 {
            tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
            let statuses = match voicebox.list_pl_model_statuses().await {
                Ok(s) => s,
                Err(e) => {
                    let _ = app.emit(
                        "voicebox-model-progress",
                        VoiceBoxModelProgressEvent {
                            model_name: name.clone(),
                            downloading: false,
                            downloaded: false,
                            loaded: false,
                            progress: None,
                            bytes_current: None,
                            bytes_total: None,
                            filename: None,
                            error: Some(e.to_string()),
                        },
                    );
                    break;
                }
            };
            let Some(st) = statuses.into_iter().find(|m| m.model_name == name) else {
                break;
            };
            let progress = if st.downloading {
                let p = st.progress.unwrap_or(last_progress).max(last_progress);
                last_progress = p;
                Some(p)
            } else {
                st.progress
            };
            let _ = app.emit(
                "voicebox-model-progress",
                VoiceBoxModelProgressEvent {
                    model_name: st.model_name.clone(),
                    downloading: st.downloading,
                    downloaded: st.downloaded,
                    loaded: st.loaded,
                    progress,
                    bytes_current: st.bytes_current,
                    bytes_total: st.bytes_total,
                    filename: st.filename.clone(),
                    error: None,
                },
            );
            if st.downloaded && !st.downloading {
                break;
            }
        }
    });

    Ok(())
}

#[tauri::command]
pub async fn voicebox_cancel_model_download(
    model_name: String,
    state: State<'_, AppArc>,
) -> Result<(), String> {
    state
        .voicebox
        .cancel_model_download(&model_name)
        .await
        .map_err(err)
}

#[tauri::command]
pub async fn voicebox_unload_model(
    model_name: String,
    state: State<'_, AppArc>,
) -> Result<(), String> {
    state.voicebox.unload_model(&model_name).await.map_err(err)
}

#[tauri::command]
pub async fn voicebox_get_profile(
    profile_id: String,
    state: State<'_, AppArc>,
) -> Result<VoiceBoxProfile, String> {
    state.voicebox.get_profile(&profile_id).await.map_err(err)
}

#[tauri::command]
pub async fn voicebox_create_profile(
    body: VoiceBoxProfileCreate,
    state: State<'_, AppArc>,
) -> Result<VoiceBoxProfile, String> {
    state.voicebox.create_profile(&body).await.map_err(err)
}

#[tauri::command]
pub async fn voicebox_update_profile(
    profile_id: String,
    body: VoiceBoxProfileCreate,
    state: State<'_, AppArc>,
) -> Result<VoiceBoxProfile, String> {
    state
        .voicebox
        .update_profile(&profile_id, &body)
        .await
        .map_err(err)
}

#[tauri::command]
pub async fn voicebox_delete_profile(
    profile_id: String,
    state: State<'_, AppArc>,
) -> Result<(), String> {
    state
        .voicebox
        .delete_profile(&profile_id)
        .await
        .map_err(err)
}

#[tauri::command]
pub async fn voicebox_list_profile_samples(
    profile_id: String,
    state: State<'_, AppArc>,
) -> Result<Vec<VoiceBoxSample>, String> {
    state
        .voicebox
        .list_profile_samples(&profile_id)
        .await
        .map_err(err)
}

#[tauri::command]
pub async fn voicebox_add_profile_sample(
    profile_id: String,
    file_path: String,
    reference_text: String,
    state: State<'_, AppArc>,
) -> Result<VoiceBoxSample, String> {
    state
        .voicebox
        .add_profile_sample(&profile_id, &file_path, &reference_text)
        .await
        .map_err(err)
}

#[tauri::command]
pub async fn voicebox_delete_profile_sample(
    sample_id: String,
    state: State<'_, AppArc>,
) -> Result<(), String> {
    state.voicebox.delete_sample(&sample_id).await.map_err(err)
}

#[tauri::command]
pub async fn voicebox_fetch_sample_audio(
    sample_id: String,
    state: State<'_, AppArc>,
) -> Result<VoiceBoxAudioPayload, String> {
    state
        .voicebox
        .fetch_sample_audio(&sample_id)
        .await
        .map_err(err)
}

#[tauri::command]
pub async fn voicebox_list_history(
    query: VoiceBoxHistoryQuery,
    state: State<'_, AppArc>,
) -> Result<VoiceBoxHistoryList, String> {
    state.voicebox.list_history(&query).await.map_err(err)
}

#[tauri::command]
pub async fn voicebox_get_history_item(
    generation_id: String,
    state: State<'_, AppArc>,
) -> Result<VoiceBoxHistoryItem, String> {
    state
        .voicebox
        .get_history_item(&generation_id)
        .await
        .map_err(err)
}

#[tauri::command]
pub async fn voicebox_delete_history_item(
    generation_id: String,
    state: State<'_, AppArc>,
) -> Result<(), String> {
    state
        .voicebox
        .delete_history_item(&generation_id)
        .await
        .map_err(err)
}

#[tauri::command]
pub async fn voicebox_fetch_history_audio(
    generation_id: String,
    state: State<'_, AppArc>,
) -> Result<VoiceBoxAudioPayload, String> {
    state
        .voicebox
        .fetch_generation_audio(&generation_id)
        .await
        .map_err(err)
}

#[tauri::command]
pub async fn sync_voicebox_profile_avatar(
    profile_id: String,
    state: State<'_, AppArc>,
) -> Result<bool, String> {
    cache_voicebox_profile_avatar(&state, &profile_id, true).await
}

#[tauri::command]
pub async fn sync_voicebox_profile_avatars(state: State<'_, AppArc>) -> Result<u32, String> {
    let profiles = state.voicebox.profiles().await.map_err(err)?;
    let mut synced = 0u32;
    for profile in profiles {
        if profile
            .avatar_path
            .as_ref()
            .is_some_and(|p| !p.trim().is_empty())
            && cache_voicebox_profile_avatar(&state, &profile.id, true)
                .await
                .unwrap_or(false)
        {
            synced += 1;
        }
    }
    Ok(synced)
}

async fn cache_voicebox_profile_avatar(
    state: &AppArc,
    profile_id: &str,
    force: bool,
) -> Result<bool, String> {
    let profile_id = profile_id.trim();
    if profile_id.is_empty() {
        return Ok(false);
    }
    let path = {
        let paths = read_paths(state)?;
        avatars::voice_avatar_path(&paths, "voicebox", profile_id)
    };
    if !force && path.is_file() {
        return Ok(true);
    }
    match state.voicebox.fetch_profile_avatar(profile_id).await {
        Ok(Some(bytes)) => {
            avatars::save_avatar_image_bytes(&path, &bytes).map_err(err)?;
            Ok(true)
        }
        Ok(None) => Ok(false),
        Err(e) => Err(err(e)),
    }
}

#[tauri::command]
pub async fn minimax_health(state: State<'_, AppArc>) -> Result<MinimaxHealth, String> {
    Ok(state.minimax.health().await)
}

#[tauri::command]
pub fn list_minimax_models() -> Vec<MinimaxModelInfo> {
    crate::minimax::MinimaxClient::list_models()
}

#[tauri::command]
pub fn list_minimax_languages() -> Vec<MinimaxLanguageInfo> {
    crate::minimax::MinimaxClient::list_languages()
}

#[tauri::command]
pub fn list_minimax_preset_voices(
    state: State<'_, AppArc>,
) -> Result<Vec<MinimaxPresetVoice>, String> {
    let settings = state.settings.read().map_err(err)?;
    let enabled = settings.effective_minimax_enabled_languages();
    Ok(crate::minimax::MinimaxClient::effective_preset_voices(
        &settings.minimax_synced_voices,
        &enabled,
    ))
}

#[tauri::command]
pub fn list_minimax_cloned_voices(
    state: State<'_, AppArc>,
) -> Result<Vec<MinimaxClonedVoice>, String> {
    Ok(state
        .settings
        .read()
        .map_err(err)?
        .minimax_cloned_voices
        .clone())
}

/// API is source of truth; local cache only enriches display names.
#[tauri::command]
pub fn set_minimax_cloned_voice_output_vol(
    state: State<'_, AppArc>,
    voice_id: String,
    output_vol: f32,
) -> Result<MinimaxClonedVoice, String> {
    let vid = voice_id.trim().to_string();
    if vid.is_empty() {
        return Err("voice_id is empty".into());
    }
    let clamped = output_vol.clamp(0.0, 10.0);
    let out = {
        let mut settings = state.settings.write().map_err(err)?;
        let entry = settings
            .minimax_cloned_voices
            .iter_mut()
            .find(|v| v.voice_id == vid)
            .ok_or_else(|| format!("cloned voice not found: {vid}"))?;
        entry.output_vol = Some(clamped);
        entry.clone()
    };
    state.persist_settings().map_err(err)?;
    Ok(out)
}

fn merge_minimax_cloned_voices(
    local: &[MinimaxClonedVoice],
    api: &[MinimaxClonedVoice],
) -> Vec<MinimaxClonedVoice> {
    let local_by_id: std::collections::HashMap<&str, &MinimaxClonedVoice> =
        local.iter().map(|v| (v.voice_id.as_str(), v)).collect();
    let mut out: Vec<MinimaxClonedVoice> = api
        .iter()
        .map(|v| {
            let local_entry = local_by_id.get(v.voice_id.as_str());
            let name = local_entry
                .map(|l| l.name.as_str())
                .filter(|n| !n.trim().is_empty())
                .map(|n| n.to_string())
                .unwrap_or_else(|| v.name.clone());
            MinimaxClonedVoice {
                voice_id: v.voice_id.clone(),
                name,
                created_at: v.created_at,
                output_vol: local_entry.and_then(|l| l.output_vol).or(v.output_vol),
                pending_activation_until: None,
            }
        })
        .collect();
    let now = chrono::Utc::now().timestamp();
    for voice in local {
        if voice
            .pending_activation_until
            .is_some_and(|until| until > now)
            && !out.iter().any(|v| v.voice_id == voice.voice_id)
        {
            out.push(voice.clone());
        }
    }
    out.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    out
}

#[cfg(test)]
mod minimax_clone_sync_tests {
    use super::*;

    fn voice(pending_activation_until: Option<i64>) -> MinimaxClonedVoice {
        MinimaxClonedVoice {
            voice_id: "test_clone".into(),
            name: "Local name".into(),
            created_at: chrono::Utc::now().timestamp(),
            output_vol: Some(2.0),
            pending_activation_until,
        }
    }

    #[test]
    fn pending_clone_survives_repeated_sync_until_activation_deadline() {
        let fresh = voice(Some(chrono::Utc::now().timestamp() + 3600));
        let first = merge_minimax_cloned_voices(&[fresh], &[]);
        assert_eq!(first.len(), 1);
        assert_eq!(merge_minimax_cloned_voices(&first, &[]).len(), 1);
        assert!(merge_minimax_cloned_voices(&[voice(Some(0))], &[]).is_empty());
        assert!(merge_minimax_cloned_voices(&[voice(None)], &[]).is_empty());
    }

    #[test]
    fn api_confirmation_clears_pending_state_and_preserves_customization() {
        let local = voice(Some(chrono::Utc::now().timestamp() + 3600));
        let mut api = voice(None);
        api.name = "API name".into();
        api.output_vol = None;
        let merged = merge_minimax_cloned_voices(&[local], &[api]);
        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0].name, "Local name");
        assert_eq!(merged[0].output_vol, Some(2.0));
        assert_eq!(merged[0].pending_activation_until, None);
        assert!(merge_minimax_cloned_voices(&merged, &[]).is_empty());
    }
}

fn sanitize_minimax_voice_refs(settings: &mut AppSettings, api_cloned: &[MinimaxClonedVoice]) {
    if settings.cursor_integration.provider != PROVIDER_MINIMAX {
        return;
    }
    let enabled = settings.effective_minimax_enabled_languages();
    let presets = crate::minimax::MinimaxClient::effective_preset_voices(
        &settings.minimax_synced_voices,
        &enabled,
    );
    let valid: std::collections::HashSet<String> = presets
        .into_iter()
        .map(|v| v.voice_id)
        .chain(api_cloned.iter().map(|v| v.voice_id.clone()))
        .collect();
    let voice = settings.cursor_integration.voice.trim().to_string();
    if valid.contains(&voice) {
        return;
    }
    let fallback = api_cloned
        .first()
        .map(|v| v.voice_id.clone())
        .or_else(|| valid.iter().find(|id| id.starts_with("Polish_")).cloned())
        .unwrap_or_else(|| crate::minimax::DEFAULT_MINIMAX_VOICE_ID.to_string());
    settings.cursor_integration.voice = fallback;
}

pub async fn sync_minimax_voices_impl(state: &AppArc) -> Result<MinimaxSyncVoicesResult, String> {
    let (presets, api_cloned, result) = state.minimax.sync_voices_from_api().await.map_err(err)?;
    let merged_cloned = {
        let settings = state.settings.read().map_err(err)?;
        merge_minimax_cloned_voices(&settings.minimax_cloned_voices, &api_cloned)
    };
    {
        let mut settings = state.settings.write().map_err(err)?;
        settings.minimax_synced_voices = presets;
        settings.minimax_cloned_voices = merged_cloned.clone();
        settings.minimax_voices_synced_at = Some(result.synced_at);
        sanitize_minimax_voice_refs(&mut settings, &merged_cloned);
    }
    state.persist_settings().map_err(err)?;
    let settings = state.settings.read().map_err(err)?;
    let _ = cursor_integration::export_config(&settings);
    Ok(result)
}

#[tauri::command]
pub async fn sync_minimax_voices(
    state: State<'_, AppArc>,
) -> Result<MinimaxSyncVoicesResult, String> {
    sync_minimax_voices_impl(state.inner()).await
}

pub async fn minimax_clone_voice_impl(
    state: &AppArc,
    source_path: String,
    voice_id: String,
    name: String,
    model: String,
    preview_text: String,
    prompt_path: Option<String>,
    prompt_text: Option<String>,
    clone_options: MinimaxCloneOptions,
) -> Result<MinimaxClonedVoice, String> {
    crate::minimax_options::validate_voice_id(&voice_id)?;
    let source_bytes = std::fs::read(&source_path).map_err(err)?;
    let filename = std::path::Path::new(&source_path)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("clone_input.mp3");
    let file_id = state
        .minimax
        .upload_voice_file("voice_clone", filename, source_bytes)
        .await
        .map_err(err)?;

    let prompt_file_id = if let Some(pp) = prompt_path {
        let pb = std::fs::read(&pp).map_err(err)?;
        let pfn = std::path::Path::new(&pp)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("prompt.mp3");
        Some(
            state
                .minimax
                .upload_voice_file("prompt_audio", pfn, pb)
                .await
                .map_err(err)?,
        )
    } else {
        None
    };

    let model_id = crate::minimax::model_from_id(&model);
    let (_body, _clone_meta) = state
        .minimax
        .clone_voice(
            file_id,
            &voice_id,
            model_id,
            &preview_text,
            prompt_file_id,
            prompt_text.as_deref(),
            &clone_options,
        )
        .await
        .map_err(err)?;

    let entry = MinimaxClonedVoice {
        voice_id: voice_id.trim().to_string(),
        name: name.trim().to_string(),
        created_at: chrono::Utc::now().timestamp(),
        output_vol: None,
        pending_activation_until: Some(chrono::Utc::now().timestamp() + 7 * 24 * 60 * 60),
    };
    {
        let mut settings = state.settings.write().map_err(err)?;
        settings
            .minimax_cloned_voices
            .retain(|v| v.voice_id != entry.voice_id);
        settings.minimax_cloned_voices.push(entry.clone());
    }
    state.persist_settings().map_err(err)?;
    if let Ok((presets, api_cloned, sync_result)) = state.minimax.sync_voices_from_api().await {
        let merged_cloned = {
            let settings = state.settings.read().map_err(err)?;
            merge_minimax_cloned_voices(&settings.minimax_cloned_voices, &api_cloned)
        };
        {
            let mut settings = state.settings.write().map_err(err)?;
            settings.minimax_synced_voices = presets;
            settings.minimax_cloned_voices = merged_cloned.clone();
            settings.minimax_voices_synced_at = Some(sync_result.synced_at);
            if merged_cloned.iter().any(|v| v.voice_id == entry.voice_id) {
                settings.cursor_integration.voice = entry.voice_id.clone();
            }
            sanitize_minimax_voice_refs(&mut settings, &merged_cloned);
        }
        state.persist_settings().map_err(err)?;
        let settings = state.settings.read().map_err(err)?;
        let _ = cursor_integration::export_config(&settings);
    }
    Ok(entry)
}

#[tauri::command]
pub async fn minimax_clone_voice(
    state: State<'_, AppArc>,
    source_path: String,
    voice_id: String,
    name: String,
    model: String,
    preview_text: String,
    prompt_path: Option<String>,
    prompt_text: Option<String>,
    clone_options: Option<MinimaxCloneOptions>,
) -> Result<MinimaxClonedVoice, String> {
    minimax_clone_voice_impl(
        state.inner(),
        source_path,
        voice_id,
        name,
        model,
        preview_text,
        prompt_path,
        prompt_text,
        clone_options.unwrap_or_default(),
    )
    .await
}

#[tauri::command]
pub async fn minimax_design_voice(
    state: State<'_, AppArc>,
    prompt: String,
    preview_text: String,
    voice_id: Option<String>,
) -> Result<MinimaxVoiceDesignResult, String> {
    let result = state
        .minimax
        .design_voice(&prompt, &preview_text, voice_id.as_deref())
        .await
        .map_err(err)?;
    let entry = MinimaxClonedVoice {
        voice_id: result.voice_id.clone(),
        name: format!("Design: {}", prompt.chars().take(40).collect::<String>()),
        created_at: chrono::Utc::now().timestamp(),
        output_vol: None,
        pending_activation_until: None,
    };
    {
        let mut settings = state.settings.write().map_err(err)?;
        settings
            .minimax_cloned_voices
            .retain(|v| v.voice_id != entry.voice_id);
        settings.minimax_cloned_voices.push(entry.clone());
    }
    state.persist_settings().map_err(err)?;
    Ok(result)
}

#[tauri::command]
pub async fn minimax_delete_voice(
    state: State<'_, AppArc>,
    voice_id: String,
    voice_type: String,
) -> Result<(), String> {
    state
        .minimax
        .delete_voice(&voice_id, &voice_type)
        .await
        .map_err(err)?;
    {
        let mut settings = state.settings.write().map_err(err)?;
        settings
            .minimax_cloned_voices
            .retain(|v| v.voice_id != voice_id);
    }
    state.persist_settings().map_err(err)?;
    Ok(())
}

#[tauri::command]
pub async fn minimax_upload_text_file(
    state: State<'_, AppArc>,
    file_path: String,
) -> Result<i64, String> {
    let bytes = std::fs::read(&file_path).map_err(err)?;
    let filename = std::path::Path::new(&file_path)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("input.txt");
    state
        .minimax
        .upload_text_file(filename, bytes)
        .await
        .map_err(err)
}

#[tauri::command]
pub fn get_session_id(state: State<'_, AppArc>) -> String {
    state.session_id.clone()
}

#[tauri::command]
pub async fn get_cursor_integration_status(
    state: State<'_, AppArc>,
) -> Result<IntegrationStatus, String> {
    let mut s = tauri::async_runtime::spawn_blocking(cursor_integration::status)
        .await
        .map_err(|e| format!("join cursor status task: {e}"))?
        .map_err(err)?;
    s.last_cursor_at = state.db.last_cursor_at().map_err(err)?;
    Ok(s)
}

#[derive(Debug, Clone, Serialize)]
pub struct AppBuildInfo {
    pub version: String,
    pub git_hash: Option<String>,
}

#[tauri::command]
pub fn get_app_build_info() -> AppBuildInfo {
    let git_hash = option_env!("GIT_HASH")
        .map(str::to_string)
        .filter(|s| !s.is_empty());
    AppBuildInfo {
        version: env!("CARGO_PKG_VERSION").to_string(),
        git_hash,
    }
}

#[tauri::command]
pub fn get_mcp_integration_status() -> McpIntegrationStatus {
    cursor_integration::mcp_status()
}

#[tauri::command]
pub fn install_cursor_hooks(
    app: AppHandle,
    state: State<'_, AppArc>,
) -> Result<InstallReport, String> {
    let settings = state.settings.read().map_err(err)?.clone();
    let report = cursor_integration::install_hooks(Some(&app), &settings).map_err(err)?;
    {
        let mut s = state.settings.write().map_err(err)?;
        s.cursor_integration.last_install_ts = Some(report.ts);
        s.cursor_integration.enabled = true;
    }
    state.persist_settings().map_err(err)?;
    Ok(report)
}

#[tauri::command]
pub fn uninstall_cursor_hooks(
    remove_script: bool,
    remove_config: bool,
) -> Result<UninstallReport, String> {
    cursor_integration::uninstall_hooks(remove_script, remove_config).map_err(err)
}

#[tauri::command]
pub fn export_cursor_hook_config(state: State<'_, AppArc>) -> Result<String, String> {
    let settings = state.settings.read().map_err(err)?.clone();
    let path = cursor_integration::export_config(&settings).map_err(err)?;
    Ok(path.to_string_lossy().to_string())
}

#[tauri::command]
pub fn set_cursor_integration(
    cfg: CursorIntegration,
    state: State<'_, AppArc>,
) -> Result<CursorIntegration, String> {
    {
        let mut s = state.settings.write().map_err(err)?;
        s.cursor_integration = cfg.clone();
    }
    state.persist_settings().map_err(err)?;
    let _ = cursor_integration::export_config(&state.settings.read().map_err(err)?.clone());
    Ok(cfg)
}

#[tauri::command]
pub fn set_cursor_dnd(minutes: i64, state: State<'_, AppArc>) -> Result<Option<i64>, String> {
    let now = chrono::Utc::now().timestamp_millis();
    let new_ts = if minutes <= 0 {
        None
    } else {
        Some(now + minutes * 60_000)
    };
    {
        let mut s = state.settings.write().map_err(err)?;
        s.cursor_integration.dnd_until_ts = new_ts;
    }
    state.persist_settings().map_err(err)?;
    let _ = cursor_integration::export_config(&state.settings.read().map_err(err)?.clone());
    Ok(new_ts)
}

#[tauri::command]
pub fn list_voice_samples(model: String, state: State<'_, AppArc>) -> Vec<VoiceSampleInfo> {
    let paths = state.paths.read().ok();
    paths
        .map(|p| voice_samples::list_status(&p, &model))
        .unwrap_or_default()
}

#[tauri::command]
pub async fn ensure_voice_sample(
    model: String,
    voice: String,
    state: State<'_, AppArc>,
) -> Result<String, String> {
    let path = voice_samples::ensure_sample(state.inner(), &model, &voice).await?;
    Ok(path.to_string_lossy().to_string())
}

#[derive(Debug, Clone, Serialize)]
pub struct VoiceSampleProgress {
    pub voice: String,
    pub index: usize,
    pub total: usize,
    pub ready: bool,
}

#[tauri::command]
pub async fn generate_all_voice_samples(
    model: String,
    state: State<'_, AppArc>,
    app: AppHandle,
) -> Result<Vec<VoiceSampleInfo>, String> {
    let state = state.inner().clone();
    let total = VOICES.len();
    for (index, voice) in VOICES.iter().enumerate() {
        let voice = (*voice).to_string();
        let _ = app.emit(
            "voice-samples:progress",
            VoiceSampleProgress {
                voice: voice.clone(),
                index,
                total,
                ready: false,
            },
        );
        voice_samples::ensure_sample(&state, &model, &voice).await?;
        let _ = app.emit(
            "voice-samples:progress",
            VoiceSampleProgress {
                voice: voice.clone(),
                index,
                total,
                ready: true,
            },
        );
    }
    let paths = state.paths.read().map_err(err)?;
    Ok(voice_samples::list_status(&paths, &model))
}

#[cfg(windows)]
fn reveal_path(path: &str) -> Result<(), String> {
    std::process::Command::new("explorer.exe")
        .arg(format!("/select,{}", path))
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[cfg(target_os = "macos")]
fn reveal_path(path: &str) -> Result<(), String> {
    std::process::Command::new("open")
        .args(["-R", path])
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[cfg(all(unix, not(target_os = "macos")))]
fn reveal_path(path: &str) -> Result<(), String> {
    let parent = std::path::Path::new(path)
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| std::path::PathBuf::from("."));
    std::process::Command::new("xdg-open")
        .arg(parent)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list_custom_skins(
    state: State<'_, AppArc>,
) -> Result<Vec<crate::skins::SkinListEntry>, String> {
    let paths = read_paths(&state)?;
    crate::skins::list_custom_skins(&paths.skins).map_err(err)
}

#[tauri::command]
pub fn read_custom_skin(
    skin_id: String,
    state: State<'_, AppArc>,
) -> Result<crate::skins::CustomSkinLoaded, String> {
    let paths = read_paths(&state)?;
    crate::skins::read_custom_skin(&paths.skins, skin_id.trim()).map_err(err)
}

#[tauri::command]
pub fn install_skin_archive(
    archive_path: String,
    overwrite: bool,
    state: State<'_, AppArc>,
) -> Result<String, String> {
    let paths = read_paths(&state)?;
    crate::skins::install_skin_archive(
        &paths.skins,
        PathBuf::from(archive_path).as_path(),
        overwrite,
    )
    .map_err(err)
}

#[tauri::command]
pub fn export_skin(
    skin_id: String,
    dest_path: String,
    state: State<'_, AppArc>,
) -> Result<(), String> {
    let paths = read_paths(&state)?;
    crate::skins::export_skin(
        &paths.skins,
        skin_id.trim(),
        PathBuf::from(dest_path).as_path(),
    )
    .map_err(err)
}

#[tauri::command]
pub fn open_skins_folder(state: State<'_, AppArc>) -> Result<(), String> {
    let paths = read_paths(&state)?;
    open_folder(&paths.skins.to_string_lossy())
}

async fn pick_file_dialog(
    app: &AppHandle,
    title: &str,
    filters: Vec<(&str, Vec<&str>)>,
) -> Result<Option<String>, String> {
    let (tx, rx) = tokio::sync::oneshot::channel::<Option<String>>();
    let mut builder = app.dialog().file().set_title(title);
    for (name, exts) in filters {
        builder = builder.add_filter(name, &exts);
    }
    builder.pick_file(move |f| {
        let _ = tx.send(f.map(|p| p.to_string()));
    });
    rx.await.map_err(err)
}

async fn save_file_dialog(
    app: &AppHandle,
    title: &str,
    default_name: &str,
    filters: Vec<(&str, Vec<&str>)>,
) -> Result<Option<String>, String> {
    let (tx, rx) = tokio::sync::oneshot::channel::<Option<String>>();
    let mut builder = app
        .dialog()
        .file()
        .set_title(title)
        .set_file_name(default_name);
    for (name, exts) in filters {
        builder = builder.add_filter(name, &exts);
    }
    builder.save_file(move |f| {
        let _ = tx.send(f.map(|p| p.to_string()));
    });
    rx.await.map_err(err)
}

#[tauri::command]
pub async fn pick_skin_archive(app: AppHandle) -> Result<Option<String>, String> {
    pick_file_dialog(
        &app,
        "Importuj skórkę",
        vec![("Paczka skórki", vec!["ttskin", "zip"])],
    )
    .await
}

#[tauri::command]
pub async fn pick_skin_export_path(
    skin_id: String,
    app: AppHandle,
) -> Result<Option<String>, String> {
    let default = format!("{skin_id}.ttskin");
    save_file_dialog(
        &app,
        "Eksportuj skórkę",
        &default,
        vec![("Paczka skórki", vec!["ttskin"])],
    )
    .await
}

#[tauri::command]
pub fn export_voice_profile_pack(
    profile_id: String,
    dest_path: String,
    state: State<'_, AppArc>,
) -> Result<(), String> {
    let settings = state.settings.read().map_err(err)?;
    let profile = find_voice_profile(&settings.voice_profiles, Some(profile_id.trim()))
        .ok_or_else(|| format!("profil głosu nie istnieje: {}", profile_id.trim()))?
        .clone();
    let paths = read_paths(&state)?;
    crate::voice_pack::export_voice_pack(&paths, &profile, PathBuf::from(dest_path).as_path())
        .map_err(err)
}

#[tauri::command]
pub fn import_voice_profile_pack(
    archive_path: String,
    state: State<'_, AppArc>,
) -> Result<crate::voice_profiles::TtsVoiceProfile, String> {
    crate::voice_pack::import_and_persist_profile(&state, PathBuf::from(archive_path).as_path())
        .map_err(err)
}

#[tauri::command]
pub async fn import_voice_profile_pack_from_url(
    url: String,
    state: State<'_, AppArc>,
) -> Result<crate::voice_profiles::TtsVoiceProfile, String> {
    crate::voice_pack::import_and_persist_profile_from_url(&state, &url)
        .await
        .map_err(err)
}

#[tauri::command]
pub async fn pick_voice_pack_archive(app: AppHandle) -> Result<Option<String>, String> {
    pick_file_dialog(
        &app,
        "Importuj Voice Pack",
        vec![("Voice Pack TTS Hub", vec!["ttshub-voice", "zip"])],
    )
    .await
}

#[tauri::command]
pub async fn pick_voice_pack_export_path(
    pack_id: String,
    app: AppHandle,
) -> Result<Option<String>, String> {
    let default = format!("{}.ttshub-voice", pack_id.trim());
    save_file_dialog(
        &app,
        "Eksportuj Voice Pack",
        &default,
        vec![("Voice Pack TTS Hub", vec!["ttshub-voice"])],
    )
    .await
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportFastWorkPortableReq {
    pub profile_id: String,
    pub dest_parent_dir: String,
    #[serde(default)]
    pub shortcut: Option<String>,
}

#[tauri::command]
pub fn export_fast_work_portable(
    req: ExportFastWorkPortableReq,
    app: AppHandle,
    state: State<'_, AppArc>,
) -> Result<crate::fast_work_export::FastWorkExportResult, String> {
    crate::fast_work_export::export_portable(
        &app,
        state.inner(),
        req.profile_id.trim(),
        PathBuf::from(req.dest_parent_dir.trim()).as_path(),
        req.shortcut,
        &state.env_minimax_key,
    )
    .map_err(err)
}

#[tauri::command]
pub async fn pick_fast_work_export_folder(app: AppHandle) -> Result<Option<String>, String> {
    pick_folder_dialog(&app).await
}

#[tauri::command]
pub fn get_clear_local_data_confirmation_word() -> String {
    crate::local_storage::confirmation_word()
}

#[tauri::command]
pub fn get_local_storage_stats(
    state: State<'_, AppArc>,
) -> Result<crate::local_storage::LocalStorageStats, String> {
    crate::local_storage::compute_stats(state.inner()).map_err(err)
}

#[tauri::command]
pub fn clear_local_app_data(
    confirmation: String,
    state: State<'_, AppArc>,
) -> Result<crate::local_storage::ClearLocalDataResult, String> {
    let expected = crate::local_storage::confirmation_word();
    if !crate::local_storage::confirmation_matches(&confirmation, &expected) {
        return Err(format!(
            "Nieprawidłowe potwierdzenie. Wpisz dokładnie nazwę tego komputera: {expected}"
        ));
    }
    crate::local_storage::clear_all(state.inner()).map_err(err)
}

/// Raw image bytes as standard base64 (for crop UI — avoids canvas CORS/taint from asset:// URLs).
#[tauri::command]
pub fn read_image_file_base64(path: String) -> Result<String, String> {
    let p = PathBuf::from(path.trim());
    if !p.is_file() {
        return Err("plik obrazu nie istnieje".into());
    }
    let meta = std::fs::metadata(&p).map_err(err)?;
    if meta.len() > 20 * 1024 * 1024 {
        return Err("plik jest za duży (max 20 MB)".into());
    }
    let bytes = std::fs::read(&p).map_err(err)?;
    Ok(base64::Engine::encode(
        &base64::engine::general_purpose::STANDARD,
        &bytes,
    ))
}

#[tauri::command]
pub fn list_source_avatars(
    state: State<'_, AppArc>,
) -> Result<std::collections::HashMap<String, String>, String> {
    let paths = read_paths(&state)?;
    Ok(avatars::list_source_avatars(&paths))
}

#[tauri::command]
pub fn get_origin_avatar(
    origin_kind: String,
    state: State<'_, AppArc>,
) -> Result<AvatarInfo, String> {
    let kind = origin_kind.trim();
    if kind.is_empty() {
        return Err("origin_kind is required".into());
    }
    let paths = read_paths(&state)?;
    Ok(avatars::origin_avatar_info(&paths, kind))
}

#[tauri::command]
pub fn list_origin_avatars(
    state: State<'_, AppArc>,
) -> Result<std::collections::HashMap<String, String>, String> {
    let paths = read_paths(&state)?;
    Ok(avatars::list_origin_avatars(&paths))
}

#[tauri::command]
pub fn save_origin_avatar(
    origin_kind: String,
    image_base64: String,
    state: State<'_, AppArc>,
) -> Result<String, String> {
    let kind = origin_kind.trim();
    if kind.is_empty() {
        return Err("origin_kind is required".into());
    }
    let paths = read_paths(&state)?;
    let path = avatars::origin_avatar_path(&paths, kind);
    avatars::save_avatar_jpeg(&path, &image_base64).map_err(err)?;
    Ok(path.to_string_lossy().into_owned())
}

#[tauri::command]
pub fn get_source_avatar(source: String, state: State<'_, AppArc>) -> Result<AvatarInfo, String> {
    avatars::validate_source(&source).map_err(err)?;
    let paths = read_paths(&state)?;
    let path = avatars::source_avatar_path(&paths, &source);
    Ok(avatars::avatar_info(&path))
}

#[tauri::command]
pub async fn get_voice_avatar(
    provider: String,
    voice_id: String,
    state: State<'_, AppArc>,
) -> Result<AvatarInfo, String> {
    avatars::validate_provider(&provider).map_err(err)?;
    let voice_id = voice_id.trim();
    if voice_id.is_empty() {
        return Err("voice_id is required".into());
    }
    let path = {
        let paths = read_paths(&state)?;
        avatars::voice_avatar_path(&paths, &provider, voice_id)
    };
    if path.is_file() {
        return Ok(avatars::avatar_info(&path));
    }
    if provider.trim().eq_ignore_ascii_case("voicebox") {
        let _ = cache_voicebox_profile_avatar(&state, voice_id, false).await;
    }
    Ok(avatars::avatar_info(&path))
}

#[tauri::command]
pub fn save_source_avatar(
    source: String,
    image_base64: String,
    state: State<'_, AppArc>,
) -> Result<String, String> {
    avatars::validate_source(&source).map_err(err)?;
    let paths = read_paths(&state)?;
    let path = avatars::source_avatar_path(&paths, &source);
    avatars::save_avatar_jpeg(&path, &image_base64).map_err(err)?;
    Ok(path.to_string_lossy().into_owned())
}

#[tauri::command]
pub fn save_voice_avatar(
    provider: String,
    voice_id: String,
    image_base64: String,
    state: State<'_, AppArc>,
) -> Result<String, String> {
    avatars::validate_provider(&provider).map_err(err)?;
    let voice_id = voice_id.trim();
    if voice_id.is_empty() {
        return Err("voice_id is required".into());
    }
    let paths = read_paths(&state)?;
    let path = avatars::voice_avatar_path(&paths, &provider, voice_id);
    avatars::save_avatar_jpeg(&path, &image_base64).map_err(err)?;
    Ok(path.to_string_lossy().into_owned())
}

#[tauri::command]
pub fn delete_source_avatar(source: String, state: State<'_, AppArc>) -> Result<(), String> {
    avatars::validate_source(&source).map_err(err)?;
    let paths = read_paths(&state)?;
    let path = avatars::source_avatar_path(&paths, &source);
    avatars::delete_avatar_file(&path).map_err(err)
}

#[tauri::command]
pub fn delete_voice_avatar(
    provider: String,
    voice_id: String,
    state: State<'_, AppArc>,
) -> Result<(), String> {
    avatars::validate_provider(&provider).map_err(err)?;
    let voice_id = voice_id.trim();
    if voice_id.is_empty() {
        return Err("voice_id is required".into());
    }
    let paths = read_paths(&state)?;
    let path = avatars::voice_avatar_path(&paths, &provider, voice_id);
    avatars::delete_avatar_file(&path).map_err(err)
}

#[tauri::command]
pub async fn pick_avatar_image(app: AppHandle) -> Result<Option<String>, String> {
    pick_file_dialog(
        &app,
        "Wybierz zdjęcie awatara",
        vec![("Obrazy", vec!["jpg", "jpeg", "png", "webp"])],
    )
    .await
}

#[tauri::command]
pub fn open_avatars_folder(state: State<'_, AppArc>) -> Result<(), String> {
    let paths = read_paths(&state)?;
    std::fs::create_dir_all(&paths.avatars).map_err(err)?;
    open_folder(&paths.avatars.to_string_lossy())
}

// ---------------------------------------------------------------------------
// Avatar MP4 layer
// ---------------------------------------------------------------------------

use crate::avatar_layer::{AvatarExportMode, AvatarRenderOptions, AvatarRenderProgress};
use crate::avatar_physics::MouthPhysicsParams;
use crate::avatar_split::AvatarSplitResult;

/// Preview the avatar split for a given voice — returns paths to the top/bottom
/// PNGs and the mouth_y_pixel coordinate so the UI can show a calibration
/// preview and let Kuba tune the slider per voice.
#[tauri::command]
pub async fn preview_avatar_split(
    provider: String,
    voice_id: String,
    mouth_y_ratio: f32,
    state: State<'_, AppArc>,
) -> Result<AvatarSplitResult, String> {
    use crate::avatars::voice_avatar_path;

    avatars::validate_provider(&provider).map_err(err)?;
    let voice_id = voice_id.trim();
    if voice_id.is_empty() {
        return Err("voice_id is required".into());
    }

    let paths = read_paths(&state)?;
    let avatar_path = voice_avatar_path(&paths, &provider, voice_id);

    if !avatar_path.is_file() {
        return Err(format!(
            "brak awatara dla głosu {} (szukano: {})",
            voice_id,
            avatar_path.display()
        ));
    }

    let temp_dir = paths
        .temp
        .join(format!("avatar_preview_{}", uuid::Uuid::new_v4()));
    let split =
        crate::avatar_split::split_avatar(&avatar_path, &temp_dir, "preview", mouth_y_ratio)
            .map_err(err)?;

    let _ = std::fs::remove_dir_all(&temp_dir);

    Ok(split)
}

/// Persist `mouth_y_ratio` for a voice in its profile, so the slider stays
/// sticky between sessions. Creates/updates the matching voice profile entry.
#[tauri::command]
pub async fn set_voice_avatar_mouth(
    voice_id: String,
    provider: String,
    mouth_y_ratio: f32,
    state: State<'_, AppArc>,
) -> Result<(), String> {
    let voice_id = voice_id.trim();
    if voice_id.is_empty() {
        return Err("voice_id is required".into());
    }
    let ratio = mouth_y_ratio.clamp(0.1, 0.9);

    let mut settings = state.settings.write().map_err(err)?;
    let profiles = &mut settings.voice_profiles;

    let changed = if let Some(profile) = profiles
        .iter_mut()
        .find(|p| p.provider.eq_ignore_ascii_case(&provider) && p.voice.trim() == voice_id)
    {
        profile.mouth_y_ratio = ratio;
        true
    } else {
        false
    };

    if changed {
        settings.save(&state.settings_path).map_err(err)?;
    }
    Ok(())
}

/// Render an avatar MP4 with hard-burned subtitles for the given generation.
/// Standalone command — the cover-mode pipeline in `render_share_mp4` uses
/// the silent `pre_render_avatar_overlay` instead.
#[tauri::command]
pub async fn render_avatar_mp4(
    id: String,
    mouth_y_ratio: Option<f32>,
    physics_json: Option<String>,
    subtitle_mode: Option<String>,
    background: Option<String>,
    progress: tauri::ipc::Channel<AvatarRenderProgress>,
    state: State<'_, AppArc>,
) -> Result<String, String> {
    let g = resolve_generation_or_err(state.inner(), &id)?;
    if g.file_path.trim().is_empty() {
        return Err("brak pliku audio dla tej generacji".into());
    }

    let (avatar_path, dest) = {
        let paths = read_paths(&state)?;
        let provider = g.provider.as_deref().unwrap_or("google");
        let voice_id = g.voice.trim();
        let avatar_path = crate::avatars::voice_avatar_path(&paths, provider, voice_id);
        if !avatar_path.is_file() {
            return Err(format!(
                "brak awatara dla głosu {} (szukano: {})",
                voice_id,
                avatar_path.display()
            ));
        }
        let dest = paths.archive.join(format!("{}_avatar.mp4", &g.id));
        (avatar_path, dest)
    };

    let ratio = if let Some(r) = mouth_y_ratio {
        r.clamp(0.1, 0.9)
    } else {
        let provider = g.provider.as_deref().unwrap_or("google");
        let voice_id = g.voice.trim();
        let settings = state.settings.read().map_err(err)?;
        settings
            .voice_profiles
            .iter()
            .find(|p| p.provider.eq_ignore_ascii_case(provider) && p.voice.trim() == voice_id)
            .map(|p| p.mouth_y_ratio)
            .unwrap_or(0.55)
    };

    let physics: Option<MouthPhysicsParams> = physics_json
        .as_ref()
        .and_then(|j| serde_json::from_str(j).ok());

    let subtitle_mode = AvatarExportMode::parse(subtitle_mode.as_deref().unwrap_or("soft-subs"));

    let progress_cb: Arc<dyn Fn(AvatarRenderProgress) + Send + Sync> = Arc::new(move |p| {
        let _ = progress.send(p);
    });

    let opts = AvatarRenderOptions {
        mouth_y_ratio: ratio,
        mouth_physics: physics,
        subtitle_mode,
        background,
        progress: Some(progress_cb),
        ..Default::default()
    };

    let gen = g.clone();
    let dest_clone = dest.clone();
    tauri::async_runtime::spawn_blocking(move || {
        crate::avatar_layer::render_avatar_mp4(&gen, &avatar_path, None, &dest_clone, &opts)
    })
    .await
    .map_err(|e| format!("join avatar render task: {e}"))?
    .map_err(err)?;

    Ok(dest.to_string_lossy().into_owned())
}

#[tauri::command]
pub fn app_restart(app: AppHandle) {
    let _ = app.restart();
}

#[tauri::command]
pub fn app_exit(app: AppHandle) {
    app.exit(0);
}

/// Pre-grant WebView2 microphone permission so Chromium exposes audio output device IDs.
#[tauri::command]
pub fn prepare_audio_device_enumeration(app: AppHandle) {
    crate::webview_media_permissions::grant_microphone_for_playback_webviews(&app);
}

#[tauri::command]
pub fn list_native_audio_output_devices(
) -> Result<Vec<crate::audio_output_devices::NativeAudioOutputDevice>, String> {
    crate::audio_output_devices::list_native_audio_outputs()
}

#[cfg(windows)]
fn open_folder(path: &str) -> Result<(), String> {
    std::process::Command::new("explorer.exe")
        .arg(path)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[cfg(target_os = "macos")]
fn open_folder(path: &str) -> Result<(), String> {
    std::process::Command::new("open")
        .arg(path)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[cfg(all(unix, not(target_os = "macos")))]
fn open_folder(path: &str) -> Result<(), String> {
    std::process::Command::new("xdg-open")
        .arg(path)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

fn reload_global_shortcuts(app: &AppHandle, state: &AppArc) -> Result<(), String> {
    crate::global_shortcuts::reload_all(app, state)
}

#[tauri::command]
pub fn get_plugins(state: State<'_, AppArc>) -> Result<Vec<crate::plugins::PluginInfo>, String> {
    crate::plugins::get_plugins_list(state.inner())
}

#[tauri::command]
pub fn install_plugin(
    id: String,
    state: State<'_, AppArc>,
    app: AppHandle,
) -> Result<Vec<crate::plugins::PluginInfo>, String> {
    let plugins = crate::plugins::install_plugin_impl(state.inner(), &id)?;
    crate::plugins::reload_after_plugin_change(&app, state.inner())?;
    Ok(plugins)
}

#[tauri::command]
pub fn uninstall_plugin(
    id: String,
    state: State<'_, AppArc>,
    app: AppHandle,
) -> Result<Vec<crate::plugins::PluginInfo>, String> {
    let plugins = crate::plugins::uninstall_plugin_impl(state.inner(), &id)?;
    crate::plugins::reload_after_plugin_change(&app, state.inner())?;
    Ok(plugins)
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetPluginEnabledReq {
    pub enabled: bool,
}

#[tauri::command]
pub fn set_plugin_enabled(
    id: String,
    req: SetPluginEnabledReq,
    state: State<'_, AppArc>,
    app: AppHandle,
) -> Result<Vec<crate::plugins::PluginInfo>, String> {
    let plugins = crate::plugins::set_plugin_enabled_impl(state.inner(), &id, req.enabled)?;
    crate::plugins::reload_after_plugin_change(&app, state.inner())?;
    Ok(plugins)
}

#[tauri::command]
pub fn get_soundboard(
    state: State<'_, AppArc>,
) -> Result<crate::plugins::soundboard::SoundboardPublicView, String> {
    crate::plugins::get_soundboard_public(state.inner())
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetSoundboardEnabledReq {
    pub enabled: bool,
}

#[tauri::command]
pub fn set_soundboard_enabled(
    req: SetSoundboardEnabledReq,
    state: State<'_, AppArc>,
    app: AppHandle,
) -> Result<crate::plugins::soundboard::SoundboardPublicView, String> {
    crate::plugins::set_plugin_enabled_impl(
        state.inner(),
        crate::plugins::SOUNDBOARD_PLUGIN_ID,
        req.enabled,
    )?;
    reload_global_shortcuts(&app, state.inner())?;
    crate::plugins::get_soundboard_public(state.inner())
}

#[tauri::command]
pub fn set_soundboard_slot(
    index: usize,
    req: crate::plugins::soundboard::AssignSoundboardSlotReq,
    state: State<'_, AppArc>,
    app: AppHandle,
) -> Result<crate::plugins::soundboard::SoundboardPublicView, String> {
    crate::plugins::set_soundboard_slot_impl(state.inner(), index, req)?;
    reload_global_shortcuts(&app, state.inner())?;
    crate::plugins::get_soundboard_public(state.inner())
}

#[tauri::command]
pub fn update_soundboard_slot(
    index: usize,
    req: crate::plugins::soundboard::PatchSoundboardSlotReq,
    state: State<'_, AppArc>,
    app: AppHandle,
) -> Result<crate::plugins::soundboard::SoundboardPublicView, String> {
    crate::plugins::update_soundboard_slot_impl(state.inner(), index, req)?;
    reload_global_shortcuts(&app, state.inner())?;
    crate::plugins::get_soundboard_public(state.inner())
}

#[tauri::command]
pub fn clear_soundboard_slot(
    index: usize,
    state: State<'_, AppArc>,
    app: AppHandle,
) -> Result<crate::plugins::soundboard::SoundboardPublicView, String> {
    crate::plugins::clear_soundboard_slot_impl(state.inner(), index)?;
    reload_global_shortcuts(&app, state.inner())?;
    crate::plugins::get_soundboard_public(state.inner())
}

#[tauri::command]
pub fn play_soundboard_slot(
    index: usize,
    state: State<'_, AppArc>,
    app: AppHandle,
) -> Result<(), String> {
    crate::plugins::play_soundboard_slot_impl(&app, state.inner(), index)
}

// === local per-provider usage counter (2026-06-07) ===

/// Roll up one provider's local usage. Returns zeros if the provider has not
/// been used yet. This is what the UI badge calls.
#[tauri::command]
pub fn get_provider_usage(
    provider: String,
    state: State<'_, AppArc>,
) -> Result<crate::usage::ProviderUsage, String> {
    let now = chrono::Utc::now().timestamp();
    crate::usage::compute_usage(&state.db, &provider, now).map_err(err)
}

/// Roll up usage for every provider that has at least one generation.
#[tauri::command]
pub fn get_all_usage(state: State<'_, AppArc>) -> Result<Vec<crate::usage::ProviderUsage>, String> {
    let now = chrono::Utc::now().timestamp();
    crate::usage::compute_all_providers(&state.db, now).map_err(err)
}
