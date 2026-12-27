import { useEffect, useMemo, useState } from "react";

import {

  getAppSettings,

  listMinimaxClonedVoices,

  listMinimaxLanguages,

  listMinimaxModels,

  listMinimaxPresetVoices,

  listModels,

  minimaxHealth,

  syncMinimaxVoices,

  type MinimaxClonedVoice,

  type MinimaxHealth,

  type MinimaxLanguageInfo,

  type MinimaxModelInfo,

  type MinimaxPresetVoice,

  type VoiceBoxHealth,

  type VoiceBoxProfile,

  type ProviderUsage,

  getProviderUsage,
  listElevenLabsModels,
  listElevenLabsVoices,
  type ElevenLabsModel,
  type ElevenLabsVoice,

} from "../api/tauri";

import { DEFAULT_MINIMAX_LANGUAGE } from "../appSettings";

import {

  effectiveMinimaxEnabledLanguages,

  filterMinimaxPresetsByLanguage,

  minimaxLanguageLabel,

  pickMinimaxVoiceForLanguage,

} from "../lib/minimaxLanguages";

import { DEFAULT_TTS_MODEL, FALLBACK_TTS_MODELS, type TtsModelInfo } from "../ttsModels";

import type { TtsProvider } from "../types";

import type { SettingsState } from "./Settings";
import { voiceboxModelForProfile } from "../lib/voiceboxProfile";

import MinimaxCloneVolumeControl from "./MinimaxCloneVolumeControl";
import MinimaxAdvancedOptions from "./MinimaxAdvancedOptions";
import { defaultMinimaxSynthesisOptions } from "../lib/minimaxOptions";
import { defaultElevenLabsSynthesisOptions } from "../lib/elevenlabsOptions";

import VoiceSamples from "./VoiceSamples";



const FALLBACK_VOICEBOX_MODELS: TtsModelInfo[] = [
  { id: "voicebox:chatterbox", display_name: "Voice Box Chatterbox" },
  { id: "voicebox:tada-1b", display_name: "Voice Box TADA 1B" },
  { id: "voicebox:tada-3b-ml", display_name: "Voice Box TADA 3B" },
];

const DEFAULT_MINIMAX_MODEL = "minimax:speech-2.8-hd";



interface Props {

  state: SettingsState;

  voices: string[];

  voiceboxProfiles: VoiceBoxProfile[];

  voiceboxModels: TtsModelInfo[];

  voiceboxHealth: VoiceBoxHealth | null;

  onChange: (s: SettingsState) => void;

  onError?: (message: string) => void;

  compact?: boolean;

}



export default function TtsPresetFields({

  state,

  voices,

  voiceboxProfiles,

  voiceboxModels,

  voiceboxHealth: _voiceboxHealth,

  onChange,

  onError,

  compact = false,

}: Props) {

  const [models, setModels] = useState<TtsModelInfo[]>(FALLBACK_TTS_MODELS);

  const [minimaxModels, setMinimaxModels] = useState<MinimaxModelInfo[]>([]);

  const [minimaxPresets, setMinimaxPresets] = useState<MinimaxPresetVoice[]>([]);

  const [minimaxCloned, setMinimaxCloned] = useState<MinimaxClonedVoice[]>([]);

  const [minimaxLanguages, setMinimaxLanguages] = useState<MinimaxLanguageInfo[]>([]);

  const [minimaxEnabledLangs, setMinimaxEnabledLangs] = useState<string[]>([DEFAULT_MINIMAX_LANGUAGE]);

  const [minimaxStatus, setMinimaxStatus] = useState<MinimaxHealth | null>(null);

  const [minimaxSyncedAt, setMinimaxSyncedAt] = useState<number | null>(null);

  const [syncingVoices, setSyncingVoices] = useState(false);
  const [elevenLabsModels, setElevenLabsModels] = useState<ElevenLabsModel[]>([]);
  const [elevenLabsVoices, setElevenLabsVoices] = useState<ElevenLabsVoice[]>([]);



  useEffect(() => {

    listModels()

      .then((apiModels) => {

        if (apiModels.length === 0) return;

        setModels(apiModels);

      })

      .catch(() => setModels(FALLBACK_TTS_MODELS));

  }, []);

  useEffect(() => {
    if (state.provider !== "elevenlabs") return;
    listElevenLabsModels().then(setElevenLabsModels).catch(() => setElevenLabsModels([]));
    listElevenLabsVoices().then(setElevenLabsVoices).catch(() => setElevenLabsVoices([]));
  }, [state.provider]);

  useEffect(() => {
    if (state.provider !== "elevenlabs") return;
    const voice = elevenLabsVoices[0]?.voice_id;
    const model = elevenLabsModels[0]?.model_id;
    if (voice && !elevenLabsVoices.some((v) => v.voice_id === state.voice)) onChange({ ...state, voice });
    else if (model && !elevenLabsModels.some((m) => m.model_id === state.model)) onChange({ ...state, model });
  }, [state.provider, state.voice, state.model, elevenLabsVoices, elevenLabsModels]);

  useEffect(() => {

    if (state.provider !== "minimax") return;

    listMinimaxModels().then(setMinimaxModels).catch(() => setMinimaxModels([]));

    listMinimaxPresetVoices().then(setMinimaxPresets).catch(() => setMinimaxPresets([]));

    listMinimaxClonedVoices().then(setMinimaxCloned).catch(() => setMinimaxCloned([]));

    listMinimaxLanguages().then(setMinimaxLanguages).catch(() => setMinimaxLanguages([]));

    getAppSettings()

      .then((view) => {

        setMinimaxEnabledLangs(

          effectiveMinimaxEnabledLanguages(view.minimax_enabled_languages),

        );

        setMinimaxSyncedAt(view.minimax_voices_synced_at ?? null);

      })

      .catch(() => {

        setMinimaxEnabledLangs([DEFAULT_MINIMAX_LANGUAGE]);

        setMinimaxSyncedAt(null);

      });

    minimaxHealth().then(setMinimaxStatus).catch(() => setMinimaxStatus(null));

  }, [state.provider]);



  const minimaxLangOptions = useMemo(() => {

    const enabled = new Set(minimaxEnabledLangs);

    return minimaxLanguages.filter((l) => enabled.has(l.code));

  }, [minimaxLanguages, minimaxEnabledLangs]);



  const clonedVoiceIds = useMemo(

    () => new Set(minimaxCloned.map((v) => v.voice_id)),

    [minimaxCloned],

  );



  const minimaxPresetsForLang = useMemo(

    () => filterMinimaxPresetsByLanguage(minimaxPresets, state.language || DEFAULT_MINIMAX_LANGUAGE),

    [minimaxPresets, state.language],

  );



  useEffect(() => {

    if (state.provider !== "minimax") return;

    const validVoiceIds = new Set([

      ...minimaxPresets.map((v) => v.voice_id),

      ...minimaxCloned.map((v) => v.voice_id),

    ]);

    if (validVoiceIds.size === 0) return;

    const nextVoice = pickMinimaxVoiceForLanguage(

      minimaxPresets,

      state.language || DEFAULT_MINIMAX_LANGUAGE,

      state.voice,

      clonedVoiceIds,

    );

    if (nextVoice !== state.voice) {

      onChange({ ...state, voice: nextVoice });

    }

  }, [

    state.provider,

    minimaxPresets,

    minimaxCloned,

    state.language,

    state.voice,

    clonedVoiceIds,

    state,

    onChange,

  ]);



  const update = <K extends keyof SettingsState>(k: K, v: SettingsState[K]) =>

    onChange({ ...state, [k]: v });



  const updateMinimaxLanguage = (languageCode: string) => {

    const voice = pickMinimaxVoiceForLanguage(

      minimaxPresets,

      languageCode,

      state.voice,

      clonedVoiceIds,

    );

    onChange({ ...state, language: languageCode, voice });

  };



  const minimaxModelOptions: TtsModelInfo[] = useMemo(

    () =>

      minimaxModels.map((m) => ({

        id: `minimax:${m.id}`,

        display_name: m.display_name,

      })),

    [minimaxModels],

  );



  const activeModels =

    state.provider === "voicebox"

      ? voiceboxModels.length > 0

        ? voiceboxModels

        : FALLBACK_VOICEBOX_MODELS

      : state.provider === "minimax"

        ? minimaxModelOptions.length > 0

          ? minimaxModelOptions

          : [{ id: DEFAULT_MINIMAX_MODEL, display_name: "Speech 2.8 HD" }]

        : state.provider === "elevenlabs"
          ? elevenLabsModels.length
            ? elevenLabsModels.map((m) => ({ id: m.model_id, display_name: m.name }))
            : [
                { id: "eleven_v4", display_name: "Eleven v4" },
                { id: "eleven_v4_turbo", display_name: "Eleven v4 Turbo" },
                { id: "eleven_multilingual_v2", display_name: "Eleven Multilingual v2" },
                { id: "eleven_flash_v2_5", display_name: "Eleven Flash v2.5" },
              ]
          : models;



  const switchProvider = (provider: TtsProvider) => {

    if (provider === state.provider) return;

    if (provider === "voicebox") {

      const profile = voiceboxProfiles[0];

      const model = voiceboxModelForProfile(
        profile,
        (voiceboxModels[0] ?? FALLBACK_VOICEBOX_MODELS[0]).id,
        voiceboxModels.length > 0 ? voiceboxModels : FALLBACK_VOICEBOX_MODELS,
      );

      onChange({

        ...state,

        provider,

        model,

        voice: profile?.name ?? state.voice,

        voiceboxProfileId: profile?.id ?? state.voiceboxProfileId,

        language: profile?.language ?? state.language,

      });

      return;

    }

    if (provider === "minimax") {

      const model = minimaxModelOptions[0]?.id ?? DEFAULT_MINIMAX_MODEL;

      const lang = minimaxLangOptions[0]?.code ?? DEFAULT_MINIMAX_LANGUAGE;

      const voice = pickMinimaxVoiceForLanguage(

        minimaxPresets,

        lang,

        state.voice,

        clonedVoiceIds,

      );

      onChange({

        ...state,

        provider,

        model,

        language: lang,

        voice,

      });

      return;

    }

    if (provider === "paradee") {
      onChange({ ...state, provider, model: "paradee:1.2", voice: "bf_isabella", multiSpeaker: false });
      return;
    }

    if (provider === "elevenlabs") {
      onChange({
        ...state,
        provider,
        model: elevenLabsModels[0]?.model_id ?? "eleven_multilingual_v2",
        voice: elevenLabsVoices[0]?.voice_id ?? "",
        multiSpeaker: false,
      });
      return;
    }

    onChange({

      ...state,

      provider,

      model: models.find((m) => m.id === DEFAULT_TTS_MODEL)?.id ?? DEFAULT_TTS_MODEL,

      voice: voices.includes(state.voice) ? state.voice : "Kore",

    });

  };



  const updateVoiceboxProfile = (profileId: string) => {

    const profile = voiceboxProfiles.find((p) => p.id === profileId);

    const models =
      voiceboxModels.length > 0 ? voiceboxModels : FALLBACK_VOICEBOX_MODELS;

    onChange({

      ...state,

      voiceboxProfileId: profileId,

      voice: profile?.name ?? profileId,

      language: profile?.language ?? state.language,

      model: voiceboxModelForProfile(profile, state.model, models),

    });

  };



  const minimaxPresetsForPicker = minimaxSyncedAt ? minimaxPresets : minimaxPresetsForLang;

  const minimaxVoiceOptions = [

    ...minimaxPresetsForPicker.map((v) => ({ id: v.voice_id, label: v.display_name })),

    ...minimaxCloned.map((v) => ({ id: v.voice_id, label: `${v.name} (klon)` })),

  ];

  const elevenLabsOptionKeys: Array<"stability" | "similarity_boost" | "style" | "speed"> =
    state.model.startsWith("eleven_v4")
      ? ["stability", "similarity_boost"]
      : ["stability", "similarity_boost", "style", "speed"];



  const gridClass = compact

    ? "grid grid-cols-1 sm:grid-cols-2 gap-3"

    : "grid grid-cols-2 md:grid-cols-4 gap-3";



  return (

    <div className={`${gridClass} text-xs`}>

      <label className="flex flex-col gap-1 text-muted">

        Provider

        <select className="field" value={state.provider} onChange={(e) => switchProvider(e.target.value as TtsProvider)}>

          <option value="google">Google Gemini</option>

          <option value="voicebox">Voice Box</option>

          <option value="minimax">Minimax Portal</option>
          <option value="elevenlabs">ElevenLabs</option>

        </select>

        <ProviderUsageBadge provider={state.provider} />

      </label>



      <label className="flex flex-col gap-1 text-muted sm:col-span-1">

        Model TTS

        <select className="field" value={state.model} onChange={(e) => update("model", e.target.value)}>

          {activeModels.map((m) => (

            <option key={m.id} value={m.id}>

              {m.display_name}

            </option>

          ))}

        </select>

      </label>



      {state.provider === "minimax" && (

        <label className="flex flex-col gap-1 text-muted">

          Język

          <select

            className="field"

            value={state.language || DEFAULT_MINIMAX_LANGUAGE}

            onChange={(e) => updateMinimaxLanguage(e.target.value)}

          >

            {minimaxLangOptions.map((l) => (

              <option key={l.code} value={l.code}>

                {l.display_name}

              </option>

            ))}

          </select>

        </label>

      )}



      <label className="flex flex-col gap-1 text-muted sm:col-span-2">

        {state.provider === "voicebox" ? "Profil" : state.provider === "minimax" ? "Głos" : "Głos"}

        {state.provider === "voicebox" ? (

          <select className="field" value={state.voiceboxProfileId} onChange={(e) => updateVoiceboxProfile(e.target.value)}>

            {voiceboxProfiles.map((p) => (

              <option key={p.id} value={p.id}>

                {p.name} · {p.language}

              </option>

            ))}

          </select>

        ) : state.provider === "paradee" ? (

          <select className="field" value={state.voice} onChange={(e) => update("voice", e.target.value)}>
            <option value="bf_isabella">Isabella · kobieta · UK</option>
            <option value="af_heart">Heart · kobieta · USA</option>
            <option value="am_puck">Puck · mężczyzna · USA</option>
            <option value="bm_fable">Fable · mężczyzna · UK</option>
          </select>

        ) : state.provider === "minimax" ? (

          <select className="field" value={state.voice} onChange={(e) => update("voice", e.target.value)}>

            {minimaxVoiceOptions.map((v) => (

              <option key={v.id} value={v.id}>

                {v.label}

              </option>

            ))}

          </select>

        ) : state.provider === "elevenlabs" ? (
          elevenLabsVoices.length === 0 ? (
            <input className="field font-mono" value={state.voice} onChange={(e) => update("voice", e.target.value)} placeholder="ElevenLabs voice_id" />
          ) : (
            <select className="field" value={state.voice} onChange={(e) => update("voice", e.target.value)}>
              {elevenLabsVoices.map((v) => <option key={v.voice_id} value={v.voice_id}>{v.name} · {v.voice_id}</option>)}
            </select>
          )
        ) : (

          <VoiceSamples

            model={state.model}

            selectedVoice={state.voice}

            onSelectVoice={(voice) => update("voice", voice)}

            onError={onError ?? (() => undefined)}

            disabled={false}

          />

        )}

      </label>


      {state.provider === "elevenlabs" && (
        <div className="flex flex-col gap-3 text-muted sm:col-span-2">
          {elevenLabsOptionKeys.map((key) => {
            const ranges = { stability: [0, 1, 0.01], similarity_boost: [0, 1, 0.01], style: [0, 1, 0.01], speed: [0.7, 1.2, 0.01] } as const;
            const labels = { stability: "Stabilność", similarity_boost: "Podobieństwo", style: "Styl", speed: "Szybkość" };
            const [min, max, step] = ranges[key];
            return (
              <label key={key} className="flex flex-col gap-1">
                {labels[key]} · {state.elevenLabsOptions[key].toFixed(2)}
                <input className="field" type="range" min={min} max={max} step={step} value={state.elevenLabsOptions[key]} onChange={(e) => onChange({ ...state, elevenLabsOptions: { ...state.elevenLabsOptions, [key]: Number(e.target.value) } })} />
              </label>
            );
          })}
          {!state.model.startsWith("eleven_v4") && <label className="flex items-center gap-2">
            <input type="checkbox" checked={state.elevenLabsOptions.use_speaker_boost} onChange={(e) => onChange({ ...state, elevenLabsOptions: { ...state.elevenLabsOptions, use_speaker_boost: e.target.checked } })} />
            Wzmocnienie podobieństwa głosu
          </label>}
          <button type="button" className="text-left text-xs underline" onClick={() => onChange({ ...state, elevenLabsOptions: defaultElevenLabsSynthesisOptions() })}>Przywróć domyślne parametry ElevenLabs</button>
        </div>
      )}



      {state.provider === "voicebox" && (

        <label className="flex flex-col gap-1 text-muted">

          Język

          <input className="field" value={state.language} onChange={(e) => update("language", e.target.value)} placeholder="pl" />

        </label>

      )}

      {state.provider === "voicebox" &&
      voiceboxProfiles.find((p) => p.id === state.voiceboxProfileId)?.personality ? (
        <label className="flex items-center gap-2 text-muted sm:col-span-2">
          <input
            type="checkbox"
            checked={state.voiceboxPersonalityEnabled}
            onChange={(e) => update("voiceboxPersonalityEnabled", e.target.checked)}
          />
          Przepisz tekst w charakterze profilu (personality)
        </label>
      ) : null}



      {state.provider === "minimax" ? (

        <label className="flex flex-col gap-1 text-muted">

          Tempo (speed)

          <input

            className="field"

            type="number"

            min={0.5}

            max={2}

            step={0.1}

            value={state.minimaxSpeed}

            onChange={(e) => update("minimaxSpeed", Number(e.target.value) || 1)}

          />

        </label>

      ) : (

        <p className="text-[10px] text-muted sm:col-span-2 self-end pb-1">

          Tempo mowy: niedostępne u tego providera (tylko Minimax).

        </p>

      )}



      {state.provider === "minimax" && (

        <>

          <label className="flex flex-col gap-1 text-muted">

            Vol

            <input

              className="field"

              type="number"

              min={0}

              max={10}

              step={0.1}

              value={state.minimaxVol}

              onChange={(e) => update("minimaxVol", Number(e.target.value) || 1)}

            />

          </label>

          <label className="flex flex-col gap-1 text-muted">

            Pitch

            <input

              className="field"

              type="number"

              min={-12}

              max={12}

              step={1}

              value={state.minimaxPitch}

              onChange={(e) => update("minimaxPitch", Number(e.target.value) || 0)}

            />

          </label>

          {clonedVoiceIds.has(state.voice) && (
            <MinimaxCloneVolumeControl
              voiceId={state.voice}
              presetVol={state.minimaxVol}
              cloned={minimaxCloned}
              className={compact ? "sm:col-span-2" : "col-span-full"}
              onClonedUpdated={(v) =>
                setMinimaxCloned((prev) =>
                  prev.map((c) => (c.voice_id === v.voice_id ? v : c)),
                )
              }
              onError={onError}
            />
          )}

          <MinimaxAdvancedOptions
            model={state.model}
            options={state.minimaxOptions ?? defaultMinimaxSynthesisOptions()}
            compact={compact}
            onChange={(minimaxOptions) => onChange({ ...state, minimaxOptions })}
          />

          <div className="flex flex-wrap items-center gap-2 sm:col-span-2">

            <p className="text-[10px] text-muted/80 flex-1 min-w-[12rem]">

              {minimaxStatus?.message ?? ""}

              {state.language

                ? ` · language_boost=${minimaxLanguages.find((l) => l.code === state.language)?.language_boost ?? minimaxLanguageLabel(state.language)}`

                : ""}

              {minimaxSyncedAt

                ? ` · sync ${new Date(minimaxSyncedAt * 1000).toLocaleString("pl-PL")}`

                : ""}

            </p>

            <button

              type="button"

              className="btn text-[10px] px-2 py-1"

              disabled={syncingVoices || !minimaxStatus?.configured}

              onClick={() => {

                void (async () => {

                  setSyncingVoices(true);

                  try {

                    await syncMinimaxVoices();

                    const [presets, cloned, view] = await Promise.all([

                      listMinimaxPresetVoices(),

                      listMinimaxClonedVoices(),

                      getAppSettings(),

                    ]);

                    setMinimaxPresets(presets);

                    setMinimaxCloned(cloned);

                    setMinimaxSyncedAt(view.minimax_voices_synced_at ?? null);

                  } catch (e) {

                    onError?.(String(e));

                  } finally {

                    setSyncingVoices(false);

                  }

                })();

              }}

            >

              {syncingVoices ? "Sync…" : "Sync głosów"}

            </button>

          </div>

        </>

      )}



      <label className="flex flex-col gap-1 text-muted sm:col-span-2">

        Styl (prompt)

        <input

          className="field"

          value={state.style}

          onChange={(e) => update("style", e.target.value)}

          placeholder='np. "Powiedz spokojnie po polsku:"'

          disabled={state.provider === "minimax"}

          title={

            state.provider === "minimax"

              ? "Minimax: wybór głosu i języka (language_boost). Pole stylu jak u Gemini nie jest wspierane 1:1."

              : undefined

          }

        />

        {state.provider === "minimax" && (

          <span className="text-[10px] text-muted/80">

            Minimax steruje brzmieniem przez głos i language_boost, nie przez osobny prompt stylu.

          </span>

        )}

      </label>

    </div>

  );

}


// === local per-provider usage counter (2026-06-07) ===
// Small inline badge rendered under the provider dropdown. Calls the
// `get_provider_usage` Tauri command on mount and on `provider` change, then
// shows "minimax: 4.1k tokens / 24h" (or "0" for never-used providers).
// Errors are swallowed silently — usage is purely informational.

function formatTokenBadge(tokens: number): string {
  const abs = Math.abs(tokens);
  if (abs >= 1_000_000) return `${(tokens / 1_000_000).toFixed(1)}M`;
  if (abs >= 1_000) return `${(tokens / 1_000).toFixed(1)}k`;
  return tokens.toString();
}

function ProviderUsageBadge({ provider }: { provider: string }) {
  const [usage, setUsage] = useState<ProviderUsage | null>(null);

  useEffect(() => {
    let cancelled = false;
    (async () => {
      try {
        const u = await getProviderUsage(provider);
        if (!cancelled) setUsage(u);
      } catch {
        // Swallow — this badge is purely informational.
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [provider]);

  if (!usage) {
    return (
      <span className="text-[10px] text-muted/70 mt-0.5">…</span>
    );
  }

  const label = `${provider}: ${formatTokenBadge(usage.last_24h_chars)} znaków · ${formatTokenBadge(usage.last_24h_generations)} gen / 24h`;
  return (
    <span
      className="tag tabular-nums shrink-0 mt-0.5 self-start"
      title={`Lokalny licznik: ${usage.total_chars} znaków, ${usage.total_tokens_est} est. tokenów, ${usage.total_generations} wygenerowań (łącznie). Ostatnie 24h: ${usage.last_24h_chars} znaków, ${usage.last_24h_generations} gen. as_of=${usage.as_of}`}
    >
      {label}
    </span>
  );
}
