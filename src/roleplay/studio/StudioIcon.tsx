import checkUrl from "../../assets/studio-icons/check.svg";
import cursorUrl from "../../assets/studio-icons/cursor.svg";
import exportUrl from "../../assets/studio-icons/export.svg";
import importUrl from "../../assets/studio-icons/import.svg";
import menuUrl from "../../assets/studio-icons/menu.svg";
import pause1sUrl from "../../assets/studio-icons/pause-1s.svg";
import pause2sUrl from "../../assets/studio-icons/pause-2s.svg";
import pauseAddUrl from "../../assets/studio-icons/pause-add.svg";
import pauseUrl from "../../assets/studio-icons/pause.svg";
import playUrl from "../../assets/studio-icons/play.svg";
import refreshUrl from "../../assets/studio-icons/refresh.svg";
import stopUrl from "../../assets/studio-icons/stop.svg";
import trashUrl from "../../assets/studio-icons/trash.svg";
import zoomFitUrl from "../../assets/studio-icons/zoom-fit.svg";
import zoomInUrl from "../../assets/studio-icons/zoom-in.svg";
import zoomOutUrl from "../../assets/studio-icons/zoom-out.svg";

export type StudioIconName =
  | "check"
  | "cursor"
  | "export"
  | "import"
  | "menu"
  | "pause"
  | "pause-1s"
  | "pause-2s"
  | "pause-add"
  | "play"
  | "refresh"
  | "stop"
  | "trash"
  | "zoom-fit"
  | "zoom-in"
  | "zoom-out";

const MAP: Record<StudioIconName, string> = {
  check: checkUrl,
  cursor: cursorUrl,
  export: exportUrl,
  import: importUrl,
  menu: menuUrl,
  pause: pauseUrl,
  "pause-1s": pause1sUrl,
  "pause-2s": pause2sUrl,
  "pause-add": pauseAddUrl,
  play: playUrl,
  refresh: refreshUrl,
  stop: stopUrl,
  trash: trashUrl,
  "zoom-fit": zoomFitUrl,
  "zoom-in": zoomInUrl,
  "zoom-out": zoomOutUrl,
};

interface Props {
  name: StudioIconName;
  size?: number;
  className?: string;
}

export default function StudioIcon({ name, size = 14, className = "" }: Props) {
  return (
    <img
      src={MAP[name]}
      width={size}
      height={size}
      alt=""
      aria-hidden
      className={`inline-block align-[-2px] ${className}`}
      draggable={false}
    />
  );
}
