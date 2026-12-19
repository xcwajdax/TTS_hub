# Extractable components

## AppViewTabs
- Source: `src/components/AppViewTabs.tsx`
- Category: layout
- Description: Persistent feature navigation across the top of the desktop app.
- Extractable props: `view`, `showMinimaxVoices`, `showVoicebox`, `showMp4`
- Hardcoded: labels, order, icon slugs, semantic token classes

## Mp4GenerationPreview
- Source: `src/mp4/Mp4GenerationPreview.tsx`
- Category: basic
- Description: Source generation summary with voice/model badges, transcript and audio timeline.
- Extractable props: generation title, voice label, transcript, duration, playback state
- Hardcoded: panel structure, metadata hierarchy, timeline styling

## Mp4LogPanel
- Source: `src/mp4/Mp4LogPanel.tsx`
- Category: basic
- Description: Export progress, ETA and ffmpeg log panel.
- Extractable props: phase, progress, elapsed, ETA, log rows
- Hardcoded: phase labels and status presentation

## VideoTemplateCanvas
- Source: `src/components/video/VideoTemplateCanvas.tsx`
- Category: basic
- Description: Zoomable composition canvas with selectable, draggable layers.
- Extractable props: aspect ratio, zoom, selected layer, layers
- Hardcoded: canvas coordinate model and selection handles

