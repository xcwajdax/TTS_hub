# Page dependency trees

## MP4 Studio
Entry: `src/mp4/Mp4StudioView.tsx`

- `src/mp4/Mp4StudioView.tsx`
  - `src/mp4/Mp4GenerationPreview.tsx`
  - `src/mp4/Mp4LogPanel.tsx`
  - `src/mp4/useMp4Export.ts`
  - `src/components/Icon.tsx`
    - `src/lib/icons.ts`
  - `src/components/video/VideoTemplateCanvas.tsx`
    - `src/components/video/VideoLayerBox.tsx`
    - `src/components/video/DraggableResizableBox.tsx`
  - `src/components/video/VideoCanvasBackgroundFields.tsx`
  - `src/components/video/VideoLayerInspector.tsx`
  - `src/components/avatar/AvatarExportPanel.tsx`
  - `src/hooks/useVideoTemplatePicker.ts`
  - `src/lib/videoTemplates.ts`
  - `src/lib/videoTemplateRect.ts`
  - `src/types/videoTemplate.ts`
  - `src/types.ts`
- shared shell `src/App.tsx`
  - `src/components/AppViewTabs.tsx`
  - `src/components/AppStatusBar.tsx`
- theme `src/styles.css`
- theme config `tailwind.config.js`

## History
Entry: `src/components/HistoryBrowseView.tsx`; it links generations into MP4 Studio through `src/mp4/openMp4Studio.ts`.

