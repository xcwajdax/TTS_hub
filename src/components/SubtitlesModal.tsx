import { useEffect, useMemo, useRef, useState } from "react";
import { save } from "@tauri-apps/plugin-dialog";
import {
  exportGenerationSubtitles,
  getGenerationSubtitles,
} from "../api/tauri";
import { usePlayback } from "../context/PlaybackContext";
import { displayTitle } from "../lib/generationTitle";
import type { Generation, SubtitlePayload, TimedWord } from "../types";
import Icon from "./Icon";

interface Props {
  open: boolean;
  gen: Generation;
  onClose: () => void;
  onToast?: (message: string) => void;
  onError?: (message: string) => void;
}

function sanitizeFilename(input: string): string {
  let out = "";
  for (const c of input.trim()) {
    if (c.charCodeAt(0) < 32 || '<>:"/\\|?*'.includes(c)) continue;
    out += c;
  }
  return out.trim() || "napisy";
}

function useCurrentAudioMs(): number {
  const { audioRef } = usePlayback();
  const [ms, setMs] = useState(() => {
    const a = audioRef.current;
    return a ? a.currentTime * 1000 : 0;
  });

  useEffect(() => {
    const audio = audioRef.current;
    if (!audio) return;
    const sync = () => setMs(audio.currentTime * 1000);
    audio.addEventListener("timeupdate", sync);
    audio.addEventListener("seeked", sync);
    sync();

    let raf = 0;
    const tick = () => {
      if (audioRef.current) setMs(audioRef.current.currentTime * 1000);
      raf = requestAnimationFrame(tick);
    };
    raf = requestAnimationFrame(tick);

    return () => {
      cancelAnimationFrame(raf);
      audio.removeEventListener("timeupdate", sync);
      audio.removeEventListener("seeked", sync);
    };
  }, [audioRef]);

  return ms;
}

function findActiveIndex(words: TimedWord[], timeMs: number): number {
  if (words.length === 0) return -1;
  if (timeMs <= words[0].startMs) return -1;
  let lo = 0;
  let hi = words.length - 1;
  let best = -1;
  while (lo <= hi) {
    const mid = (lo + hi) >> 1;
    if (words[mid].startMs <= timeMs) {
      best = mid;
      lo = mid + 1;
    } else {
      hi = mid - 1;
    }
  }
  return best;
}

export default function SubtitlesModal({ open, gen, onClose, onToast, onError }: Props) {
  const { playing } = usePlayback();
  const currentMs = useCurrentAudioMs();

  const [payload, setPayload] = useState<SubtitlePayload | null | undefined>(undefined);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [exporting, setExporting] = useState<"srt" | "json" | null>(null);

  const wordRefs = useRef<Array<HTMLSpanElement | null>>([]);
  const activeRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (!open) return;
    let cancelled = false;
    setPayload(undefined);
    setErrorMsg(null);
    getGenerationSubtitles(gen.id)
      .then((p) => {
        if (!cancelled) setPayload(p);
      })
      .catch((e: unknown) => {
        if (!cancelled) {
          setPayload(null);
          setErrorMsg(typeof e === "string" ? e : "Nie udało się wczytać napisów.");
        }
      });
    return () => {
      cancelled = true;
    };
  }, [open, gen.id]);

  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [open, onClose]);

  const words = payload?.words ?? [];
  const activeIndex = useMemo(() => findActiveIndex(words, currentMs), [words, currentMs]);

  useEffect(() => {
    if (!open || !playing || activeIndex < 0) return;
    const span = wordRefs.current[activeIndex];
    span?.scrollIntoView({ block: "center", behavior: "smooth" });
  }, [activeIndex, open, playing]);

  if (!open) return null;

  const stem = sanitizeFilename(displayTitle(gen));

  const saveAs = async (format: "srt" | "json") => {
    if (!payload || words.length === 0) return;
    try {
      setExporting(format);
      const defaultName = format === "srt" ? `${stem}.srt` : `${stem}.words.json`;
      const filters =
        format === "srt"
          ? [{ name: "SRT (napisy)", extensions: ["srt"] }]
          : [{ name: "JSON (czasy słów)", extensions: ["json"] }];
      const dest = await save({ defaultPath: defaultName, filters });
      if (!dest) {
        setExporting(null);
        return;
      }
      await exportGenerationSubtitles(gen.id, dest, format);
      onToast?.(format === "srt" ? `Zapisano SRT: ${dest}` : `Zapisano JSON: ${dest}`);
    } catch (e) {
      const msg = typeof e === "string" ? e : "Nie udało się zapisać pliku napisów.";
      onError ? onError(msg) : setErrorMsg(msg);
    } finally {
      setExporting(null);
    }
  };

  const renderKaraoke = () => (
    <div
      ref={activeRef}
      className="subtitles-karaoke leading-relaxed text-[15px] font-medium flex flex-wrap gap-x-1.5 gap-y-1"
    >
      {words.map((w, i) => {
        const isActive = i === activeIndex;
        const isPast = activeIndex >= 0 && i < activeIndex;
        const cls = isActive
          ? "text-accent bg-accent/15 rounded px-0.5 transition-colors"
          : isPast
            ? "text-foreground/70"
            : "text-muted";
        return (
          <span
            key={`${w.startMs}-${i}`}
            ref={(el) => {
              wordRefs.current[i] = el;
            }}
            className={cls}
            data-active={isActive ? "true" : undefined}
          >
            {w.text || "\u00A0"}
          </span>
        );
      })}
    </div>
  );

  const renderEmpty = (msg: string) => (
    <div className="flex flex-col items-center justify-center text-muted text-sm py-10 gap-2">
      <Icon name="info" size={20} className="opacity-40" />
      <p>{msg}</p>
    </div>
  );

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 p-4"
      onClick={onClose}
      role="presentation"
    >
      <div
        className="w-full max-w-xl max-h-[85vh] flex flex-col bg-panel border border-border shadow-xl overflow-hidden"
        onClick={(e) => e.stopPropagation()}
        role="dialog"
        aria-modal="true"
        aria-labelledby="subtitles-modal-title"
      >
        <header className="flex items-start justify-between gap-3 px-4 py-3 border-b border-border">
          <div className="min-w-0">
            <h2 id="subtitles-modal-title" className="text-base font-semibold truncate">
              Czasy słów
            </h2>
            <p className="text-[11px] text-muted mt-1 truncate">
              {displayTitle(gen)} · {words.length} słów
            </p>
          </div>
          <button
            type="button"
            className="shrink-0 p-1 text-muted hover:text-accent transition-colors"
            onClick={onClose}
            aria-label="Zamknij"
          >
            <Icon name="close" size={16} />
          </button>
        </header>

        <div className="subtitles-modal__body p-5 min-h-[200px] max-h-[55vh] overflow-y-auto">
          {payload === undefined ? (
            <div className="flex items-center justify-center text-muted text-sm py-10 gap-2">
              <Icon name="spinner" size={16} spin />
              <span>Wczytuję napisy…</span>
            </div>
          ) : errorMsg ? (
            <div className="flex flex-col items-center justify-center text-muted text-sm py-10 gap-2">
              <Icon name="alert" size={20} className="opacity-60" />
              <p>{errorMsg}</p>
            </div>
          ) : payload === null ? (
            renderEmpty("Brak pliku napisów dla tej generacji. Asynchroniczne generacje nie zwracają czasów słów.")
          ) : words.length === 0 ? (
            renderEmpty("Plik napisów nie zawiera rozpoznanych słów.")
          ) : (
            renderKaraoke()
          )}
        </div>

        <footer className="flex flex-wrap justify-end gap-2 px-4 py-3 border-t border-border">
          <button
            type="button"
            className="btn text-sm"
            onClick={() => void saveAs("json")}
            disabled={!payload || words.length === 0 || exporting !== null}
          >
            {exporting === "json" ? (
              <span className="inline-flex items-center gap-2">
                <Icon name="spinner" size={12} spin /> Zapisuję…
              </span>
            ) : (
              "Zapisz JSON"
            )}
          </button>
          <button
            type="button"
            className="btn-primary text-sm"
            onClick={() => void saveAs("srt")}
            disabled={!payload || words.length === 0 || exporting !== null}
          >
            {exporting === "srt" ? (
              <span className="inline-flex items-center gap-2">
                <Icon name="spinner" size={12} spin /> Zapisuję…
              </span>
            ) : (
              "Zapisz SRT"
            )}
          </button>
        </footer>
      </div>
    </div>
  );
}
