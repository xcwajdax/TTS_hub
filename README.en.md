<div align="center">

<img src="docs/logotts.png" alt="TTS Hub" width="280" />

**Desktop TTS studio for Windows - Google Gemini · MiniMax · Voice Box**

*Open source ([MIT](LICENSE)) · your API keys, your data, local API on `127.0.0.1:8765`*

[![Tauri](https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri&logoColor=white)](https://tauri.app/)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)
[![Release](https://img.shields.io/badge/release-v0.1.0-orange)](https://github.com/xcwajdax/TTS_hub/releases/tag/v0.1.0)

[Polish version](README.md) · [Quick start](#quick-start) · [What it does](#what-it-does) · [App variants](#app-variants) · [Documentation](#documentation) · [Local API](#local-api)

</div>

<p align="center">
  <img src="docs/screenshots/main-window.png" alt="TTS Hub - TTS editor, voice profiles, generation history, and waveform" width="920" />
</p>

## What is TTS Hub?

TTS Hub is a native desktop app built with **Tauri 2 + React 18 + Rust**. It turns text into speech through **Google Gemini TTS**, **MiniMax**, or local **Voice Box**. The UI is in Polish, and the app also exposes a local HTTP API that can be used from scripts, Cursor, n8n, MCP, or your own automation.

This is more than a simple text box. In practice you get:

- a text editor with a generation queue, waveform, seek, and history archive,
- voice profiles, folders, tags, and history sorting rules,
- roleplay, chat, soundboard, voice packs, UI skins, and avatars,
- audio export, MP4 generation, and tools for working with local files,
- two helper windows for quick setup and playback.

## What it does

- Generates speech with **Google Gemini**, **MiniMax**, and **Voice Box**.
- Works locally through `http://127.0.0.1:8765` with no auth, only on this machine.
- Supports **WAV** natively and **MP3/OGG** through `ffmpeg`.
- Stores history in SQLite and lets you archive, tag, and sort items into folders.
- Supports **roleplay** and **chat** as separate workflows.
- Offers a Windows **soundboard** with eight slots and global hotkeys.
- Integrates with **Cursor** via hooks, a skill, and a custom MCP bridge.
- Provides a browser mock mode when you only want to preview the UI.

## App variants

| Variant | What it includes | How to run |
|---|---|---|
| **Full app** | the complete product: TTS, history, roleplay, chat, settings, toasts, API | `npm run tauri dev` |
| **Fast Work** | a lighter subset of the product | `npm run dev:fast-work` / `npm run tauri:build:fast-work` |

The full app and Fast Work use separate Tauri configs, separate Vite entry points, and separate builds. Keep the workflows separate.

## Quick start

**Requirements:**

- Windows 10 or 11
- Node.js 18+
- Rust stable
- WebView2
- `ffmpeg` only if you want MP3 or OGG export

```powershell
copy studios.env.example studios.env
npm install
npm run tauri dev
```

After launch, the app also starts the local API at `http://127.0.0.1:8765`.

### If you only want to preview the UI

Vite without Tauri has no backend, so generation and audio playback will not work. For a preview, use:

```powershell
npm run dev:mock
```

or open:

```text
http://127.0.0.1:1420?mock=1
```

### If you use Voice Box

- External mode runs on `http://127.0.0.1:17493`.
- Bundled mode can be enabled in the app settings.
- On first use, it is worth going through **Quick Setup** to test providers before generating anything.

## Main commands

- `npm run tauri dev` - full app in development mode.
- `npm run tauri:build` - installer for the full app.
- `npm run tauri:build:fast-work` - installer for Fast Work.
- `npm run build` - frontend build.
- `npm run build:fast-work` - Fast Work frontend build.
- `npm run test` - Vitest tests.
- `npm run clean` - clean build artifacts.

## Local API

TTS Hub exposes an HTTP server on `http://127.0.0.1:8765`, but only while the Tauri app is running.

Most useful endpoints:

- `GET /health` - quick service check.
- `GET /voices` - list Gemini voices.
- `POST /generate` - generate speech.
- `GET /history` - generation history.
- `GET /audio/{id}` - fetch audio.
- `GET /cursor/config` - Cursor integration config.

Full reference: [docs/API.md](docs/API.md).

## Documentation

- [docs/QUICK_SETUP.md](docs/QUICK_SETUP.md) - provider setup wizard.
- [docs/API.md](docs/API.md) - full local HTTP API reference.
- [docs/CURSOR_SKILL.md](docs/CURSOR_SKILL.md) - Cursor integration and TTS Hub usage as a tool.
- [docs/VOICEBOX_FORK.md](docs/VOICEBOX_FORK.md) - local Voice Box and backend fork status.
- [docs/VOICE_WORKFLOWS.md](docs/VOICE_WORKFLOWS.md) - voice profiles, soundboard, hotkeys, and audio workflows.
- [docs/SKINS.md](docs/SKINS.md) - UI skins and color variables.
- [docs/PROJECT_GUIDELINES.md](docs/PROJECT_GUIDELINES.md) - repository working rules.
- [docs/PUBLICATION_READINESS.md](docs/PUBLICATION_READINESS.md) - release readiness status.

## Extra notes

- Runtime data lives in `%APPDATA%\TTS_hub\` - settings, SQLite, archive, and sample cache are stored there.
- The project is **MIT**, but provider API costs are billed separately by the services themselves.
- `studios.env` contains local secrets and should not be committed.

## License

The source code is available under the [MIT](LICENSE) license. External TTS providers such as Google Gemini and MiniMax have their own billing and usage terms.
