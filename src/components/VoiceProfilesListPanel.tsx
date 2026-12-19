import { useCallback, useEffect, useMemo, useState } from "react";
import { confirm } from "@tauri-apps/plugin-dialog";
import { getAppSettings } from "../api/tauri";
import type { TtsVoiceProfile } from "../appSettings";
import { getMockAppSettingsView } from "../lib/mockUi";
import { isMockUiMode } from "../lib/mockUi/isMockUiMode";
import {
  deleteVoiceProfile,
  groupProfilesByProvider,
  isRerouteProfile,
  previewTextForProfile,
  setRerouteVoiceProfile,
} from "../lib/voiceProfiles";
import { exportVoicePackFromProfile, importVoicePackFromDialog } from "../lib/voicePack";
import { VOICE_PROFILES_CHANGED } from "../lib/voiceProfilesEvents";
import { shortcutDisplayLabel } from "../lib/quickHotkeyPreset";
import { providerBadgeMeta } from "../lib/providerBadge";
import type { Generation } from "../types";
import VoiceProfileChatRow from "./VoiceProfileChatRow";
import VoiceProfileContextMenu from "./VoiceProfileContextMenu";
import VoiceProfileShortcutFooter from "./VoiceProfileShortcutFooter";
import FastWorkExportDialog from "./FastWorkExportDialog";

function ProviderGroupHeading({
  provider,
  label,
  count,
  headingId,
  collapsed,
  onToggle,
}: {
  provider: string;
  label: string;
  count: number;
  headingId: string;
  collapsed: boolean;
  onToggle: () => void;
}) {
  const badge = providerBadgeMeta(provider);
  return (
    <h3 id={headingId} className="voice-profile-chat-group-heading">
      <button
        type="button"
        className="flex w-full min-w-0 items-center gap-1.5 text-left"
        aria-expanded={!collapsed}
        aria-label={`${collapsed ? "Rozwiń" : "Zwiń"} grupę ${label}`}
        onClick={onToggle}
      >
        <span aria-hidden="true" className="w-3 text-center text-muted/80">{collapsed ? "▸" : "▾"}</span>
        <img src={badge.iconUrl} alt="" className="size-3.5 object-contain shrink-0" draggable={false} />
        <span className="truncate">{label}</span>
        <span className="ml-auto tabular-nums text-muted/80 font-medium">{count}</span>
      </button>
    </h3>
  );
}

interface Props {
  variant?: "sidebar" | "settings";
  recentGenerations: Generation[];
  activeProfileId: string | null;
  onSelectProfile: (profile: TtsVoiceProfile) => void;
  onEditProfile: (profile: TtsVoiceProfile) => void;
  onError: (message: string) => void;
  onSuccess?: (message: string) => void;
  onProfileDeleted?: (profileId: string) => void;
}

export default function VoiceProfilesListPanel({
  variant = "sidebar",
  recentGenerations,
  activeProfileId,
  onSelectProfile,
  onEditProfile,
  onError,
  onSuccess,
  onProfileDeleted,
}: Props) {
  const [profiles, setProfiles] = useState<TtsVoiceProfile[]>([]);
  const [collapsedProviders, setCollapsedProviders] = useState<string[]>(() => {
    try {
      const value: unknown = JSON.parse(localStorage.getItem("ttsHub.voiceProfiles.collapsedProviders") ?? "[]");
      return Array.isArray(value) ? value.filter((item): item is string => typeof item === "string") : [];
    } catch {
      return [];
    }
  });
  const [rerouteProfileId, setRerouteProfileId] = useState<string | null>(null);
  const [contextMenu, setContextMenu] = useState<{
    profile: TtsVoiceProfile;
    x: number;
    y: number;
  } | null>(null);
  const [fastWorkExportProfile, setFastWorkExportProfile] = useState<TtsVoiceProfile | null>(null);

  const refresh = () => {
    if (isMockUiMode()) {
      const view = getMockAppSettingsView();
      setProfiles(view.voice_profiles ?? []);
      setRerouteProfileId(view.reroute_voice_profile_id ?? null);
      return;
    }
    void getAppSettings()
      .then((view) => {
        setProfiles(view.voice_profiles ?? []);
        setRerouteProfileId(view.reroute_voice_profile_id ?? null);
      })
      .catch(() => {
        setProfiles([]);
        setRerouteProfileId(null);
      });
  };

  useEffect(() => {
    refresh();
    window.addEventListener(VOICE_PROFILES_CHANGED, refresh);
    return () => window.removeEventListener(VOICE_PROFILES_CHANGED, refresh);
  }, []);

  const groups = useMemo(() => groupProfilesByProvider(profiles), [profiles]);
  const listed = useMemo(() => groups.flatMap((g) => g.profiles), [groups]);
  const toggleProvider = (provider: string) => {
    setCollapsedProviders((current) => {
      const next = current.includes(provider)
        ? current.filter((item) => item !== provider)
        : [...current, provider];
      try {
        localStorage.setItem("ttsHub.voiceProfiles.collapsedProviders", JSON.stringify(next));
      } catch {
        // Keep the toggle usable when browser storage is unavailable.
      }
      return next;
    });
  };

  const selectedProfile = useMemo(
    () => listed.find((p) => p.id === activeProfileId) ?? null,
    [listed, activeProfileId],
  );

  useEffect(() => {
    if (activeProfileId && !listed.some((p) => p.id === activeProfileId)) {
      setContextMenu(null);
    }
  }, [listed, activeProfileId]);

  const handleDeleteProfile = useCallback(
    (profile: TtsVoiceProfile) => {
      void (async () => {
        const ok = await confirm(
          `Usunąć profil „${profile.name}"? Skrót i reroute globalny zostaną usunięte. Historia generacji pozostaje.`,
          { title: "Usuń profil głosu", kind: "warning" },
        );
        if (!ok) return;
        try {
          await deleteVoiceProfile(profile.id);
          setContextMenu(null);
          onProfileDeleted?.(profile.id);
          onSuccess?.(`Usunięto profil „${profile.name}".`);
        } catch (e) {
          onError(String(e));
        }
      })();
    },
    [onError, onProfileDeleted, onSuccess],
  );

  const handleImportPack = useCallback(() => {
    void (async () => {
      try {
        const profile = await importVoicePackFromDialog();
        if (!profile) return;
        onSelectProfile(profile);
        onSuccess?.(`Zaimportowano Voice Pack „${profile.name}".`);
      } catch (e) {
        onError(String(e));
      }
    })();
  }, [onError, onSelectProfile, onSuccess]);

  const handleExportPack = useCallback(
    (profile: TtsVoiceProfile) => {
      void (async () => {
        try {
          const dest = await exportVoicePackFromProfile(profile);
          if (!dest) return;
          onSuccess?.(`Wyeksportowano Voice Pack „${profile.name}".`);
        } catch (e) {
          onError(String(e));
        }
      })();
    },
    [onError, onSuccess],
  );

  if (listed.length === 0) {
    return (
      <div
        className={`flex flex-col items-center justify-center gap-2 text-center ${
          variant === "settings" ? "px-6 py-16" : "px-4 py-10"
        }`}
      >
        <p className="text-sm text-muted">Brak zapisanych profili głosu</p>
        <p className="text-[11px] text-muted/80 leading-relaxed max-w-sm">
          {variant === "settings"
            ? "Dodaj profil w zakładce Voice Box lub Głosy Minimax, albo użyj „Dodaj do listy profili” przy profilu Voice Box."
            : "Kliknij „Dodaj nowy profil” na dole lub dodaj profil Voice Box w zakładce Voice Box."}
        </p>
        <button
          type="button"
          className="mt-2 text-xs text-accent hover:underline"
          onClick={handleImportPack}
        >
          Importuj Voice Pack…
        </button>
      </div>
    );
  }

  return (
    <div className="flex flex-col min-h-0 h-full">
      <div
        className={`shrink-0 flex items-center justify-between gap-2 border-b border-border/50 ${
          variant === "settings" ? "px-4 py-2" : "px-3 py-1.5"
        }`}
      >
        <p className="text-muted leading-snug text-[10px] flex-1 min-w-0">
          Profile są zgrupowane według providera. Kliknij nagłówek, aby zwinąć grupę; kliknij profil, aby go wybrać. PPM — edycja, Voice Pack, reroute lub usunięcie.
          {rerouteProfileId ? (
            <>
              {" "}
              <span className="text-accent2 font-medium">Reroute aktywny.</span>
            </>
          ) : null}
        </p>
        <button
          type="button"
          className="shrink-0 text-[10px] px-2 py-1 rounded border border-border/80 hover:border-accent/60 text-muted hover:text-foreground transition-colors"
          onClick={handleImportPack}
        >
          Importuj pack
        </button>
      </div>
      <div
        className={`voice-profile-chat-list flex-1 min-h-0 overflow-y-auto ${
          variant === "settings" ? "px-1" : ""
        }`}
      >
        {groups.map((group) => (
          <section
            key={group.provider}
            className="voice-profile-chat-group"
            aria-labelledby={`vp-provider-${group.provider}`}
          >
            <ProviderGroupHeading
              headingId={`vp-provider-${group.provider}`}
              provider={group.provider}
              label={group.label}
              count={group.profiles.length}
              collapsed={collapsedProviders.includes(group.provider)}
              onToggle={() => toggleProvider(group.provider)}
            />
            <div id={`vp-provider-content-${group.provider}`} hidden={collapsedProviders.includes(group.provider)}>
            {group.profiles.map((profile) => {
              const preview = previewTextForProfile(profile, recentGenerations);
              const selected = profile.id === activeProfileId;
              const reroute = isRerouteProfile(profile.id, rerouteProfileId);
              const shortcutHint =
                !reroute && profile.shortcut?.trim() && profile.shortcut_enabled !== false
                  ? shortcutDisplayLabel(profile.shortcut)
                  : null;
              return (
                <VoiceProfileChatRow
                  key={profile.id}
                  profile={profile}
                  preview={preview}
                  shortcutHint={shortcutHint}
                  selected={selected}
                  isReroute={reroute}
                  onSelect={() => onSelectProfile(profile)}
                  onContextMenu={(e) => {
                    e.preventDefault();
                    onSelectProfile(profile);
                    setContextMenu({ profile, x: e.clientX, y: e.clientY });
                  }}
                />
              );
            })}
            </div>
          </section>
        ))}
      </div>
      {selectedProfile ? (
        <VoiceProfileShortcutFooter
          profile={selectedProfile}
          onError={onError}
          onSuccess={onSuccess}
          onDelete={() => handleDeleteProfile(selectedProfile)}
        />
      ) : (
        <p className="shrink-0 border-t border-border px-3 py-2 text-[10px] text-muted text-center leading-snug">
          Wybierz profil z listy — ustawienia załadują się do syntezy w edytorze.
        </p>
      )}
      {contextMenu ? (
        <VoiceProfileContextMenu
          profile={contextMenu.profile}
          anchorX={contextMenu.x}
          anchorY={contextMenu.y}
          isReroute={isRerouteProfile(contextMenu.profile.id, rerouteProfileId)}
          onEditSettings={() => onEditProfile(contextMenu.profile)}
          onExportPack={() => handleExportPack(contextMenu.profile)}
          onExportFastWork={() => setFastWorkExportProfile(contextMenu.profile)}
          onSetReroute={() => {
            void setRerouteVoiceProfile(contextMenu.profile.id)
              .then(() => {
                setRerouteProfileId(contextMenu.profile.id);
                onSuccess?.(`Reroute globalny: ${contextMenu.profile.name}`);
              })
              .catch((e) => onError(String(e)));
          }}
          onClearReroute={() => {
            void setRerouteVoiceProfile(null)
              .then(() => {
                setRerouteProfileId(null);
                onSuccess?.("Reroute globalny wyłączony");
              })
              .catch((e) => onError(String(e)));
          }}
          onDelete={() => handleDeleteProfile(contextMenu.profile)}
          onClose={() => setContextMenu(null)}
        />
      ) : null}
      {fastWorkExportProfile ? (
        <FastWorkExportDialog
          profile={fastWorkExportProfile}
          onClose={() => setFastWorkExportProfile(null)}
          onSuccess={onSuccess}
          onError={onError}
        />
      ) : null}
    </div>
  );
}
