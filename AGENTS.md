# AGENTS.md — TTS Hub

Desktop TTS app (Tauri 2 + React + Rust, Windows-first, MIT). Full rules in [`docs/PROJECT_GUIDELINES.md`](docs/PROJECT_GUIDELINES.md); HTTP API in [`docs/API.md`](docs/API.md); Cursor TTS skill in [`docs/CURSOR_SKILL.md`](docs/CURSOR_SKILL.md). This file is the short list of things that will silently break or waste time if you don't know them.

## Stack & repo layout

| Layer | Path | Notes |
|---|---|---|
| Frontend (full) | `src/` | TS + React 18 + Vite → `index.html` → `src/main.tsx` |
| Frontend (Fast Work variant) | `src/fast-work/` | Separate entry → `index.fast-work.html` → `src/fast-work/main.tsx` |
| Tauri shell | `src-tauri/` | Rust 2021, **single crate** (no Cargo workspace). Entry `main.rs` → `tts_hub_lib::run` (`lib.rs`) |
| HTTP API | `src-tauri/src/http_api.rs` | axum on `127.0.0.1:8765`, started in `lib.rs` setup |
| Voicebox fork | `voicebox-backend/` | Vendored `jamiepine/voicebox` `v0.4.1` (`backend/` only). Policy: `docs/VOICEBOX_FORK.md` |
| MCP bridge | `mcp/ttshub-mcp-server/` | Python (`uv run --project mcp/ttshub-mcp-server ttshub-mcp`); wraps `:8765` for opencode/Cursor |

Ownership rules:
- All Tauri commands are registered in **`lib.rs::run_full()` `tauri::generate_handler![…]`** (one giant list). `src-tauri/src/commands.rs` is a thin shim — logic lives in domain modules (`google.rs`, `minimax.rs`, `voicebox.rs`, `db.rs`, `job_queue.rs`, …).
- Frontend IPC **must** go through `src/api/tauri.ts`. Do not call `invoke()` inline.
- `src/roleplay/`, `src/chat/`, `src/plugins/`, `src/skins/` are feature areas; their Rust counterparts live in `src-tauri/src/roleplay/`, `src-tauri/src/chat/`, `src-tauri/src/plugins/`.

## Two product variants — do not mix them up

| | Full | Fast Work |
|---|---|---|
| Tauri config | `src-tauri/tauri.conf.json` | `src-tauri/tauri.fast-work.conf.json` |
| Vite mode | default | `fast-work` |
| Cargo feature | `default = ["full"]` | `--no-default-features --features fast-work` |
| Build script | `npm run build` | `npm run build:fast-work` |
| Output dir | `dist/` | `dist-fast-work/` |
| HTML entry | `index.html` | `index.fast-work.html` |
| FE code | `src/` | `src/fast-work/` |
| Windows | `main`, `quick-setup`, `quick-hotkey-toast`, `playback-toast` | single `fast-work` |

`lib.rs::run()` switches on `#[cfg(feature = "fast-work")]`. Commands available in fast-work are a strict subset of full.

## Commands — exact, not "tauri dev"

Always use the `npm run` wrappers — they preflight checks you would otherwise rediscover the hard way:

```powershell
npm run tauri dev               # full app dev (= setup:voicebox-sidecar + unlock-dev-exe + tauri dev)
npm run tauri:build             # installer (slow first time — also runs build:voicebox-server)
npm run tauri:build:fast-work   # fast-work installer
npm run build                   # frontend only: tsc && vite build  → dist/
npm run build:fast-work         # frontend fast-work  → dist-fast-work/
npm run dev:mock                # Vite only with mock data (?mock=1)
npm run dev:fast-work           # Vite fast-work on :1421
npm run test                    # vitest run (single)
npm run test:watch
npm run clean                   # kills tts-hub, wipes dist/, cargo clean
pwsh -File scripts/test-voicebox-contract.ps1   # needs Voicebox on :17493
```

There is **no `lint` script** in `package.json`. Typecheck + build is the gate (`npx tsc -p tsconfig.json` for typecheck only). CI runs only the Voicebox backend compile/test (`.github/workflows/voicebox-backend.yml`) — no JS/Rust CI yet.

`npm run tauri dev` is mandatory on Windows: it runs `scripts/unlock-dev-exe.js` first, which kills a leftover `src-tauri/target/debug/tts-hub.exe` (otherwise `cargo` fails with os error 5). It also runs `setup:voicebox-sidecar` which writes a placeholder sidecar PE/script so `cargo build` doesn't fail before a real PyInstaller binary exists.

## Browser-only preview (mock mode)

`npm run dev` (Vite, no Tauri) **has no backend** — TTS, audio, history DB, IPC are dead. The app detects `isTauri()` and degrades. To preview UI with fake data: `npm run dev:mock` or open `http://127.0.0.1:1420?mock=1`. **Always verify UI changes in `npm run tauri dev`** — mockup is not enough.

## Multi-window frontend — one main.tsx, many boots

`src/main.tsx::boot()` branches on the Tauri webview window label and renders different React roots:

| Label | Renders |
|---|---|
| `main` | `<App />` |
| `quick-setup` | `<QuickSetupApp />` (Szybka konfiguracja wizard) |
| `quick-hotkey-toast` | `<QuickHotkeyToast standalone />` |
| `playback-toast` | `<PlaybackToast standalone />` |

When adding a window: declare it in `src-tauri/tauri.conf.json` `app.windows[]`, add its label to `src-tauri/capabilities/default.json` `windows[]`, and add a branch in `boot()`.

## Ports & CSP

| Port | Who |
|---|---|
| `1420` | Vite dev (full app HMR) |
| `1421` | Vite dev (Fast Work) |
| `1421` / `1422` | HMR `ws://` (full / fast-work) |
| `8765` | TTS Hub HTTP API |
| `17493` | Voicebox backend |

CSP allowlist in both Tauri configs includes `http://127.0.0.1:8765` and `http://localhost:*` — keep in sync if you add origins. Asset protocol scope is `**`.

## Voicebox: dev vs bundled

- **External (default dev)**: TTS Hub expects Voicebox already running on `:17493`. Start manually:
  ```powershell
  cd voicebox-backend
  python -m venv .venv
  .\ .venv/Scripts/python.exe -m pip install -r backend/requirements.txt
  .\ .venv/Scripts/python.exe -m backend.main --host 127.0.0.1 --port 17493
  ```
- **Bundled dev**: set `"voicebox_server_mode": "bundled"` in `%APPDATA%\TTS_hub\settings.json`. Debug build auto-spawns `voicebox-backend/.venv/Scripts/python.exe` (`src-tauri/src/voicebox_server/manager.rs`). No binary needed.
- **Bundled release**: needs PyInstaller sidecar in `src-tauri/binaries/voicebox-server-<triple>[.exe]` (built by `scripts/build-voicebox-server.ps1`, ~30 min first time, gitignored). `setup-dev-voicebox-sidecar` writes a placeholder so `cargo build` doesn't fail before that.

## Pre-commit — blocks real commits

Hook at `.githooks/pre-commit` rejects:

- `studios.env`, `.env`, `*.config.json` (except `*.example`)
- Secret regexes: `AIzaSy…`, `ghp_…`, `github_pat_…`, `sk-…`
- **Absolute Windows paths**: `C:\Users\…`, `C:/Users/`, `…\VIBELIFE2026\` — yes, this workspace's own path can trip it; use repo-relative paths in commits.

Enable once after clone: `git config core.hooksPath .githooks`.

## Tests

- `vitest.config.ts` only picks `src/**/*.test.ts`. `tsconfig.json` **excludes `**/*.test.ts`** — they are pure-function tests, run via Vitest only.
- Existing: `src/ttsModels.test.ts`, plus `*.test.ts` under `src/lib/` (`voiceboxProfile`, `voiceboxOptions`, `voiceboxConnection`, `minimaxVoiceModify`, `playbackPositionLock`, `formatTime`, `isTyping`, `voiceoverBriefFilter`, `voiceProfiles.group`).
- PowerShell integration probes: `scripts/test-voicebox-contract.ps1` (needs `:17493`), `scripts/test-playback-toast.ps1`.

## Quirks that bite

- **`tsconfig.json` has `"paths": { "@vibelife/icons/*": ["../Icons/icons/*"] }`**, mirrored by Vite alias. Requires sibling `../Icons/icons` to exist. Vite `server.fs.allow` already includes the parent — but missing sibling breaks the build.
- `TTS_hub.code-workspace` includes `../TTS_hub_site` — open the workspace, not just the folder.
- **Tailwind colors are CSS variables** (`bg`, `panel`, `accent`, `accent2`, `muted`, `ink`, `heading` ← `--color-*`). Skins in `skins/<name>/` define these vars; see `docs/SKINS.md`. Don't hardcode hex.
- `--autoplay-policy=no-user-gesture-required` is baked into `tauri.conf.json` `additionalBrowserArgs` (needed for the audio-unlock script in `lib.rs`).
- **MP3/OGG export requires `ffmpeg` on PATH.** WAV is native.
- Release Cargo profile: `panic="abort"`, `lto=true`, `opt-level="s"`, `strip=true` — cold builds are very slow.
- Workspace data dir: `%APPDATA%\TTS_hub\` (settings.json, SQLite, archive, voice samples). Reset by deleting it.
- UI copy is **Polish**; commit messages and code comments may be Polish or English — pick one per commit. `<!-- tts-summary -->` markers (Cursor rule `cursor-tts-summary.mdc`) must be Polish and contain no code/lists/backticks if generated.

## CHANGELOG — after every implementation

After any successful implementation (feature, bugfix, refactor with verification — same trigger as the canvas rule in `.cursor/rules/cursor-implementation-canvas.mdc`), prepend a section to `CHANGELOG.md` under `## [Unreleased]`.

- **Date**: today, ISO (`YYYY-MM-DD`).
- **Format**: same `## What's New` / `## Fixed` / `## Other` headings the in-app updater parses (`src-tauri/src/updater.rs:225-277`); unknown headings go to "Other". Polish fallbacks accepted only for `Fixed` (`Poprawki`).
- **Content**: 1–5 bullets per section, user-visible framing (what + why), not raw commit messages. Reference-relative file paths only (`src/foo.rs`, `docs/API.md`) — never `C:\Users\…`.
- **Batch small commits**: multiple related edits on the same day → one combined `## [Unreleased]` block updated once at end of day, not one block per commit.
- **At release cut**: turn `## [Unreleased]` into `## [X.Y.Z] — YYYY-MM-DD`, add a fresh empty `## [Unreleased]` on top, then mirror the section into the GitHub Release body (parser reads the same headings).
- **No PR template change** — the checklist at `.github/pull_request_template.md` stays as-is; CHANGELOG is part of the implementation, not the PR.

## Don't hand-edit

`src-tauri/gen/schemas/*.json`, `src-tauri/target/`, `src-tauri/binaries/voicebox-server-*`, `dist/`, `dist-fast-work/`, `voicebox-backend/.venv`, `mcp/ttshub-mcp-server/.venv`.

## MCP for this session

`ttshub` MCP server in this session wraps the TTS Hub HTTP API on `:8765`. Before any `generate_speech`/`list_history`/etc., call `health` — it requires TTS Hub running (`npm run tauri dev`). Env defaults (`TTSHUB_DEFAULT_MODEL=minimax:speech-2.8-hd`, `TTSHUB_DEFAULT_VOICE=grzegorz_braun`) are set in `~/.config/opencode/opencode.jsonc` per `mcp/ttshub-mcp-server/README.md`.
