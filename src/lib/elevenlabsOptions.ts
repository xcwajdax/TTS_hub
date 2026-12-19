export interface ElevenLabsSynthesisOptions {
  stability: number;
  similarity_boost: number;
  style: number;
  speed: number;
  use_speaker_boost: boolean;
}

export function defaultElevenLabsSynthesisOptions(): ElevenLabsSynthesisOptions {
  return { stability: 0.5, similarity_boost: 0.75, style: 0, speed: 1, use_speaker_boost: true };
}

export function normalizeElevenLabsSynthesisOptions(
  options: Partial<ElevenLabsSynthesisOptions> | null | undefined,
): ElevenLabsSynthesisOptions {
  const defaults = defaultElevenLabsSynthesisOptions();
  const clamp = (value: number | undefined, fallback: number, min: number, max: number) =>
    Math.min(max, Math.max(min, Number.isFinite(value) ? value! : fallback));
  return {
    stability: clamp(options?.stability, defaults.stability, 0, 1),
    similarity_boost: clamp(options?.similarity_boost, defaults.similarity_boost, 0, 1),
    style: clamp(options?.style, defaults.style, 0, 1),
    speed: clamp(options?.speed, defaults.speed, 0.7, 1.2),
    use_speaker_boost: options?.use_speaker_boost ?? defaults.use_speaker_boost,
  };
}
