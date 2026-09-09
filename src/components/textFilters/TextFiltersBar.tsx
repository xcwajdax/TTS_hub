import { useEffect, useState } from "react";
import type { SaveMode, TextFilterPreset, TextFiltersSettings } from "../../appSettings";
import type { SettingsState } from "../Settings";
import { PLAYBACK_PREVIEW_LABELS } from "../../lib/activeVoiceContext";
import { resolvePlaybackPreviewMode } from "../../lib/playbackPreviewRegistry";
import { voiceboxModelsForPicker } from "../../lib/voiceboxProfile";
import type { IconSlug } from "../../lib/icons";
import type { TtsModelInfo } from "../../ttsModels";
import Icon from "../Icon";
import ActiveVoiceProfileHero from "../ActiveVoiceProfileHero";
import CustomFiltersModal from "./CustomFiltersModal";
import type { SettingsTabId } from "../settings/settingsTabs";

export type SettingsTab = SettingsTabId;

// === subtitle granularity (2026-09-09) — local persistence ===
// Stored in localStorage rather than SettingsState to avoid rippling through
// the 8+ conversion helpers (settingsStateToCursor, presetToSettingsState
// etc.). The default "word" matches the worker-side Rust default.
export type SubtitleGranularity = "word" | "phoneme" | "off";
const SUBTITLE_GRANULARITY_STORAGE_KEY = "tts-hub.composer.subtitleGranularity";
const SUBTITLE_GRANULARITY_LABELS: Record<SubtitleGranularity, string> = {
  word: "Słowa",
  phoneme: "Sylaby",
  off: "Bez napisów",
};
const SUBTITLE_GRANULARITY_TITLES: Record<SubtitleGranularity, string> = {
  word:
    "Per-słowo: MiniMax per-fonem scalany w całe słowa. Najlepsze do ogólnego odsłuchu i napisów w Modalu Czasy słów.",
  phoneme:
    "Per-sylaba: każdy fonem z MiniMax jako osobny cue. Dobre dla karaoke (\\kf złote wypełnienie).",
  off:
    "Bez napisów: plik SRT nie jest zapisywany (JSON nadal tak). Najszybsze TTFB audio.",
};
const SUBTITLE_GRANULARITIES: SubtitleGranularity[] = ["word", "phoneme", "off"];

function loadSubtitleGranularity(): SubtitleGranularity {
  try {
    const raw = localStorage.getItem(SUBTITLE_GRANULARITY_STORAGE_KEY);
    if (raw && (SUBTITLE_GRANULARITIES as string[]).includes(raw)) {
      return raw as SubtitleGranularity;
    }
  } catch {
    /* localStorage may be unavailable in some embed contexts */
  }
  return "word";
}

function saveSubtitleGranularity(value: SubtitleGranularity) {
  try {
    localStorage.setItem(SUBTITLE_GRANULARITY_STORAGE_KEY, value);
  } catch {
    /* ignore */
  }
}

interface Props {
  settings: TextFiltersSettings;
  activePreset: TextFilterPreset;
  ttsSettings: SettingsState;
  activeVoiceProfileId: string | null;
  saveMode: SaveMode;
  saveFormat: string;
  onSettingsChange: (next: TextFiltersSettings) => void;
  onPresetUpdate: (preset: TextFilterPreset) => void;
  onOpenSettings: (tab: SettingsTab) => void;
  onSaveModeToggle: () => void;
  voiceboxModels?: TtsModelInfo[];
  onVoiceboxModelChange?: (modelId: string) => void;
  /**
   * Fired whenever the user picks a different subtitle granularity in the
   * text-filters-bar dropdown. MainPanel passes this value through to every
   * `POST /generate` body. See `subtitle_granularity` in commands.rs.
   */
  onSubtitleGranularityChange?: (value: SubtitleGranularity) => void;
}

const TOOLBAR_BTN =
  "inline-flex items-center justify-center min-w-[22px] h-6 px-0.5 text-ink hover:bg-panel2 disabled:opacity-40 disabled:cursor-not-allowed shrink-0";

function BarBtn({
  title,
  onClick,
  icon,
  disabled,
  active,
  className = "",
}: {
  title: string;
  onClick?: () => void;
  icon?: IconSlug;
  disabled?: boolean;
  active?: boolean;
  className?: string;
}) {
  return (
    <button
      type="button"
      className={`${TOOLBAR_BTN} ${active ? "text-accent2" : ""} ${className}`.trim()}
      title={title}
      aria-label={title}
      onClick={onClick}
      disabled={disabled}
    >
      {icon ? <Icon name={icon} size={14} /> : null}
    </button>
  );
}

export default function TextFiltersBar({
  settings,
  activePreset,
  ttsSettings,
  activeVoiceProfileId,
  saveMode,
  saveFormat,
  onSettingsChange,
  onPresetUpdate,
  onOpenSettings,
  onSaveModeToggle,
  voiceboxModels = [],
  onVoiceboxModelChange,
  onSubtitleGranularityChange,
}: Props) {
  const [rulesOpen, setRulesOpen] = useState(false);

  // === subtitle granularity (2026-09-09) — local state, synced upward ===
  // Initial value comes from localStorage so the choice persists across
  // composer reloads. Updates fire `onSubtitleGranularityChange` so MainPanel
  // can attach the value to every `POST /generate` body.
  const [subtitleGranularity, setSubtitleGranularityState] =
    useState<SubtitleGranularity>(loadSubtitleGranularity);
  const setSubtitleGranularity = (value: SubtitleGranularity) => {
    setSubtitleGranularityState(value);
    saveSubtitleGranularity(value);
  };
  useEffect(() => {
      onSubtitleGranularityChange?.(subtitleGranularity);
    }, [subtitleGranularity, onSubtitleGranularityChange]);

  const filterPreviewLabel =
    PLAYBACK_PREVIEW_LABELS[resolvePlaybackPreviewMode(activePreset)];

  const voiceboxModelOptions =
    ttsSettings.provider === "voicebox"
      ? voiceboxModelsForPicker(voiceboxModels, ttsSettings.model)
      : [];

  const selectPreset = (id: string) => {
    onSettingsChange({ ...settings, active_preset_id: id });
  };

  const updatePresetInSettings = (preset: TextFilterPreset) => {
    onPresetUpdate(preset);
    onSettingsChange({
      ...settings,
      presets: settings.presets.map((p) => (p.id === preset.id ? preset : p)),
    });
  };

  const autosaveOn = saveMode === "auto";

  return (
    <>
      <div className="text-filters-bar flex flex-nowrap items-center gap-x-2 px-0 text-xs overflow-x-auto scrollbar-thin">
        <ActiveVoiceProfileHero
          ttsSettings={ttsSettings}
          activeVoiceProfileId={activeVoiceProfileId}
          activePreset={activePreset}
          onOpenSettings={onOpenSettings}
        />

        {ttsSettings.provider === "voicebox" ? (
          <label className="inline-flex items-center gap-1 text-muted shrink-0">
            <span className="hidden md:inline">Model</span>
            <select
              className="toolbar-select toolbar-select--model"
              value={ttsSettings.model}
              onChange={(e) => onVoiceboxModelChange?.(e.target.value)}
              disabled={!onVoiceboxModelChange || voiceboxModelOptions.length === 0}
              title="Model TTS używany przy generacji tym profilem Voice Box"
            >
              {voiceboxModelOptions.map((m) => (
                <option key={m.id} value={m.id}>
                  {m.display_name}
                </option>
              ))}
            </select>
          </label>
        ) : null}

        <label className="inline-flex items-center gap-1 text-muted shrink-0">
          <span className="hidden md:inline">Filtr</span>
          <select
            className="toolbar-select"
            value={activePreset.id}
            onChange={(e) => selectPreset(e.target.value)}
          >
            {settings.presets.map((p) => (
              <option key={p.id} value={p.id}>
                {p.name}
              </option>
            ))}
          </select>
          <span
            className="active-voice-context-chip shrink-0 hidden sm:inline-flex"
            title={`Tryb podglądu odtwarzania: ${filterPreviewLabel}`}
          >
            {filterPreviewLabel}
          </span>
        </label>

        {/* === subtitle granularity dropdown (2026-09-09) === */}
        {/* Sits next to the existing "Filtr" select and the "Reguły" button
            so the user sees it as part of the per-generation controls rather
            than buried in settings. The label text is shown on >= md screens
            to keep the bar tight on narrow viewports. */}
        <label
          className="inline-flex items-center gap-1 text-muted shrink-0"
          title={SUBTITLE_GRANULARITY_TITLES[subtitleGranularity]}
        >
          <span className="hidden md:inline">Napisy</span>
          <select
            className="toolbar-select"
            value={subtitleGranularity}
            onChange={(e) =>
              setSubtitleGranularity(e.target.value as SubtitleGranularity)
            }
          >
            {SUBTITLE_GRANULARITIES.map((g) => (
              <option key={g} value={g}>
                {SUBTITLE_GRANULARITY_LABELS[g]}
              </option>
            ))}
          </select>
        </label>

        <button
          type="button"
          className="text-xs text-muted hover:text-ink shrink-0 whitespace-nowrap"
          onClick={() => setRulesOpen(true)}
          title="Reguły filtrów tekstu"
        >
          Reguły{activePreset.custom.length > 0 ? ` (${activePreset.custom.length})` : ""}
        </button>

        <span className="w-px h-4 bg-border/60 shrink-0 mx-0.5" aria-hidden />

        <BarBtn
          title="Folder archiwum — ustawienia ścieżek"
          icon="folder"
          onClick={() => onOpenSettings("organization")}
        />
        <BarBtn
          title={
            autosaveOn
              ? "Autozapis włączony — kliknij, aby wyłączyć"
              : "Autozapis wyłączony — kliknij, aby włączyć"
          }
          icon="save"
          active={autosaveOn}
          onClick={onSaveModeToggle}
        />
        <button
          type="button"
          className="inline-flex items-center gap-0.5 text-[10px] uppercase font-mono text-muted hover:text-ink shrink-0"
          title="Format zapisu — ustawienia ogólne"
          onClick={() => onOpenSettings("general")}
        >
          {saveFormat}
          <Icon name="chevron-down" size={10} className="opacity-60" />
        </button>
      </div>

      <CustomFiltersModal
        open={rulesOpen}
        preset={activePreset}
        onClose={() => setRulesOpen(false)}
        onChange={updatePresetInSettings}
      />
    </>
  );
}
