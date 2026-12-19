import { useCallback, useEffect, useRef, useState, type MouseEvent, type ReactNode } from "react";
import { usePlayback } from "../context/PlaybackContext";
import {
  TIMELINE_VIEW_CHANGE_EVENT,
  useTimelineView,
} from "../context/TimelineViewContext";
import { useAudioWaveform } from "../hooks/useAudioWaveform";
import { useSmoothPlaybackTime } from "../hooks/useSmoothPlaybackTime";
import { formatTime } from "../lib/formatTime";
import {
  formatPlaybackRateLabel,
  PLAYBACK_RATE_OPTIONS,
  type PlaybackRate,
} from "../lib/playbackPrefs";
import { timelineViewBarCount } from "../lib/timelineView";
import { drawWaveform } from "../lib/waveformCanvas";
import AudioOutputSelect from "./AudioOutputSelect";
import GenerationClipboardButtons from "./video/GenerationClipboardButtons";
import GenerationTextModal from "./GenerationTextModal";
import Icon from "./Icon";
import SubtitlesModal from "./SubtitlesModal";
import TimelinePanelMenu from "./TimelinePanelMenu";
import TimelineRuler from "./TimelineRuler";
import type { ArchiveFolder, ArchiveTag, Generation } from "../types";

const DEFAULT_VOLUME = 0.8;
const VOLUME_STORAGE_KEY = "tts-hub.playback.volume";
const MUTED_STORAGE_KEY = "tts-hub.playback.muted";

interface LayoutParts {
  controls: ReactNode;
  timeline: ReactNode;
  modals: ReactNode;
  headerCorner: ReactNode;
}

interface Props {
  src: string | null;
  className?: string;
  current?: Generation | null;
  folders?: ArchiveFolder[];
  tags?: ArchiveTag[];
  onHistoryChanged?: () => void;
  onError?: (e: string) => void;
  onToast?: (message: string) => void;
  renderLayout?: (parts: LayoutParts) => ReactNode;
}

function readStoredVolume(): number {
  const stored = window.localStorage.getItem(VOLUME_STORAGE_KEY);
  const value = stored == null ? DEFAULT_VOLUME : Number(stored);
  return Number.isFinite(value) ? Math.min(1, Math.max(0, value)) : DEFAULT_VOLUME;
}

export default function WaveformPlayer({
  src,
  className = "",
  current = null,
  folders = [],
  tags = [],
  onHistoryChanged,
  onError,
  onToast,
  renderLayout,
}: Props) {
  const { audioRef, playing, togglePlay, seekTo, playbackRate, setPlaybackRate } = usePlayback();
  const { mode: timelineMode } = useTimelineView();
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const wrapRef = useRef<HTMLDivElement>(null);
  const [contextMenu, setContextMenu] = useState<{ x: number; y: number } | null>(null);
  const [textModalOpen, setTextModalOpen] = useState(false);
  const [subtitlesOpen, setSubtitlesOpen] = useState(false);

  const barCount = timelineViewBarCount(timelineMode);
  const { peaks, duration: decodedDuration, loading, error: waveformError } = useAudioWaveform(src, barCount);
  const { currentTime, duration, setTimeImmediate, setDurationExternal } = useSmoothPlaybackTime({
    audioRef,
    src,
  });
  const [volume, setVolume] = useState(readStoredVolume);
  const [muted, setMuted] = useState(() => window.localStorage.getItem(MUTED_STORAGE_KEY) === "true");

  const progress = duration > 0 ? currentTime / duration : 0;
  const effectiveMuted = muted || volume === 0;
  const volumePercent = Math.round(volume * 100);
  const awaitingAudio = !src;

  useEffect(() => {
    if (decodedDuration != null) setDurationExternal(decodedDuration);
  }, [decodedDuration, setDurationExternal]);

  useEffect(() => {
    if (!waveformError || !onError) return;
    onError(`Nie udało się wczytać audio: ${waveformError}`);
  }, [waveformError, onError]);

  useEffect(() => {
    const audio = audioRef.current;
    if (!audio) return;
    audio.volume = volume;
    audio.muted = effectiveMuted;
    window.localStorage.setItem(VOLUME_STORAGE_KEY, String(volume));
    window.localStorage.setItem(MUTED_STORAGE_KEY, String(muted));
  }, [audioRef, effectiveMuted, muted, volume]);

  const draw = useCallback(() => {
    const canvas = canvasRef.current;
    const wrap = wrapRef.current;
    if (!canvas || !wrap) return;

    const dpr = window.devicePixelRatio || 1;
    const w = wrap.clientWidth;
    const h = wrap.clientHeight;
    if (w <= 0 || h <= 0) return;

    canvas.width = w * dpr;
    canvas.height = h * dpr;
    canvas.style.width = `${w}px`;
    canvas.style.height = `${h}px`;

    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);

    drawWaveform(ctx, w, h, peaks, progress, timelineMode);
  }, [peaks, progress, timelineMode]);

  useEffect(() => {
    const onSkin = () => draw();
    const onTimeline = () => draw();
    window.addEventListener("tts-hub-skin-change", onSkin);
    window.addEventListener(TIMELINE_VIEW_CHANGE_EVENT, onTimeline);
    return () => {
      window.removeEventListener("tts-hub-skin-change", onSkin);
      window.removeEventListener(TIMELINE_VIEW_CHANGE_EVENT, onTimeline);
    };
  }, [draw]);

  useEffect(() => {
    draw();
    const wrap = wrapRef.current;
    if (!wrap) return;
    const ro = new ResizeObserver(() => draw());
    ro.observe(wrap);
    return () => ro.disconnect();
  }, [draw]);

  const seekAtClientX = (clientX: number) => {
    const audio = audioRef.current;
    const wrap = wrapRef.current;
    if (!audio || !wrap) return;

    const rect = wrap.getBoundingClientRect();
    if (rect.width <= 0) return;
    const ratio = Math.min(1, Math.max(0, (clientX - rect.left) / rect.width));

    const audioDuration =
      Number.isFinite(audio.duration) && audio.duration > 0 ? audio.duration : null;
    const total = audioDuration ?? (duration > 0 ? duration : 0);
    if (total <= 0) return;

    seekTo(ratio * total);
    setTimeImmediate(audio.currentTime);
  };

  const changeVolume = (nextVolume: number) => {
    const clamped = Math.min(1, Math.max(0, nextVolume));
    setVolume(clamped);
    if (clamped > 0 && muted) setMuted(false);
  };

  const toggleMute = () => {
    if (volume === 0) {
      setVolume(DEFAULT_VOLUME);
      setMuted(false);
      return;
    }
    setMuted((value) => !value);
  };

  const openContextMenu = (e: MouseEvent<HTMLElement>) => {
    const rect = e.currentTarget.getBoundingClientRect();
    setContextMenu({ x: rect.left, y: rect.bottom + 4 });
  };

  const headerCorner =
    current && onHistoryChanged && onError ? (
      <button
        type="button"
        className="shrink-0 w-7 h-7 text-muted hover:text-accent flex items-center justify-center text-base leading-none transition-colors"
        aria-label="Opcje generacji i wyglądu timeline"
        title="Opcje generacji i wyglądu timeline"
        onClick={openContextMenu}
      >
        ⋮
      </button>
    ) : null;

  const controls = (
    <div className={`flex flex-nowrap items-center gap-x-2 min-w-0 ${className}`}>
      <div className="flex shrink-0 items-center gap-x-2">
        <button
          type="button"
          onClick={togglePlay}
          disabled={loading || awaitingAudio}
          className="shrink-0 w-8 h-8 flex items-center justify-center text-muted hover:text-accent transition-colors disabled:opacity-40"
          aria-label={playing ? "Pauza" : "Odtwarzaj"}
        >
          {loading || awaitingAudio ? (
            <Icon name="spinner" size={16} spin className="opacity-80" />
          ) : (
            <Icon name={playing ? "pause" : "play"} size={16} />
          )}
        </button>

        <span className="text-[10px] tabular-nums text-muted shrink-0 min-w-[36px]">
          {formatTime(currentTime)}
        </span>

        {current && (
          <button
            type="button"
            className="shrink-0 flex items-center gap-1 text-[10px] text-muted hover:text-accent transition-colors"
            aria-label="Pokaż tekst generacji"
            title="Pokaż tekst generacji"
            onClick={() => setTextModalOpen(true)}
          >
            <Icon name="view-full" size={14} />
            <span>Tekst</span>
          </button>
        )}

        {current?.provider === "minimax" && (
          <button
            type="button"
            className="shrink-0 flex items-center gap-1 text-[10px] text-muted hover:text-accent transition-colors"
            aria-label="Pokaż czasy słów (MiniMax)"
            title="Czasy słów (MiniMax)"
            onClick={() => setSubtitlesOpen(true)}
          >
            <Icon name="view-full" size={14} />
            <span>Czasy</span>
          </button>
        )}
      </div>

      <div className="flex-1 min-w-2" aria-hidden />

      <div className="flex shrink-0 items-stretch gap-x-2 min-w-0">
        <div className="flex h-8 shrink-0 items-center gap-2 text-muted" aria-label="Sterowanie glosnoscia">
          <button
            type="button"
            onClick={toggleMute}
            className="w-7 h-7 flex items-center justify-center text-xs hover:text-accent transition-colors"
            aria-label={effectiveMuted ? "Wlacz dzwiek" : "Wycisz"}
            title={effectiveMuted ? "Wlacz dzwiek" : "Wycisz"}
          >
            {effectiveMuted ? "🔇" : volume < 0.5 ? "🔉" : "🔊"}
          </button>
          <input
            type="range"
            min={0}
            max={100}
            value={volumePercent}
            onChange={(e) => changeVolume(Number(e.currentTarget.value) / 100)}
            className="w-16 cursor-pointer [accent-color:rgb(var(--color-accent2))]"
            aria-label="Glosnosc"
            aria-valuetext={`${volumePercent}%`}
            title={`Glosnosc ${volumePercent}%`}
          />
          <span className="text-[10px] tabular-nums min-w-[30px] text-right">
            {volumePercent}%
          </span>
        </div>

        <AudioOutputSelect flat />

        {current && (
          <GenerationClipboardButtons
            gen={current}
            variant="timeline"
            showTemplatePicker
            onError={onError}
            onToast={onToast}
            className="shrink-0"
          />
        )}

        <label className="flex h-8 shrink-0 items-center gap-1 text-muted whitespace-nowrap">
          <span className="text-[10px]">Tempo</span>
          <select
            value={playbackRate}
            onChange={(e) => setPlaybackRate(Number(e.currentTarget.value) as PlaybackRate)}
            className="text-[10px] bg-transparent px-0 py-0.5 text-foreground cursor-pointer outline-none w-9 shrink-0"
            aria-label="Predkosc odtwarzania"
            title="Globalna predkosc odtwarzania"
          >
            {PLAYBACK_RATE_OPTIONS.map((rate) => (
              <option key={rate} value={rate}>
                {formatPlaybackRateLabel(rate)}
              </option>
            ))}
          </select>
        </label>
      </div>
    </div>
  );

  const timeline = (
    <div className="playback-timeline w-full min-w-0 border-t border-border">
      <div
        ref={wrapRef}
        className="relative w-full min-w-0 h-12 bg-panel2/50 overflow-hidden cursor-pointer"
        onContextMenu={(e) => {
          e.preventDefault();
          setContextMenu({ x: e.clientX, y: e.clientY });
        }}
        onPointerDown={(e) => {
          if (e.button !== 0) return;
          e.preventDefault();
          e.stopPropagation();
          seekAtClientX(e.clientX);
        }}
        role="progressbar"
        aria-label="Pozycja odtwarzania — kliknij, aby przeskoczyc; prawy przycisk: wyglad"
        aria-valuemin={0}
        aria-valuemax={duration}
        aria-valuenow={currentTime}
      >
        <TimelineRuler duration={duration} />
        <canvas ref={canvasRef} className="absolute inset-0 pointer-events-none" aria-hidden />
      </div>
    </div>
  );

  const modals = (
    <>
      {contextMenu && (
        <TimelinePanelMenu
          anchorX={contextMenu.x}
          anchorY={contextMenu.y}
          current={current}
          folders={folders}
          tags={tags}
          onChanged={onHistoryChanged ?? (() => undefined)}
          onError={onError ?? (() => undefined)}
          onToast={onToast}
          onClose={() => setContextMenu(null)}
        />
      )}

      {current && textModalOpen && (
        <GenerationTextModal
          open={textModalOpen}
          gen={current}
          onClose={() => setTextModalOpen(false)}
        />
      )}

      {current && subtitlesOpen && (
        <SubtitlesModal
          open={subtitlesOpen}
          gen={current}
          onClose={() => setSubtitlesOpen(false)}
          onToast={onToast}
          onError={onError}
        />
      )}
    </>
  );

  if (renderLayout) {
    return <>{renderLayout({ controls, timeline, modals, headerCorner })}</>;
  }

  return (
    <div className="flex flex-col gap-1 min-w-0">
      {controls}
      {timeline}
      {modals}
    </div>
  );
}
