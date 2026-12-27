# Avatar MP4 Layer (South Park puppet-mouth)

**Date:** 2026-09-01
**Status:** Design (pre-implementation)
**Author:** Buuch (with Jakub)
**Branch target:** `feat/avatar-mp4-layer`
**Related skills:** `software-development/ttshub-development`, `superpowers:brainstorming`, `superpowers:writing-plans`

---

## 1. Cel

Warstwa animowanego awatara nałożona na wygenerowany MP4 z TTShub. Mechanika stylu animacji "kanadyjczyków z South Park":

- Statyczna dolna połowa awatara (broda, szyja, body)
- Górna połowa (głowa) podskakuje i obraca się z prostą fizyką (impuls + grawitacja + tłumienie)
- Animacja triggerowana per-słowo z timed-word subtitles (już generowanych przez MiniMax `subtitle_type=word_streaming`)
- Synchronizacja ust (otwarcie/zamknięcie) per-fonem aktywnego słowa

**Awatar źródłowy:** per-voice (Kuba wybrał tę opcję), rezolwowany z `avatars/voices/{provider}/{voice_id}.jpg` — wzorzec z istniejącego `avatars.rs`.

**Output:** MP4 z awatarem w tle + audio + (opcjonalnie) napisy. H.264, AAC, square 720x720 (rozszerzalne do 1080x1080/vertical 1080x1920).

---

## 2. Kontekst projektu — co już istnieje

| Komponent | Status | Uwagi |
|---|---|---|
| `src-tauri/src/avatars.rs` | ✅ istnieje | `voice_avatar_path()`, `AVATAR_SIZE=512`, JPG w `paths.avatars/voices/{provider}/{voice_id}.jpg` |
| `src-tauri/src/audio.rs::ensure_ffmpeg` | ✅ istnieje | Walidacja ffmpeg w PATH; wzorzec do skopiowania |
| `src-tauri/src/subtitle_export.rs` | ✅ istnieje (2026-09-01) | **Wzorzec architektoniczny** — pure I/O, `SubtitleExportMode`, `SubtitleRenderOptions`, progress callback, hard/soft subs |
| `src-tauri/src/minimax_subtitles.rs` | ✅ istnieje | `parse_minimax_subtitles_with_duration()`, `format_srt()`, `TimedWord` struct |
| `src-tauri/src/video_export.rs` | ✅ istnieje | `probe_audio_duration_ms()` |
| `src/hooks/useAvatars.ts` | ✅ istnieje | `useVoiceAvatar(provider, voiceId)` — hook do pobierania awatara |
| `src/api/tauri.ts::getVoiceAvatar` | ✅ istnieje | Tauri command wrapper |
| Tauri command `export_mp4_with_subtitles` | ✅ istnieje (2026-09-01) | `subtitle_export.rs::export_mp4_with_subtitles()` |

**Insight:** Avatar layer powinien być zbudowany jako **brat `subtitle_export.rs`** — ten sam wzorzec (pure I/O, options struct, progress callback, hard/soft modes), ten sam flow (audio + srt → MP4). Nie wymyślam nowej architektury — kopiuję wzorzec.

---

## 3. Architektura wysokopoziomowa

```
generation (audio.mp3 + subtitles.json + voice_id)
 │
 │ voice_id → avatars::voice_avatar_path(provider, voice_id)
 │ fallback → avatars::source_avatar_path("http") jeśli brak voice-avatar
 │
 ▼
 AvatarPipeline.render(generation, options)
 │
 ├─ 1. AvatarSplit::split(jpg, mouth_y_ratio)
 │       └→ temp/{generation_id}/avatar_top.png, avatar_bottom.png
 │       └→ mouth_y_pixel = (int)(H * mouth_y_ratio)
 │
 ├─ 2. MouthPhysicsSimulator::simulate(words, fps=30, params)
 │       └→ Vec<Frame> = [{t_ms, top_y_offset_px, top_rotation_deg, mouth_open_px}]
 │
 ├─ 3. AvatarFrameEncoder::encode(top_png, frames, mouth_y_pixel)
 │       └→ temp/{generation_id}/avatar_top_anim.mp4 (animowany overlay)
 │
 ├─ 4. FFmpegComposite::composite(top_anim.mp4, bottom.png, audio.mp3, srt)
 │       └→ archive/{generation_id}_avatar.mp4  (final output)
 │
 ▼
 UI: "Renderuj MP4 z avatarem" → progress bar → preview / open folder
```

---

## 4. Avatar split (klucz techniczny)

### 4.1 Wybór podejścia do ustalenia `mouth_y_pixel`

| Podejście | Plusy | Minusy |
|---|---|---|
| A. Hardcoded `0.55` | Zero UI | Słaby dla twarzy z brodą/włosami |
| B. Auto-detect face landmark (mediapipe Rust) | Precyzyjne | +200MB binary, complex build |
| C. **Manual slider per voice** | Kontrola artystyczna, szybki start | Kuba stroi raz |

**Decyzja: C** (manual slider, default `0.55`, zapisywany w voice_profile).

### 4.2 Implementacja splitu

```rust
// src-tauri/src/avatar_split.rs
pub struct AvatarSplitResult {
    pub top_path: PathBuf,         // PNG z głową
    pub bottom_path: PathBuf,      // PNG z dołem
    pub mouth_y_pixel: u32,        // y-coordinate granicy
    pub width: u32,
    pub height: u32,
}

pub fn split_avatar(
    source_jpg: &Path,
    out_dir: &Path,
    stem: &str,
    mouth_y_ratio: f32,
) -> Result<AvatarSplitResult> {
    // 1. Wczytaj JPG → image::open
    // 2. clamp mouth_y_ratio do [0.1, 0.9]
    // 3. mouth_y_pixel = (h * mouth_y_ratio).round()
    // 4. Wytnij dwa podobrazy (image::imageops::crop)
    // 5. Zapisz jako PNG obok siebie w out_dir/{stem}_top.png i _bottom.png
    // 6. Zwróć AvatarSplitResult
}
```

**Dependencja:** `image` crate — już w `Cargo.toml` (linia `image = "..."`).

**Wymiar wyjściowy:** docelowo **1024×1024** (square, dobra rozdzielczość dla TikTok/Reels); upscaling z 512×512 zachowuje ostrość.

---

## 5. Fizyka puppet-mouth (serce efektu)

### 5.1 Źródło ruchu

`subtitle_type=word_streaming` z MiniMax → `TimedWord { start_ms, end_ms, text }`. Iteracja po tych wordach = profil ruchu głowy.

**Bonus:** jeśli `subtitle_enable=false`, fallback — wykrywamy aktywność audio przez amplitude envelope (RMS w 30ms oknach). Suboptymalne (gorsza synchronizacja ust), ale działa.

### 5.2 Parametry fizyki (per-voice profile)

```rust
pub struct MouthPhysicsParams {
    /// Prędkość reakcji na nowe słowo (ms). 30=snappy, 80=ciężkie.
    pub reaction_time_ms: f32,
    /// Jak mocno góra podskakuje per słowo (px). 8-15=subtelne, 25-40=komiczne.
    pub bounce_amplitude_px: f32,
    /// Obrót góry (stopnie). 2-4°=realistyczny, 6-10°=exaggerated SP.
    pub rotation_deg: f32,
    /// Tarcie obrotu (0..1). 0.85=szybko wraca, 0.65=buja się.
    pub rotation_damping: f32,
    /// Grawitacja przy powrocie (px/s²). 800=normalna, 400=moon.
    pub gravity_y: f32,
    /// Bezwładność (1.0=standard).
    pub mass: f32,
    /// Pivot point rotation (y-fraction, 0=szczyt głowy, 1=podbródek).
    pub pivot_y_ratio: f32,
    /// Per-word random seed dla reproducibility.
    pub rng_seed: u64,
}
```

**Domyślne wartości** (zapisz w `voice_profiles.rs::VoiceProfile`):
```rust
mouth_physics: MouthPhysicsParams {
    reaction_time_ms: 50.0,
    bounce_amplitude_px: 18.0,
    rotation_deg: 4.0,
    rotation_damping: 0.85,
    gravity_y: 700.0,
    mass: 1.0,
    pivot_y_ratio: 0.85,    // pivot blisko podbródka — naturalny pivot SP
    rng_seed: 42,
}
```

### 5.3 Algorytm symulacji

```rust
// src-tauri/src/avatar_physics.rs

pub struct Frame {
    pub t_ms: u64,
    pub top_y_offset_px: f32,    // ujemne = w górę
    pub top_rotation_deg: f32,
    pub mouth_open_px: f32,      // 0..max_mouth_open
}

pub fn simulate(
    words: &[TimedWord],
    duration_ms: u64,
    fps: u32,                     // 30 standard
    params: &MouthPhysicsParams,
) -> Vec<Frame> {
    let frame_dt_ms = 1000.0 / fps as f64;
    let total_frames = (duration_ms as f64 / frame_dt_ms).ceil() as usize;
    let mut rng = SmallRng::seed_from_u64(params.rng_seed);
    
    let mut frames = Vec::with_capacity(total_frames);
    let mut vy: f32 = 0.0;
    let mut vrot: f32 = 0.0;
    let mut rot: f32 = 0.0;
    let mut last_word_idx: Option<usize> = None;
    
    for frame_i in 0..total_frames {
        let t_ms = (frame_i as f64 * frame_dt_ms) as u64;
        
        // 1. Aktywne słowo
        let active_word = words.iter().find(|w| t_ms >= w.start_ms && t_ms < w.end_ms);
        
        // 2. Impuls na nowe słowo
        if let Some(w) = active_word {
            let idx = words.iter().position(|x| x.text == w.text && x.start_ms == w.start_ms).unwrap();
            if last_word_idx != Some(idx) {
                // Nowe słowo — impuls
                let sign: f32 = if rng.gen_bool(0.5) { 1.0 } else { -1.0 };
                let amp = params.bounce_amplitude_px + rng.gen_range(-3.0..3.0);
                vy -= amp;                                    // impulse w górę
                vrot += sign * params.rotation_deg;           // impulse rotacji
                last_word_idx = Some(idx);
            }
        }
        
        // 3. Fizyka (Euler integration)
        let dt = frame_dt_ms / 1000.0;
        vy += params.gravity_y * dt / params.mass;
        rot += vrot * dt;
        
        // 4. Tarcie
        vy *= 0.92_f32.powf(dt * 60.0);    // ~0.92 per frame @ 60fps
        vrot *= params.rotation_damping.powf(dt * 60.0);
        
        // 5. Clamp
        let top_y_offset_px = vy.clamp(-30.0, 5.0);
        let top_rotation_deg = rot.clamp(-15.0, 15.0);
        
        // 6. Mouth open per fonem aktywnego słowa
        let mouth_open_px = match active_word {
            None => 0.0,
            Some(w) => classify_phoneme(&w.text, t_ms - w.start_ms, w.end_ms - w.start_ms),
        };
        
        frames.push(Frame { t_ms, top_y_offset_px, top_rotation_deg, mouth_open_px });
    }
    
    frames
}

fn classify_phoneme(word: &str, offset_ms: u64, total_ms: u64) -> f32 {
    // Heurystyka: jeśli word zawiera samogłoskę i jesteśmy w środku → 1.0
    // Jeśli słowo się kończy → 0.3 (zamknięcie ust)
    // Jeśli cisza między słowami → 0.0
    let mid = total_ms / 2;
    let vowels = ['a', 'e', 'i', 'o', 'u', 'y', 'ą', 'ę', 'ó'];
    let lower = word.to_lowercase();
    let has_vowel = lower.chars().any(|c| vowels.contains(&c));
    
    if !has_vowel { return 0.4; }
    if offset_ms < total_ms / 3 || offset_ms > 2 * total_ms / 3 { return 0.5; }
    1.0
}
```

**Prostszy fallback:** zamiast fonemów — użyj `volume envelope` z audio (RMS w każdym frame). Głośniej = bardziej otwarte usta.

---

## 6. Frame encoder (animowany top half)

### 6.1 Podejście

Per-frame PNG overlay w ffmpeg `filter_complex` jest zbyt wolny (setki inputów dla 30s klipu = 900 PNG). Lepsze podejście:

1. **Wariant A (rekomendowany):** Rust renderuje animowany MP4 top-half klatka-po-klatce z pomocą biblioteki video-encoder (np. `rav1e`, `x264-sys` — zbyt ciężkie) — **odrzucam**.

2. **Wariant B (rekomendowany):** Użyj `ffmpeg` z `geq` filter + loop input — renderuj top half z formula generowaną per-frame:
   ```bash
   ffmpeg -loop 1 -i top.png -t {duration} \
     -vf "rotate={rotation*PI/180}:ow=512:oh=512:c=none:fillcolor=black@0" \
     -r 30 -pix_fmt yuv420p \
     top_anim.mp4
   ```
   ALE rotation jest stała — nie działa dla animacji. ❌

3. **Wariant C (REKOMENDOWANY FINALNIE):** Wygeneruj **sekwencję PNG** do temp dir (tylko jeśli zmiana klatka-do-klatki; przy 30fps 30s klipu = 900 PNG, ~50MB dysk), potem `ffmpeg -framerate 30 -i frame_%05d.png -c:v libx264 -pix_fmt yuv420p top_anim.mp4`. Minus: dysk. Plus: prosto i niezawodnie.

4. **Wariant D (najlepszy):** Nowa zależność `image` + `x264-sys` do bezpośredniego enkodowania w Rust, bez ffmpeg dla animacji. Czysty, ale +dependency.

**Decyzja: C** (PNG sequence → ffmpeg), analogicznie do wzorca z `subtitle_export.rs` (który używa ffmpeg do złożenia). Kuba może wyczyścić temp/ po renderze.

### 6.2 Nowy moduł: `avatar_render.rs`

```rust
pub fn render_avatar_overlay_frames(
    top_png: &Path,
    bottom_png: &Path,
    frames: &[Frame],
    mouth_y_pixel: u32,
    out_dir: &Path,
    fps: u32,
) -> Result<PathBuf> {
    // 1. Wczytaj top_png i bottom_png (image::open)
    // 2. Dla każdego Frame:
    //    - Skopiuj bottom_png (statyczny)
    //    - Wytnij odpowiedni wycinek z top_png przesunięty o top_y_offset_px
    //    - Opcjonalnie obróć top_png o top_rotation_deg wokół (cx, mouth_y*pivot_y_ratio)
    //    - Narysuj "mouth_open" ellipse na granicy (jeśli > 0)
    //    - Skomponuj bottom + shifted_top
    //    - Zapisz jako PNG do out_dir/frame_{:05}.png
    // 3. Zwróć out_dir (ścieżka do sekwencji)
}

pub fn encode_frames_to_mp4(
    frames_dir: &Path,
    fps: u32,
    audio_path: &Path,
    dest: &Path,
    width: u32,
    height: u32,
) -> Result<()> {
    ensure_ffmpeg()?;
    Command::new("ffmpeg")
        .arg("-y").arg("-framerate").arg(fps.to_string())
        .arg("-i").arg(frames_dir.join("frame_%05d.png"))
        .arg("-i").arg(audio_path)
        .arg("-c:v").arg("libx264").arg("-pix_fmt").arg("yuv420p")
        .arg("-c:a").arg("aac").arg("-b:a").arg("192k")
        .arg("-shortest")
        .arg(dest)
        .output()?;
    Ok(())
}
```

**Uwaga:** operacje na obrazkach w Rust z `image` crate są powolne (~30-50ms per frame przy 1024×1024). Dla 30s klipu = ~900 ramek × 40ms = 36s renderowania. Akceptowalne.

---

## 7. Finalna kompozycja (ffmpeg composite)

```bash
ffmpeg -y \
  -i avatar_top_anim.mp4 \
  -i avatar_bottom.png \
  -i audio.mp3 \
  -i subtitles.srt \
  -filter_complex "
    [1:v]loop={duration}:1:0,trim=0:{duration},scale=1024:1024,format=yuva420p[bot];
    [0:v][bot]overlay=0:0:shortest=1,
            subtitles=subtitles.srt:force_style='FontName=Inter,FontSize=24,PrimaryColour=&HFFFFFF&'
    [v];
    [v]format=yuv420p[vout]
  " \
  -map "[vout]" -map 2:a \
  -c:v libx264 -preset medium -crf 23 \
  -c:a aac -b:a 192k \
  -shortest \
  archive/{id}_avatar.mp4
```

**Tryby (mirror wzorca z `SubtitleExportMode`):**
- `AvatarExportMode::SoftSubs` — napisy w `mov_text`, kontener MP4
- `AvatarExportMode::HardBurn` — napisy wypalane w piksele (overlay z subtitle_export)
- `AvatarExportMode::NoSubs` — bez napisów

---

## 8. Nowe pliki w TTShub

```
src-tauri/src/
├── avatar_layer.rs          # ORKIESTRATOR: split → simulate → render → composite
├── avatar_split.rs          # JPG → top/bottom PNG
├── avatar_physics.rs        # MouthPhysicsParams + simulate()
└── avatar_render.rs         # frame-by-frame PNG + ffmpeg encode

src/components/avatar/
├── AvatarExportPanel.tsx    # UI: mouth_y slider, physics, "Render" button
├── AvatarSplitPreview.tsx   # preview top/bottom overlay z sliderem
└── PhysicsParamsForm.tsx    # edycja parametrów fizyki

src/lib/
└── avatarProfiles.ts        # TS typy dla ustawień per-voice

docs/plans/2026-09-01-avatar-mp4-layer-design.md   # TEN PLIK
docs/plans/2026-09-01-avatar-mp4-layer-plan.md     # TODO: implementation plan (writing-plans skill)
```

---

## 9. Zmiany w istniejących strukturach

### 9.1 `voice_profiles.rs` — dodaj pola

```rust
pub struct VoiceProfile {
    // ... istniejące pola ...
    
    /// Default 0.55. Slider per-voice w UI.
    #[serde(default = "default_mouth_y_ratio")]
    pub mouth_y_ratio: f32,
    
    /// Parametry fizyki animacji. None = użyj domyślnych.
    #[serde(default)]
    pub mouth_physics: Option<MouthPhysicsParams>,
}

fn default_mouth_y_ratio() -> f32 { 0.55 }
```

### 9.2 DB schema — opcjonalne nowe pole

**Generation** — NIE dodajemy nowego pola. Avatar = deterministycznie z voice_id. Jeśli kiedyś będzie per-generation override — wtedy.

---

## 10. Nowe Tauri commands

```rust
#[tauri::command]
pub async fn preview_avatar_split(
    voice_id: String,
    provider: String,
    mouth_y_ratio: f32,
) -> Result<AvatarSplitPreview, String>
// → {top_path, bottom_path, mouth_y_pixel, width, height}
// → wyświetl w UI do kalibracji slidera

#[tauri::command]
pub async fn render_avatar_mp4(
    generation_id: String,
    options: AvatarRenderOptions,
    progress: tauri::ipc::Channel<AvatarRenderProgress>,
) -> Result<String, String>
// → ścieżka do MP4

#[tauri::command]
pub async fn set_voice_avatar_mouth(
    voice_id: String,
    provider: String,
    mouth_y_ratio: f32,
) -> Result<(), String>
// → zapisz do voice_profiles.json

#[tauri::command]
pub async fn upload_voice_avatar(
    voice_id: String,
    provider: String,
    source_path: String,
) -> Result<AvatarInfo, String>
// → zapisz JPG do avatars/voices/{provider}/{voice_id}.jpg
```

---

## 11. Nowe HTTP API endpoints (mirror)

```
POST /avatar/render                  →200 mp4_path |400 no_avatar_for_voice
GET  /avatar/preview/{voice_id}      →200 {top, bottom, mouth_y_px} (lub 404 brak awatara)
POST /avatar/voice/{voice_id}/mouth  →200 ok
POST /avatar/voice/{voice_id}/upload →200 avatar_info
```

---

## 12. UI flow (`AvatarExportPanel`)

```
┌─ Avatar MP4 ──────────────────────────────────────────┐
│  Voice: wojciech_mann (avatar: ✓ znaleziony)        │
│                                                       │
│  Pozycja ust (Y):  [────●────────] 0.55              │
│  ┌────preview────────────────┐                       │
│  │ ┌────────────┐           │                       │
│  │ │ top half   │  [split]   │                       │
│  │ │ podział ●  │           │                       │
│  │ │ bottom     │           │                       │
│  │ └────────────┘           │                       │
│  └──────────────────────────┘                       │
│  [Zapisz pozycję]                                    │
│                                                       │
│  Parametry fizyki:                                   │
│  Reaction time:   [────●──────] 50ms                 │
│  Bounce amplitude:[───────●──] 18px                  │
│  Rotation:        [──●────────] 4°                   │
│  Gravity:         [───────●──] 700                   │
│  Pivot Y:         [─────────●] 0.85                  │
│                                                       │
│  Napisy:  ☑ Osadź w MP4                              │
│  Format:  ◉ Soft subs  ○ Hard burn  ○ Bez napisów    │
│                                                       │
│  Tło:  ◉ Białe  ○ Czarne  ○ Kolor (#)              │
│                                                       │
│  [🎬 Renderuj MP4]   ETA: ~25s (10s audio)         │
│                                                       │
│  Output: C:\...\archive\{id}_avatar.mp4               │
│  [▶ Preview w historii]  [📂 Otwórz folder]        │
└──────────────────────────────────────────────────────┘
```

**Wymagania UI:**
- Avatar split preview musi reagować na slider mouth_y_ratio w czasie rzeczywistym (debounce 100ms)
- Progress bar z fazami: "Splitting avatar", "Simulating physics", "Rendering frames", "Encoding MP4"
- Przycisk "Zapisz pozycję" persistuje slider per voice (użyteczne dla powtarzalnych workflow)

---

## 13. Error handling

| Sytuacja | Reakcja |
|---|---|
| Brak awatara dla voice | Modal "Wgraj awatar" → file picker → upload_voice_avatar |
| Awatar nie JPG/PNG | Walidacja w command + format wspierany w komunikacie |
| mouth_y_ratio poza [0.1, 0.9] | Walidacja w command (clamp) |
| ffmpeg nie znaleziony | Ten sam fallback co `audio.rs::ensure_ffmpeg` |
| Audio > 5 min | Progress bar z ETA, brak limitu twardego |
| Brak subtitles.json | Auto-switch na "renderuj bez napisów" + warning toast |
| Disk space < 500MB | Pre-check przed renderem |
| Frames PNG disk overflow | Cleanup temp/ po renderze (hook w finally) |

---

## 14. Testing strategy

### 14.1 Unit testy (w `avatar_physics.rs`)

```rust
#[test]
fn simulate_deterministic_with_fixed_seed() {
    let words = vec![/* 3 słowa */];
    let frames1 = simulate(&words, 1000, 30, &params_with_seed(42));
    let frames2 = simulate(&words, 1000, 30, &params_with_seed(42));
    assert_eq!(frames1, frames2);  // deterministyczne
}

#[test]
fn bounce_clamps_to_safe_range() {
    // Symuluj 100 słów z amplitude=40, sprawdź że Y nigdy > -35
}

#[test]
fn rotation_respects_pivot_point() {
    // Sprawdź że pivot Y=0 → obrót wokół środka głowy
}
```

### 14.2 Visual smoke

- PNG diff `top_png` vs `top_png` po rotate 0° — brak utraty pikseli poza split-line
- PNG diff `avatar_top_anim.mp4` frame[15] vs `top_png` przesunięty o `frames[15].top_y_offset_px` — match

### 14.3 E2E

- Generacja testowa z voice `wojciech_mann`, output MP4 → `tests/fixtures/`
- `ffprobe`:
  - `duration` ≈ audio duration
  - `has_audio` = true
  - `has_video` = true
  - `nb_frames` ≈ duration × 30

### 14.4 Performance budget

- Split: <100ms (single JPG read+write)
- Simulate: <50ms (Vec of 900 frames)
- Render frames: <30s (900 frames × 1024×1024 PNG encode)
- ffmpeg composite: <10s
- **Total for 30s audio: <45s** na laptopie Kuby (RTX 3060)

---

## 15. Phased rollout

| Faza | Co | Output | Czas |
|---|---|---|---|
| **v0.1** | `avatar_split.rs` + `preview_avatar_split` command + UI: slider mouth_y z preview | Kuba widzi podgląd splitu, zapisuje per voice | 2-3h |
| **v0.2** | `avatar_physics.rs` + deterministyczna symulacja + unit testy | Frame sequence istnieje, validation passes | 2h |
| **v0.3** | `avatar_render.rs` + frame PNG sequence + ffmpeg encode | MP4 działa z animowanym avatarem | 3-4h |
| **v0.4** | `avatar_layer.rs` orchestrator + UI button "Renderuj" + polish + subtitle embed | Production ready | 2-3h |
| **v0.5** (post) | Auto-detect face landmark (opcjonalnie), per-generation avatar override, vertical 9:16 | Enhancements | tbd |

**Total est:** ~10-12h rozłożone na 4-5 sesji.

---

## 16. Decyzje architektoniczne (Q&A)

| Pytanie | Decyzja | Uzasadnienie |
|---|---|---|
| Per voice vs per generation avatar? | **Per voice** | Kuba wybrał, prostsza architektura, brak nowego pola w DB |
| mouth_y_ratio: hardcoded/slider/auto-detect? | **Manual slider per voice** | Kontrola artystyczna, zero nowych deps, jednorazowy setup |
| Frame encoder: PNG seq vs raw ffmpeg vs Rust lib? | **PNG sequence → ffmpeg** | Analogicznie do `subtitle_export.rs`, brak nowych deps |
| Random seed: per-frame losowość czy deterministyczna? | **Deterministyczna (seeded)** | Reprodukowalność = można zrobić "ten sam rendering powtórnie" |
| Bottom half: statyczny PNG czy animowany? | **Statyczny PNG** | Prostota; ewentualna animacja tła w v0.5+ |
| Format wyjściowy: square 1:1 vs vertical 9:16? | **Square 720x720 default, konfigurowalny** | Uniwersalny (TikTok/Reels/YT Shorts crop); UI pozwoli vertical |
| Bez subtitlés: graceful fallback czy error? | **Graceful fallback + warning** | Mniej friction, lepsze UX |

---

## 17. Open questions do Jakuba

1. **Slider mouth_y_ratio** — czy chcesz go **per voice profile** (jak proponuję) czy w **globalnych ustawieniach aplikacji** (szybsze do zmiany, ale mniej precyzyjne)?

2. **Bottom half** — czy ma być **statyczny PNG** (prostsze), czy chcesz **subtelne animacje** (np. oddychanie — klata porusza się ±2px na 4s cyklu)? Oddychanie = 30 min dodatkowej pracy.

3. **Background color** — czy TTShub powinien wspierać **własne tło** (Kuba uploaduje PNG tła) czy tylko stałe kolory (biały/czarny/custom hex)? Własne tło = 1h dodatkowej pracy.

4. **Render queue** — czy rendering avatara powinien iść przez **job_queue** (długo, async, z postępem) czy **sync** w command (blokujący, ale prostszy)? Subtitle export już jest sync — dla spójności proponuję sync, ale dla >1min audio queue ma sens.

---

## 18. Następne kroki

1. **Akceptacja designu** przez Jakuba (ten dokument)
2. **Invoke `superpowers:writing-plans`** — rozbić na bite-sized tasks dla OpenCode CLI
3. **Branch `feat/avatar-mp4-layer`** + implementacja wg plan tasks
4. **OpenCode delegacja** dla v0.1 (split + preview) — bezpieczny start
5. **Manual review** każdej fazy przed merge do main
6. **Update `ttshub-development` skill** po shipping z lekcjami

---

**Wzorzec architektoniczny zapożyczony z:** `src-tauri/src/subtitle_export.rs` (2026-09-01).
**Kuzyni:** `src-tauri/src/audio.rs::convert_with_ffmpeg` (kompozycja ffmpeg), `src/hooks/useAvatars.ts::useVoiceAvatar` (avatar resolution).