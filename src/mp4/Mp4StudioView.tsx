import { useCallback, useEffect, useMemo, useState } from "react";
import type { TtsVoiceProfile } from "../appSettings";
import type { Generation } from "../types";
import {
  BUILTIN_WHATSAPP_TEMPLATE_ID,
  type VideoCanvas,
  type VideoLayer,
  type VideoLayerType,
  type VideoTemplate,
} from "../types/videoTemplate";
import { LAYER_LABELS } from "../types/videoTemplate";
import { useVideoTemplatePicker } from "../hooks/useVideoTemplatePicker";
import {
  getVideoTemplate,
  listVideoExports,
  saveVideoTemplate,
} from "../lib/videoTemplates";
import {
  canonicalizeVideoLayer,
  normalizeLayerPatch,
  normalizeVideoTemplate,
} from "../lib/videoTemplateRect";
import type { VideoExportRecord } from "../types/videoTemplate";
import { convertFileSrc } from "@tauri-apps/api/core";
import { ADD_LAYER_OPTIONS, createDefaultLayer } from "../lib/videoLayerFactory";
import { resolveProfileForGeneration } from "../lib/voiceProfiles";
import { displayTitle } from "../lib/generationTitle";
import { formatDurationMs, formatGenerationMs } from "../lib/formatTime";
import { isMockUiMode } from "../lib/mockUi/isMockUiMode";
import { isGenerationPlayable } from "../lib/generationPlayback";
import Icon from "../components/Icon";
import VideoTemplateCanvas from "../components/video/VideoTemplateCanvas";
import VideoLayerInspector from "../components/video/VideoLayerInspector";
import VideoCanvasBackgroundFields from "../components/video/VideoCanvasBackgroundFields";
import AvatarExportPanel from "../components/avatar/AvatarExportPanel";
import Mp4LogPanel from "./Mp4LogPanel";
import Mp4GenerationPreview from "./Mp4GenerationPreview";
import { useMp4Export } from "./useMp4Export";

interface Props {
  initialGenerationId: string | null;
  generations: Generation[];
  voiceProfiles?: TtsVoiceProfile[];
  onError: (msg: string) => void;
  onToast?: (msg: string) => void;
  onClose?: () => void;
}

const DEFAULT_ZOOM = 1.0;

function findGeneration(
  id: string | null,
  generations: Generation[],
): Generation | null {
  if (!id) return null;
  return generations.find((g) => g.id === id) ?? null;
}

export default function Mp4StudioView({
  initialGenerationId,
  generations,
  voiceProfiles = [],
  onError,
  onToast,
  onClose,
}: Props) {
  const {
    templates,
    selectedId,
    setSelectedId,
    loading: pickerLoading,
    refresh: refreshPicker,
  } = useVideoTemplatePicker();
  const [template, setTemplate] = useState<VideoTemplate | null>(null);
  const [selectedLayerId, setSelectedLayerId] = useState<string | null>(null);
  const [zoom, setZoom] = useState(DEFAULT_ZOOM);
  const [dirty, setDirty] = useState(false);
  const [savingTemplate, setSavingTemplate] = useState(false);
  const [layoutConfirmed, setLayoutConfirmed] = useState(false);
  const [existingVideo, setExistingVideo] = useState<VideoExportRecord | null>(null);
  const [workspaceView, setWorkspaceView] = useState<"project" | "result">("project");

  const generation = useMemo(
    () => findGeneration(initialGenerationId, generations),
    [initialGenerationId, generations],
  );

  // Load template body when the user picks one.
  useEffect(() => {
    const id = selectedId || BUILTIN_WHATSAPP_TEMPLATE_ID;
    if (!id) return;
    let cancelled = false;
    void (async () => {
      try {
        const tpl = await getVideoTemplate(id);
        if (cancelled) return;
        setTemplate(normalizeVideoTemplate(tpl));
        setSelectedLayerId(tpl.layers[0]?.id ?? null);
        setDirty(false);
        setLayoutConfirmed(false);
      } catch (e) {
        onError(String(e));
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [selectedId, onError]);

  // When the generation changes (e.g. a different history row was opened),
  // reset the "confirmed" state so the user re-confirms the layout.
  useEffect(() => {
    setLayoutConfirmed(false);
  }, [initialGenerationId]);

  const handleTemplateChange = useCallback(
    (id: string) => {
      setSelectedId(id);
      setDirty(false);
    },
    [setSelectedId],
  );

  const updateLayer = useCallback(
    (layerId: string, patch: Partial<VideoLayer>) => {
      setTemplate((prev) => {
        if (!prev) return prev;
        setDirty(true);
        const layer = prev.layers.find((l) => l.id === layerId);
        const normalized = layer
          ? normalizeLayerPatch(patch, layer, prev.canvas.width, prev.canvas.height)
          : patch;
        return {
          ...prev,
          layers: prev.layers.map((l) =>
            l.id === layerId
              ? canonicalizeVideoLayer({ ...l, ...normalized } as VideoLayer)
              : l,
          ),
        };
      });
      setLayoutConfirmed(false);
    },
    [],
  );

  const updateCanvas = useCallback((patch: Partial<VideoCanvas>) => {
    setTemplate((prev) => {
      if (!prev) return prev;
      setDirty(true);
      return { ...prev, canvas: { ...prev.canvas, ...patch } };
    });
    setLayoutConfirmed(false);
  }, []);

  const handleSaveTemplate = useCallback(async () => {
    if (!template) return;
    setSavingTemplate(true);
    try {
      const saved = await saveVideoTemplate(normalizeVideoTemplate(template));
      setTemplate(saved);
      setDirty(false);
      void refreshPicker();
      onToast?.("Szablon zapisany.");
    } catch (e) {
      onError(String(e));
    } finally {
      setSavingTemplate(false);
    }
  }, [template, onToast, onError, refreshPicker]);

  const handleAddLayer = useCallback(
    (type: VideoLayerType) => {
      if (!template) return;
      const layer = createDefaultLayer(type, template.canvas.width, template.canvas.height);
      setTemplate((prev) =>
        prev
          ? {
              ...prev,
              layers: [...prev.layers, layer],
            }
          : prev,
      );
      setSelectedLayerId(layer.id);
      setDirty(true);
      setLayoutConfirmed(false);
    },
    [template],
  );

  const handleRemoveLayer = useCallback(() => {
    if (!template || !selectedLayerId || template.layers.length <= 1) return;
    setTemplate((prev) => {
      if (!prev) return prev;
      const layers = prev.layers.filter((l) => l.id !== selectedLayerId);
      setSelectedLayerId(layers[layers.length - 1]?.id ?? null);
      return { ...prev, layers };
    });
    setDirty(true);
    setLayoutConfirmed(false);
  }, [template, selectedLayerId]);

  const handleMoveLayer = useCallback(
    (direction: "up" | "down") => {
      if (!template || !selectedLayerId) return;
      setTemplate((prev) => {
        if (!prev) return prev;
        const idx = prev.layers.findIndex((l) => l.id === selectedLayerId);
        if (idx < 0) return prev;
        const target = direction === "up" ? idx - 1 : idx + 1;
        if (target < 0 || target >= prev.layers.length) return prev;
        const next = [...prev.layers];
        [next[idx], next[target]] = [next[target], next[idx]];
        return { ...prev, layers: next };
      });
      setDirty(true);
      setLayoutConfirmed(false);
    },
    [template, selectedLayerId],
  );

  const { state, liveEtaMs, startCopy, startSave, cancel, reset } = useMp4Export({
    generation,
    voiceProfiles,
    templateId: selectedId || null,
  });

  const refreshExistingVideo = useCallback(async () => {
    if (!initialGenerationId) {
      setExistingVideo(null);
      return;
    }
    try {
      const records = await listVideoExports(200, 0);
      const forGeneration = records.filter((record) => record.generationId === initialGenerationId);
      const matchingTemplate = forGeneration.find((record) => record.templateId === selectedId);
      setExistingVideo(matchingTemplate ?? forGeneration[0] ?? null);
    } catch (e) {
      onError(String(e));
    }
  }, [initialGenerationId, onError, selectedId]);

  useEffect(() => {
    void refreshExistingVideo();
  }, [refreshExistingVideo]);

  useEffect(() => {
    if (state.phase === "done") void refreshExistingVideo();
  }, [refreshExistingVideo, state.phase, state.lastFilePath]);

  useEffect(() => {
    if (!state.lastFilePath || !initialGenerationId) return;
    setExistingVideo((prev) => ({
      id: prev?.id ?? `live-${initialGenerationId}`,
      generationId: initialGenerationId,
      templateId: selectedId,
      filePath: state.lastFilePath!,
      thumbPath: null,
      durationMs: prev?.durationMs ?? null,
      fileSizeBytes: prev?.fileSizeBytes ?? 0,
      renderParamsHash: prev?.renderParamsHash ?? "live",
      createdAt: prev?.createdAt ?? Date.now(),
      source: "manual",
      title: prev?.title ?? "Nowo wygenerowane MP4",
      isPrivate: prev?.isPrivate,
    }));
  }, [initialGenerationId, selectedId, state.lastFilePath]);

  // Empty / missing generation.
  if (!initialGenerationId) {
    return (
      <div className="mp4-studio-empty h-full flex items-center justify-center text-center p-6">
        <div className="max-w-md space-y-3">
          <Icon name="film" size={42} className="mx-auto text-muted opacity-60" />
          <h2 className="text-lg font-semibold">Studio MP4</h2>
          <p className="text-sm text-muted">
            Wybierz generację z Historii (PPM → <em>Studio MP4</em> lub ikona
            <Icon name="film" size={14} className="inline align-text-bottom mx-1" />
            na kafelku), aby przygotować i wyeksportować wideo MP4 z wybranym
            layoutem.
          </p>
        </div>
      </div>
    );
  }

  if (!generation) {
    return (
      <div className="mp4-studio-missing h-full flex items-center justify-center text-center p-6">
        <div className="max-w-md space-y-3">
          <p className="text-sm text-red-300">
            Nie znaleziono generacji o id <code>{initialGenerationId}</code>.
          </p>
          <p className="text-xs text-muted">
            Mogła zostać usunięta. Wróć do Historii i wybierz inną.
          </p>
          {onClose && (
            <button type="button" className="btn" onClick={onClose}>
              Wróć
            </button>
          )}
        </div>
      </div>
    );
  }

  const playable = isGenerationPlayable(generation);
  const titleLabel = displayTitle(generation);
  const profile = resolveProfileForGeneration(generation, voiceProfiles);
  const voiceLabel =
    profile?.name ?? generation.voice?.trim() ?? "Profil usunięty";
  const busy = state.phase === "starting" || state.phase === "render";
  const showActionButtons = layoutConfirmed && !busy && playable;

  // Surface the CoverLayer's animated-avatar state so the third column can
  // mount AvatarExportPanel only when relevant. `selectedLayerId` is irrelevant
  // here — we always show the panel if the cover is in animated_avatar mode.
  const coverLayer =
    template?.layers.find(
      (l): l is Extract<VideoLayer, { type: "cover" }> => l.type === "cover",
    ) ?? null;
  const isAnimatedCover =
    coverLayer !== null && coverLayer.mode === "animated_avatar";
  // Mouth/physics defaults: prefer the live layer values, then the voice
  // profile (`mouth_y_ratio` from the backend), then hard-coded 0.55.
  const avatarInitialMouthYRatio =
    coverLayer?.mouthYRatio ?? profile?.mouth_y_ratio ?? 0.55;
  const avatarInitialPhysics = coverLayer?.mouthPhysics;
  const avatarProvider = profile?.provider ?? generation.provider ?? "google";
  const avatarVoiceId = profile?.voice ?? generation.voice ?? "";

  const headerExtras: string[] = [];
  if (generation.duration_ms && generation.duration_ms > 0) {
    headerExtras.push(`audio ${formatDurationMs(generation.duration_ms)}`);
  }
  const genTime = formatGenerationMs(generation.generation_ms);
  if (genTime) headerExtras.push(`gen. ${genTime}`);
  if (generation.input_chars != null) {
    headerExtras.push(`${generation.input_chars} zn`);
  }

  return (
    <div className="mp4-studio-view flex h-full min-h-0 flex-col bg-bg">
      <header className="flex shrink-0 items-center gap-3 border-b border-border bg-panel px-4 py-2.5">
        <div className="grid h-9 w-9 shrink-0 place-items-center rounded-lg border border-accent/40 bg-accent/10">
          <Icon name="film" size={18} className="opacity-90" />
        </div>
        <div className="min-w-0 flex-1">
          <div className="flex min-w-0 items-center gap-2">
            <h1 className="text-sm font-semibold text-heading">Studio MP4</h1>
            <span className="text-border">/</span>
            <span className="truncate text-xs text-heading" title={titleLabel}>{titleLabel}</span>
          </div>
          <div className="mt-0.5 flex items-center gap-2 text-[10px] text-muted">
            <span className="truncate" title={voiceLabel}>{voiceLabel}</span>
            <span>·</span>
            <span>{generation.provider ?? "—"}</span>
            <span>·</span>
            <span>{headerExtras.join(" · ") || "—"}</span>
            {!playable && (
              <span className="text-amber-300">
                {isMockUiMode()
                  ? "tryb mock — eksport niedostępny"
                  : generation.status !== "done"
                    ? `status: ${generation.status}`
                    : "Brak pliku audio"}
              </span>
            )}
          </div>
        </div>
        {onClose && (
          <button type="button" className="btn text-xs shrink-0" onClick={onClose} title="Zamknij studio MP4">
            ← Wróć
          </button>
        )}
      </header>

      <div className="shrink-0 px-3 pt-3">
        <Mp4GenerationPreview
          generation={generation}
          voiceProfiles={voiceProfiles}
        />
      </div>
      <div className="mt-3 grid min-h-0 flex-1 grid-cols-[240px_minmax(420px,1fr)_320px] overflow-hidden border-t border-border">
        <aside className="flex min-h-0 flex-col border-r border-border bg-panel/65">
          <div className="border-b border-border p-3">
            <div className="mb-2 flex items-center justify-between">
              <p className="text-[10px] font-semibold uppercase tracking-wider text-muted">Szablon</p>
              <span className={`rounded px-1.5 py-0.5 text-[9px] ${dirty ? "bg-amber-900/30 text-amber-300" : "bg-emerald-900/30 text-emerald-300"}`}>
                {dirty ? "niezapisany" : "zapisany"}
              </span>
            </div>
            <select
              className="input w-full text-xs"
              value={selectedId}
              onChange={(e) => handleTemplateChange(e.target.value)}
              disabled={pickerLoading || templates.length === 0 || busy}
              aria-label="Szablon MP4"
            >
              {templates.length === 0 ? <option value={selectedId}>Domyślny…</option> : templates.map((t) => (
                <option key={t.id} value={t.id}>{t.name}{t.isBuiltin ? " (wbud.)" : ""}</option>
              ))}
            </select>
            <button type="button" className="btn mt-2 w-full text-[11px]" disabled={!dirty || !template || savingTemplate} onClick={() => void handleSaveTemplate()}>
              {savingTemplate ? "Zapisuję…" : "Zapisz szablon"}
            </button>
          </div>

          <div className="flex items-center justify-between px-3 pb-2 pt-3">
            <p className="text-[10px] font-semibold uppercase tracking-wider text-muted">Warstwy</p>
            {selectedLayerId && template && template.layers.length > 1 && (
              <button type="button" className="text-[10px] text-red-300" onClick={handleRemoveLayer}>Usuń</button>
            )}
          </div>
          <div className="min-h-0 flex-1 overflow-y-auto px-2 pb-2">
            <ul className="flex flex-col gap-1">
              {template?.layers.map((layer, index) => (
                <li key={layer.id} className="group flex items-center gap-1">
                  <button
                    type="button"
                    className={`flex min-w-0 flex-1 items-center gap-2 rounded-md border px-2.5 py-2 text-left text-xs ${selectedLayerId === layer.id ? "border-accent/40 bg-accent/15 text-heading" : "border-transparent text-muted hover:bg-panel2"}`}
                    onClick={() => setSelectedLayerId(layer.id)}
                  >
                    <Icon name="clip-insert" size={12} />
                    <span className="truncate">{LAYER_LABELS[layer.type]}</span>
                    {!layer.visible && <span className="ml-auto text-[9px]">ukryta</span>}
                  </button>
                  {selectedLayerId === layer.id && (
                    <div className="flex shrink-0 gap-0.5">
                      <button type="button" className="btn px-1.5 py-1 text-[10px]" onClick={() => handleMoveLayer("up")} disabled={index <= 0} title="Przenieś wyżej">↑</button>
                      <button type="button" className="btn px-1.5 py-1 text-[10px]" onClick={() => handleMoveLayer("down")} disabled={index >= template.layers.length - 1} title="Przenieś niżej">↓</button>
                    </div>
                  )}
                </li>
              ))}
            </ul>
            {template && (
              <div className="mt-3 border-t border-border pt-3">
                <p className="mb-2 px-1 text-[10px] font-semibold uppercase tracking-wider text-muted">Dodaj</p>
                <div className="grid grid-cols-2 gap-1.5">
                  {ADD_LAYER_OPTIONS.map(({ type, label }) => (
                    <button key={type} type="button" className="btn min-w-0 truncate px-2 py-2 text-left text-[10px]" onClick={() => handleAddLayer(type)} disabled={busy} title={`Dodaj: ${label}`}>
                      + {label}
                    </button>
                  ))}
                </div>
              </div>
            )}
          </div>
          {template && <div className="border-t border-border p-3"><VideoCanvasBackgroundFields canvas={template.canvas} onChange={updateCanvas} /></div>}
        </aside>

        <section className="flex min-h-0 min-w-0 flex-col bg-black/10">
          <div className="flex h-11 shrink-0 items-center border-b border-border px-3">
            <div className="flex rounded-md border border-border bg-panel p-0.5 text-[11px]">
              <button type="button" className={`rounded px-3 py-1.5 ${workspaceView === "project" ? "bg-panel2 text-heading" : "text-muted"}`} onClick={() => setWorkspaceView("project")}>Projekt</button>
              <button type="button" className={`rounded px-3 py-1.5 ${workspaceView === "result" ? "bg-panel2 text-heading" : "text-muted"}`} onClick={() => setWorkspaceView("result")}>Wynik</button>
            </div>
            <label className="ml-auto flex items-center gap-2 text-[10px] text-muted">
              Zoom
              <input type="range" min={0.3} max={1} step={0.05} value={zoom} onChange={(e) => setZoom(Number(e.target.value))} disabled={busy || workspaceView === "result"} />
              <span className="w-8 text-right">{Math.round(zoom * 100)}%</span>
            </label>
          </div>
          <div className="mp4-studio-workspace flex min-h-0 flex-1 items-start justify-center overflow-auto p-5">
            {workspaceView === "project" ? (
              template ? (
                <VideoTemplateCanvas template={template} selectedLayerId={selectedLayerId} onSelectLayer={setSelectedLayerId} onUpdateLayer={updateLayer} zoom={zoom} />
              ) : <p className="self-center text-sm text-muted">Ładowanie szablonu…</p>
            ) : existingVideo ? (
              isMockUiMode() ? (
                <div className="flex w-full max-w-2xl flex-col items-center justify-center gap-2 rounded-lg border border-accent/30 bg-gradient-to-br from-accent/20 via-panel2 to-black p-10 text-center" style={{ aspectRatio: template ? `${template.canvas.width} / ${template.canvas.height}` : "1 / 1" }}>
                  <Icon name="film" size={38} /><span className="text-sm text-heading">Podgląd wygenerowanego MP4</span><span className="text-xs text-muted">Dane przykładowe trybu mockup</span>
                </div>
              ) : (
                <video key={`${existingVideo.id}:${existingVideo.filePath}`} src={convertFileSrc(existingVideo.filePath)} controls className="max-h-full max-w-full rounded-lg border border-border bg-black object-contain" poster={existingVideo.thumbPath ? convertFileSrc(existingVideo.thumbPath) : undefined} />
              )
            ) : (
              <div className="self-center rounded-lg border border-dashed border-border bg-panel/30 p-8 text-center"><Icon name="film" size={30} className="mx-auto mb-2 opacity-60" /><p className="text-xs text-muted">Wynik pojawi się tutaj po wygenerowaniu MP4.</p></div>
            )}
          </div>
          <div className="flex h-10 shrink-0 items-center border-t border-border bg-panel/50 px-3 text-[10px] text-muted">
            <span>{template ? `${template.canvas.width} × ${template.canvas.height} px` : "—"}</span>
            <span className="mx-2">·</span><span>{workspaceView === "project" ? "Edytor układu" : existingVideo?.title ?? "Wynik MP4"}</span>
            <span className="ml-auto h-1.5 w-1.5 rounded-full bg-accent" />
            <span className="ml-2">{selectedLayerId ? "Warstwa zaznaczona" : "Brak zaznaczenia"}</span>
          </div>
        </section>

        <aside className="min-h-0 overflow-y-auto border-l border-border bg-panel/80 p-3">
          <div className="mb-3 flex items-center gap-2 border-b border-border pb-3">
            <Icon name="tab-settings" size={15} className="opacity-80" />
            <h2 className="text-xs font-semibold text-heading">Właściwości</h2>
          </div>
          <VideoLayerInspector
            layer={template?.layers.find((layer) => layer.id === selectedLayerId) ?? null}
            canvasWidth={template?.canvas.width ?? 720}
            canvasHeight={template?.canvas.height ?? 720}
            onChange={(patch) => { if (selectedLayerId) updateLayer(selectedLayerId, patch); }}
          />
          {isAnimatedCover && coverLayer && (
            <AvatarExportPanel genId={generation.id} provider={avatarProvider} voiceId={avatarVoiceId} initialMouthYRatio={avatarInitialMouthYRatio} initialPhysics={avatarInitialPhysics} mode="embedded" onLayerChange={(patch) => updateLayer(coverLayer.id, patch)} />
          )}
          <Mp4LogPanel state={state} liveEtaMs={liveEtaMs} showEtaWhenIdle onCancel={() => void cancel()} className="mt-3" />
        </aside>
      </div>

      <footer className="flex shrink-0 items-center gap-3 border-t border-border bg-panel px-4 py-2.5">
        <span className={`h-2 w-2 rounded-full ${layoutConfirmed ? "bg-emerald-400" : "bg-accent"}`} />
        <span className="text-[11px] text-muted">{layoutConfirmed ? "Układ gotowy do eksportu" : "Sprawdź układ i uruchom eksport"}</span>
        {dirty && <span className="text-[10px] text-amber-300">Eksport użyje niezapisanych zmian</span>}
        <div className="ml-auto flex items-center gap-2">
          {showActionButtons && (
            <>
              <button type="button" className="btn text-xs" disabled={!playable || !template || busy} onClick={() => void startCopy()} data-testid="mp4-action-copy">Kopiuj MP4</button>
              <button type="button" className="btn text-xs" disabled={!playable || !template || busy} onClick={() => void startSave()} data-testid="mp4-action-save">Zapisz na dysk</button>
            </>
          )}
          <button
            type="button"
            className="btn border-accent bg-accent/90 px-5 text-xs font-semibold text-white hover:bg-accent"
            disabled={!playable || !template || busy}
            onClick={() => {
              if (!playable) { onError("Ta generacja nie jest gotowa do eksportu MP4."); return; }
              if (state.phase === "done" || state.phase === "error") reset();
              setLayoutConfirmed(true);
            }}
          >
            {busy ? "Generuję MP4…" : layoutConfirmed ? "✓ Układ potwierdzony" : "Generuj MP4"}
          </button>
        </div>
      </footer>
    </div>
  );
}
