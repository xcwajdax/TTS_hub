import { useEffect, useRef, useState } from "react";
import StudioIcon from "./StudioIcon";

interface Props {
  onInsert: (sec: number) => void;
  disabled?: boolean;
  cursorSec: number;
}

const MIN_SEC = 0.1;
const MAX_SEC = 30;

export default function PauseButtons({ onInsert, disabled = false, cursorSec }: Props) {
  const [customOpen, setCustomOpen] = useState(false);
  const [customSec, setCustomSec] = useState(1.0);
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    if (customOpen) inputRef.current?.focus();
  }, [customOpen]);

  const insert = (sec: number) => {
    if (disabled) return;
    const clamped = Math.max(MIN_SEC, Math.min(MAX_SEC, sec));
    onInsert(clamped);
    setCustomOpen(false);
  };

  return (
    <div className="flex items-center gap-1 border border-border rounded px-1.5 py-0.5 bg-panel/50">
      <span
        className="text-[10px] text-muted uppercase tracking-wide flex items-center gap-1"
        title={`Kursor na osi czasu: ${cursorSec.toFixed(2)}s`}
      >
        <StudioIcon name="pause" size={12} /> Pauza
      </span>
      <button
        type="button"
        className="btn btn-ghost text-xs px-1.5 flex items-center gap-1"
        onClick={() => insert(1)}
        disabled={disabled}
        title="Wstaw pauzę 1s od pozycji kursora"
      >
        <StudioIcon name="pause-1s" size={12} /> +1s
      </button>
      <button
        type="button"
        className="btn btn-ghost text-xs px-1.5 flex items-center gap-1"
        onClick={() => insert(2)}
        disabled={disabled}
        title="Wstaw pauzę 2s od pozycji kursora"
      >
        <StudioIcon name="pause-2s" size={12} /> +2s
      </button>
      <button
        type="button"
        className={`btn btn-ghost text-xs px-1.5 flex items-center gap-1 ${customOpen ? "bg-panel2" : ""}`}
        onClick={() => setCustomOpen((v) => !v)}
        disabled={disabled}
        title="Wstaw pauzę o niestandardowej długości"
      >
        <StudioIcon name="pause-add" size={12} /> Custom
      </button>
      {customOpen ? (
        <div className="flex items-center gap-1 ml-1">
          <input
            ref={inputRef}
            type="number"
            step={0.1}
            min={MIN_SEC}
            max={MAX_SEC}
            value={customSec}
            onChange={(e) => setCustomSec(Number(e.target.value))}
            onKeyDown={(e) => {
              if (e.key === "Enter") insert(customSec);
              if (e.key === "Escape") setCustomOpen(false);
            }}
            className="w-16 text-xs px-1 border border-border rounded bg-panel"
            aria-label="Długość pauzy (sekundy)"
          />
          <span className="text-[10px] text-muted">s</span>
          <button
            type="button"
            className="btn btn-primary text-xs px-1.5 flex items-center gap-1"
            onClick={() => insert(customSec)}
            title="Wstaw"
          >
            <StudioIcon name="check" size={12} /> Wstaw
          </button>
        </div>
      ) : null}
    </div>
  );
}
