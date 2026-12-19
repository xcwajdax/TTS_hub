# TTS Hub — specyfikacja produktu

Wersja dokumentu: **0.1.0** · maj 2026

## 1. Cel produktu

**TTS Hub** to aplikacja desktopowa (Windows/macOS/Linux) do syntezy mowy przez **Google Gemini TTS**, **MiniMax**, **ElevenLabs** i lokalny **Voice Box**, z interfejsem do pracy ręcznej oraz **lokalnym API HTTP** do automatyzacji.

## 2. Stos technologiczny

| Warstwa | Technologia |
|---------|-------------|
| Shell | Tauri 2 |
| Backend | Rust (tokio, axum, rusqlite, reqwest) |
| Frontend | React 18, TypeScript, Vite, Tailwind CSS |
| TTS | Google Generative Language API (modele `*-tts*`), MiniMax, ElevenLabs, Voice Box |
| Historia | SQLite (`history.db`) |
| Konwersja audio | WAV natywnie; MP3/OGG przez `ffmpeg` |

## 3. Układ interfejsu

W pełnej aplikacji, po wybraniu MiniMax, obok przycisku **Generuj** dostępny jest selektor **Emocja**. Zmiana dotyczy bieżących ustawień syntezy i działa również przy generowaniu skrótem Ctrl+Enter. Opcja **Automatycznie** pomija `voice_setting.emotion`, pozostawiając dobór emocji MiniMax. Selektor współdzieli wartość z ustawieniami zaawansowanymi; zapisany profil głosu nie jest automatycznie nadpisywany. Lista opcji uwzględnia obsługę wybranego modelu.

Proporcje siatki (desktop):

```
┌──────────────────────────────┬─────────────┐
│  Panel główny (~75%)         │  Sidebar    │
│  · ustawienia TTS            │  (~25%)     │
│  · próbki głosów             │  Sesja /    │
│  · edytor tekstu             │  Archiwum   │
├──────────────────────────────┤             │
│  Pasek odtwarzania (~10%)    │             │
│  · waveform + sterowanie     │             │
└──────────────────────────────┴─────────────┘
```

## 4. Funkcje użytkownika

### 4.1 Generacja

- Tryb **single-speaker** lub **multi-speaker** (dialog z etykietami mówców w tekście).
- Wybór **modelu TTS** (lista z API Google + fallback lokalny).
- **~30 głosów** (Zephyr, Kore, Puck, …).
- Opcjonalny **prompt stylu** (np. „Powiedz to spokojnie szeptem”).
- Skrót **Ctrl+Enter** do generacji.
- Pasek postępu generacji (szacowany czas wg długości tekstu).
- **Profile głosu** — zapisany zestaw providera, modelu, głosu, stylu i parametrów providera; kliknięcie profilu uruchamia generację z tekstu edytora. Szczegóły: [VOICE_WORKFLOWS.md](./VOICE_WORKFLOWS.md).

### 4.2 Odtwarzanie

- **Waveform** z seekiem, czasem, głośnością i wyciszeniem; trzy tryby wizualizacji (słupki, słupki szczegółowe, linia fali), wybór w ustawieniach Wygląd, menu PPM na timeline lub domyślnie ze skórki (`preferences.timeline_view`).
- **Wybór wyjścia audio** w pasku tytułu i panelu odtwarzania; WebView2 używa `setSinkId`, a Windows ma fallback listy WASAPI. Szczegóły: [VOICE_WORKFLOWS.md](./VOICE_WORKFLOWS.md).
- Metadane: model, głos, format, statystyki tekstu (znaki, słowa, tempo).
- Nawigacja po sesji (indeks X/Y).

### 4.3 Historia

- **Sesja** — niezarchiwizowane generacje w folderze `temp/` (bieżące uruchomienie oraz poprzednie, do limitu `temp_history_max` w ustawieniach). Lista w UI jest pogrupowana po sesjach (bieżąca na górze) i datach. Bieżąca sesja nie jest obcinana przez limit; najstarsze pozycje z poprzednich uruchomień są usuwane przy przekroczeniu limitu.
- **Archiwum** — trwałe zapisy po akcji „Zapisz do archiwum”.
- Edycja tytułu, rozwijany tekst, czas względny.
- Akcje: Odtwórz, Zapisz (format z ustawień), Usuń, Pokaż w eksploratorze.
- Opcja: kliknięcie w kartę = odtwarzanie.

### 4.4 Próbki głosów

- Krótka fraza TTS per głos, **cache lokalny** per model.
- Odtwarzanie pojedynczej próbki lub **batch** wszystkich (zdarzenie postępu).

### 4.5 Ustawienia zaawansowane

- Profile **API key** (wiele kluczy + aktywny profil; fallback: `studios.env`).
- Tryb zapisu: **ręczny** / **automatyczny** do archiwum.
- Format zapisu: WAV / MP3 / OGG.
- Własne ścieżki folderów **temp** i **archive**.
- **Maks. generacji w historii sesji (temp)** — limit globalny dla poprzednich uruchomień (domyślnie 100, zakres 10–500).
- **Szybkie skróty TTS** — globalne presety dla zaznaczonego tekstu; mogą wskazywać zapisany profil głosu.
- **Rozszerzenia** — wbudowany soundboard z 8 slotami, plikami lub generacjami z historii oraz skrótami globalnymi.

## 5. Modele TTS (domyślny zestaw)

| Id API | Etykieta UI |
|--------|-------------|
| `gemini-3.1-flash-tts-preview` | Gemini 3.1 Flash TTS (Preview) |
| `gemini-2.5-flash-preview-tts` | Gemini 2.5 Flash Preview TTS |
| `gemini-2.5-pro-preview-tts` | Gemini 2.5 Pro Preview TTS |

Lista może być rozszerzana dynamicznie przez API Google.

## 6. Dane i pliki

| Ścieżka | Zawartość |
|---------|-----------|
| `%APPDATA%/TTS_hub/temp/` | Audio sesji (czyszczone przy starcie) |
| `%APPDATA%/TTS_hub/archive/` | Archiwum trwałe |
| `%APPDATA%/TTS_hub/history.db` | SQLite |
| `%APPDATA%/TTS_hub/voice_samples/` | Cache próbek głosów |
| `%APPDATA%/TTS_hub/settings.json` | Ustawienia aplikacji |
| `%APPDATA%/TTS_hub/plugins/soundboard.json` | Konfiguracja slotów soundboarda |
| `%APPDATA%/TTS_hub/plugins/soundboard/` | Kopie plików przypisanych ręcznie do soundboarda |

## 7. Lokalne API

Szczegóły: [API.md](./API.md) — port **8765**, brak auth, tylko loopback.

## 8. Wymagania niefunkcjonalne

- Generacja **asynchroniczna** (Rust) — UI nie blokuje się na czas TTS.
- Klucz API **poza repozytorium** (`studios.env`, gitignored).
- Release Rust: LTO, `opt-level = "s"`, strip symboli.

## 9. Ograniczenia znane

- Wymaga aktywnego konta Google AI Studio i limitów API.
- MP3/OGG zależą od zewnętrznego `ffmpeg`.
- API HTTP bez uwierzytelnienia — przeznaczone wyłącznie na localhost.
- Frontend w przeglądarce (sam Vite) **nie** udostępnia `invoke` Tauri — pełna funkcjonalność tylko w oknie aplikacji.

## 10. Roadmap (sugestie po v0.1)

- [x] **Profile głosu — edytor zaawansowany MiniMax** — pad XY `voice_modify` (X = `pitch` głębiej/jaśniej, Y = `intensity` mocniej/miękcej, `timbre` jako suwak) oraz studio presetów `sound_effects` (jeden efekt na żądanie). Plan: [.cursor/plans/voice-profiles-panel.plan.md](../.cursor/plans/voice-profiles-panel.plan.md).
- [x] **Voice Box — seed, chunking, normalize** — pola `voicebox_options` na profilu TTS Hub, przekazywane addytywnie przez klienta Rust (`voicebox.rs`) do `/generate`.
- [ ] **Voice Box `effects_chain`** — pedalboard DSP na serwerze Voice Box; klient TTS Hub nadal go nie wysyła (osobny kontrakt niż presety MiniMax).
- [ ] Naprawa buildu produkcyjnego TypeScript (`captureStream`).
- [ ] Testy integracyjne API.
- [ ] CI (build + lint).
- [ ] Oficjalna licencja open source.
- [ ] Instalator z podpisem kodu (Windows).
- [ ] **Node Audio Routing** — node-owy edytor routingu audio + realtime mixer (`cpal`) + wirtualny mikrofon przez auto-detekcję VB-CABLE/VoiceMeeter. Node'y: TTS / mic / file / loopback → gain / mixer / ducking / EQ-comp-gate → speakers / file / virtual mic. Plan: [.cursor/plans/node-audio-routing.plan.md](../.cursor/plans/node-audio-routing.plan.md).
- [ ] **VS Code / Cursor extension (TTS Hub)** — opcjonalna migracja cienkiej integracji z hook/skill do rozszerzenia VS Code: wykrywanie `<!-- tts-summary -->`, wywołanie lokalnego API Hub, status bar i ustawienia; logika syntezy pozostaje w aplikacji. Etapy: kryteria go/no-go → kontrakt API → MVP → współistnienie ze starym trybem → ewentualna dystrybucja VSIX. Plan: [.cursor/plans/vscode-cursor-extension.plan.md](../.cursor/plans/vscode-cursor-extension.plan.md).
