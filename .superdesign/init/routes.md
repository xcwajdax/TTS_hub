# Route and view map

TTS Hub is a single-window Vite React application without React Router. `src/main.tsx` boots `src/App.tsx`; `App.tsx` switches an internal `AppView` state.

| View | Component | Shell |
|---|---|---|
| `tts` | main generation workspace in `src/App.tsx` | AppViewTabs + status bar |
| `history` | `src/components/HistoryBrowseView.tsx` | AppViewTabs + status bar |
| `mp4` | `src/mp4/Mp4StudioView.tsx` | AppViewTabs + status bar |
| `settings` | `src/components/settings/SettingsHub.tsx` | AppViewTabs + status bar |
| `roleplay` | `src/roleplay/studio/StudioView.tsx` | AppViewTabs + status bar |

MP4 is opened either from the top MP4 tab or from a generation in History. In mock mode (`?mock=1`) it opens with a sample generation and template.

