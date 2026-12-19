import { invoke, convertFileSrc } from "@tauri-apps/api/core";
import type {
  AppBuildInfo,
  AppSettings,
  AppSettingsView,
  CursorIntegration,
  CursorIntegrationStatus,
  CursorInstallReport,
  McpIntegrationStatus,
  TtsVoiceProfile,
  UpdateCheckResult,
} from "../appSettings";
import type {
  ArchiveFolder,
  ArchiveTag,
  AudioFormat,
  FolderFilterId,
  FolderRule,
  FolderRuleInput,
  GenerateRequest,
  Generation,
  HistoryScope,
  JobScope,
  SubtitlePayload,
  UsageSummary,
} from "../types";
import type { TtsModelInfo } from "../ttsModels";
import type { PluginManifest, SoundboardPublicView } from "../plugins/types";

/** Enqueue a generation. Returns the persisted row with status='queued'. */
export async function generate(req: GenerateRequest): Promise<Generation> {
  return invoke<Generation>("generate", { req });
}

export async function listHistory(
  scope: HistoryScope,
  folderId?: FolderFilterId | null,
): Promise<Generation[]> {
  return invoke<Generation[]>("list_history", {
    scope,
    folderId: folderId ?? null,
  });
}

/**
 * List generations filtered by `origin_kind` (free-form, e.g. "telegram",
 * "discord", "webhook", "cli"). Distinct from listHistory which is scoped
 * to the in-TTShub session/archive. New in 2026-06-07 — see plan:
 * ~/.hermes/plans/2026-06-07_071243-ttshub-origin-attribution.md
 */
export async function listGenerationsForOrigin(
  originKind: string,
  limit?: number,
): Promise<Generation[]> {
  return invoke<Generation[]>("list_generations_for_origin", {
    originKind,
    limit: limit ?? null,
  });
}

export async function listFolders(): Promise<ArchiveFolder[]> {
  return invoke<ArchiveFolder[]>("list_folders");
}

export async function listTags(): Promise<ArchiveTag[]> {
  return invoke<ArchiveTag[]>("list_tags");
}

export async function createTag(name: string, color?: string | null): Promise<ArchiveTag> {
  return invoke<ArchiveTag>("create_tag", { name, color: color ?? null });
}

export async function renameTag(id: string, newName: string): Promise<ArchiveTag> {
  return invoke<ArchiveTag>("rename_tag", { id, newName });
}

export async function deleteTag(id: string): Promise<void> {
  return invoke("delete_tag", { id });
}

export async function setGenerationTags(
  generationId: string,
  tagIds: string[],
): Promise<Generation> {
  return invoke<Generation>("set_generation_tags", { generationId, tagIds });
}

export async function createFolder(name: string, color?: string | null): Promise<ArchiveFolder> {
  return invoke<ArchiveFolder>("create_folder", { name, color: color ?? null });
}

export async function renameFolder(id: string, newName: string): Promise<ArchiveFolder> {
  return invoke<ArchiveFolder>("rename_folder", { id, newName });
}

export async function deleteFolder(id: string, mode: "unassign" | "delete_items"): Promise<void> {
  return invoke("delete_folder", { id, mode });
}

export async function moveToFolder(
  generationId: string,
  folderId: string | null,
): Promise<Generation> {
  return invoke<Generation>("move_to_folder", { generationId, folderId });
}

export async function listFolderRules(): Promise<FolderRule[]> {
  return invoke<FolderRule[]>("list_folder_rules");
}

export async function upsertFolderRule(rule: FolderRuleInput): Promise<FolderRule> {
  return invoke<FolderRule>("upsert_folder_rule", { rule });
}

export async function deleteFolderRule(id: string): Promise<void> {
  return invoke("delete_folder_rule", { id });
}

export async function getTokenUsage(): Promise<UsageSummary> {
  return invoke<UsageSummary>("get_token_usage");
}

// === local per-provider usage counter (2026-06-07) ===
export interface ProviderUsage {
  provider: string;
  total_chars: number;
  total_tokens_est: number;
  total_generations: number;
  last_24h_chars: number;
  last_24h_generations: number;
  as_of: number;
}

export async function getProviderUsage(provider: string): Promise<ProviderUsage> {
  return invoke<ProviderUsage>("get_provider_usage", { provider });
}

export async function getAllUsage(): Promise<ProviderUsage[]> {
  return invoke<ProviderUsage[]>("get_all_usage");
}

export async function listJobs(scope: JobScope): Promise<Generation[]> {
  return invoke<Generation[]>("list_jobs", { scope });
}

export interface BulkApprovalResult {
  approved: number;
  rejected: number;
  skipped: number;
}

export async function setSafeMode(enabled: boolean): Promise<boolean> {
  return invoke<boolean>("set_safe_mode", { enabled });
}

export async function setPrivacyMode(mode: string): Promise<string> {
  return invoke<string>("set_privacy_mode", { mode });
}

export async function cyclePrivacyMode(): Promise<string> {
  return invoke<string>("cycle_privacy_mode");
}

export async function approveGenerations(ids: string[]): Promise<BulkApprovalResult> {
  return invoke<BulkApprovalResult>("approve_generations", { ids });
}

export async function rejectGenerations(ids: string[]): Promise<BulkApprovalResult> {
  return invoke<BulkApprovalResult>("reject_generations", { ids });
}

export async function cancelJob(id: string): Promise<void> {
  return invoke("cancel_job", { id });
}

export async function resumeJob(id: string): Promise<Generation> {
  return invoke<Generation>("resume_job", { id });
}

export async function discardJob(id: string): Promise<void> {
  return invoke("discard_job", { id });
}

export async function resumeAllInterrupted(): Promise<Generation[]> {
  return invoke<Generation[]>("resume_all_interrupted");
}

export async function discardAllInterrupted(): Promise<number> {
  return invoke<number>("discard_all_interrupted");
}

export async function archiveGeneration(id: string, format: AudioFormat): Promise<Generation> {
  return invoke<Generation>("archive_generation", { id, format });
}

export async function updateGenerationTitle(id: string, title: string): Promise<Generation> {
  return invoke<Generation>("update_generation_title", { id, title });
}

export async function updateGenerationUiColor(
  id: string,
  uiColor: string | null,
): Promise<Generation> {
  return invoke<Generation>("update_generation_ui_color", { id, uiColor });
}

export async function deleteGeneration(id: string): Promise<void> {
  return invoke("delete_generation", { id });
}

export async function readTextFile(path: string): Promise<string> {
  return invoke<string>("read_text_file", { path });
}

export async function writeTextFile(path: string, content: string): Promise<void> {
  return invoke("write_text_file", { path, content });
}

export async function exportGenerationToPath(id: string, destPath: string): Promise<void> {
  return invoke("export_generation_to_path", { id, destPath });
}

export async function exportGenerationMp4ToPath(
  id: string,
  destPath: string,
  templateId?: string | null,
): Promise<void> {
  return invoke("export_generation_mp4_to_path", {
    id,
    destPath,
    templateId: templateId ?? null,
  });
}

/**
 * Read parsed MiniMax word timings for a generation. Returns null when the
 * generation has no sidecar subtitle JSON on disk (e.g. async polling path).
 */
export async function getGenerationSubtitles(id: string): Promise<SubtitlePayload | null> {
  return invoke<SubtitlePayload | null>("get_generation_subtitles", { id });
}

/**
 * Save parsed word timings as SRT (subtitle file) or JSON (portable list).
 * Throws when the generation has no subtitles — call `getGenerationSubtitles`
 * first to check.
 */
export async function exportGenerationSubtitles(
  id: string,
  destPath: string,
  format: "srt" | "json",
): Promise<void> {
  return invoke("export_generation_subtitles", { id, destPath, format });
}

export async function revealInExplorer(path: string): Promise<void> {
  return invoke("reveal_in_explorer", { path });
}

export async function copyGenerationMp4ToClipboard(
  id: string,
  templateId?: string | null,
): Promise<void> {
  return invoke("copy_generation_mp4_to_clipboard", {
    id,
    templateId: templateId ?? null,
  });
}

export async function cancelGenerationMp4Export(id: string): Promise<boolean> {
  return invoke<boolean>("cancel_generation_mp4_export", { id });
}

export async function copyGenerationAudioToClipboard(
  id: string,
  format: AudioFormat = "mp3",
): Promise<void> {
  return invoke("copy_generation_audio_to_clipboard", { id, format });
}

export async function openArchiveFolder(): Promise<void> {
  return invoke("open_archive_folder");
}

export async function pickArchiveFolder(): Promise<string | null> {
  return invoke<string | null>("pick_archive_folder");
}

export async function pickArchiveFolderSettings(): Promise<string | null> {
  return invoke<string | null>("pick_archive_folder_save");
}

export async function pickTempFolder(): Promise<string | null> {
  return invoke<string | null>("pick_temp_folder");
}

export interface ClearLocalDataResult {
  removedGenerations: number;
  bytesRemoved: number;
}

export interface StorageCategoryStats {
  id: string;
  bytes: number;
  fileCount: number;
}

export interface LocalStorageStats {
  rootPath: string;
  dbPath: string;
  dbBytes: number;
  settingsBytes: number;
  totalBytes: number;
  generationCount: number;
  chatSessionCount: number;
  roleplayProjectCount: number;
  categories: StorageCategoryStats[];
}

export async function getClearLocalDataConfirmationWord(): Promise<string> {
  return invoke<string>("get_clear_local_data_confirmation_word");
}

export async function getLocalStorageStats(): Promise<LocalStorageStats> {
  return invoke<LocalStorageStats>("get_local_storage_stats");
}

export async function clearLocalAppData(confirmation: string): Promise<ClearLocalDataResult> {
  return invoke<ClearLocalDataResult>("clear_local_app_data", { confirmation });
}

export async function getAppSettings(): Promise<AppSettingsView> {
  return invoke<AppSettingsView>("get_app_settings");
}

export async function setAppSettings(settings: AppSettings): Promise<AppSettingsView> {
  return invoke<AppSettingsView>("set_app_settings", { settings });
}

export interface ProbeResult {
  ok: boolean;
  message: string;
  model_count?: number;
  profile_count?: number;
}

export async function probeGoogle(apiKey: string): Promise<ProbeResult> {
  return invoke<ProbeResult>("probe_google", { apiKey });
}

export async function probeVoicebox(baseUrl: string): Promise<ProbeResult> {
  return invoke<ProbeResult>("probe_voicebox", { baseUrl });
}

export async function probeMinimax(apiKey: string): Promise<ProbeResult> {
  return invoke<ProbeResult>("probe_minimax", { apiKey });
}

export interface ElevenLabsVoice { voice_id: string; name: string; category?: string | null; labels: Record<string, string>; preview_url?: string | null; }
export interface ElevenLabsModel { model_id: string; name: string; languages: unknown[]; can_do_text_to_speech: boolean; }
export async function probeElevenLabs(apiKey: string): Promise<ProbeResult> { return invoke<ProbeResult>("probe_elevenlabs", { apiKey }); }
export async function listElevenLabsVoices(): Promise<ElevenLabsVoice[]> { return invoke<ElevenLabsVoice[]>("list_elevenlabs_voices"); }
export async function listElevenLabsModels(): Promise<ElevenLabsModel[]> { return invoke<ElevenLabsModel[]>("list_elevenlabs_models"); }

export async function openQuickSetupWindow(): Promise<void> {
  return invoke("open_quick_setup_window");
}

export async function closeQuickSetupWindow(): Promise<void> {
  return invoke("close_quick_setup_window");
}

export async function testQuickHotkeyPreset(presetId: string): Promise<Generation> {
  return invoke<Generation>("test_quick_hotkey_preset", { presetId });
}

export async function listVoices(): Promise<string[]> {
  return invoke<string[]>("list_voices");
}

export async function listModels(): Promise<TtsModelInfo[]> {
  return invoke<TtsModelInfo[]>("list_models");
}

export interface VoiceBoxHealth {
  status: string;
  model_loaded: boolean;
  model_downloaded: boolean | null;
  model_size: string | null;
  gpu_available: boolean;
  gpu_type: string | null;
  vram_used_mb: number | null;
  backend_type: string | null;
  backend_variant: string | null;
  gpu_compatibility_warning: string | null;
}

export interface VoiceBoxProfile {
  id: string;
  name: string;
  description: string | null;
  language: string;
  default_engine: string | null;
  personality: string | null;
  generation_count: number;
  sample_count: number;
  voice_type?: string | null;
  avatar_path?: string | null;
  preset_engine?: string | null;
  preset_voice_id?: string | null;
  design_prompt?: string | null;
  created_at?: string | null;
  updated_at?: string | null;
}

export interface VoiceBoxProfileCreate {
  name: string;
  description?: string | null;
  language?: string | null;
  voice_type?: string | null;
  preset_engine?: string | null;
  preset_voice_id?: string | null;
  design_prompt?: string | null;
  default_engine?: string | null;
  personality?: string | null;
}

export interface VoiceBoxSample {
  id: string;
  profile_id: string;
  audio_path: string;
  reference_text: string;
}

export interface VoiceBoxHistoryItem {
  id: string;
  profile_id: string;
  profile_name: string | null;
  text: string;
  language: string;
  audio_path: string | null;
  duration: number | null;
  seed: number | null;
  instruct: string | null;
  engine: string | null;
  model_size: string | null;
  status: string;
  error: string | null;
  is_favorited: boolean | null;
  created_at: string | null;
}

export interface VoiceBoxHistoryList {
  items: VoiceBoxHistoryItem[];
  total: number;
}

export interface VoiceBoxHistoryQuery {
  profile_id?: string | null;
  search?: string | null;
  limit?: number | null;
  offset?: number | null;
}

export interface VoiceBoxAudioPayload {
  bytes_base64: string;
  format: string;
}

export interface VoiceboxServerStatus {
  mode: string;
  base_url: string;
  reachable: boolean;
  health_status?: string | null;
  bundled_spawn_ready: boolean;
  /** Dev: voicebox-backend/.venv ready */
  dev_venv_ready?: boolean;
  /** Dev: can run in-app install */
  dev_install_available?: boolean;
  installing?: boolean;
  message?: string | null;
}

export async function voiceboxServerStatus(): Promise<VoiceboxServerStatus> {
  return invoke<VoiceboxServerStatus>("voicebox_server_status");
}

export async function voiceboxServerStart(): Promise<VoiceboxServerStatus> {
  return invoke<VoiceboxServerStatus>("voicebox_server_start");
}

export async function voiceboxServerInstall(): Promise<VoiceboxServerStatus> {
  return invoke<VoiceboxServerStatus>("voicebox_server_install");
}

export async function voiceboxServerStop(): Promise<void> {
  return invoke("voicebox_server_stop");
}

export interface VoiceboxLogLine {
  line: string;
  stream: string;
  ts: string;
}

export async function voiceboxServerLogSnapshot(): Promise<VoiceboxLogLine[]> {
  return invoke<VoiceboxLogLine[]>("voicebox_server_log_snapshot");
}

export async function voiceboxServerLogClear(): Promise<void> {
  return invoke("voicebox_server_log_clear");
}

export async function voiceboxHealth(): Promise<VoiceBoxHealth> {
  return invoke<VoiceBoxHealth>("voicebox_health");
}

export async function listVoiceboxProfiles(): Promise<VoiceBoxProfile[]> {
  return invoke<VoiceBoxProfile[]>("list_voicebox_profiles");
}

export async function listVoiceboxModels(): Promise<TtsModelInfo[]> {
  return invoke<TtsModelInfo[]>("list_voicebox_models");
}

export interface VoiceBoxPlModelStatus {
  model_name: string;
  display_name: string;
  hub_model_id: string;
  engine: string;
  model_size: string | null;
  downloaded: boolean;
  downloading: boolean;
  loaded: boolean;
  size_mb: number | null;
  progress: number | null;
  bytes_current: number | null;
  bytes_total: number | null;
  filename: string | null;
}

export interface VoiceBoxModelProgressEvent {
  model_name: string;
  downloading: boolean;
  downloaded: boolean;
  loaded: boolean;
  progress: number | null;
  bytes_current: number | null;
  bytes_total: number | null;
  filename: string | null;
  error: string | null;
}

/** Backend model_name values for PL clone allowlist. */
export const VOICEBOX_PL_MODEL_NAMES = [
  "chatterbox-tts",
  "tada-1b",
  "tada-3b-ml",
] as const;

export type VoiceboxPlModelName = (typeof VOICEBOX_PL_MODEL_NAMES)[number];

export async function voiceboxListPlModelStatus(): Promise<VoiceBoxPlModelStatus[]> {
  return invoke<VoiceBoxPlModelStatus[]>("voicebox_list_pl_model_status");
}

export async function voiceboxDownloadModel(modelName: string): Promise<void> {
  return invoke("voicebox_download_model", { modelName });
}

export async function voiceboxCancelModelDownload(modelName: string): Promise<void> {
  return invoke("voicebox_cancel_model_download", { modelName });
}

export async function voiceboxUnloadModel(modelName: string): Promise<void> {
  return invoke("voicebox_unload_model", { modelName });
}

export async function voiceboxGetProfile(profileId: string): Promise<VoiceBoxProfile> {
  return invoke<VoiceBoxProfile>("voicebox_get_profile", { profileId });
}

export async function voiceboxCreateProfile(
  body: VoiceBoxProfileCreate,
): Promise<VoiceBoxProfile> {
  return invoke<VoiceBoxProfile>("voicebox_create_profile", { body });
}

export async function voiceboxUpdateProfile(
  profileId: string,
  body: VoiceBoxProfileCreate,
): Promise<VoiceBoxProfile> {
  return invoke<VoiceBoxProfile>("voicebox_update_profile", { profileId, body });
}

export async function voiceboxDeleteProfile(profileId: string): Promise<void> {
  return invoke("voicebox_delete_profile", { profileId });
}

export async function voiceboxListProfileSamples(profileId: string): Promise<VoiceBoxSample[]> {
  return invoke<VoiceBoxSample[]>("voicebox_list_profile_samples", { profileId });
}

export async function voiceboxAddProfileSample(
  profileId: string,
  filePath: string,
  referenceText: string,
): Promise<VoiceBoxSample> {
  return invoke<VoiceBoxSample>("voicebox_add_profile_sample", {
    profileId,
    filePath,
    referenceText,
  });
}

export async function voiceboxDeleteProfileSample(sampleId: string): Promise<void> {
  return invoke("voicebox_delete_profile_sample", { sampleId });
}

export async function voiceboxFetchSampleAudio(sampleId: string): Promise<VoiceBoxAudioPayload> {
  return invoke<VoiceBoxAudioPayload>("voicebox_fetch_sample_audio", { sampleId });
}

export async function voiceboxListHistory(
  query: VoiceBoxHistoryQuery,
): Promise<VoiceBoxHistoryList> {
  return invoke<VoiceBoxHistoryList>("voicebox_list_history", { query });
}

export async function voiceboxGetHistoryItem(generationId: string): Promise<VoiceBoxHistoryItem> {
  return invoke<VoiceBoxHistoryItem>("voicebox_get_history_item", { generationId });
}

export async function voiceboxDeleteHistoryItem(generationId: string): Promise<void> {
  return invoke("voicebox_delete_history_item", { generationId });
}

export async function voiceboxFetchHistoryAudio(
  generationId: string,
): Promise<VoiceBoxAudioPayload> {
  return invoke<VoiceBoxAudioPayload>("voicebox_fetch_history_audio", { generationId });
}

/** Pobiera awatar profilu z serwera Voice Box i zapisuje lokalnie (voices/voicebox/{id}.jpg). */
export async function syncVoiceboxProfileAvatar(profileId: string): Promise<boolean> {
  return invoke<boolean>("sync_voicebox_profile_avatar", { profileId });
}

/** Synchronizuje awatary wszystkich profili Voice Box, które mają avatar_path. */
export async function syncVoiceboxProfileAvatars(): Promise<number> {
  return invoke<number>("sync_voicebox_profile_avatars");
}

export interface MinimaxHealth {
  configured: boolean;
  ok: boolean;
  message: string;
}

export interface MinimaxModelInfo {
  id: string;
  display_name: string;
}

export interface MinimaxLanguageInfo {
  code: string;
  language_boost: string;
  display_name: string;
}

export interface MinimaxPresetVoice {
  voice_id: string;
  display_name: string;
  language: string;
}

export interface MinimaxClonedVoice {
  voice_id: string;
  name: string;
  created_at: number;
  /** Mnożnik głośności klonu (0–10), stosowany do presetowego minimax_vol. */
  output_vol?: number | null;
}

export interface MinimaxSyncVoicesResult {
  system_count: number;
  cloning_count: number;
  generation_count: number;
  synced_at: number;
}

export async function minimaxHealth(): Promise<MinimaxHealth> {
  return invoke<MinimaxHealth>("minimax_health");
}

export function listMinimaxModels(): Promise<MinimaxModelInfo[]> {
  return invoke<MinimaxModelInfo[]>("list_minimax_models");
}

export function listMinimaxLanguages(): Promise<MinimaxLanguageInfo[]> {
  return invoke<MinimaxLanguageInfo[]>("list_minimax_languages");
}

export function listMinimaxPresetVoices(): Promise<MinimaxPresetVoice[]> {
  return invoke<MinimaxPresetVoice[]>("list_minimax_preset_voices");
}

export async function listMinimaxClonedVoices(): Promise<MinimaxClonedVoice[]> {
  return invoke<MinimaxClonedVoice[]>("list_minimax_cloned_voices");
}

export async function setMinimaxClonedVoiceOutputVol(
  voiceId: string,
  outputVol: number,
): Promise<MinimaxClonedVoice> {
  return invoke<MinimaxClonedVoice>("set_minimax_cloned_voice_output_vol", {
    voiceId,
    outputVol,
  });
}

export async function syncMinimaxVoices(): Promise<MinimaxSyncVoicesResult> {
  return invoke<MinimaxSyncVoicesResult>("sync_minimax_voices");
}

export interface MinimaxCloneOptions {
  need_noise_reduction: boolean;
  need_volume_normalization: boolean;
  language?: string | null;
}

export interface MinimaxVoiceDesignResult {
  voice_id: string;
  trial_audio_bytes: number[];
}

export async function minimaxCloneVoice(params: {
  sourcePath: string;
  voiceId: string;
  name: string;
  model: string;
  previewText: string;
  promptPath?: string | null;
  promptText?: string | null;
  cloneOptions?: MinimaxCloneOptions | null;
}): Promise<MinimaxClonedVoice> {
  return invoke<MinimaxClonedVoice>("minimax_clone_voice", {
    sourcePath: params.sourcePath,
    voiceId: params.voiceId,
    name: params.name,
    model: params.model,
    previewText: params.previewText,
    promptPath: params.promptPath ?? null,
    promptText: params.promptText ?? null,
    cloneOptions: params.cloneOptions ?? null,
  });
}

export async function minimaxDesignVoice(params: {
  prompt: string;
  previewText: string;
  voiceId?: string | null;
}): Promise<MinimaxVoiceDesignResult> {
  return invoke<MinimaxVoiceDesignResult>("minimax_design_voice", {
    prompt: params.prompt,
    previewText: params.previewText,
    voiceId: params.voiceId ?? null,
  });
}

export async function minimaxDeleteVoice(
  voiceId: string,
  voiceType: "voice_cloning" | "voice_generation",
): Promise<void> {
  return invoke<void>("minimax_delete_voice", { voiceId, voiceType });
}

export async function minimaxUploadTextFile(filePath: string): Promise<number> {
  return invoke<number>("minimax_upload_text_file", { filePath });
}

export interface VoiceSampleInfo {
  voice: string;
  ready: boolean;
}

export async function listVoiceSamples(model: string): Promise<VoiceSampleInfo[]> {
  return invoke<VoiceSampleInfo[]>("list_voice_samples", { model });
}

export async function ensureVoiceSample(model: string, voice: string): Promise<string> {
  return invoke<string>("ensure_voice_sample", { model, voice });
}

export async function generateAllVoiceSamples(model: string): Promise<VoiceSampleInfo[]> {
  return invoke<VoiceSampleInfo[]>("generate_all_voice_samples", { model });
}

export async function getSessionId(): Promise<string> {
  return invoke<string>("get_session_id");
}

export async function getCursorIntegrationStatus(): Promise<CursorIntegrationStatus> {
  return invoke<CursorIntegrationStatus>("get_cursor_integration_status");
}

export async function getAppBuildInfo(): Promise<AppBuildInfo> {
  return invoke<AppBuildInfo>("get_app_build_info");
}

export async function checkForUpdates(force = false): Promise<UpdateCheckResult> {
  return invoke<UpdateCheckResult>("check_for_updates", { force });
}

export async function getMcpIntegrationStatus(): Promise<McpIntegrationStatus> {
  return invoke<McpIntegrationStatus>("get_mcp_integration_status");
}

export async function installCursorHooks(): Promise<CursorInstallReport> {
  return invoke<CursorInstallReport>("install_cursor_hooks");
}

export async function uninstallCursorHooks(
  removeScript: boolean,
  removeConfig: boolean,
): Promise<unknown> {
  return invoke("uninstall_cursor_hooks", {
    removeScript,
    removeConfig,
  });
}

export async function setCursorIntegration(cfg: CursorIntegration): Promise<CursorIntegration> {
  return invoke<CursorIntegration>("set_cursor_integration", { cfg });
}

export async function setCursorDnd(minutes: number): Promise<number | null> {
  return invoke<number | null>("set_cursor_dnd", { minutes });
}

export async function exportCursorHookConfig(): Promise<string> {
  return invoke<string>("export_cursor_hook_config");
}

export interface SkinListEntry {
  id: string;
  name: string;
  version: string;
  author: string;
  source: "builtin" | "custom";
  dir_path?: string;
}

export interface SkinManifestPayload {
  id: string;
  name: string;
  version: string;
  author: string;
  extends?: string;
  tokens?: Record<string, string>;
  css?: string;
  icons?: { filter?: string; variant?: string };
  registry?: {
    homepage?: string;
    update_url?: string;
    manifest_url?: string;
  };
}

export interface CustomSkinLoaded {
  manifest: SkinManifestPayload;
  dir_path: string;
  css_text?: string;
}

export async function listCustomSkins(): Promise<SkinListEntry[]> {
  return invoke<SkinListEntry[]>("list_custom_skins");
}

export async function readCustomSkin(skinId: string): Promise<CustomSkinLoaded> {
  return invoke<CustomSkinLoaded>("read_custom_skin", { skinId });
}

export async function installSkinArchive(
  archivePath: string,
  overwrite = false,
): Promise<string> {
  return invoke<string>("install_skin_archive", { archivePath, overwrite });
}

export async function exportSkin(skinId: string, destPath: string): Promise<void> {
  return invoke("export_skin", { skinId, destPath });
}

export async function openSkinsFolder(): Promise<void> {
  return invoke("open_skins_folder");
}

export async function pickSkinArchive(): Promise<string | null> {
  return invoke<string | null>("pick_skin_archive");
}

export async function pickSkinExportPath(skinId: string): Promise<string | null> {
  return invoke<string | null>("pick_skin_export_path", { skinId });
}

export async function exportVoiceProfilePack(
  profileId: string,
  destPath: string,
): Promise<void> {
  return invoke("export_voice_profile_pack", { profileId, destPath });
}

export async function importVoiceProfilePack(
  archivePath: string,
): Promise<TtsVoiceProfile> {
  return invoke<TtsVoiceProfile>("import_voice_profile_pack", { archivePath });
}

export async function importVoiceProfilePackFromUrl(url: string): Promise<TtsVoiceProfile> {
  return invoke<TtsVoiceProfile>("import_voice_profile_pack_from_url", { url });
}

export async function pickVoicePackArchive(): Promise<string | null> {
  return invoke<string | null>("pick_voice_pack_archive");
}

export async function pickVoicePackExportPath(packId: string): Promise<string | null> {
  return invoke<string | null>("pick_voice_pack_export_path", { packId });
}

export interface FastWorkExportResult {
  destDir: string;
  configPath: string;
  launcherPath?: string | null;
}

export async function exportFastWorkPortable(
  profileId: string,
  destParentDir: string,
  shortcut?: string | null,
): Promise<FastWorkExportResult> {
  return invoke<FastWorkExportResult>("export_fast_work_portable", {
    req: {
      profileId,
      destParentDir,
      shortcut: shortcut ?? null,
    },
  });
}

export async function pickFastWorkExportFolder(): Promise<string | null> {
  return invoke<string | null>("pick_fast_work_export_folder");
}

export type AvatarInfo = {
  exists: boolean;
  path: string | null;
};

export async function readImageFileBase64(path: string): Promise<string> {
  return invoke<string>("read_image_file_base64", { path });
}

export async function listSourceAvatars(): Promise<Record<string, string>> {
  return invoke<Record<string, string>>("list_source_avatars");
}

export async function getSourceAvatar(source: string): Promise<AvatarInfo> {
  return invoke<AvatarInfo>("get_source_avatar", { source });
}

export async function listOriginAvatars(): Promise<Record<string, string>> {
  return invoke<Record<string, string>>("list_origin_avatars");
}

export async function getOriginAvatar(originKind: string): Promise<AvatarInfo> {
  return invoke<AvatarInfo>("get_origin_avatar", { originKind });
}

export async function saveOriginAvatar(originKind: string, imageBase64: string): Promise<string> {
  return invoke<string>("save_origin_avatar", { originKind, imageBase64 });
}

export async function getVoiceAvatar(provider: string, voiceId: string): Promise<AvatarInfo> {
  return invoke<AvatarInfo>("get_voice_avatar", { provider, voiceId });
}

export async function saveSourceAvatar(source: string, imageBase64: string): Promise<string> {
  return invoke<string>("save_source_avatar", { source, imageBase64 });
}

export async function saveVoiceAvatar(
  provider: string,
  voiceId: string,
  imageBase64: string,
): Promise<string> {
  return invoke<string>("save_voice_avatar", { provider, voiceId, imageBase64 });
}

export async function deleteSourceAvatar(source: string): Promise<void> {
  return invoke("delete_source_avatar", { source });
}

export async function deleteVoiceAvatar(provider: string, voiceId: string): Promise<void> {
  return invoke("delete_voice_avatar", { provider, voiceId });
}

export async function pickAvatarImage(): Promise<string | null> {
  return invoke<string | null>("pick_avatar_image");
}

export async function openAvatarsFolder(): Promise<void> {
  return invoke("open_avatars_folder");
}

export async function getPlugins(): Promise<PluginManifest[]> {
  return invoke<PluginManifest[]>("get_plugins");
}

export async function installPlugin(id: string): Promise<PluginManifest[]> {
  return invoke<PluginManifest[]>("install_plugin", { id });
}

export async function uninstallPlugin(id: string): Promise<PluginManifest[]> {
  return invoke<PluginManifest[]>("uninstall_plugin", { id });
}

export async function setPluginEnabled(
  id: string,
  enabled: boolean,
): Promise<PluginManifest[]> {
  return invoke<PluginManifest[]>("set_plugin_enabled", { id, req: { enabled } });
}

export async function setSoundboardEnabled(
  enabled: boolean,
): Promise<SoundboardPublicView> {
  return invoke<SoundboardPublicView>("set_soundboard_enabled", { req: { enabled } });
}

export async function getSoundboard(): Promise<SoundboardPublicView> {
  return invoke<SoundboardPublicView>("get_soundboard");
}

export async function setSoundboardSlot(
  index: number,
  body: { generationId?: string; filePath?: string },
): Promise<SoundboardPublicView> {
  return invoke<SoundboardPublicView>("set_soundboard_slot", { index, req: body });
}

export async function updateSoundboardSlot(
  index: number,
  body: { label?: string; shortcut?: string; enabled?: boolean },
): Promise<SoundboardPublicView> {
  return invoke<SoundboardPublicView>("update_soundboard_slot", { index, req: body });
}

export async function clearSoundboardSlot(index: number): Promise<SoundboardPublicView> {
  return invoke<SoundboardPublicView>("clear_soundboard_slot", { index });
}

export async function playSoundboardSlot(index: number): Promise<void> {
  return invoke("play_soundboard_slot", { index });
}

export async function appRestart(): Promise<void> {
  await invoke("app_restart");
}

export async function appExit(): Promise<void> {
  return invoke("app_exit");
}

/** WebView2: allow enumerateDevices() to return speaker IDs. */
export async function prepareAudioDeviceEnumeration(): Promise<void> {
  await invoke("prepare_audio_device_enumeration");
}

export interface NativeAudioOutputDevice {
  id: string;
  label: string;
}

/** Windows WASAPI list when Chromium enumerateDevices returns no outputs. */
export async function listNativeAudioOutputDevices(): Promise<NativeAudioOutputDevice[]> {
  return invoke<NativeAudioOutputDevice[]>("list_native_audio_output_devices");
}

/** Local HTTP API (see src-tauri http_api.rs). Reliable for <audio> in the Tauri webview. */
export const LOCAL_API_BASE = "http://127.0.0.1:8765";

export function audioSrc(filePath: string): string {
  return convertFileSrc(filePath);
}

export function playbackAudioSrc(generationId: string): string {
  return `${LOCAL_API_BASE}/audio/${encodeURIComponent(generationId)}`;
}

export interface RoleplayProjectSummary {
  id: string;
  name: string;
  created_at: number;
  updated_at: number;
  status: string;
  segment_count: number;
}

export interface RoleplaySegment {
  id: string;
  project_id: string;
  order_index: number;
  text: string;
  voice_profile_id: string;
  color: string;
  generation_id?: string | null;
  status: string;
  retry_count?: number;
  error?: string | null;
}

export interface RoleplayProject {
  id: string;
  name: string;
  created_at: number;
  updated_at: number;
  doc_json: string;
  palette_json: string;
  timeline_json: string;
  status: string;
  segments: RoleplaySegment[];
}

export interface SaveRoleplayProjectReq {
  id: string;
  name: string;
  doc_json: string;
  palette_json: string;
  timeline_json: string;
  status: string;
  segments: Array<{
    id: string;
    order_index: number;
    text: string;
    voice_profile_id: string;
    color: string;
  }>;
}

export interface RoleplayQueueProgress {
  project_id: string;
  total: number;
  done: number;
  current_segment_id: string | null;
  paused: boolean;
}

export async function roleplayListProjects(): Promise<RoleplayProjectSummary[]> {
  return invoke("roleplay_list_projects");
}

export async function roleplayCreateProject(name: string): Promise<RoleplayProject> {
  return invoke("roleplay_create_project", { name });
}

export async function roleplayLoadProject(id: string): Promise<RoleplayProject> {
  return invoke("roleplay_load_project", { id });
}

export async function roleplaySaveProject(req: SaveRoleplayProjectReq): Promise<RoleplayProject> {
  return invoke("roleplay_save_project", { req });
}

export async function roleplayDeleteProject(id: string): Promise<void> {
  return invoke("roleplay_delete_project", { id });
}

export async function roleplayRebuildTimeline(projectId: string): Promise<RoleplayProject> {
  return invoke("roleplay_rebuild_timeline", { projectId });
}

export async function roleplayUpdateTimeline(projectId: string, timelineJson: string): Promise<void> {
  return invoke("roleplay_update_timeline", { projectId, timelineJson });
}

export async function roleplayStartQueue(projectId: string): Promise<RoleplayQueueProgress> {
  return invoke("roleplay_start_queue", { projectId });
}

export async function roleplayPauseQueue(projectId: string): Promise<void> {
  return invoke("roleplay_pause_queue", { projectId });
}

export async function roleplayResumeQueue(projectId: string): Promise<void> {
  return invoke("roleplay_resume_queue", { projectId });
}

export async function roleplayCancelQueue(projectId: string): Promise<void> {
  return invoke("roleplay_cancel_queue", { projectId });
}

export async function roleplayGetQueueProgress(projectId: string): Promise<RoleplayQueueProgress> {
  return invoke("roleplay_get_queue_progress", { projectId });
}

export async function roleplayRegenerateSegment(
  projectId: string,
  segmentId: string,
): Promise<void> {
  return invoke("roleplay_regenerate_segment", { projectId, segmentId });
}

export async function roleplayDeleteClip(
  projectId: string,
  clipId: string,
): Promise<RoleplayProject> {
  return invoke("roleplay_delete_clip", { projectId, clipId });
}

export async function roleplayImportAudio(projectId: string, sourcePath: string): Promise<string> {
  return invoke("roleplay_import_audio", { projectId, sourcePath });
}

export async function roleplayWriteMixWav(projectId: string, wavBase64: string): Promise<string> {
  return invoke("roleplay_write_mix_wav", { projectId, wavBase64 });
}

export async function roleplayExportMix(
  wavPath: string,
  destPath: string,
  format: string,
): Promise<string> {
  return invoke("roleplay_export_mix", { wavPath, destPath, format });
}

export async function roleplayExportMp4(
  projectId: string,
  wavPath: string,
  destPath: string,
  templateId?: string | null,
): Promise<string> {
  return invoke("roleplay_export_mp4", {
    projectId,
    wavPath,
    destPath,
    templateId: templateId ?? null,
  });
}

// === chat-window (2026-06-06) ===
import type {
  AddMessageReq,
  ChatMessage,
  ChatSession,
} from "../chat/types";

export async function chatCreateSession(
  source: string,
  title?: string,
): Promise<ChatSession> {
  return invoke<ChatSession>("chat_create_session", { source, title });
}

export async function chatListSessions(
  source?: string,
  savedOnly = false,
): Promise<ChatSession[]> {
  return invoke<ChatSession[]>("chat_list_sessions", { source, savedOnly });
}

export async function chatGetSession(id: string): Promise<ChatSession | null> {
  return invoke<ChatSession | null>("chat_get_session", { id });
}

export async function chatUpdateSession(
  id: string,
  title?: string | null,
  isSaved?: boolean,
): Promise<void> {
  return invoke<void>("chat_update_session", { id, title, isSaved });
}

export async function chatDeleteSession(id: string): Promise<void> {
  return invoke<void>("chat_delete_session", { id });
}

export async function chatListMessages(sessionId: string): Promise<ChatMessage[]> {
  return invoke<ChatMessage[]>("chat_list_messages", { sessionId });
}

export async function chatAddMessage(
  sessionId: string,
  req: AddMessageReq,
): Promise<ChatMessage> {
  return invoke<ChatMessage>("chat_add_message", { sessionId, ...req });
}

/** Returns the generation_id (audio file pointer) for a chat message. */
export async function chatReplayMessage(messageId: string): Promise<string> {
  return invoke<string>("chat_replay_message", { messageId });
}

export async function chatListRecentSources(): Promise<[string, number][]> {
  return invoke<[string, number][]>("chat_list_recent_sources");
}

// ===========================================================================
// Avatar MP4 layer (animated_avatar cover)
// ===========================================================================

export interface AvatarSplitResult {
  topPath: string;
  bottomPath: string;
  mouthYPixel: number;
  width: number;
  height: number;
}

export interface AvatarRenderProgress {
  phase: string;
  percent: number;
  message: string;
}

export interface CoverMouthPhysicsJson {
  reaction_time_ms: number;
  bounce_amplitude_px: number;
  rotation_deg: number;
  rotation_damping: number;
  gravity_y: number;
  mass: number;
  pivot_y_ratio: number;
  rng_seed?: number;
}

export async function previewAvatarSplit(
  provider: string,
  voiceId: string,
  mouthYRatio: number,
): Promise<AvatarSplitResult> {
  return invoke<AvatarSplitResult>("preview_avatar_split", {
    provider,
    voiceId,
    mouthYRatio,
  });
}

export async function setVoiceAvatarMouth(
  voiceId: string,
  provider: string,
  mouthYRatio: number,
): Promise<void> {
  return invoke<void>("set_voice_avatar_mouth", {
    voiceId,
    provider,
    mouthYRatio,
  });
}

/**
 * Render an MP4 with an animated avatar cover for the given generation.
 * The function subscribes to `mp4-avatar-render-progress` events for live
 * progress updates, then resolves with the absolute path to the produced MP4.
 */
export async function renderAvatarMp4(
  id: string,
  options: {
    mouthYRatio?: number | null;
    physicsJson?: string | null;
    subtitleMode?: "hard-burn" | "soft-subs" | "no-subs" | null;
    background?: string | null;
    onProgress?: (p: AvatarRenderProgress) => void;
  } = {},
): Promise<string> {
  const { Channel } = await import("@tauri-apps/api/core");
  let channel: InstanceType<typeof Channel<AvatarRenderProgress>> | null = null;
  if (options.onProgress) {
    const onProgress = options.onProgress;
    channel = new Channel<AvatarRenderProgress>();
    channel.onmessage = onProgress;
  }
  return invoke<string>("render_avatar_mp4", {
    id,
    mouthYRatio: options.mouthYRatio ?? null,
    physicsJson: options.physicsJson ?? null,
    subtitleMode: options.subtitleMode ?? null,
    background: options.background ?? null,
    progress: channel,
  });
}
