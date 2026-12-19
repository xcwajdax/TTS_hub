import { useState } from "react";
import { probeElevenLabs, type ProbeResult } from "../../../api/tauri";
import ProbeStatus from "../../quickSetup/ProbeStatus";

interface Props { apiKey: string; envKeyAvailable: boolean; effectiveConfigured: boolean; onApiKeyChange: (v: string) => void; }

export default function ElevenLabsProviderSection({ apiKey, envKeyAvailable, effectiveConfigured, onApiKeyChange }: Props) {
  const [probing, setProbing] = useState(false);
  const [result, setResult] = useState<ProbeResult | null>(null);
  const runTest = async () => {
    setProbing(true); setResult(null);
    try {
      if (!apiKey.trim() && envKeyAvailable) {
        setResult({ ok: true, message: "Wykryto ELEVENLABS_API_KEY. Test połączenia pominięty." });
        return;
      }
      setResult(await probeElevenLabs(apiKey.trim()));
    } catch (e) { setResult({ ok: false, message: String(e) }); }
    finally { setProbing(false); }
  };
  return <div className="flex flex-col gap-4">
    {envKeyAvailable || effectiveConfigured ? <p className="text-xs text-green-400/90">ElevenLabs jest skonfigurowany.</p> : null}
    <label className="flex flex-col gap-1 text-xs text-muted">Klucz API ElevenLabs
      <input className="field font-mono text-sm" type="password" autoComplete="off" value={apiKey} onChange={(e) => onApiKeyChange(e.target.value)} placeholder={envKeyAvailable ? "Puste = ELEVENLABS_API_KEY" : "Klucz z elevenlabs.io"} />
    </label>
    <div className="flex flex-wrap items-center gap-2"><button type="button" className="btn text-xs" onClick={() => void runTest()} disabled={probing}>{probing ? "Testuję…" : "Testuj połączenie"}</button><ProbeStatus probing={probing} result={result} /></div>
    <p className="text-[11px] text-muted">Klucz jest przechowywany lokalnie. Głosy i modele pobierane są z konta ElevenLabs.</p>
  </div>;
}
