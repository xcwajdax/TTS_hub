<div align="center">

<img src="docs/logotts.png" alt="TTS Hub" width="280" />

**Desktopowe studio TTS dla Windows - Google Gemini · MiniMax · ElevenLabs · Voice Box**

*Open source ([MIT](LICENSE)) · Twoje klucze API, Twoje dane, lokalne API na `127.0.0.1:8765`*

[![Tauri](https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri&logoColor=white)](https://tauri.app/)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)
[![Release](https://img.shields.io/badge/release-v0.1.0-orange)](https://github.com/xcwajdax/TTS_hub/releases/tag/v0.1.0)

[English version](README.en.md) · [Szybki start](#szybki-start) · [Co potrafi](#co-potrafi) · [Wersje aplikacji](#wersje-aplikacji) · [Dokumentacja](#dokumentacja) · [API lokalne](#api-lokalne)

</div>

<p align="center">
  <img src="docs/screenshots/main-window.png" alt="TTS Hub - edytor TTS, profile głosu, historia generacji i waveform" width="920" />
</p>

## Czym jest TTS Hub?

TTS Hub to natywna aplikacja desktopowa zbudowana w **Tauri 2 + React 18 + Rust**, która zamienia tekst na mowę przez **Google Gemini TTS**, **MiniMax**, **ElevenLabs** albo lokalny **Voice Box**. Interfejs jest po polsku, a do tego aplikacja wystawia lokalne HTTP API, które można podpiąć pod skrypty, Cursor, n8n, MCP albo własne automatyzacje.

To nie jest sam edytor do jednego promptu. W praktyce dostajesz:

- edytor tekstu z kolejką generacji, waveformem, seekiem i archiwum historii,
- profile głosu, foldery, tagi i reguły porządkowania historii,
- roleplay, czat, soundboard, voice packi, skórki UI i awatary,
- eksport audio, generację MP4 i narzędzia do pracy z lokalnymi plikami,
- dwa okna pomocnicze do szybkiej konfiguracji i odtwarzania.

## Co potrafi

- Generować mowę przez **Google Gemini**, **MiniMax**, **ElevenLabs** i **Voice Box**.
- Wybrać emocję głosu **MiniMax** bezpośrednio obok przycisku **Generuj**.
- Pracować w trybie **lokalnym** przez `http://127.0.0.1:8765` bez uwierzytelniania, tylko na tej maszynie.
- Obsługiwać **WAV** natywnie, a **MP3/OGG** przez `ffmpeg`.
- Pamiętać historię w SQLite i pozwalać ją archiwizować, tagować oraz przenosić do folderów.
- Wspierać **roleplay** i **chat** jako osobne obszary pracy.
- Oferować **soundboard** z ośmioma slotami i globalnymi skrótami Windows.
- Współpracować z **Cursor** przez hooki, skill i własny bridge MCP.
- Dawać podgląd UI w przeglądarce w trybie mock, gdy chcesz tylko obejrzeć układ.

## Wersje aplikacji

| Wariant | Co zawiera | Jak uruchomić |
|---|---|---|
| **Pełna aplikacja** | cały produkt: TTS, historia, roleplay, chat, settings, toasty, API | `npm run tauri dev` |
| **Fast Work** | lżejszy wariant z podzbiorem funkcji | `npm run dev:fast-work` / `npm run tauri:build:fast-work` |

Pełna aplikacja i Fast Work mają osobne konfiguracje Tauri, osobne wejścia Vite i osobne buildy. Nie mieszaj ich w jednym workflow.

## Szybki start

**Wymagania:**

- Windows 10 lub 11
- Node.js 18+
- Rust stable
- WebView2
- `ffmpeg` tylko jeśli chcesz eksportować MP3 albo OGG

```powershell
copy studios.env.example studios.env
npm install
npm run tauri dev
```

Po starcie aplikacja uruchamia też lokalne API pod `http://127.0.0.1:8765`.

### Jeśli chcesz tylko obejrzeć UI

Frontend Vite bez Tauri nie ma backendu, więc generacja i odtwarzanie audio nie zadziałają. Do samego podglądu użyj:

```powershell
npm run dev:mock
```

albo otwórz:

```text
http://127.0.0.1:1420?mock=1
```

### Jeśli używasz Voice Box

- Tryb zewnętrzny działa na `http://127.0.0.1:17493`.
- Tryb wbudowany można włączyć w ustawieniach aplikacji.
- Przy pierwszym użyciu warto przejść przez **Szybką konfigurację**, żeby przetestować providerów przed pierwszą generacją.

## Najważniejsze komendy

- `npm run tauri dev` - pełna aplikacja w trybie deweloperskim.
- `npm run tauri:build` - instalator pełnej aplikacji.
- `npm run tauri:build:fast-work` - instalator wariantu Fast Work.
- `npm run build` - build samego frontendu.
- `npm run build:fast-work` - build frontendu Fast Work.
- `npm run test` - testy Vitest.
- `npm run clean` - czyszczenie artefaktów builda.

## API lokalne

TTS Hub wystawia serwer HTTP na `http://127.0.0.1:8765`, ale tylko gdy działa aplikacja Tauri.

Najczęściej używane endpointy:

- `GET /health` - szybki test, czy serwis działa.
- `GET /voices` - lista głosów Gemini.
- `POST /generate` - generacja mowy.
- `GET /history` - historia generacji.
- `GET /audio/{id}` - pobranie audio.
- `GET /cursor/config` - konfiguracja integracji Cursor.

Pełna referencja: [docs/API.md](docs/API.md).

## Dokumentacja

- [docs/QUICK_SETUP.md](docs/QUICK_SETUP.md) - kreator pierwszej konfiguracji providerów.
- [docs/API.md](docs/API.md) - pełna dokumentacja lokalnego HTTP API.
- [docs/CURSOR_SKILL.md](docs/CURSOR_SKILL.md) - integracja z Cursor i korzystanie z TTS Hub jako narzędzia.
- [docs/VOICEBOX_FORK.md](docs/VOICEBOX_FORK.md) - lokalny Voice Box i stan forka backendu.
- [docs/VOICE_WORKFLOWS.md](docs/VOICE_WORKFLOWS.md) - profile głosu, soundboard, skróty i workflowy audio.
- [docs/SKINS.md](docs/SKINS.md) - skórki UI i zmienne kolorów.
- [docs/PROJECT_GUIDELINES.md](docs/PROJECT_GUIDELINES.md) - zasady pracy w repozytorium.
- [docs/PUBLICATION_READINESS.md](docs/PUBLICATION_READINESS.md) - status gotowości do publicznego release.

## Dodatkowe uwagi

- Dane runtime trafiają do `%APPDATA%\TTS_hub\` - tam są ustawienia, SQLite, archiwum i cache próbek.
- Projekt jest **MIT**, ale koszty użycia providerów API ponosisz osobno.
- `studios.env` zawiera lokalne sekrety i nie powinien trafiać do repo.

## Licencja

Kod źródłowy jest dostępny na licencji [MIT](LICENSE). Zewnętrzne usługi TTS, takie jak Google Gemini i MiniMax, mają własne zasady rozliczeń i wykorzystania.
