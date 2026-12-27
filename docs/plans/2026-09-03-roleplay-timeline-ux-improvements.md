# Roleplay Studio — Usprawnienia UX osi czasu

**Date:** 2026-09-03
**Status:** Design (pre-implementation)
**Author:** Buuch (z Jakubem)
**Branch target:** `feat/roleplay-timeline-ux`
**Related skills:** `software-development/ttshub-development`, `superpowers:writing-plans`

---

## 1. Cel

W trybie **Roleplay → Studio** (zakładka *Oś czasu*) użytkownik pracuje z klipami audio na wielu ścieżkach i potrzebuje pełnej kontroli edycyjnej porównywalnej z mini-DAW. Obecny widok (`src/roleplay/studio/StudioView.tsx`) ma już transport play/stop, zoom i podstawowy seek, ale:

- seek działa tylko w trakcie odtwarzania (nie można swobodnie scrollować kursor po osi),
- brak możliwości wstawiania pauz,
- brak tooltipów z treścią segmentu,
- import ląduje na dowolnej istniejącej ścieżce (często "voice"),
- skróty myszki są szczątkowe (tylko Ctrl+wheel zoom, MMB pan),
- przyciski transportu są czysto tekstowe,
- nie ma szybkiego usuwania/regenerowania zaznaczonego klipu bez klikania w dolny panel.

Ten plan wprowadza 8 konkretnych poprawek, w kolejności od najważniejszych dla workflow.

---

## 2. Kontekst projektu — co już istnieje

| Komponent | Status | Uwagi |
|---|---|---|
| `src/roleplay/studio/StudioView.tsx` | ✅ istnieje | Główny widok — toolbar + ruler + lanes + dolny panel |
| `src/roleplay/studio/engine.ts` | ✅ istnieje | `StudioEngine.play(timeline, fromSec)`, `seek()` robi restart `play()` |
| `src/roleplay/studio/ClipBlock.tsx` | ✅ istnieje | Bloki z falami + uchwyty trim + drag |
| `src/roleplay/studio/ClipTooltip.tsx` | ✅ istnieje (orphaned!) | Portal-based tooltip — **nie jest nigdzie używany** |
| `src/roleplay/studio/TimeRuler.tsx` | ✅ istnieje | Ruler + grid + kursor + kliknięcie seek |
| `src/roleplay/types.ts::makePauseClip` | ✅ istnieje | Helper do tworzenia klipów `kind: "pause"` |
| Tauri `roleplay_import_audio` | ✅ istnieje | Kopiuje plik do `paths.roleplay_projects/{project_id}/import_*.{ext}` |
| Tauri `roleplay_regenerate_segment` | ✅ istnieje | Ustawia segment na PENDING i enqueue'uje |
| Tauri `roleplay_update_timeline` | ✅ istnieje | Persist `timeline_json` do DB |
| `src/roleplay/segments.ts` (segment text lookup) | ❓ do sprawdzenia | Patrz §10.1 |
| SVG ikony w `src/assets/tab-icons/` | ✅ istnieje | Wzorzec: `viewBox="0 0 16 16"`, `fill="none"`, `currentColor` |

**Insight 1:** `engine.seek()` to de facto `play(timeline, toSec)` — wystarczy więc pozwolić `handleSeek` ustawiać kursor zawsze, nawet gdy nie gramy.

**Insight 2:** `makePauseClip` jest gotowe. Brakuje tylko: (a) przycisków +1s/+2s/+Custom w toolbara, (b) funkcji rozpychającej klipy po `startSec + duration` w prawo, (c) selektora aktywnej ścieżki dla pauzy.

**Insight 3:** `ClipTooltip` jest gotowy (portal, 5s auto-close) — wystarczy go podłączyć w `ClipBlock` z hover-handlerem i lookupie tekstu segmentu.

---

## 3. Architektura wysokopoziomowa

```
StudioView
 │
 ├─ Toolbar (góra)
 │   ├─ [▶] [⏸] [⏹] ikony SVG             ← usprawnienie #6
 │   ├─ [Pauza +1s] [+2s] [+Custom…]        ← usprawnienie #2
 │   ├─ [Import audio → nowa ścieżka]       ← usprawnienie #4
 │   └─ [Zoom slider]
 │
 ├─ Timeline body
 │   ├─ TimeRuler (seek w dowolnym momencie) ← usprawnienie #1
 │   ├─ Track lanes
 │   │   └─ ClipBlock (hover → ClipTooltip)  ← usprawnienie #3
 │   └─ Mouse interactions
 │       ├─ Ctrl+Wheel = zoom (anchor at cursor)
 │       ├─ MMB drag = pan                  ← usprawnienie #5
 │       ├─ Shift+Wheel = horizontal scroll ← usprawnienie #5
 │       └─ Space + drag = pan              ← usprawnienie #5
 │
 └─ Bottom panel (selected clip)
     ├─ [Usuń klip]                         ← usprawnienie #7
     ├─ [Wygeneruj ponownie]                ← usprawnienie #8 (przeniesiony też do menu kontekstowego)
     └─ Trim / Fade / Gain (bez zmian)
```

---

## 4. Usprawnienie #1 — swobodne scroblowanie (seek when paused)

### 4.1 Problem
`handleSeek` (StudioView.tsx:493) wywołuje `engine.seek(timeline, clamped)` tylko gdy `playingRef.current === true`. Kliknięcie na ruler gdy transport nie gra — aktualizuje jedynie `cursorSec` w state, ale engine nadal wskazuje starą pozycję. Skutkuje to tym, że po `Play` audio startuje od miejsca, w którym był engine (np. koniec), mimo że użytkownik kliknął środek.

### 4.2 Rozwiązanie
Rozdzielamy dwie rzeczy:
- **Wizualny kursor** (`cursorSec`) — zawsze reaguje na kliknięcie na ruler i drag,
- **Pozycja engine** (`startOffset`) — synchronizowana przy starcie oraz przy seek w trakcie gry.

```ts
const handleSeek = useCallback((sec: number) => {
  const end = engine.getTimelineEnd(timeline);
  const clamped = Math.max(0, Math.min(end, sec));
  setCursorSec(clamped);

  if (!playingRef.current) {
    // Tylko aktualizacja wizualna — engine wznowi od tej pozycji przy Play.
    engineRef.current?.setIdlePosition(clamped); // nowa metoda (patrz §4.3)
    return;
  }
  // W trakcie gry: hot-restart z nowej pozycji.
  void engine.seek(timeline, clamped).then(() => {
    playingRef.current = true;
    setPlaying(true);
  });
}, [engine, timeline]);
```

### 4.3 Nowa metoda w `StudioEngine`
```ts
private idlePosition = 0;
setIdlePosition(sec: number) { this.idlePosition = sec; }
async play(timeline: RoleplayTimeline, fromSec = this.idlePosition) { /* … */ }
```

### 4.4 Zachowania
| Stan | Klik na ruler | Drag na ruler |
|---|---|---|
| Paused | kursor wskakuje w miejsce, nic nie gra | drag przemieszcza kursor |
| Playing | hot-seek (jak dziś) | drag przesuwa kursor na żywo |

Dodatkowo: **klik w pustą przestrzeń na lane** (nie w klip) → `handleSeek` z `sec = e.clientX / pxPerSec`. Dziś nic się nie dzieje.

---

## 5. Usprawnienie #2 — wstawianie pauz audio

### 5.1 UX flow
1. Użytkownik klika na ruler w miejscu, w którym chce pauzę → kursor ustawia się na `cursorSec`.
2. Klika jeden z przycisków toolbara: `+1s` / `+2s` / `+Custom…`.
3. Wszystkie klipy zaczynające się **po `cursorSec`** przesuwają się w prawo o `pauseDur`.
4. Na wybranej (aktywnej) ścieżce wstawiany jest `pause-clip` (`makePauseClip`).
5. Wizualny kursor zostaje na tej samej osi czasu (`cursorSec`); playhead audio startuje od tego samego miejsca.

### 5.2 Komponent paska pauz
```tsx
// src/roleplay/studio/PauseButtons.tsx
interface Props {
  onInsert: (sec: number) => void;
  cursorSec: number;
}

export default function PauseButtons({ onInsert, cursorSec }: Props) {
  const [customOpen, setCustomOpen] = useState(false);
  const [customSec, setCustomSec] = useState(1.0);
  return (
    <div className="flex items-center gap-1 border border-border rounded px-1">
      <span className="text-[10px] text-muted uppercase tracking-wide">Pauza</span>
      <button className="btn btn-ghost text-xs px-1.5" onClick={() => onInsert(1)}>+1s</button>
      <button className="btn btn-ghost text-xs px-1.5" onClick={() => onInsert(2)}>+2s</button>
      <button className="btn btn-ghost text-xs px-1.5" onClick={() => setCustomOpen(v => !v)}>
        +Custom…
      </button>
      {customOpen && (
        <div className="flex items-center gap-1 ml-1">
          <input
            type="number"
            step={0.1}
            min={0.1}
            max={30}
            value={customSec}
            onChange={e => setCustomSec(Number(e.target.value))}
            className="w-14 text-xs px-1 border border-border rounded bg-panel"
          />
          <button
            className="btn btn-primary text-xs px-1.5"
            onClick={() => { onInsert(customSec); setCustomOpen(false); }}
          >
            Wstaw
          </button>
        </div>
      )}
    </div>
  );
}
```

### 5.3 Logika wstawiania (`StudioView.tsx`)
```ts
const handleInsertPause = useCallback((pauseDur: number) => {
  if (pauseDur <= 0) return;
  const trackId = selectedTrackId ?? timeline.tracks[0]?.id;
  if (!trackId) {
    onError("Brak aktywnej ścieżki dla pauzy.");
    return;
  }
  const pause = makePauseClip(trackId, cursorSec, pauseDur);
  const newClips = timeline.clips
    .map(c => (c.startSec >= cursorSec ? { ...c, startSec: c.startSec + pauseDur } : c))
    .concat(pause)
    .sort((a, b) => a.startSec - b.startSec || a.trackId.localeCompare(b.trackId));

  void persistTimeline({ ...timeline, clips: newClips });
}, [cursorSec, selectedTrackId, timeline, persistTimeline, onError]);
```

### 5.4 Persistencja
`pause-clip` ma już `kind: "pause"` w serializacji (`types.ts:228`). Po `roleplay_update_timeline` silnik w `engine.ts::play` (linie 182–202) już obsługuje pauzy jako ciszę — nic w engine nie trzeba zmieniać.

### 5.5 Edge case
- Pauza wstawiona **dokładnie na granicy klipu** (`cursorSec === clip.startSec`): klip przesuwa się o `pauseDur` (warunek `>=`), pauza ląduje przed nim. OK.
- Pauza wstawiona **w środku klipu A**: klip A **nie** jest rozcinany — zostaje w miejscu, klipy za nim jadą w prawo. Zachowanie zgodne z „insert before cursor" — alternatywą jest split klipu (deferred do v2).

---

## 6. Usprawnienie #3 — tooltip z tekstem segmentu na hover

### 6.1 Wire-up `ClipTooltip`
Komponent `ClipTooltip.tsx` jest gotowy (portal, auto-close 5s). Trzeba go podłączyć w `ClipBlock`:

```tsx
// ClipBlock.tsx — nowe props i stan
import { useState } from "react";
import ClipTooltip from "./ClipTooltip";

interface Props {
  // …istniejące props
  tooltipText?: string;
  tooltipVoiceName?: string;
}

const [hover, setHover] = useState<{ x: number; y: number } | null>(null);

const onEnter = (e: React.MouseEvent) => setHover({ x: e.clientX, y: e.clientY });
const onLeave = () => setHover(null);
```

```tsx
return (
  <>
    <div /* …istniejący root */ onMouseEnter={onEnter} onMouseLeave={onLeave} onMouseMove={onEnter} />
    {hover && tooltipText && (
      <ClipTooltip
        text={tooltipText}
        voiceName={tooltipVoiceName}
        isPause={clip.kind === "pause"}
        x={hover.x}
        y={hover.y}
        onClose={() => setHover(null)}
      />
    )}
  </>
);
```

### 6.2 Lookup tekstu segmentu
`StudioView.tsx` ma dostęp do `project.segments` (`RoleplaySegment[]`). Trzeba zbudować mapę:

```ts
const segmentTextMap = useMemo(() => {
  const m = new Map<string, { text: string; voiceName?: string }>();
  for (const s of project.segments) {
    const profile = profiles.find(p => p.id === s.voice_profile_id);
    m.set(s.id, { text: s.text, voiceName: profile?.name });
  }
  return m;
}, [project.segments, profiles]);
```

i przekazać do każdego `ClipBlock`:

```tsx
{(() => {
  const seg = clip.segmentId ? segmentTextMap.get(clip.segmentId) : undefined;
  return (
    <ClipBlock
      …
      tooltipText={seg?.text ?? (clip.kind === "pause" ? `Pauza ${clip.durationSec.toFixed(1)}s` : "")}
      tooltipVoiceName={seg?.voiceName}
    />
  );
})()}
```

### 6.3 Zachowanie
- Hover delay: 250 ms (żeby tooltip nie latał przy przelotach).
- Pauza nie ma tekstu — pokaż `Pauza 2.0s` (np. szary placeholder).
- Maks. szerokość tooltip: `max-w-[400px]` (już ustawione).

---

## 7. Usprawnienie #4 — import audio na osobną ścieżkę

### 7.1 Problem
`handleImport` (StudioView.tsx:549) używa `timeline.tracks[0]?.id` — czyli import ląduje na pierwszej ścieżce voice'owej (np. "Kuba"), co jest mylące i psuje miks.

### 7.2 Rozwiązanie: dedykowana ścieżka „Import"
Przy pierwszym imporcie (gdy brak ścieżki `kind === "import"`) tworzona jest **nowa, osobna ścieżka** typu *import*. Ścieżka jest wizualnie wyróżniona (np. ikona, inny kolor, szersza etykieta „Import").

### 7.3 Schemat `TimelineTrack`
Nowe pole `kind: "voice" | "import"` z domyślnym `"voice"`:

```ts
// types.ts
export type TrackKind = "voice" | "import";

export interface TimelineTrack {
  id: string;
  name: string;
  kind?: TrackKind;          // <— NOWE, opcjonalne = "voice"
  voiceProfileId?: string;
  gainDb: number;
  muted: boolean;
  solo: boolean;
  effects: TrackEffect[];
}
```

`normalizeTimeline` i `timelineToJson` dodają `kind` do mapowania.

### 7.4 Implementacja `handleImport`
```ts
const handleImport = async () => {
  const picked = await open({ /* … */ });
  if (!picked) return;

  // Znajdź lub utwórz ścieżkę Import
  let importTrack = timeline.tracks.find(t => t.kind === "import");
  if (!importTrack) {
    importTrack = {
      id: `track-import-${crypto.randomUUID().slice(0,8)}`,
      name: "Import",
      kind: "import",
      gainDb: 0, muted: false, solo: false, effects: [],
    };
  }
  const nextTracks = timeline.tracks.some(t => t.kind === "import")
    ? timeline.tracks
    : [...timeline.tracks, importTrack];

  const stored = await roleplayImportAudio(project.id, picked);
  const decoded = await loadDecoded(stored);
  const clip: TimelineClip = {
    id: crypto.randomUUID(),
    trackId: importTrack.id,
    sourcePath: stored,
    startSec: timelineEnd,
    offsetSec: 0,
    durationSec: decoded.duration,
    gainDb: 0, fadeInSec: 0, fadeOutSec: 0.02,
    gainEnvelope: [],
    kind: "clip",
  };
  // …cache buffers + persistTimeline({ tracks: nextTracks, clips: [...timeline.clips, clip] })
};
```

### 7.5 UI: `TrackHeader` badge
```tsx
// TrackHeader.tsx — nowy props
{track.kind === "import" && (
  <span className="ml-1 text-[10px] bg-accent/20 text-accent px-1 rounded uppercase">
    import
  </span>
)}
```

Ścieżka import renderuje się **pod** ścieżkami voice (sortowanie: voice → import).

---

## 8. Usprawnienie #5 — bogate interakcje myszką

### 8.1 Macierz skrótów (docelowa)

| Gest | Akcja | Status |
|---|---|---|
| **Ctrl/Cmd + Wheel** | Zoom (anchor pod kursorem) | ✅ istnieje (linia 508) |
| **Wheel bez modyfikatora** | Native scroll (pion + poziom) | ✅ domyślne |
| **MMB drag** | Pan poziomy | ✅ istnieje (linia 530) |
| **Shift + Wheel** | Szybki horizontal scroll | 🆕 dodaj |
| **Space + drag** (gdziekolwiek) | Pan poziomy (alternatywa dla MMB) | 🆕 dodaj |
| **Alt + Wheel** | Skok co 1 sekundę | 🆕 opcjonalnie |
| **Klik w pustą przestrzeń lane** | Seek do tej pozycji | 🆕 dodaj (powiązane z #1) |

### 8.2 Implementacja

#### 8.2.1 Shift + Wheel
```ts
const handleWheel = (e: React.WheelEvent<HTMLDivElement>) => {
  if (!(e.shiftKey || e.ctrlKey || e.metaKey)) return;
  if (e.shiftKey && !e.ctrlKey && !e.metaKey) {
    e.preventDefault();
    const el = timelineScrollRef.current;
    if (!el) return;
    el.scrollLeft += e.deltaY;
    if (rulerScrollRef.current) rulerScrollRef.current.scrollLeft = el.scrollLeft;
    return;
  }
  // istniejący kod Ctrl+Wheel zoom
  handleTimelineWheel(e);
};
```

#### 8.2.2 Space + drag (globalny)
```ts
useEffect(() => {
  let spaceDown = false;
  let startX = 0, startScroll = 0;
  const onKey = (e: KeyboardEvent) => {
    if (e.code === "Space" && !isTyping(e.target)) {
      e.preventDefault();
      spaceDown = e.type === "keydown";
      document.body.style.cursor = spaceDown ? "grab" : "";
    }
  };
  const onDown = (e: MouseEvent) => {
    if (!spaceDown) return;
    e.preventDefault();
    const el = timelineScrollRef.current;
    if (!el) return;
    startX = e.clientX;
    startScroll = el.scrollLeft;
    const onMove = (ev: MouseEvent) => {
      el.scrollLeft = startScroll - (ev.clientX - startX);
      if (rulerScrollRef.current) rulerScrollRef.current.scrollLeft = el.scrollLeft;
    };
    const up = () => {
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", up);
    };
    window.addEventListener("mousemove", onMove);
    window.addEventListener("mouseup", up);
  };
  window.addEventListener("keydown", onKey);
  window.addEventListener("keyup", onKey);
  window.addEventListener("mousedown", onDown);
  return () => {
    window.removeEventListener("keydown", onKey);
    window.removeEventListener("keyup", onKey);
    window.removeEventListener("mousedown", onDown);
    document.body.style.cursor = "";
  };
}, []);
```

#### 8.2.3 Klik w pustą przestrzeń lane = seek
W kontenerze timeline (linia 808):
```tsx
onClick={(e) => {
  if (e.target === e.currentTarget) {
    // klik w puste tło — seek
    const rect = timelineScrollRef.current!.getBoundingClientRect();
    const sec = (e.clientX - rect.left + timelineScrollRef.current!.scrollLeft) / pxPerSec;
    handleSeek(sec);
  }
}}
```

### 8.3 Hard rule
**Zoom nigdy nie przekracza** `ZOOM_MIN..ZOOM_MAX` (4..240). **Cursor w lewo od 0** jest clampowany do 0.

---

## 9. Usprawnienie #6 — ikonki SVG na przyciskach transportu

### 9.1 Biblioteka inline SVG
Nowy folder `src/assets/studio-icons/` (wzorzec z `src/assets/tab-icons/`):
- `play.svg` — trójkąt w prawo
- `pause.svg` — dwa pionowe słupki
- `stop.svg` — kwadrat
- `import.svg` — strzałka w dół do „poziomu"
- `export.svg` — strzałka w górę z „poziomu"
- `zoom-in.svg`, `zoom-out.svg`, `zoom-fit.svg`
- `pause-1s.svg`, `pause-custom.svg` (opcjonalnie)
- `trash.svg` (dla usprawnienia #7)
- `refresh.svg` (dla usprawnienia #8)

Wszystkie 16×16, `fill="none"`, `stroke="currentColor"`, `stroke-width="1.25"` — wzorzec z `tab-roleplay.svg`.

### 9.2 Helper `<StudioIcon name="play" />`
```tsx
// src/roleplay/studio/StudioIcon.tsx
import playUrl from "../../assets/studio-icons/play.svg";
import pauseUrl from "../../assets/studio-icons/pause.svg";
// … etc

const MAP = {
  play: playUrl, pause: pauseUrl, stop: stopUrl,
  import: importUrl, export: exportUrl,
  trash: trashUrl, refresh: refreshUrl,
  "zoom-in": zoomInUrl, "zoom-out": zoomOutUrl, "zoom-fit": zoomFitUrl,
};

export default function StudioIcon({ name, size = 14, className = "" }: { name: keyof typeof MAP; size?: number; className?: string }) {
  return <img src={MAP[name]} width={size} height={size} alt="" className={`inline-block align-[-2px] ${className}`} aria-hidden />;
}
```

(Vite obsługuje import SVG jako URL out-of-the-box — `vite.config.ts`.)

### 9.3 Refactor toolbara
```tsx
<button type="button" className="btn btn-primary text-xs flex items-center gap-1"
        onClick={() => void handlePlay()} disabled={playing}>
  <StudioIcon name="play" /> Odtwórz
</button>
<button type="button" className="btn text-xs flex items-center gap-1" onClick={handleStop}>
  <StudioIcon name="stop" /> Stop
</button>
```

Analogicznie: Import, Eksport miksu, Eksport MP4, Wygeneruj ponownie, Usuń klip.

---

## 10. Usprawnienie #7 — usuwanie zaznaczonej generacji

### 10.1 API
Dwa nowe Tauri commands + dwa odpowiedniki HTTP:

#### Rust (`src-tauri/src/roleplay/commands.rs`)
```rust
#[tauri::command]
pub fn roleplay_delete_clip(
    state: State<'_, Arc<AppState>>,
    project_id: String,
    clip_id: String,
) -> Result<RoleplayProject, String> {
    let mut project = state.db.roleplay_get_project(&project_id)
        .map_err(err)?
        .ok_or_else(|| "projekt nie istnieje".to_string())?;

    let tl = crate::roleplay::queue::parse_timeline(&project.timeline_json);
    let new_clips: Vec<_> = tl.clips.iter().filter(|c| c.id != clip_id).cloned().collect();

    // Jeśli klip miał segment — segment oznaczamy jako PENDING z generation_id=None
    // (klip można potem zregenerować; nie usuwamy segmentu, bo jest w BookEditor).
    if let Some(removed) = tl.clips.iter().find(|c| c.id == clip_id) {
        if let Some(seg_id) = &removed.segment_id {
            if let Some(seg) = project.segments.iter_mut().find(|s| s.id == *seg_id) {
                seg.status = SEG_STATUS_PENDING.to_string();
                seg.generation_id = None;
                seg.error = None;
                state.db.roleplay_update_segment(seg).map_err(err)?;
            }
        }
    }

    let new_tl = crate::roleplay::queue::serialize_timeline(&RoleplayTimeline {
        tracks: tl.tracks,
        clips: new_clips,
    });
    state.db.roleplay_update_timeline(&project_id, &new_tl).map_err(err)?;
    state.db.roleplay_get_project(&project_id)
        .map_err(err)?
        .ok_or_else(|| "projekt nie istnieje".to_string())
}
```

#### JS wrapper (`src/api/tauri.ts`)
```ts
export async function roleplayDeleteClip(projectId: string, clipId: string): Promise<RoleplayProject> {
  return invoke("roleplay_delete_clip", { projectId, clipId });
}
```

### 10.2 UI
W dolnym panelu (selectedClip) — dodaj przycisk na początku:

```tsx
<button
  type="button"
  className="btn btn-danger text-xs flex items-center gap-1 ml-auto"
  onClick={async () => {
    if (!confirm(`Usunąć klip z osi czasu? Segment pozostanie w scenariuszu.`)) return;
    try {
      const p = await roleplayDeleteClip(project.id, selectedClip.id);
      onProjectChange(p);
      setSelectedClipId(null);
      onToast?.("Klip usunięty.");
    } catch (e) { onError(String(e)); }
  }}
>
  <StudioIcon name="trash" /> Usuń klip
</button>
```

Skrót klawiaturowy: **Delete** / **Backspace** gdy nic nie jest edytowane:
```ts
useEffect(() => {
  const onKey = (e: KeyboardEvent) => {
    if ((e.key === "Delete" || e.key === "Backspace") && selectedClipId && !isTyping(e.target)) {
      e.preventDefault();
      // trigger tego samego handlera co przycisk
    }
  };
  window.addEventListener("keydown", onKey);
  return () => window.removeEventListener("keydown", onKey);
}, [selectedClipId]);
```

### 10.3 Edge case: klip z `segmentId`
- Klip znika z timeline,
- Segment w DB przechodzi w `status = "pending"`, `generation_id = null`,
- Segment **nie znika ze scenariusza** (BookEditor zachowuje tekst i voice),
- Użytkownik może kliknąć „Wygeneruj ponownie" w BookEditor → pojawi się nowy klip.

---

## 11. Usprawnienie #8 — regenerowanie danego fragmentu z toolbara

### 11.1 Status quo
Przycisk „Wygeneruj ponownie" już istnieje w dolnym panelu (linia 956). Brakuje:
- Ikony `refresh.svg`,
- Skrótu klawiaturowego **R** (gdy nic nie jest edytowane i zaznaczony jest klip z `segmentId`),
- Tooltip z potwierdzeniem („Wygeneruje ponownie fragment XYZ"),
- Opcjonalnie: **regeneracja wielu zaznaczonych** (multi-select — deferred do v2, plan poniżej przewiduje tylko single).

### 11.2 Refactor istniejącego przycisku
```tsx
{selectedClip?.segmentId && (
  <button
    type="button"
    className="btn text-xs flex items-center gap-1"
    onClick={() => void roleplayRegenerateSegment(project.id, selectedClip.segmentId!).catch(onError)}
    title={`Wygeneruj ponownie: ${selectedClip.segmentId.slice(0,8)}`}
  >
    <StudioIcon name="refresh" /> Wygeneruj ponownie
  </button>
)}
```

### 11.3 Skrót **R**
```ts
useEffect(() => {
  const onKey = (e: KeyboardEvent) => {
    if (!selectedClipId) return;
    const clip = timeline.clips.find(c => c.id === selectedClipId);
    if (!clip?.segmentId) return;
    if (isTyping(e.target)) return;
    if (e.key === "r" && !e.ctrlKey && !e.metaKey) {
      e.preventDefault();
      void roleplayRegenerateSegment(project.id, clip.segmentId).catch(onError);
    }
  };
  window.addEventListener("keydown", onKey);
  return () => window.removeEventListener("keydown", onKey);
}, [selectedClipId, timeline.clips, project.id, onError]);
```

---

## 12. Nowe pliki w TTShub

| Ścieżka | Cel |
|---|---|
| `src/roleplay/studio/PauseButtons.tsx` | Komponent +1s/+2s/+Custom |
| `src/roleplay/studio/StudioIcon.tsx` | Helper `<StudioIcon name="…" />` |
| `src/assets/studio-icons/play.svg` + 10 innych | Biblioteka ikon 16×16 |
| `src/lib/isTyping.ts` | `isTyping(target): boolean` (input/textarea/contentEditable/role="textbox") |
| `docs/plans/2026-09-03-roleplay-timeline-ux-improvements.md` | ten dokument |

## 13. Zmiany w istniejących plikach

### 13.1 `src/roleplay/types.ts`
- Dodać `TrackKind` i pole `kind?: TrackKind` w `TimelineTrack`.
- Zaktualizować `normalizeTimeline` i `timelineToJson` o mapowanie `kind`.

### 13.2 `src/roleplay/studio/engine.ts`
- Dodać `private idlePosition = 0`, `setIdlePosition(sec)`.
- `play(timeline, fromSec = this.idlePosition)`.

### 13.3 `src/roleplay/studio/ClipBlock.tsx`
- Nowe props `tooltipText`, `tooltipVoiceName`.
- Hover state + render `<ClipTooltip>` (gdy tekst).

### 13.4 `src/roleplay/studio/StudioView.tsx`
- Import + użycie `PauseButtons`, `StudioIcon`.
- Nowe handlery: `handleInsertPause`, `handleDeleteClip`.
- Nowe efekty: Space+drag pan, Shift+Wheel horizontal, klik w pusty lane = seek, Delete/Backspace = usuń, R = regenerate.
- Refactor toolbara (ikony).
- Refactor importu (osobna ścieżka „Import").
- `selectedClipId` czyszczony po usunięciu.

### 13.5 `src/roleplay/studio/TrackHeader.tsx`
- Nowy props `kind` → badge „IMPORT".

### 13.6 `src/api/tauri.ts`
- Dodać `roleplayDeleteClip(projectId, clipId)`.

### 13.7 `src-tauri/src/roleplay/commands.rs`
- Nowy command `roleplay_delete_clip` (§10.1).
- Rejestracja w `lib.rs::invoke_handler`.

### 13.8 `src-tauri/src/roleplay/queue.rs`
- Wyciągnąć `parse_timeline` i `serialize_timeline` do helperów (jeśli jeszcze nie są publiczne) — używane przez nowy command.

---

## 14. Nowe Tauri commands

| Command | Sygnatura | Opis |
|---|---|---|
| `roleplay_delete_clip` | `(project_id: String, clip_id: String) -> RoleplayProject` | Usuwa klip z timeline; jeśli miał `segment_id`, ustawia segment na PENDING. |

## 15. Nowe HTTP API endpoints (mirror)

| Endpoint | Metoda | Body | Response |
|---|---|---|---|
| `/api/roleplay/{id}/clips/{clip_id}` | DELETE | — | `RoleplayProject` (po usunięciu) |

(Ścieżka w `mcp/roleplay_http.py` — wzorzec z istniejących endpointów CRUD.)

---

## 16. UI flow — podsumowanie

```
┌────────────────────────────────────────────────────────────────────────┐
│ Studio toolbar:                                                         │
│  [◀ Podsumowanie] [▶ Play] [⏹ Stop]  ⏸ Pauza kolejki  ▶ Wznów  ✕ Anuluj │
│  [⏬ Import] [⏫ Eksport] [⏫ MP4]  ⏸ Pauza +1s +2s +Custom   🔍 zoom    │
│  ☐ Wycisz podgląd                                    kolejka: 3/5      │
├──────────────┬─────────────────────────────────────────────────────────┤
│ Track headers│ TimeRuler + grid (klik = seek)                          │
│  ▸ Kuba      │                                                          │
│  ▸ Anna      │  ▓▓▓▓Klip1▓▓▓▓  ▓▓Klip2▓▓  ░░Pauza░░  ▓Klip3▓          │
│  ⬇ Import    │  ╠══ playhead ══╣                                       │
│              │  ↑ drag pan, Ctrl+wheel zoom, Shift+wheel scroll         │
├──────────────┴─────────────────────────────────────────────────────────┤
│ Selected: clip #xyz  • offset [12.4]  • dur [3.2]  • fade [0.05/0.02]  │
│ [⟲ Wygeneruj ponownie] [🗑 Usuń klip] [↺ Reset trim]   [skróty: R, Del]│
└────────────────────────────────────────────────────────────────────────┘
```

---

## 17. Error handling

| Sytuacja | Zachowanie |
|---|---|
| Brak aktywnej ścieżki przy wstawianiu pauzy | `onError("Brak aktywnej ścieżki dla pauzy.")` |
| Import pliku > 200 MB | Walidacja w Rust (`file_size > 200*1024*1024`) → błąd „Plik za duży" |
| `roleplay_delete_clip` — klip nie istnieje | 200 OK z projektem bez zmian + `onToast?.("Klip już nie istnieje.")` |
| Hover na klipie którego segment usunięto | `tooltipText = "[segment usunięty]"` (grey) |
| Engine seek w trakcie `playingRef.current = true`, ale timeline empty | `engine.stop()` + `setPlaying(false)` |

---

## 18. Testing strategy

### 18.1 Unit testy (Vitest)

| Plik | Co testujemy |
|---|---|
| `src/roleplay/types.smoke.ts` | rozszerzyć o: `normalizeTimeline` z `kind: "import"`, `timelineToJson` round-trip |
| `src/roleplay/studio/engine.smoke.ts` | `setIdlePosition` + `play()` bez argumentu startuje od idle |
| `src/roleplay/studio/PauseButtons.smoke.ts` (nowy) | przyciski emitują poprawne `sec`, custom input clamps 0.1..30 |
| `src/lib/isTyping.test.ts` (nowy) | input/textarea/contentEditable/role="textbox" → true; div → false |

### 18.2 Visual smoke (manualnie / Playwright)
- Otwórz Studio z 4 klipami.
- Kliknij środek osi czasu → kursor wskakuje.
- Kliknij „Pauza +2s" → klipy za kursorem jadą w prawo, pojawia się szary blok „Pauza 2.0s".
- Hover na klipie → tooltip z tekstem.
- Ctrl+Wheel na osi → zoom (kursor pod myszą niezmienny).
- Shift+Wheel → szybki scroll.
- Spacja + drag → pan.
- Zaznacz klip → Delete → klip znika.
- Zaznacz klip → R → toast „Regeneracja w toku".

### 18.3 E2E
- Wygeneruj 2 segmenty, zregeneruj jeden, usuń drugi, wstaw pauzę, odtwórz od początku i od środka → miks w MP4 odpowiada oczekiwaniu.

---

## 19. Phased rollout

| Faza | Zakres | Est. effort |
|---|---|---|
| **F1 (foundation)** | #1 seek-when-paused + #6 ikony SVG + #8 skrót R | 1.0 d |
| **F2 (pauzy + import)** | #2 pauzy + #4 dedykowana ścieżka Import | 1.5 d |
| **F3 (mouse + tooltip)** | #5 skróty myszki + #3 tooltip | 1.0 d |
| **F4 (CRUD)** | #7 usuwanie klipu + delete command w Rust + skrót Delete | 0.5 d |
| **Razem** | | **4.0 d** |

Rekomendacja: F1 → F2 → F3 → F4 (każda faza landuje jako osobny commit na `feat/roleplay-timeline-ux`).

---

## 20. Decyzje architektoniczne (Q&A)

**Q: Pauza rozcinająca klip vs. pauza wpychająca klipy w prawo?**
A: Wpychająca (zgodnie z briefem). Split klipu → v2 z multi-track trim UI.

**Q: Czy delete-clip powinien usuwać segment ze scenariusza?**
A: Nie. Segment zostaje w BookEditor (tekst + voice), przechodzi w `pending`. Użytkownik może zregenerować.

**Q: Multi-select klipów?**
A: Nie teraz. Wymaga zmian w engine (mix wielu selection ranges). v2.

**Q: Skróty klawiaturowe — konflikt z globalnymi?**
A: Spacja i Delete są blokowane tylko gdy `isTyping(target)`. R jest sprawdzane tylko gdy zaznaczony klip.

**Q: Czy zmiana `TimelineTrack.kind` wymaga migracji DB?**
A: Nie — `kind` jest opcjonalne w JSON. Stare timeline'y ładują się z `kind = "voice"` (default).

**Q: Dlaczego osobna ścieżka „Import", a nie marker na klipie?**
A: Ścieżka jest spójna z modelem mentalnym użytkownika (każdy DAW ma osobne ścieżki dla nagrań vs. instrumentów), łatwiej zastosować efekty/mute do całości importu, prostszy routing miks.

---

## 21. Open questions do Jakuba

1. **Czy skrót R powinien działać też w scenariuszu (BookEditor)?** — może kolidować z pisaniem. Rekomendacja: tylko w Studio.
2. **Czy import powinien automatycznie rozpoznawać nazwę pliku jako nazwę klipu/ścieżki?** — rekomendacja: tak, w polu tooltip ścieżki.
3. **Czy pauza powinna mieć swoją ścieżkę (np. ostatnia lane „Pauzy")?** — rekomendacja: nie, pauza leży na aktywnej ścieżce.
4. **Limit rozmiaru importu** — rekomendacja 200 MB; OK?

---

## 22. Następne kroki

1. Zatwierdzenie planu przez Jakuba (komentarz / LGTM).
2. Utworzenie brancha `feat/roleplay-timeline-ux` z `main`.
3. Implementacja fazy F1 (seek-when-paused + ikony + skrót R).
4. Code review po F1, potem F2…F4.
5. Po F4: smoke test manualny + Playwright visual test + aktualizacja `docs/VOICE_WORKFLOWS.md` (sekcja „Roleplay → Studio").
