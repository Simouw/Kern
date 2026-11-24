import { Show } from "solid-js";
import GitView from "../components/GitView";
import Settings from "../components/Settings";
import StudioPanel from "../components/StudioPanel";
import type { SettingsSection } from "../components/Settings";
import { Icon } from "./icons";
import {
  closeGit,
  closeSettings,
  closeStudio,
  current,
  gitPath,
  models,
  openSession,
  projectSessions,
  providers,
  refreshConfig,
  refreshProvidersAndModels,
  refreshStudioAttachments,
  setSpaceId,
  setStudioSelectRequested,
  settingsSection,
  studioOpen,
  studioSelectRequested,
  studioSession,
  t,
  unlock,
} from "./store";
import { createEffect } from "solid-js";

export function SettingsView() {
  return (
    <div class="settings-full" role="dialog" aria-modal="true" aria-label="Settings">
      <button class="icon-btn settings-close" onClick={closeSettings} aria-label="Close settings">
        <Icon name="x" size={16} />
      </button>
      <Settings
        t={t}
        lang="en"
        providers={providers()}
        initialSection={settingsSection() as SettingsSection}
        onLanguage={() => undefined}
        onToken={(value) => void unlock(value)}
        onProvidersChanged={() => void refreshProvidersAndModels()}
        onCatalogChanged={() => void refreshProvidersAndModels()}
        onConfigChanged={() => void refreshConfig()}
        onOpenSpace={(id) => {
          setSpaceId(id);
          const first = projectSessions(id)[0];
          if (first) void openSession(first);
          else closeSettings();
        }}
      />
    </div>
  );
}

export function GitShell() {
  return (
    <div class="git-full" role="dialog" aria-modal="true" aria-label="Git">
      <GitView
        t={t}
        path={gitPath()}
        sessionId={current()?.id}
        models={models()}
        onClose={closeGit}
      />
    </div>
  );
}

export function StudioShell() {
  createEffect(() => {
    if (!studioSelectRequested()) return;
    const session = studioSession();
    if (!session) return;
    const timer = window.setTimeout(() => {
      window.dispatchEvent(new KeyboardEvent("keydown", { key: "i", ctrlKey: true }));
      setStudioSelectRequested(false);
    }, 450);
    return () => window.clearTimeout(timer);
  });

  return (
    <Show when={studioOpen() && studioSession()}>
      <div class="floating studio-window-shell">
        <StudioPanel
          t={t}
          session={studioSession()!}
          focus={false}
          chatVisible
          onToggleFocus={() => undefined}
          onToggleChat={() => undefined}
          onClose={closeStudio}
          onAttachmentsChanged={() => void refreshStudioAttachments()}
        />
      </div>
    </Show>
  );
}
