import {
  minimaxDeleteVoice,
  type MinimaxClonedVoice,
} from "../api/tauri";
import MinimaxCloneVolumeControl from "./MinimaxCloneVolumeControl";

interface Props {
  voices: MinimaxClonedVoice[];
  onVolumeChange: (voice: MinimaxClonedVoice) => void;
  onDeleted: (voiceId: string) => void;
  onError: (msg: string) => void;
  onSuccess?: (msg: string) => void;
}

export default function MinimaxClonedVoicesList({
  voices,
  onVolumeChange,
  onDeleted,
  onError,
  onSuccess,
}: Props) {
  const handleDelete = async (voiceId: string) => {
    try {
      await minimaxDeleteVoice(voiceId, "voice_cloning");
      onDeleted(voiceId);
      onSuccess?.(`Usunięto głos „${voiceId}" z konta MiniMax.`);
    } catch (e) {
      onError(String(e));
    }
  };

  return (
    <section className="flex flex-col gap-3 lg:sticky lg:top-4 lg:max-h-[calc(100vh-7rem)] lg:overflow-y-auto lg:pr-1">
      <h3 className="text-xs uppercase tracking-wide text-muted">
        Sklonowane głosy ({voices.length})
      </h3>
      {voices.length === 0 ? (
        <p className="text-xs text-muted">
          Brak sklonowanych głosów — użyj formularza po lewej.
        </p>
      ) : (
        <ul className="flex flex-col gap-2">
          {voices.map((c) => (
            <li
              key={c.voice_id}
              className="border border-border rounded-md bg-panel2/40 p-3 flex flex-col gap-2"
            >
              <div className="flex items-center justify-between gap-2">
                <div className="min-w-0">
                  <div className="text-sm font-medium truncate">{c.name}</div>
                  <div className="text-[10px] text-muted truncate">
                    {c.voice_id} · {new Date(c.created_at * 1000).toLocaleString("pl-PL")}
                  </div>
                </div>
                <button
                  type="button"
                  className="btn-ghost text-[10px] text-red-300/90 shrink-0"
                  onClick={() => void handleDelete(c.voice_id)}
                >
                  Usuń z API
                </button>
              </div>
              <MinimaxCloneVolumeControl
                voiceId={c.voice_id}
                presetVol={1}
                cloned={voices}
                onClonedUpdated={onVolumeChange}
                onError={onError}
              />
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
