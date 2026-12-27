import { invoke } from "@tauri-apps/api/core";
import type {
  VideoExportRecord,
  VideoTemplate,
  VideoTemplateMeta,
} from "../types/videoTemplate";
import { createDefaultLayer } from "./videoLayerFactory";
import { isMockUiMode } from "./mockUi/isMockUiMode";

const MOCK_TEMPLATE: VideoTemplate = {
  id: "builtin-whatsapp-karaoke",
  name: "WhatsApp karaoke",
  version: 1,
  canvas: {
    width: 720,
    height: 720,
    background: "#10131a",
    backgroundMode: "solid",
    backgroundTo: null,
    backgroundAngle: 180,
  },
  layers: [
    createDefaultLayer("cover", 720, 720),
    createDefaultLayer("karaoke", 720, 720),
    createDefaultLayer("footer", 720, 720),
  ],
  output: {
    videoCodec: "libx264",
    audioCodec: "aac",
    audioBitrateK: 192,
    tune: "stillimage",
  },
};

export async function listVideoTemplates(): Promise<VideoTemplateMeta[]> {
  if (isMockUiMode()) {
    return [{ id: MOCK_TEMPLATE.id, name: MOCK_TEMPLATE.name, updatedAt: Date.now(), isBuiltin: true }];
  }
  return invoke<VideoTemplateMeta[]>("list_video_templates");
}

export async function getVideoTemplate(id: string): Promise<VideoTemplate> {
  if (isMockUiMode()) return { ...MOCK_TEMPLATE, id, layers: MOCK_TEMPLATE.layers.map((layer) => ({ ...layer })) };
  return invoke<VideoTemplate>("get_video_template", { id });
}

export async function saveVideoTemplate(template: VideoTemplate): Promise<VideoTemplate> {
  if (isMockUiMode()) return template;
  return invoke<VideoTemplate>("save_video_template", { template });
}

export async function deleteVideoTemplate(id: string): Promise<void> {
  return invoke("delete_video_template", { id });
}

export async function duplicateVideoTemplate(
  sourceId: string,
  name: string,
): Promise<VideoTemplate> {
  return invoke<VideoTemplate>("duplicate_video_template", {
    args: { sourceId, name },
  });
}

export async function newVideoTemplateFromPreset(
  preset: "whatsapp" | "portrait-916" | "landscape-169",
  name: string,
): Promise<VideoTemplate> {
  const presetId =
    preset === "portrait-916"
      ? "portrait-916"
      : preset === "landscape-169"
        ? "landscape-169"
        : "whatsapp";
  return invoke<VideoTemplate>("new_video_template_from_preset", {
    args: { preset: presetId, name },
  });
}

export async function previewVideoTemplateFrame(
  template: VideoTemplate,
): Promise<string> {
  const result = await invoke<{ path: string }>("preview_video_template_frame", { template });
  return result.path;
}

export async function listVideoExports(
  limit = 100,
  offset = 0,
): Promise<VideoExportRecord[]> {
  if (isMockUiMode()) {
    return (await import("./mockUi/fixtures")).MOCK_VIDEO_EXPORTS.slice(offset, offset + limit);
  }
  return invoke<VideoExportRecord[]>("list_video_exports", { limit, offset });
}

export async function deleteVideoExport(id: string): Promise<void> {
  return invoke("delete_video_export_by_id", { id });
}

export async function copyVideoExportToClipboard(id: string): Promise<void> {
  return invoke("copy_video_export_to_clipboard", { id });
}
