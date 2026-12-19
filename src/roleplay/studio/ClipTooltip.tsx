import { useEffect } from "react";
import { createPortal } from "react-dom";

interface Props {
  text: string;
  voiceName?: string;
  isPause?: boolean;
  x: number;
  y: number;
  onClose: () => void;
}

export default function ClipTooltip({ text, voiceName, isPause, x, y, onClose }: Props) {
  useEffect(() => {
    const t = window.setTimeout(onClose, 5000);
    return () => clearTimeout(t);
  }, [onClose]);

  return createPortal(
    <div
      className="fixed z-[1000] bg-panel2 border border-border rounded shadow-lg px-3 py-2 text-xs max-w-[400px] pointer-events-none"
      style={{ left: x + 12, top: y + 12 }}
      role="tooltip"
    >
      {voiceName && (
        <div className="text-[10px] text-muted mb-0.5 truncate">{voiceName}</div>
      )}
      <div className="text-heading whitespace-pre-wrap break-words">
        {isPause ? <span className="text-muted">{text}</span> : text}
      </div>
    </div>,
    document.body,
  );
}