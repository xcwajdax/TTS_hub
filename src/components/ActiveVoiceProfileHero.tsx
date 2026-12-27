import { type ReactNode, useEffect, useMemo, useState } from "react";
import { getAppSettings } from "../api/tauri";
import type { TtsVoiceProfile } from "../appSettings";
import type { SettingsState } from "./Settings";
import { useVoiceAvatar } from "../hooks/useAvatars";
import { buildActiveVoiceContext } from "../lib/activeVoiceContext";
import {
  effectiveVoiceId,
  profileVoiceId,
  resolveVoiceProfile,
} from "../lib/voiceProfiles";
import { VOICE_PROFILES_CHANGED } from "../lib/voiceProfilesEvents";
import type { TtsProvider } from "../types";
import AvatarImage from "./avatars/AvatarImage";
import Icon from "./Icon";
import type { SettingsTabId } from "./settings/settingsTabs";

interface Props {
  ttsSettings: SettingsState;
  activeVoiceProfileId: string | null;
  avatarSize?: number;
  className?: string;
  onOpenSettings?: (tab: SettingsTabId) => void;
  children?: ReactNode;
}

export default function ActiveVoiceProfileHero({
  ttsSettings,
  activeVoiceProfileId,
  avatarSize = 36,
  className = "",
  onOpenSettings,
  children,
}: Props) {
  const [profiles, setProfiles] = useState<TtsVoiceProfile[]>([]);

  useEffect(() => {
    const refresh = () => {
      void getAppSettings()
        .then((view) => setProfiles(view.voice_profiles ?? []))
        .catch(() => setProfiles([]));
    };
    refresh();
    window.addEventListener(VOICE_PROFILES_CHANGED, refresh);
    return () => window.removeEventListener(VOICE_PROFILES_CHANGED, refresh);
  }, []);

  const activeProfile = useMemo(
    () => resolveVoiceProfile(profiles, activeVoiceProfileId),
    [profiles, activeVoiceProfileId],
  );

  const context = useMemo(
    () => buildActiveVoiceContext(ttsSettings, activeProfile),
    [ttsSettings, activeProfile],
  );

  const provider = (activeProfile?.provider ?? ttsSettings.provider) as TtsProvider;
  const voiceId = activeProfile
    ? profileVoiceId(activeProfile)
    : effectiveVoiceId(ttsSettings);
  const avatar = useVoiceAvatar(provider, voiceId);

  return (
    <div
      className={`active-voice-profile-hero min-w-0 ${className}`.trim()}
    >
      <AvatarImage
        filePath={avatar?.path ?? null}
        fallbackLabel={context.profileName}
        size={avatarSize}
        className="active-voice-profile-hero__avatar shrink-0"
        title={context.profileName}
      />
      <div className="active-voice-profile-hero__content min-w-0">
        <div className="active-voice-profile-hero__identity">
          <span className="active-voice-profile-hero__name truncate max-w-[12rem] font-semibold text-heading text-xs leading-tight">
            {context.profileName}
          </span>
          <div className="active-voice-profile-hero__meta flex items-center gap-1 min-w-0 text-[10px] text-muted leading-tight">
            <Icon
              name={context.providerIcon}
              size={12}
              className="active-voice-profile-hero__provider-icon shrink-0 opacity-80"
            />
            <span className="truncate max-w-[14rem]" title={context.barMetaLine}>
              {context.barMetaLine}
            </span>
            {context.barChips.map((chip) => (
              <span
                key={chip.label}
                className="active-voice-context-chip shrink-0"
                title={chip.title ?? chip.label}
              >
                {chip.label}
              </span>
            ))}
          </div>
        </div>
      </div>
      <div className="active-voice-profile-hero__actions">
        {children}
        {onOpenSettings ? (
          <button
            type="button"
            className="active-voice-context__settings-btn"
            onClick={() => onOpenSettings("voice_profiles")}
          >
            Profile głosu
          </button>
        ) : null}
      </div>
      <div
        className="active-voice-context__panel active-voice-context__panel--inline"
        role="group"
        aria-label="Szczegóły aktywnego profilu"
      >
        <dl className="active-voice-context__grid">
          {context.cardRows.map((row) => (
            <div key={row.label} className="active-voice-context__cell" title={`${row.label}: ${row.value}`}>
              <dt className="active-voice-context__cell-label">{row.label}</dt>
              <dd
                className={`active-voice-context__cell-value ${row.muted ? "text-muted/70 italic" : ""}`.trim()}
              >
                {row.value}
              </dd>
            </div>
          ))}
        </dl>
      </div>
    </div>
  );
}
