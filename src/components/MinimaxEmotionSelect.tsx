import { emotionOptionsForModel } from "../lib/minimaxCapabilities";
import type { MinimaxEmotion } from "../lib/minimaxOptions";

export const MINIMAX_EMOTION_LABELS: Record<MinimaxEmotion, string> = {
  happy: "Radość",
  sad: "Smutek",
  angry: "Złość",
  fearful: "Strach",
  disgusted: "Odraza",
  surprised: "Zaskoczenie",
  calm: "Spokój",
  fluent: "Płynna mowa",
  whisper: "Szept",
};

interface Props {
  model: string;
  value: MinimaxEmotion | null | undefined;
  onChange: (emotion: MinimaxEmotion | null) => void;
  className?: string;
  disabled?: boolean;
}

export default function MinimaxEmotionSelect({ model, value, onChange, className = "field", disabled }: Props) {
  const emotions = emotionOptionsForModel(model);
  return (
    <select
      aria-label="Emocja MiniMax"
      title="Emocja głosu dla następnej generacji. Automatycznie: MiniMax dobierze emocję do tekstu."
      className={className}
      value={value ?? ""}
      disabled={disabled}
      onChange={(event) => onChange((event.target.value || null) as MinimaxEmotion | null)}
    >
      <option value="">Automatycznie</option>
      {value && !emotions.includes(value) && (
        <option value={value} disabled>{MINIMAX_EMOTION_LABELS[value]} — niedostępne w tym modelu</option>
      )}
      {emotions.map((emotion) => (
        <option key={emotion} value={emotion}>{MINIMAX_EMOTION_LABELS[emotion]}</option>
      ))}
    </select>
  );
}
