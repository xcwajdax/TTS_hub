use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::Path;
use uuid::Uuid;

use crate::editor_quick_gen::EditorQuickGenSettings;
use crate::minimax::{
    self, MinimaxClonedVoice, MinimaxPresetVoice, MinimaxProviderSettings, MinimaxSynthesisOptions,
    DEFAULT_MINIMAX_LANGUAGE, DEFAULT_MINIMAX_VOICE_ID,
};
use crate::quick_hotkeys::QuickHotkeysSettings;
use crate::text_filters::TextFiltersSettings;
use crate::voice_profiles::{normalize_voice_profiles, TtsVoiceProfile};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SaveMode {
    Manual,
    Auto,
}

impl Default for SaveMode {
    fn default() -> Self {
        Self::Manual
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiProfile {
    pub id: String,
    pub name: String,
    pub api_key: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CursorIntegration {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_true")]
    pub autoplay: bool,
    #[serde(default = "default_max_sentences")]
    pub max_sentences: u32,
    #[serde(default = "default_cursor_provider")]
    pub provider: String,
    #[serde(default = "default_cursor_model")]
    pub model: String,
    #[serde(default = "default_cursor_voice")]
    pub voice: String,
    #[serde(default)]
    pub style: Option<String>,
    #[serde(default)]
    pub format: Option<String>,
    #[serde(default)]
    pub profile_id: Option<String>,
    #[serde(default)]
    pub language: Option<String>,
    #[serde(default)]
    pub engine: Option<String>,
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
    #[serde(default = "default_true")]
    pub use_summary_markers: bool,
    #[serde(default)]
    pub dnd_until_ts: Option<i64>,
    #[serde(default)]
    pub last_install_ts: Option<i64>,
}

fn default_true() -> bool {
    true
}
fn default_max_sentences() -> u32 {
    10
}
fn default_cursor_provider() -> String {
    PROVIDER_MINIMAX.to_string()
}
fn default_cursor_model() -> String {
    "speech-2.8-hd".to_string()
}
fn default_cursor_voice() -> String {
    DEFAULT_MINIMAX_VOICE_ID.to_string()
}

impl CursorIntegration {
    pub fn normalize(&mut self) {
        self.provider = self.provider.trim().to_lowercase();
        if !ALL_PROVIDERS.contains(&self.provider.as_str()) {
            self.provider = default_cursor_provider();
        }
        self.model = self.model.trim().to_string();
        self.voice = self.voice.trim().to_string();
        if self.model.is_empty() {
            self.model = match self.provider.as_str() {
                PROVIDER_MINIMAX => "speech-2.8-hd".to_string(),
                PROVIDER_VOICEBOX => "voicebox:chatterbox".to_string(),
                PROVIDER_PARADEE => "paradee:1.2".to_string(),
                PROVIDER_ELEVENLABS => "eleven_multilingual_v2".to_string(),
                _ => "gemini-2.5-flash-preview-tts".to_string(),
            };
        }
        if self.voice.is_empty() {
            self.voice = match self.provider.as_str() {
                PROVIDER_MINIMAX => minimax::MinimaxClient::default_voice_for_language(
                    self.language.as_deref().unwrap_or(DEFAULT_MINIMAX_LANGUAGE),
                )
                .to_string(),
                PROVIDER_VOICEBOX => String::new(),
                PROVIDER_PARADEE => "bf_isabella".to_string(),
                PROVIDER_ELEVENLABS => String::new(),
                _ => "Kore".to_string(),
            };
        }
        if let Some(fmt) = self.format.as_mut() {
            *fmt = fmt.trim().to_lowercase();
            if !matches!(fmt.as_str(), "wav" | "mp3" | "ogg") {
                *fmt = String::new();
            }
            if fmt.is_empty() {
                self.format = None;
            }
        }
        if self.format.is_none() {
            self.format = Some(match self.provider.as_str() {
                PROVIDER_MINIMAX => "mp3".to_string(),
                PROVIDER_ELEVENLABS => "mp3".to_string(),
                _ => "wav".to_string(),
            });
        }
        if let Some(speed) = self.minimax_speed {
            self.minimax_speed = Some(speed.clamp(0.5, 2.0));
        }
        if let Some(vol) = self.minimax_vol {
            self.minimax_vol = Some(vol.clamp(0.0, 10.0));
        }
        if let Some(pitch) = self.minimax_pitch {
            self.minimax_pitch = Some(pitch.clamp(-12, 12));
        }
        if self.provider != PROVIDER_MINIMAX {
            self.minimax_speed = None;
            self.minimax_vol = None;
            self.minimax_pitch = None;
        } else if self.minimax_speed.is_none() {
            self.minimax_speed = Some(1.0);
            self.minimax_vol = Some(1.0);
            self.minimax_pitch = Some(0);
        }
        if self.provider == PROVIDER_VOICEBOX {
            if self.language.is_none() {
                self.language = Some(DEFAULT_MINIMAX_LANGUAGE.to_string());
            }
            self.engine = self.engine.take().filter(|e| !e.trim().is_empty());
        } else if self.provider == PROVIDER_MINIMAX {
            self.profile_id = None;
            self.engine = None;
            let lang = self
                .language
                .take()
                .map(|l| l.trim().to_ascii_lowercase())
                .filter(|l| minimax::is_known_language_code(l));
            self.language = Some(lang.unwrap_or_else(|| DEFAULT_MINIMAX_LANGUAGE.to_string()));
        } else {
            self.profile_id = None;
            self.language = None;
            self.engine = None;
        }
        if self.provider == PROVIDER_ELEVENLABS {
            if let Some(options) = self.elevenlabs_options.as_mut() {
                options.normalize();
            }
        } else {
            self.elevenlabs_options = None;
        }
    }
}

impl Default for CursorIntegration {
    fn default() -> Self {
        Self {
            enabled: false,
            autoplay: true,
            max_sentences: 10,
            provider: default_cursor_provider(),
            model: default_cursor_model(),
            voice: default_cursor_voice(),
            style: None,
            format: Some("mp3".to_string()),
            profile_id: None,
            language: Some(DEFAULT_MINIMAX_LANGUAGE.to_string()),
            engine: None,
            minimax_speed: Some(1.0),
            minimax_vol: Some(1.0),
            minimax_pitch: Some(0),
            minimax_options: None,
            elevenlabs_options: None,
            use_summary_markers: true,
            dnd_until_ts: None,
            last_install_ts: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    #[serde(default)]
    pub save_mode: SaveMode,
    #[serde(default = "default_save_format")]
    pub save_format: String,
    pub temp_path: Option<String>,
    pub archive_path: Option<String>,
    #[serde(default)]
    pub api_profiles: Vec<ApiProfile>,
    pub active_api_id: Option<String>,
    #[serde(default)]
    pub cursor_integration: CursorIntegration,
    #[serde(default = "default_max_concurrent_jobs")]
    pub max_concurrent_jobs: u32,
    #[serde(default = "default_active_skin_id")]
    pub active_skin_id: String,
    #[serde(default)]
    pub skin_registry_urls: Vec<String>,
    #[serde(default)]
    pub text_filters: TextFiltersSettings,
    #[serde(default)]
    pub minimax_cloned_voices: Vec<MinimaxClonedVoice>,
    /// System voices from last `get_voice` API sync; empty = built-in catalog.
    #[serde(default)]
    pub minimax_synced_voices: Vec<MinimaxPresetVoice>,
    #[serde(default)]
    pub minimax_voices_synced_at: Option<i64>,
    #[serde(default)]
    pub quick_hotkeys: QuickHotkeysSettings,
    #[serde(default)]
    pub editor_quick_gen: EditorQuickGenSettings,
    #[serde(default)]
    pub voice_profiles: Vec<TtsVoiceProfile>,
    /// When set, incoming generation requests (except roleplay / quick hotkeys)
    /// are forced through this saved voice profile regardless of caller params.
    #[serde(default)]
    pub reroute_voice_profile_id: Option<String>,
    #[serde(default)]
    pub quick_setup_completed: bool,
    /// First-run interactive tutorial (Quick Setup → TTS tour → README summary).
    #[serde(default)]
    pub ui_tutorial_completed: bool,
    #[serde(default)]
    pub enabled_providers: Vec<String>,
    #[serde(default = "default_minimax_enabled_languages")]
    pub minimax_enabled_languages: Vec<String>,
    pub voicebox_base_url: Option<String>,
    /// `external` (default) | `bundled` (future sidecar) | `disabled`
    #[serde(default = "default_voicebox_server_mode")]
    pub voicebox_server_mode: String,
    pub minimax_api_key: Option<String>,
    #[serde(default)]
    pub elevenlabs_api_key: Option<String>,
    #[serde(default)]
    pub minimax_provider_settings: MinimaxProviderSettings,
    /// Max non-archived temp history rows from prior app sessions (current session always kept).
    #[serde(default = "default_temp_history_max")]
    pub temp_history_max: u32,
    /// Initial row count (and load-more step) for the sidebar "Ostatnie generacje" panel.
    #[serde(default = "default_quick_history_page_size")]
    pub quick_history_page_size: u32,
    /// Main playback bar waveform: bars | bars-detailed | line
    #[serde(default = "default_timeline_view")]
    pub timeline_view: String,
    /// When true, new generations are held for user approval before synthesis.
    #[serde(default)]
    pub safe_mode: bool,
    /// normal | private | incognito
    #[serde(default = "default_privacy_mode")]
    pub privacy_mode: String,
    /// Expand the queue panel and switch to approval tab when a pending item arrives.
    #[serde(default = "default_safe_mode_auto_open_queue")]
    pub safe_mode_auto_open_queue: bool,
    #[serde(default = "default_video_template_id")]
    pub default_video_template_id: Option<String>,
    #[serde(default = "default_true")]
    pub auto_archive_mp4_on_clipboard: bool,
    /// When true, roleplay segment jobs do not trigger global playback preview.
    #[serde(default = "default_true")]
    pub roleplay_mute_preview: bool,
    /// Show the bottom-right playback popup window.
    #[serde(default = "default_true")]
    pub playback_popup_enabled: bool,
}

fn default_privacy_mode() -> String {
    "normal".to_string()
}

pub const PRIVACY_MODE_NORMAL: &str = "normal";
pub const PRIVACY_MODE_PRIVATE: &str = "private";
pub const PRIVACY_MODE_INCOGNITO: &str = "incognito";

pub const PRIVATE_UI_COLOR: &str = "#dc2626";

fn default_safe_mode_auto_open_queue() -> bool {
    true
}

fn default_video_template_id() -> Option<String> {
    Some("builtin-whatsapp-karaoke".to_string())
}

fn default_minimax_enabled_languages() -> Vec<String> {
    vec![DEFAULT_MINIMAX_LANGUAGE.to_string()]
}

pub const PROVIDER_GOOGLE: &str = "google";
pub const PROVIDER_VOICEBOX: &str = "voicebox";
pub const PROVIDER_MINIMAX: &str = "minimax";
pub const PROVIDER_PARADEE: &str = "paradee";
pub const PROVIDER_ELEVENLABS: &str = "elevenlabs";

const ALL_PROVIDERS: &[&str] = &[
    PROVIDER_GOOGLE,
    PROVIDER_VOICEBOX,
    PROVIDER_MINIMAX,
    PROVIDER_PARADEE,
    PROVIDER_ELEVENLABS,
];

fn default_active_skin_id() -> String {
    "vibelife".to_string()
}

fn default_save_format() -> String {
    "wav".to_string()
}

pub const MIN_CONCURRENT_JOBS: u32 = 1;
pub const MAX_CONCURRENT_JOBS_CAP: u32 = 8;

fn default_max_concurrent_jobs() -> u32 {
    3
}

pub const MIN_TEMP_HISTORY_MAX: u32 = 10;
pub const MAX_TEMP_HISTORY_MAX: u32 = 500;

fn default_temp_history_max() -> u32 {
    100
}

pub const MIN_QUICK_HISTORY_PAGE_SIZE: u32 = 5;
pub const MAX_QUICK_HISTORY_PAGE_SIZE: u32 = 100;

fn default_quick_history_page_size() -> u32 {
    30
}

fn default_timeline_view() -> String {
    "bars".to_string()
}

fn default_voicebox_server_mode() -> String {
    "external".to_string()
}

const TIMELINE_VIEWS: &[&str] = &["bars", "bars-detailed", "line"];

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            save_mode: SaveMode::Manual,
            save_format: default_save_format(),
            temp_path: None,
            archive_path: None,
            api_profiles: Vec::new(),
            active_api_id: None,
            cursor_integration: CursorIntegration::default(),
            max_concurrent_jobs: default_max_concurrent_jobs(),
            active_skin_id: default_active_skin_id(),
            skin_registry_urls: Vec::new(),
            text_filters: TextFiltersSettings::default(),
            minimax_cloned_voices: Vec::new(),
            minimax_synced_voices: Vec::new(),
            minimax_voices_synced_at: None,
            quick_hotkeys: QuickHotkeysSettings::default(),
            editor_quick_gen: EditorQuickGenSettings::default(),
            voice_profiles: Vec::new(),
            reroute_voice_profile_id: None,
            quick_setup_completed: false,
            ui_tutorial_completed: false,
            enabled_providers: Vec::new(),
            minimax_enabled_languages: default_minimax_enabled_languages(),
            voicebox_base_url: None,
            voicebox_server_mode: default_voicebox_server_mode(),
            minimax_api_key: None,
            elevenlabs_api_key: None,
            minimax_provider_settings: MinimaxProviderSettings::default(),
            temp_history_max: default_temp_history_max(),
            quick_history_page_size: default_quick_history_page_size(),
            timeline_view: default_timeline_view(),
            safe_mode: false,
            privacy_mode: default_privacy_mode(),
            safe_mode_auto_open_queue: default_safe_mode_auto_open_queue(),
            default_video_template_id: default_video_template_id(),
            auto_archive_mp4_on_clipboard: true,
            roleplay_mute_preview: true,
            playback_popup_enabled: true,
        }
    }
}

/// Strips UTF-8 BOM and surrounding whitespace (PowerShell / some editors add BOM).
fn prepare_settings_json(raw: &str) -> &str {
    raw.strip_prefix('\u{feff}').unwrap_or(raw).trim()
}

impl AppSettings {
    pub fn load(path: &Path) -> Result<Self> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let raw =
            std::fs::read_to_string(path).with_context(|| format!("read {}", path.display()))?;
        let json = prepare_settings_json(&raw);
        if json.is_empty() {
            return Ok(Self::default());
        }

        match serde_json::from_str::<Self>(json) {
            Ok(mut settings) => {
                settings.normalize();
                Ok(settings)
            }
            Err(e) => {
                let backup = path.with_extension("json.bak");
                if std::fs::copy(path, &backup).is_ok() {
                    eprintln!(
                        "settings.json: parse failed ({e}); backup at {}",
                        backup.display()
                    );
                } else {
                    eprintln!("settings.json: parse failed ({e})");
                }
                Ok(Self::default())
            }
        }
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut copy = self.clone();
        copy.normalize();
        let raw = serde_json::to_string_pretty(&copy)?;
        std::fs::write(path, raw)?;
        Ok(())
    }

    pub fn active_google_key(&self, env_key: &str) -> String {
        if let Some(id) = &self.active_api_id {
            if let Some(profile) = self.api_profiles.iter().find(|p| p.id == *id) {
                let key = profile.api_key.trim();
                if !key.is_empty() {
                    return key.to_string();
                }
            }
        }
        env_key.to_string()
    }

    pub fn effective_voicebox_url(&self, env_url: &str) -> String {
        self.voicebox_base_url
            .as_ref()
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .map(|s| s.trim_end_matches('/').to_string())
            .unwrap_or_else(|| {
                let e = env_url.trim();
                if e.is_empty() {
                    "http://127.0.0.1:17493".to_string()
                } else {
                    e.trim_end_matches('/').to_string()
                }
            })
    }

    /// Effective set of providers the user enabled in the Quick Setup wizard.
    /// Pusta lista = kompatybilność wsteczna (instalacje sprzed kreatora) → wszystkie dozwolone.
    pub fn enabled_provider_set(&self) -> std::collections::HashSet<String> {
        if self.enabled_providers.is_empty() {
            ALL_PROVIDERS.iter().map(|s| s.to_string()).collect()
        } else {
            self.enabled_providers
                .iter()
                .map(|p| p.trim().to_ascii_lowercase())
                .filter(|p| ALL_PROVIDERS.contains(&p.as_str()))
                .collect()
        }
    }

    /// Czy `provider` jest skonfigurowany (włączony w kreatorze Szybka konfiguracja)?
    /// Nieznany provider (nie z `ALL_PROVIDERS`) zwraca `false`.
    pub fn is_provider_enabled(&self, provider: &str) -> bool {
        let p = provider.trim().to_ascii_lowercase();
        if !ALL_PROVIDERS.contains(&p.as_str()) {
            return false;
        }
        self.enabled_provider_set().contains(p.as_str())
    }

    pub fn effective_minimax_key(&self, env_key: &str) -> String {
        self.minimax_api_key
            .as_ref()
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string())
            .unwrap_or_else(|| env_key.trim().to_string())
    }

    pub fn effective_elevenlabs_key(&self, env_key: &str) -> String {
        self.elevenlabs_api_key
            .as_ref()
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| env_key.trim().to_string())
    }

    pub fn normalize(&mut self) {
        self.save_format = self.save_format.trim().to_lowercase();
        if !matches!(self.save_format.as_str(), "wav" | "mp3" | "ogg") {
            self.save_format = default_save_format();
        }
        self.temp_path = normalize_optional_path(self.temp_path.take());
        self.archive_path = normalize_optional_path(self.archive_path.take());
        for profile in &mut self.api_profiles {
            if profile.id.trim().is_empty() {
                profile.id = Uuid::new_v4().to_string();
            }
            profile.name = profile.name.trim().to_string();
            if profile.name.is_empty() {
                profile.name = "Profil API".to_string();
            }
        }
        if let Some(id) = &self.active_api_id {
            if !self.api_profiles.iter().any(|p| p.id == *id) {
                self.active_api_id = None;
            }
        }
        if self.max_concurrent_jobs < MIN_CONCURRENT_JOBS {
            self.max_concurrent_jobs = MIN_CONCURRENT_JOBS;
        } else if self.max_concurrent_jobs > MAX_CONCURRENT_JOBS_CAP {
            self.max_concurrent_jobs = MAX_CONCURRENT_JOBS_CAP;
        }
        if self.temp_history_max < MIN_TEMP_HISTORY_MAX {
            self.temp_history_max = MIN_TEMP_HISTORY_MAX;
        } else if self.temp_history_max > MAX_TEMP_HISTORY_MAX {
            self.temp_history_max = MAX_TEMP_HISTORY_MAX;
        }
        if self.quick_history_page_size < MIN_QUICK_HISTORY_PAGE_SIZE {
            self.quick_history_page_size = MIN_QUICK_HISTORY_PAGE_SIZE;
        } else if self.quick_history_page_size > MAX_QUICK_HISTORY_PAGE_SIZE {
            self.quick_history_page_size = MAX_QUICK_HISTORY_PAGE_SIZE;
        }
        self.active_skin_id = self.active_skin_id.trim().to_string();
        if self.active_skin_id.is_empty() {
            self.active_skin_id = default_active_skin_id();
        }
        self.skin_registry_urls = self
            .skin_registry_urls
            .iter()
            .map(|u| u.trim().to_string())
            .filter(|u| !u.is_empty())
            .collect();
        self.text_filters.normalize();
        self.cursor_integration.normalize();
        self.quick_hotkeys.normalize();
        self.editor_quick_gen.normalize();
        normalize_voice_profiles(&mut self.voice_profiles);
        if let Some(id) = self.reroute_voice_profile_id.take() {
            let trimmed = id.trim().to_string();
            if trimmed.is_empty() || !self.voice_profiles.iter().any(|p| p.id == trimmed) {
                self.reroute_voice_profile_id = None;
            } else {
                self.reroute_voice_profile_id = Some(trimmed);
            }
        }
        self.voicebox_base_url = normalize_optional_path(self.voicebox_base_url.take());
        self.minimax_api_key = self
            .minimax_api_key
            .take()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        self.elevenlabs_api_key = self
            .elevenlabs_api_key
            .take()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let mut seen = std::collections::HashSet::new();
        self.enabled_providers = self
            .enabled_providers
            .iter()
            .map(|p| p.trim().to_lowercase())
            .filter(|p| ALL_PROVIDERS.contains(&p.as_str()))
            .filter(|p| seen.insert(p.clone()))
            .collect();
        let mut lang_seen = std::collections::HashSet::new();
        self.minimax_enabled_languages = self
            .minimax_enabled_languages
            .iter()
            .map(|c| c.trim().to_ascii_lowercase())
            .filter(|c| minimax::is_known_language_code(c))
            .filter(|c| lang_seen.insert(c.clone()))
            .collect();
        self.timeline_view = self.timeline_view.trim().to_ascii_lowercase();
        if !TIMELINE_VIEWS.contains(&self.timeline_view.as_str()) {
            self.timeline_view = default_timeline_view();
        }
        for v in &mut self.minimax_cloned_voices {
            v.normalize_output_vol();
            if v.voice_id.eq_ignore_ascii_case("robert_maklowicz") && v.output_vol.is_none() {
                v.output_vol = Some(2.0);
            }
        }
        self.normalize_privacy_mode();
    }

    fn normalize_privacy_mode(&mut self) {
        let raw = self.privacy_mode.trim().to_ascii_lowercase();
        self.privacy_mode = match raw.as_str() {
            PRIVACY_MODE_PRIVATE => PRIVACY_MODE_PRIVATE.to_string(),
            PRIVACY_MODE_INCOGNITO => PRIVACY_MODE_INCOGNITO.to_string(),
            "safe" => {
                self.safe_mode = true;
                PRIVACY_MODE_NORMAL.to_string()
            }
            "off" | PRIVACY_MODE_NORMAL | "" => PRIVACY_MODE_NORMAL.to_string(),
            _ => PRIVACY_MODE_NORMAL.to_string(),
        };
    }

    pub fn effective_minimax_enabled_languages(&self) -> Vec<String> {
        minimax::effective_enabled_language_codes(&self.minimax_enabled_languages)
    }
}

fn normalize_optional_path(value: Option<String>) -> Option<String> {
    value
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

#[cfg(test)]
mod enabled_providers_tests {
    use super::*;

    #[test]
    fn empty_list_means_backward_compat_all_allowed() {
        let s = AppSettings::default();
        assert!(s.enabled_providers.is_empty());
        assert!(s.is_provider_enabled(PROVIDER_GOOGLE));
        assert!(s.is_provider_enabled(PROVIDER_MINIMAX));
        assert!(s.is_provider_enabled(PROVIDER_VOICEBOX));
        assert_eq!(s.enabled_provider_set().len(), 3);
    }

    #[test]
    fn non_empty_list_filters_by_quick_setup() {
        let mut s = AppSettings::default();
        s.enabled_providers = vec![PROVIDER_MINIMAX.to_string()];
        assert!(s.is_provider_enabled(PROVIDER_MINIMAX));
        assert!(!s.is_provider_enabled(PROVIDER_GOOGLE));
        assert!(!s.is_provider_enabled(PROVIDER_VOICEBOX));
    }

    #[test]
    fn is_provider_enabled_is_case_insensitive_and_validates_known_ids() {
        let mut s = AppSettings::default();
        s.enabled_providers = vec![PROVIDER_MINIMAX.to_string()];
        assert!(s.is_provider_enabled("Minimax"));
        assert!(s.is_provider_enabled("MINIMAX"));
        assert!(!s.is_provider_enabled("openai"));
        assert!(!s.is_provider_enabled(""));
        assert!(!s.is_provider_enabled("  "));
    }

    #[test]
    fn unknown_providers_in_list_are_ignored_after_normalize() {
        let mut s = AppSettings::default();
        s.enabled_providers = vec!["openai".into(), PROVIDER_VOICEBOX.into()];
        s.normalize();
        // openai nie jest w ALL_PROVIDERS → zostaje odfiltrowany przez normalize.
        assert!(s.is_provider_enabled(PROVIDER_VOICEBOX));
        assert!(!s.is_provider_enabled("openai"));
    }
}
