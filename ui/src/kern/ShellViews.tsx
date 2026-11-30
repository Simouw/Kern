import { Suspense, createEffect, lazy } from "solid-js";
import type { SettingsSection } from "../components/Settings";

// The Git view, Settings and the RE workbench are large, rarely opened surfaces.
// Keep them out of the initial bundle and load them on first use.
const GitView = lazy(() => import("../components/GitView"));
const Settings = lazy(() => import("../components/Settings"));
const ReWorkbench = lazy(() => import("./ReWorkbench"));
import { Icon } from "./icons";
import {
  agents,
  closeGit,
  closeSettings,
  current,
  gitPath,
  lang,
  models,
  openSession,
  projectSessions,
  providers,
  refreshConfig,
  refreshProvidersAndModels,
  setLang,
  setSettingsSection,
  setSpaceId,
  setStudioSelectRequested,
  settingsSection,
  studioSelectRequested,
  studioSession,
  t,
  unlock,
} from "./store";

export function SettingsView() {
  return (
    <div class="settings-full" role="dialog" aria-modal="true" aria-labelledby="settings-dialog-title">
      <button class="icon-btn settings-close" onClick={closeSettings} aria-label={t("kern.close")}>
        <Icon name="x" size={16} />
      </button>
      <Suspense fallback={<div class="settings-loading" aria-busy="true" />}>
        <Settings
          t={t}
          lang={lang()}
          providers={providers()}
          models={models()}
          agents={agents()}
          initialSection={settingsSection() as SettingsSection}
          onSectionChange={setSettingsSection}
          onLanguage={setLang}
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
      </Suspense>
    </div>
  );
}

export function GitShell() {
  return (
    <div class="git-full" role="dialog" aria-modal="true" aria-label={t("kern.git")}>
      <Suspense fallback={<div class="settings-loading" aria-busy="true" />}>
        <GitView
          t={t}
          path={gitPath()}
          sessionId={current()?.id}
          models={models()}
          onClose={closeGit}
        />
      </Suspense>
    </div>
  );
}

export function ReShell() {
  return (
    <div class="re-full" role="dialog" aria-modal="true" aria-label={t("kern.reTitle")}>
      <Suspense fallback={<div class="settings-loading" aria-busy="true" />}>
        <ReWorkbench />
      </Suspense>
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

  // Studio is now embedded natively as an Onlook-first Split View inside ChatStage / HulyShell,
  // never as a floating overlay covering the UI.
  return null;
}
