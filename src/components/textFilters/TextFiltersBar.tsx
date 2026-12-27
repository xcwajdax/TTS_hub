import { useEffect, useState } from "react";
import type { SaveMode } from "../../appSettings";
import type { SettingsState } from "../Settings";
import { voiceboxModelsForPicker } from "../../lib/voiceboxProfile";
import type { IconSlug } from "../../lib/icons";
import type { TtsModelInfo } from "../../ttsModels";
import Icon from "../Icon";
import ActiveVoiceProfileHero from "../ActiveVoiceProfileHero";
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
  ttsSettings: SettingsState;
  activeVoiceProfileId: string | null;
  saveMode: SaveMode;
  saveFormat: string;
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
  ttsSettings,
  activeVoiceProfileId,
  saveMode,
  saveFormat,
  onOpenSettings,
  onSaveModeToggle,
  voiceboxModels = [],
  onVoiceboxModelChange,
  onSubtitleGranularityChange,
}: Props) {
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

  const voiceboxModelOptions =
    ttsSettings.provider === "voicebox"
      ? voiceboxModelsForPicker(voiceboxModels, ttsSettings.model)
      : [];

  const autosaveOn = saveMode === "auto";

  return (
      <div className="text-filters-bar px-0 text-xs">
        <ActiveVoiceProfileHero
          ttsSettings={ttsSettings}
          activeVoiceProfileId={activeVoiceProfileId}
          onOpenSettings={onOpenSettings}
        >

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

        {/* === subtitle granularity dropdown (2026-09-09) === */}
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
        </ActiveVoiceProfileHero>
      </div>
  );
}
