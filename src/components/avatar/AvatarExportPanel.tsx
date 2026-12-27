import { useEffect, useState } from "react";
import { convertFileSrc } from "@tauri-apps/api/core";
import {
  previewAvatarSplit,
  renderAvatarMp4,
  revealInExplorer,
  setVoiceAvatarMouth,
  type AvatarSplitResult,
} from "../../api/tauri";
import type { CoverMouthPhysics } from "../../types/videoTemplate";
import { DEFAULT_COVER_MOUTH_PHYSICS } from "../../lib/avatarProfiles";
import Icon from "../Icon";

/**
 * Display mode:
 * - `full`     — original standalone modal: own Render MP4 button, subtitle
 *                picker, background picker, close button. Used from the
 *                history detail panel when the user wants to render an
 *                animated avatar as a separate MP4 file (not embedded in
 *                the template).
 * - `embedded` — slim panel used inside the MP4 Studio third column. No
 *                render button, no close button, no subtitles, no
 *                background picker — those live on the template layers.
 *                Changes are streamed back through `onLayerChange` so the
 *                CoverLayer fields (`mouthYRatio`, `mouthPhysics`) stay in
 *                sync with the template. Save-for-voice is unchanged and
 *                still talks to the backend.
 */
export type AvatarExportPanelMode = "full" | "embedded";

interface Props {
  /** Generation to render with avatar. */
  genId: string;
  /** Provider of the voice for avatar resolution. */
  provider: string;
  /** Voice ID for avatar resolution. */
  voiceId: string;
  /** Stored mouth_y_ratio from the voice profile (or undefined). */
  initialMouthYRatio?: number;
  /**
   * Initial physics to display. When omitted, defaults to
   * `DEFAULT_COVER_MOUTH_PHYSICS`. Embedded mode prefers a layer-backed
   * value (`cover.mouthPhysics`) so a template round-trip is lossless.
   */
  initialPhysics?: CoverMouthPhysics;
  /**
   * `embedded` mode = panel embedded inside MP4 Studio third column;
   * hides the close / render / subtitle / background controls.
   * `full` mode (default) = standalone modal as before.
   */
  mode?: AvatarExportPanelMode;
  /**
   * `embedded` mode only — fires whenever the user moves the mouth slider
   * or edits a physics field. The host should patch the active CoverLayer
   * (e.g. via `updateLayer`) so the change persists with the template.
   */
  onLayerChange?: (patch: {
    mouthYRatio?: number;
    mouthPhysics?: CoverMouthPhysics;
  }) => void;
  /** `full` mode only — close handler for the modal overlay. */
  onClose?: () => void;
  /** `full` mode only — called after a successful MP4 render. */
  onRendered?: (mp4Path: string) => void;
}

type SubtitleMode = "soft-subs" | "hard-burn" | "no-subs";
type Background = "white" | "black" | string;

interface PhysicsParams {
  reactionTimeMs: number;
  bounceAmplitudePx: number;
  rotationDeg: number;
  rotationDamping: number;
  gravityY: number;
  mass: number;
  pivotYRatio: number;
  rngSeed?: number;
}

function toPhysicsStruct(p: PhysicsParams): CoverMouthPhysics {
  return {
    reaction_time_ms: p.reactionTimeMs,
    bounce_amplitude_px: p.bounceAmplitudePx,
    rotation_deg: p.rotationDeg,
    rotation_damping: p.rotationDamping,
    gravity_y: p.gravityY,
    mass: p.mass,
    pivot_y_ratio: p.pivotYRatio,
    rng_seed: p.rngSeed ?? DEFAULT_COVER_MOUTH_PHYSICS.rng_seed,
  };
}

function fromPhysicsStruct(s: CoverMouthPhysics | undefined): PhysicsParams {
  const d = DEFAULT_COVER_MOUTH_PHYSICS;
  if (!s) {
    return {
      reactionTimeMs: d.reaction_time_ms,
      bounceAmplitudePx: d.bounce_amplitude_px,
      rotationDeg: d.rotation_deg,
      rotationDamping: d.rotation_damping,
      gravityY: d.gravity_y,
      mass: d.mass,
      pivotYRatio: d.pivot_y_ratio,
      rngSeed: d.rng_seed,
    };
  }
  return {
    reactionTimeMs: s.reaction_time_ms,
    bounceAmplitudePx: s.bounce_amplitude_px,
    rotationDeg: s.rotation_deg,
    rotationDamping: s.rotation_damping,
    gravityY: s.gravity_y,
    mass: s.mass,
    pivotYRatio: s.pivot_y_ratio,
    rngSeed: s.rng_seed,
  };
}

export default function AvatarExportPanel({
  genId,
  provider,
  voiceId,
  initialMouthYRatio,
  initialPhysics,
  mode = "full",
  onLayerChange,
  onClose,
  onRendered,
}: Props) {
  const isEmbedded = mode === "embedded";
  const [mouthYRatio, setMouthYRatio] = useState(initialMouthYRatio ?? 0.55);
  const [physics, setPhysics] = useState<PhysicsParams>(
    fromPhysicsStruct(initialPhysics),
  );
  const [showPhysics, setShowPhysics] = useState(false);
  const [subtitleMode, setSubtitleMode] = useState<SubtitleMode>("soft-subs");
  const [background, setBackground] = useState<Background>("white");
  const [split, setSplit] = useState<AvatarSplitResult | null>(null);
  const [splitLoading, setSplitLoading] = useState(false);
  const [saving, setSaving] = useState(false);
  const [rendering, setRendering] = useState(false);
  const [renderedPath, setRenderedPath] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    const timer = window.setTimeout(async () => {
      setSplitLoading(true);
      try {
        const result = await previewAvatarSplit(provider, voiceId, mouthYRatio);
        setSplit(result);
        setError(null);
      } catch (e) {
        setError(String(e));
        setSplit(null);
      } finally {
        setSplitLoading(false);
      }
    }, 150);
    return () => window.clearTimeout(timer);
  }, [mouthYRatio, provider, voiceId]);

  useEffect(() => {
    if (!isEmbedded || !onLayerChange) return;
    onLayerChange({
      mouthYRatio,
      mouthPhysics: toPhysicsStruct(physics),
    });
  }, [isEmbedded, onLayerChange, mouthYRatio, physics]);

  const handleSavePosition = async () => {
    setSaving(true);
    try {
      await setVoiceAvatarMouth(voiceId, provider, mouthYRatio);
      setError(null);
    } catch (e) {
      setError(String(e));
    } finally {
      setSaving(false);
    }
  };

  const handleRender = async () => {
    if (isEmbedded) return;
    setRendering(true);
    setError(null);
    try {
      const physicsJson = JSON.stringify(toPhysicsStruct(physics));
      const path = await renderAvatarMp4(genId, {
        mouthYRatio,
        physicsJson,
        subtitleMode,
        background,
      });
      setRenderedPath(path);
      onRendered?.(path);
    } catch (e) {
      setError(String(e));
    } finally {
      setRendering(false);
    }
  };

  const handleReveal = async () => {
    if (!renderedPath) return;
    void revealInExplorer(renderedPath);
  };

  const bgColor =
    background === "white"
      ? "#ffffff"
      : background === "black"
        ? "#000000"
        : background;

  return (
    <div
      className={[
        "flex flex-col gap-4 border border-border rounded-lg bg-panel2",
        isEmbedded ? "p-3" : "p-4 min-w-[360px] max-w-[480px]",
      ].join(" ")}
      data-mode={mode}
    >
      <div className="flex items-center justify-between">
        <h3 className="text-sm font-semibold flex items-center gap-2">
          <Icon name="film" size={16} />
          {isEmbedded ? "Awatar (warstwa okładki)" : "Avatar MP4"}
        </h3>
        {!isEmbedded && (
          <button
            type="button"
            className="text-muted hover:text-foreground"
            onClick={onClose}
            aria-label="Zamknij"
          >
            <Icon name="close" size={16} />
          </button>
        )}
      </div>

      <div
        className="relative rounded overflow-hidden border border-border"
        style={{ backgroundColor: bgColor }}
      >
        {splitLoading && (
          <div className="absolute inset-0 flex items-center justify-center bg-black/40 z-10">
            <span className="text-xs text-white">Ładowanie…</span>
          </div>
        )}
        {split ? (
          <div className="relative" style={{ height: 200 }}>
            <img
              src={convertFileSrc(split.topPath)}
              alt="Górna połowa"
              className="absolute inset-0 w-full object-contain"
              style={{ height: split.mouthYPixel }}
            />
            <img
              src={convertFileSrc(split.bottomPath)}
              alt="Dolna połowa"
              className="absolute left-0 w-full object-contain"
              style={{ top: split.mouthYPixel, height: 200 - split.mouthYPixel }}
            />
            <div
              className="absolute left-0 right-0 border-t-2 border-dashed"
              style={{ top: split.mouthYPixel, borderColor: "#ff00ff" }}
            />
          </div>
        ) : (
          <div className="h-[200px] flex items-center justify-center text-xs text-muted">
            {!error ? "Wczytaj awatar…" : "Brak awatara"}
          </div>
        )}
      </div>

      <div className="flex flex-col gap-1.5">
        <div className="flex items-center justify-between text-xs">
          <span className="text-muted">Pozycja ust (Y)</span>
          <span className="font-mono">{mouthYRatio.toFixed(2)}</span>
        </div>
        <input
          type="range"
          min={0.1}
          max={0.9}
          step={0.01}
          value={mouthYRatio}
          onChange={(e) => setMouthYRatio(parseFloat(e.target.value))}
          className="w-full"
        />
        <button
          type="button"
          className="btn btn--ghost text-[10px]"
          disabled={saving}
          onClick={() => void handleSavePosition()}
        >
          {saving ? "Zapisywanie…" : "Zapisz pozycję dla głosu"}
        </button>
        {isEmbedded && (
          <p className="text-[10px] text-muted leading-snug">
            Zmiana jest zapisywana automatycznie w warstwie okładki
            szablonu. Aby zapisać pozycję per-głos (awatar profilu),
            kliknij przycisk powyżej.
          </p>
        )}
      </div>

      <div>
        <button
          type="button"
          className="flex items-center gap-1 text-xs text-muted hover:text-foreground w-full"
          onClick={() => setShowPhysics(!showPhysics)}
        >
          <span className="text-[10px] text-muted">{showPhysics ? "▼" : "▶"}</span>
          Parametry fizyki
        </button>
        {showPhysics && (
          <div className="mt-2 flex flex-col gap-2 pl-4 border-l-2 border-border">
            <PhysicsField
              label="Reaction time"
              value={physics.reactionTimeMs}
              min={10}
              max={200}
              step={5}
              unit="ms"
              onChange={(v) => setPhysics({ ...physics, reactionTimeMs: v })}
            />
            <PhysicsField
              label="Bounce amplitude"
              value={physics.bounceAmplitudePx}
              min={5}
              max={50}
              step={1}
              unit="px"
              onChange={(v) => setPhysics({ ...physics, bounceAmplitudePx: v })}
            />
            <PhysicsField
              label="Rotation"
              value={physics.rotationDeg}
              min={0}
              max={15}
              step={0.5}
              unit="°"
              onChange={(v) => setPhysics({ ...physics, rotationDeg: v })}
            />
            <PhysicsField
              label="Gravity"
              value={physics.gravityY}
              min={200}
              max={1500}
              step={50}
              unit="px/s²"
              onChange={(v) => setPhysics({ ...physics, gravityY: v })}
            />
            <PhysicsField
              label="Pivot Y"
              value={physics.pivotYRatio}
              min={0.5}
              max={1.0}
              step={0.05}
              unit=""
              onChange={(v) => setPhysics({ ...physics, pivotYRatio: v })}
            />
          </div>
        )}
      </div>

      {!isEmbedded && (
        <>
          <div className="flex flex-col gap-1">
            <span className="text-xs text-muted">Napisy</span>
            <div className="flex gap-2">
              {(["soft-subs", "hard-burn", "no-subs"] as const).map((m) => (
                <label
                  key={m}
                  className="flex items-center gap-1.5 text-xs cursor-pointer"
                >
                  <input
                    type="radio"
                    name="subtitle-mode"
                    value={m}
                    checked={subtitleMode === m}
                    onChange={() => setSubtitleMode(m)}
                    className="accent-accent"
                  />
                  {m === "soft-subs" ? "Soft" : m === "hard-burn" ? "Hard" : "Bez"}
                </label>
              ))}
            </div>
          </div>

          <div className="flex flex-col gap-1">
            <span className="text-xs text-muted">Tło</span>
            <div className="flex gap-2 items-center">
              {(["white", "black"] as const).map((bg) => (
                <button
                  key={bg}
                  type="button"
                  onClick={() => setBackground(bg)}
                  className={[
                    "w-6 h-6 rounded border-2 text-[10px]",
                    background === bg ? "border-accent" : "border-border",
                  ].join(" ")}
                  style={{ backgroundColor: bg === "white" ? "#fff" : "#000" }}
                  title={bg}
                />
              ))}
              <input
                type="color"
                value={
                  background === "white" || background === "black"
                    ? "#ffffff"
                    : background
                }
                onChange={(e) => setBackground(e.target.value)}
                className="w-6 h-6 rounded border border-border cursor-pointer"
                title="Kolor"
              />
            </div>
          </div>
        </>
      )}

      {error && (
        <div className="text-xs text-red-400 bg-red-500/10 rounded p-2">{error}</div>
      )}

      {!isEmbedded && (
        <div className="flex flex-col gap-2">
          <button
            type="button"
            className="btn btn--accent w-full"
            disabled={rendering || !split}
            onClick={() => void handleRender()}
          >
            {rendering ? (
              <>
                <Icon name="spinner" size={14} spin />
                Renderuję…
              </>
            ) : (
              <>
                <Icon name="film" size={14} />
                Renderuj MP4
              </>
            )}
          </button>

          {renderedPath && (
            <div className="flex items-center gap-2 text-xs">
              <Icon name="x-circle" size={14} className="text-green-400" />
              <span className="text-muted truncate flex-1">{renderedPath}</span>
              <button
                type="button"
                className="btn btn--ghost text-[10px]"
                onClick={() => void handleReveal()}
              >
                Otwórz folder
              </button>
            </div>
          )}
        </div>
      )}
    </div>
  );
}

interface PhysicsFieldProps {
  label: string;
  value: number;
  min: number;
  max: number;
  step: number;
  unit: string;
  onChange: (v: number) => void;
}

function PhysicsField({ label, value, min, max, step, unit, onChange }: PhysicsFieldProps) {
  return (
    <div className="flex items-center gap-2">
      <span className="text-[10px] text-muted w-24 shrink-0">{label}</span>
      <input
        type="range"
        min={min}
        max={max}
        step={step}
        value={value}
        onChange={(e) => onChange(parseFloat(e.target.value))}
        className="flex-1"
      />
      <span className="text-[10px] font-mono w-16 text-right">
        {value}{unit}
      </span>
    </div>
  );
}
