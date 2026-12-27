# Changelog

Wszystkie istotne zmiany w TTS Hub. Format zgodny z parserem powiadomień o aktualizacjach (`src-tauri/src/updater.rs`): sekcje `## What's New` trafiają do sekcji „Co nowego" w aplikacji, `## Fixed` do „Poprawki", reszta do „Inne".

Zasada: **po każdej udanej implementacji** (feature / fix / refactor z weryfikacją) dopisz wpis na górze pliku pod bieżącą datą — szczegóły w `AGENTS.md`.

## [Unreleased]

## What's New

- 2026-12-19: **Oś czasu Roleplay Studio ma wygodniejszą obsługę** — przewijanie po osi działa także w spoczynku, w oknie wstawiania pauz wybierasz długość (1 s, 2 s lub własną) i pauza jest renderowana jako cisza, a najechanie na klip pokazuje tooltip z tekstem segmentu i nazwą głosu. Zaimportowany plik trafia na osobną ścieżkę „Import”, przyciski transportu mają ikony SVG, a spacja z przeciągnięciem przesuwa widok; zaznaczony klip można usunąć albo wygenerować ponownie (`src/roleplay/studio/StudioView.tsx`, `src/roleplay/studio/PauseButtons.tsx`, `src/roleplay/studio/ClipTooltip.tsx`, `src/assets/studio-icons/`).

- 2026-11-20: **Grupy profili można zwijać**, a awatary głosów ElevenLabs i Paradee można dodawać, podmieniać i usuwać w ustawieniach awatarów (`src/components/VoiceProfilesListPanel.tsx`, `src/components/avatars/AvatarsSettingsPanel.tsx`, `src-tauri/src/avatars.rs`).

- 2026-11-20: **Modele ElevenLabs v4 i v4 Turbo** — można je teraz wybierać obok modeli v2.5; v4 korzysta z endpointu syntezy HTTP, a v4 Turbo z Text to Dialogue WebSocket. Dla v4 pokazywane są tylko obsługiwane parametry głosu (`src-tauri/src/elevenlabs.rs`, `src/components/Settings.tsx`, `src/components/TtsPresetFields.tsx`).

- 2026-11-15: **Provider ElevenLabs** — konfiguracja klucza API, pobieranie głosów i modeli z konta oraz synteza audio zapisywana w kolejce i historii. Ustawienia stabilności, podobieństwa, stylu, szybkości i wzmocnienia głosu działają także w profilach, skrótach i szybkiej generacji (`src-tauri/src/elevenlabs.rs`, ustawienia providerów).

- 2026-11-15: **Lokalny provider Paradee** — wybór czterech głosów angielskich, automatyczne profile Isabella, Heart, Puck i Fable oraz zapis generacji w historii; wymagany jest Python z pakietem `paradee` (`src-tauri/src/paradee.rs`, ustawienia providerów).

- 2026-09-19: **Czytelniejszy postęp eksportu MP4 i zatrzymywanie renderu** — pasek pokazuje faktyczny postęp ffmpeg, ETA uwzględnia zmierzoną prędkość renderowania, log aktualizuje bieżący etap zamiast dopisywać setki identycznych wpisów, a przycisk „Zatrzymaj generowanie” kończy proces bez pozostawiania zawieszonego eksportu (`src/mp4/Mp4LogPanel.tsx`, `src/mp4/useMp4Export.ts`, `src-tauri/src/video_export.rs`).
- 2026-09-19: **Rozbudowane ustawienia karaoke w Studiu MP4** — inspektor pozwala wybrać płynne wypełnianie lub podświetlanie całych słów, czcionkę, kolory tekstu, aktywnego słowa i tła oraz krycie tła. Projekt reaguje na zmiany na żywo, a te same wartości są używane przez finalny eksport MP4 (`src/components/video/VideoLayerInspector.tsx`, `src-tauri/src/minimax_subtitles.rs`).
- 2026-09-18: **Studio MP4 ma układ edytora skupiony na płótnie** — szablony i warstwy są w lewej kolumnie, płótno lub gotowy wynik w centrum, a właściwości oraz log eksportu w prawej. Podgląd źródłowej generacji z awatarem, tekstem, metadanymi i odtwarzaniem pozostaje u góry, natomiast powtórzony odtwarzacz w dolnej belce został usunięty.
- 2026-09-18: **Eksport MP4 jest dostępny w stałej belce akcji** — przyciski generowania, kopiowania i zapisu pozostają pod ręką bez zajmowania osobnej kolumny edytora.
- Studio MP4 pokazuje obok szablonu podgląd wideo przypisanego do bieżącej generacji i odświeża go po udanym eksporcie.
- Tryb mockup ładuje przykładowy szablon i istniejące wideo, dzięki czemu można zweryfikować układ bez uruchamiania Tauri.
- Canvas szablonu otwiera się domyślnie w skali 100%, a jego podgląd i wygenerowane wideo są wyrównane od góry oraz zachowują te same proporcje.

- 2026-09-13: **Animowane logo w ustawieniach** — zapętlona, przezroczysta animacja znaku aplikacji jest teraz wyśrodkowana nad przeglądem sekcji ustawień.
- 2026-09-13: **Belka profilu mieści się w dwóch rzędach** — kontrolki TTS są teraz obok nazwy profilu, a komplet parametrów tworzy krótką, poziomą listę w drugim rzędzie. Przy mniejszej szerokości lista przewija się poziomo bez widocznego paska, z bezpiecznym odstępem od prawej krawędzi.
- 2026-09-13: **Czytelniejsza belka aktywnego profilu głosu** — dane wybranego profilu, wcześniej dostępne po kliknięciu awatara, są stale widoczne w zwartej karcie obok nazwy głosu. Z karty można bezpośrednio przejść do profili głosu.
- 2026-09-13: **Emocja MiniMax przed generacją** — wybór emocji jest dostępny obok przycisku „Generuj”, bez otwierania ustawień zaawansowanych. Polskie nazwy i opcja „Automatycznie” są wspólne dla edytora, ustawień oraz profili głosu.
- **MiniMax — podgląd i eksport czasów słów w playback-bar**: dla generacji z providerem `minimax` pojawia się przycisk „Czasy" obok „Tekst" w `WaveformPlayer`. Otwiera modal z widokiem karaoke — aktywne słowo jest wyróżnione i auto-scrolluje się do środka okna podczas odtwarzania; zsynchronizowane z `audioRef.currentTime` (płynny rAF). Stopka udostępnia eksport `Zapisz JSON` (znormalizowana lista `{ text, startMs, endMs }`) i `Zapisz SRT` (kompatybilny z `ffmpeg -vf subtitles=`). Backend czyta sidecar `{id}_subtitles.json` zapisywany od dawna przez `job_queue.rs` i parsuje go przez istniejący `minimax_subtitles::parse_minimax_subtitles_with_duration`, więc nie ma zmian w schemacie DB. Nowe komendy: `get_generation_subtitles`, `export_generation_subtitles` (`src-tauri/src/commands.rs`). Nowy modal: `src/components/SubtitlesModal.tsx`. Asynchroniczne generacje (ścieżka `generate_audio_async`) nadal nie mają sidecara — modal pokazuje wtedy stosowny pusty stan zamiast błędu.
- **MiniMax — poprawione usuwanie głosów**: endpoint `DELETE /minimax/voices/:voice_id` wymaga teraz query parametru `voice_type` (`voice_cloning` dla klonów z `voice_clone`, `voice_generation` dla głosów z `voice_design`). HTTP wrapper i Tauri command `minimax_delete_voice` przekazują tę wartość do backendu, dzięki czemu usuwanie sklonowanych głosów z UI nie kończy się błędem `2013 invalid params, voice_type`.

## Fixed

- 2026-12-27: **Ikony interfejsu wracają w zainstalowanej aplikacji** — polityka CSP zezwala teraz na obrazy `data:` i `blob:`, więc ikony SVG dołączane do bundla nie są już blokowane przez WebView (`src-tauri/tauri.conf.json`).

- 2026-12-27: **Koniec cyklicznego migania okna konsoli i zawieszania aplikacji** — sprawdzanie dostępności PowerShell jest cache'owane na czas życia procesu i uruchamiane z ukrytym oknem (`CREATE_NO_WINDOW`), a status integracji Cursor działa asynchronicznie poza wątkiem UI, zamiast co 10 sekund startować `pwsh.exe` (`src-tauri/src/cursor_integration.rs`, `src-tauri/src/commands.rs`).

- 2026-11-20: **Import profili głosu kompiluje się z ustawieniami ElevenLabs** — format paczki przenosi teraz opcje syntezy ElevenLabs, zachowując kompatybilność ze starszymi paczkami (`src-tauri/src/voice_pack.rs`).

- 2026-11-15: **Paradee wybiera właściwy interpreter Python** — provider sprawdza interpretery z PATH i używa tego, który ładuje pakiet Paradee wraz z zależnościami; można też wskazać go przez `TTSHUB_PYTHON` (`src-tauri/src/paradee.rs`).

- 2026-09-23: **Czystszy start developerski Tauri** — usunięto nieużywany kod i importy Rust, a kod uruchomieniowy Fast Work jest kompilowany tylko dla tego wariantu. Pomocnicze katalogi Cargo nie wywołują już przebudów; przygotowanie istniejącego sidecara nie zapisuje go ponownie (`src-tauri/.taurignore`, `scripts/setup-dev-voicebox-sidecar.js`).
- 2026-09-23: **Odblokowywanie aplikacji uwzględnia alternatywny katalog Cargo** — skrypt startowy poprawnie rozpoznaje ścieżkę pliku wykonywalnego i zamyka pozostawioną instancję również przy ustawionym `CARGO_TARGET_DIR`, zapobiegając konfliktom portu API i skrótów (`scripts/unlock-dev-exe.js`).
- 2026-09-23: **Przywrócono kompilację testów Rust** — dane testowe generacji i profili głosowych zawierają brakujące pola aktualnych modeli.

- 2026-09-23: **Animowany baner jest uwzględniany w eksporcie MP4** — zapis, schowek, podgląd szablonu i Roleplay wyszukują animację w zasobach aplikacji. Brakujący plik zgłasza czytelny błąd zamiast znikać z filmu; stare rendery są odświeżane.

- 2026-09-13: **Pierwsza synteza aktywuje klon MiniMax** — kolejka nie odrzuca już głosu tylko dlatego, że `get_voice` pomija nieaktywne klony; identyfikator weryfikuje API syntezy.
- 2026-09-13: **Świeże klony MiniMax pozostają dostępne w profilach po synchronizacji** — API zwraca je dopiero po pierwszej syntezie, więc aplikacja zachowuje lokalnie potwierdzone klony przez okres aktywacji (7 dni). Po pojawieniu się głosu w API ponownie obowiązuje zwykła synchronizacja. Nieprawidłowy voice_id jest odrzucany przed uploadem.
- 2026-09-13: **Usunięto filtry tekstu z interfejsu aplikacji** — belka edytora, szybka generacja, skróty, ustawienia i toasty odtwarzania nie pokazują już presetów ani reguł filtrów, dzięki czemu obszar generowania jest prostszy i mniej rozproszony.
- 2026-09-13: **Czasy słów MiniMax nie zlepiają już całego tekstu w jeden wpis** — parser zachowuje teraz czasowe tokeny spacji zwracane przez `subtitle_type: "word"` i używa ich jako granic słów. Eksport JSON/SRT oraz podgląd „Czasy” zachowują osobne słowa z właściwymi przedziałami czasowymi (`src-tauri/src/minimax_subtitles.rs`, `src-tauri/src/http_api.rs`).
- **Karaoke w eksportach MP4 zachowuje oryginalny tekst TTS**: warstwa wyświetla teraz treść zapisaną przy generacji, a z pliku MiniMax JSON pobiera wyłącznie timing. Podział MiniMax na fonemy lub normalizacja tekstu przez providera nie zmieniają już napisów widocznych w filmie (`src-tauri/src/minimax_subtitles.rs`, `src-tauri/src/video_export.rs`).
- **Klonowanie głosu MiniMax raportowało sukces bez tworzenia głosu**: `MinimaxClient::clone_voice` sprawdza teraz `base_resp.status_code` (analogicznie do `design_voice` / `delete_voice`). Wcześniej kod akceptował HTTP 200 nawet gdy MiniMax zwracał kod aplikacyjny inny niż `0` (np. `2038 No cloning permission` dla niezweryfikowanego konta) — toast pokazywał „Dodano głos XXX", a głos nie powstawał na koncie.
- **Upload pliku do MiniMax ignorował błędy aplikacyjne**: `MinimaxClient::upload_voice_file` waliduje teraz `base_resp.status_code`, dzięki czemu rate-limit (`1002`), brak salda (`1008`) czy błędny klucz API (`1004` / `2049`) nie przechodzą dalej jako cichy sukces.
- **Klonowanie MiniMax — upload z błędnym MIME typem**: Content-Type uploadowanego pliku audio jest teraz wybierany na podstawie rozszerzenia (`audio/mpeg` dla mp3, `audio/mp4` dla m4a, `audio/wav` dla wav) zamiast zawsze `audio/mpeg`. Pliki `.wav` / `.m4a` były odrzucane przy uploadzie przed wysłaniem `voice_clone`, więc klony nie powstawały mimo pozornie poprawnej odpowiedzi.
- **Klonowanie MiniMax — częściowy `clone_prompt`**: pole `clone_prompt` jest wysyłane tylko gdy użytkownik dostarczył **oba** wymagane pola (`prompt_audio` + `prompt_text`). Wcześniej samo `prompt_audio` łamało kontrakt API i skutkowało błędem 2013.
- **Klonowanie MiniMax — payload zgodny z oficjalnym przykładem**: pola `need_noise_reduction` / `need_volume_normalization` dodawane są tylko gdy ustawione na `true` (reszta identyczna z Python SDK).

## Other

- 2026-09-13: odświeżono [README.md](README.md), żeby lepiej opisywał aktualny zakres aplikacji, wariant Fast Work, lokalne API, szybki start i główne dokumenty projektu.
- 2026-09-13: dodano [README.en.md](README.en.md) jako pełną angielską wersję strony głównej projektu i link z polskiego README.

## [0.1.0] — 2026-05-23

Pierwszy publiczny release (pre-release). Windows x64, NSIS + MSI, MIT.

### What's New

- **Providery TTS**: Google Gemini TTS, MiniMax, lokalny Voice Box (zewnętrzny serwer na `:17493`).
- **Wielozakładkowy edytor** z kolejką generacji, waveformem z seekiem, karaoke inline (MiniMax), archiwum historii i folderami.
- **Roleplay i czat głosowy** — wielogłosowe skrypty, sesje z agentem, studio timeline z miksem i eksportem MP4.
- **Integracje**: lokalne REST API na `http://127.0.0.1:8765` (Cursor skill + hooki, MCP server, n8n, skrypty), globalne skróty Windows, pakiety głosów.
- **Skórki UI**: VIBELIFE, Matrix, Light Zen (`skins/`).
- **Profile głosu** — pad XY MiniMax `voice_modify` (jasność × siła), studio presetów `sound_effects`, pola Voice Box seed/chunking/normalize w kliencie Rust.
- **Quick Setup wizard** — włączanie providerów z testem połączenia przed pierwszą generacją.
- **Voice Box fork** backendu `jamiepine/voicebox` v0.4.1 w `voicebox-backend/` (przygotowanie pod sidecar w instalatorze).

### Fixed

- Sanityzacja lokalnych ścieżek Windows w commitach (`docs/PRIVACY_DISCLOSURE.md`).

### Other

- Dokumentacja: `docs/SPECIFICATION.md`, `docs/API.md`, `docs/CURSOR_SKILL.md`, `docs/VOICEBOX_FORK.md`, `docs/PROJECT_GUIDELINES.md`.
- CI: Voicebox backend compile + `cargo test voicebox_server` na Ubuntu (`.github/workflows/voicebox-backend.yml`).

[Unreleased]: https://github.com/xcwajdax/TTS_hub/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/xcwajdax/TTS_hub/releases/tag/v0.1.0
