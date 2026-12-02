import type { T } from "../../i18n";
import {
  activeProject,
  closeGit,
  closeRe,
  closeSettings,
  closeStudio,
  current,
  openGit,
  openRe,
  openSession,
  openSettings,
  openStudio,
  projectSessions,
  projects,
  setModelPickerOpen,
  spaceId,
  studioOpen,
} from "../store";
import {
  resetTourDemoSignals,
  setTourGitDemoMode,
  setTourStudioDemoMode,
} from "./tourSignals";
import type { TourDefinition, TourId, TourStep } from "./types";

const isDesktopViewport = () =>
  typeof window === "undefined" || window.innerWidth > 819;

let studioAutoOpenedByTour = false;

function resetTourOpenedStudio() {
  setTourStudioDemoMode("off");
  if (studioAutoOpenedByTour) {
    closeStudio();
    studioAutoOpenedByTour = false;
  }
}

function resetTourGit() {
  setTourGitDemoMode(false);
  closeGit();
}

function findWorkspaceDir(): string {
  return current()?.directory ?? activeProject()?.worktree ?? projects()[0]?.worktree ?? "";
}

function findStudioSession() {
  return current() ?? projectSessions(spaceId())[0] ?? null;
}

async function openTourStudio(mode: "launch" | "preview") {
  closeSettings();
  resetTourGit();
  closeRe();
  const sess = findStudioSession();
  if (sess && current()?.id !== sess.id) {
    await openSession(sess);
  }
  if (!studioOpen()) {
    studioAutoOpenedByTour = true;
    openStudio();
  }
  setTourStudioDemoMode(mode);
}

function openTourGitSurface() {
  resetTourOpenedStudio();
  closeSettings();
  closeRe();
  const dir = findWorkspaceDir();
  if (dir) {
    setTourGitDemoMode(false);
    openGit(dir);
  } else {
    setTourGitDemoMode(true);
    openGit("__tour_demo__");
  }
  window.dispatchEvent(new CustomEvent("kern:git-tab", { detail: "changes" }));
}

function openTourReSurface(tab: "study" | "native" | "js" | "formats" | "compare" | "ledger" = "study") {
  resetTourOpenedStudio();
  resetTourGit();
  closeSettings();
  openRe();
  window.dispatchEvent(new CustomEvent("kern:re-tab", { detail: tab }));
}

function ensureDesktopChatSurface() {
  resetTourOpenedStudio();
  resetTourGit();
  closeSettings();
  closeRe();
  // Expand desktop navigator if collapsed so rail and sidebar anchors are visible.
  const nav = document.querySelector<HTMLElement>(".shell-navigator.collapsed");
  if (nav) {
    document
      .querySelector<HTMLButtonElement>('.shell-workbench-bar button[aria-expanded="false"]')
      ?.click();
  }
}

function delegateClick(
  root: HTMLElement | Document,
  selector: string,
  onComplete: () => void,
): () => void {
  const handler = (event: Event) => {
    const el = event.target as HTMLElement | null;
    if (el?.closest(selector)) {
      onComplete();
    }
  };
  root.addEventListener("click", handler, true);
  return () => root.removeEventListener("click", handler, true);
}

function buildStudioTourSteps(prefix: string): TourStep[] {
  return [
    {
      id: `${prefix}-studio-launch`,
      target: '[data-tour="studio-launch"]',
      fallbackTarget: '[data-tour="studio-head"]',
      title: (t) => t("tour.studio.launch.title"),
      description: (t) => t("tour.studio.launch.desc"),
      placement: "right",
      padding: 8,
      radius: 14,
      when: () => isDesktopViewport(),
      beforeEnter: () => openTourStudio("launch"),
      interactive: {
        hint: (t) => t("tour.studio.launch.hint"),
        observe: (_target, onComplete) =>
          delegateClick(
            document,
            '[data-tour="studio-launch"] button, [data-tour="studio-launch"] summary, [data-tour="studio-launch"] input',
            onComplete,
          ),
      },
    },
    {
      id: `${prefix}-studio-interact`,
      target: '[data-tour="studio-panel"]',
      fallbackTarget: '[data-tour="studio-toolbar"]',
      title: (t) => t("tour.studio.interact.title"),
      description: (t) => t("tour.studio.interact.desc"),
      placement: "right",
      padding: 6,
      radius: 12,
      when: () => isDesktopViewport(),
      beforeEnter: () => openTourStudio("preview"),
      interactive: {
        hint: (t) => t("tour.studio.interact.hint"),
        observe: (_target, onComplete) =>
          delegateClick(
            document,
            ".preview-select-btn, .preview-vp-btn, .studio-tour-demo-el",
            onComplete,
          ),
      },
    },
  ];
}

function buildGitTourSteps(prefix: string): TourStep[] {
  return [
    {
      id: `${prefix}-git-diff`,
      target: '[data-tour="git-files"]',
      fallbackTarget: '[data-tour="git-tabs"]',
      title: (t) => t("tour.git.diff.title"),
      description: (t) => t("tour.git.diff.desc"),
      placement: "right",
      padding: 6,
      radius: 12,
      beforeEnter: () => openTourGitSurface(),
      interactive: {
        hint: (t) => t("tour.git.diff.hint"),
        observe: (_target, onComplete) =>
          delegateClick(document, ".git-file-name, .git-file-act", onComplete),
      },
    },
    {
      id: `${prefix}-git-commit`,
      target: '[data-tour="git-commit"]',
      fallbackTarget: '[data-tour="git-tabs"]',
      title: (t) => t("tour.git.commit.title"),
      description: (t) => t("tour.git.commit.desc"),
      placement: "right",
      padding: 6,
      radius: 12,
      beforeEnter: () => openTourGitSurface(),
      onExit: () => setTourGitDemoMode(false),
      interactive: {
        hint: (t) => t("tour.git.commit.hint"),
        observe: (target, onComplete) =>
          delegateClick(
            target,
            "button, textarea",
            onComplete,
          ),
      },
    },
  ];
}

function buildReTourSteps(prefix: string): TourStep[] {
  return [
    {
      id: `${prefix}-re-load`,
      target: '[data-tour="re-inputs"]',
      fallbackTarget: '[data-tour="rail-re"]',
      title: (t) => t("tour.re.load.title"),
      description: (t) => t("tour.re.load.desc"),
      placement: "bottom",
      padding: 6,
      radius: 10,
      beforeEnter: () => openTourReSurface("study"),
      interactive: {
        hint: (t) => t("tour.re.load.hint"),
        observe: (target, onComplete) =>
          delegateClick(
            target,
            "input, button",
            onComplete,
          ),
      },
    },
    {
      id: `${prefix}-re-ai`,
      target: '[data-tour="re-ai-card"]',
      fallbackTarget: '[data-tour="re-tabs"]',
      title: (t) => t("tour.re.ai.title"),
      description: (t) => t("tour.re.ai.desc"),
      placement: "right",
      padding: 6,
      radius: 12,
      beforeEnter: () => openTourReSurface("study"),
      interactive: {
        hint: (t) => t("tour.re.ai.hint"),
        observe: (_target, onComplete) =>
          delegateClick(document, '[data-tour="re-ai-card"] button', onComplete),
      },
    },
    {
      id: `${prefix}-re-tabs`,
      target: '[data-tour="re-tabs"]',
      fallbackTarget: '[data-tour="rail-re"]',
      title: (t) => t("tour.re.tabs.title"),
      description: (t) => t("tour.re.tabs.desc"),
      placement: "bottom",
      padding: 6,
      radius: 10,
      beforeEnter: () => openTourReSurface("study"),
      interactive: {
        hint: (t) => t("tour.re.tabs.hint"),
        observe: (_target, onComplete) =>
          delegateClick(document, ".re-tab", onComplete),
      },
    },
  ];
}

export const TOURS: Record<TourId, TourDefinition> = {
  core: {
    id: "core",
    version: 4,
    title: (t) => t("tour.core.title"),
    description: (t) => t("tour.core.description"),
    durationLabel: (t) => t("tour.core.duration"),
    steps: [
      {
        id: "navigator",
        target: () => (isDesktopViewport() ? '[data-tour="navigator"]' : '[data-tour="mobile-tabbar"]'),
        fallbackTarget: '[data-tour="mobile-tabbar"]',
        title: (t) => t("tour.core.navigator.title"),
        description: (t) => t("tour.core.navigator.desc"),
        placement: "right",
        padding: 6,
        radius: 12,
        beforeEnter: () => ensureDesktopChatSurface(),
      },
      ...buildStudioTourSteps("core"),
      ...buildGitTourSteps("core"),
      ...buildReTourSteps("core"),
      {
        id: "rail-dock",
        target: '[data-tour="rail-dock"]',
        title: (t) => t("tour.core.dock.title"),
        description: (t) => t("tour.core.dock.desc"),
        placement: "right",
        padding: 6,
        radius: 12,
        when: () => isDesktopViewport(),
        beforeEnter: () => ensureDesktopChatSurface(),
      },
      {
        id: "settings-connection",
        target: '[data-tour="settings-connection-card"]',
        fallbackTarget: '[data-tour="rail-settings"]',
        title: (t) => t("tour.core.accounts.title"),
        description: (t) => t("tour.core.accounts.desc"),
        placement: "bottom",
        padding: 8,
        radius: 14,
        beforeEnter: () => {
          resetTourDemoSignals();
          closeGit();
          closeRe();
          openSettings("connection");
        },
      },
    ],
  },
  models: {
    id: "models",
    version: 1,
    title: (t) => t("tour.models.title"),
    description: (t) => t("tour.models.description"),
    durationLabel: (t) => t("tour.models.duration"),
    steps: [
      {
        id: "connection",
        target: '[data-tour="settings-connection-card"]',
        title: (t) => t("tour.models.connection.title"),
        description: (t) => t("tour.models.connection.desc"),
        placement: "bottom",
        padding: 8,
        radius: 14,
        beforeEnter: () => openSettings("connection"),
      },
      {
        id: "providers",
        target: '[data-tour="settings-providers-toolbar"]',
        title: (t) => t("tour.models.providers.title"),
        description: (t) => t("tour.models.providers.desc"),
        placement: "bottom",
        padding: 8,
        radius: 12,
        beforeEnter: () => openSettings("providers"),
      },
      {
        id: "picker",
        target: '[data-tour="model-picker"]',
        title: (t) => t("tour.models.picker.title"),
        description: (t) => t("tour.models.picker.desc"),
        placement: "top",
        padding: 6,
        radius: 10,
        beforeEnter: () => ensureDesktopChatSurface(),
        onExit: () => setModelPickerOpen(false),
        when: () => Boolean(current()),
      },
    ],
  },
  workbench: {
    id: "workbench",
    version: 3,
    title: (t) => t("tour.workbench.title"),
    description: (t) => t("tour.workbench.description"),
    durationLabel: (t) => t("tour.workbench.duration"),
    steps: [
      ...buildStudioTourSteps("wb"),
      ...buildGitTourSteps("wb"),
      ...buildReTourSteps("wb"),
      {
        id: "dock",
        target: '[data-tour="rail-dock"]',
        title: (t) => t("tour.workbench.dock.title"),
        description: (t) => t("tour.workbench.dock.desc"),
        placement: "right",
        padding: 6,
        radius: 12,
        beforeEnter: () => ensureDesktopChatSurface(),
        when: () => isDesktopViewport(),
      },
    ],
  },
};
