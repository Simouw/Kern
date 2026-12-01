import {
  closeGit,
  closeRe,
  closeSettings,
  current,
  openSettings,
  setModelPickerOpen,
} from "../store";
import type { TourDefinition, TourId } from "./types";

const isDesktopViewport = () =>
  typeof window === "undefined" || window.innerWidth > 819;

function ensureDesktopChatSurface() {
  closeSettings();
  closeGit();
  closeRe();
  // Expand desktop navigator if collapsed so navigation targets are visible.
  const nav = document.querySelector<HTMLElement>(".shell-navigator.collapsed");
  if (nav) {
    document
      .querySelector<HTMLButtonElement>('.shell-workbench-bar button[aria-expanded="false"]')
      ?.click();
  }
}

export const TOURS: Record<TourId, TourDefinition> = {
  core: {
    id: "core",
    version: 2,
    title: (t) => t("tour.core.title"),
    description: (t) => t("tour.core.description"),
    durationLabel: (t) => t("tour.core.duration"),
    steps: [
      {
        id: "navigator",
        target: '[data-tour="navigator"]',
        fallbackTarget: '[data-tour="mobile-tabbar"]',
        title: (t) => t("tour.core.navigator.title"),
        description: (t) => t("tour.core.navigator.desc"),
        placement: "right",
        padding: 6,
        radius: 12,
        beforeEnter: () => ensureDesktopChatSurface(),
      },
      {
        id: "search",
        target: '[data-tour="search-trigger"]',
        fallbackTarget: '[data-tour="mobile-chats-search"]',
        title: (t) => t("tour.core.search.title"),
        description: (t) => t("tour.core.search.desc"),
        placement: "right",
        padding: 6,
        radius: 9,
        beforeEnter: () => ensureDesktopChatSurface(),
      },
      {
        id: "composer",
        target: '[data-tour="composer"]',
        fallbackTarget: '[data-tour="new-chat"]',
        title: (t) => t("tour.core.composer.title"),
        description: (t) => t("tour.core.composer.desc"),
        placement: "top",
        padding: 8,
        radius: 16,
        when: () => isDesktopViewport(),
        beforeEnter: () => ensureDesktopChatSurface(),
      },
      {
        id: "model-agent",
        target: '[data-tour="model-agent"]',
        title: (t) => t("tour.core.model.title"),
        description: (t) => t("tour.core.model.desc"),
        placement: "top",
        padding: 6,
        radius: 10,
        when: () => isDesktopViewport() && Boolean(current()),
        beforeEnter: () => ensureDesktopChatSurface(),
        onExit: () => setModelPickerOpen(false),
        interactive: {
          hint: (t) => t("tour.core.model.hint"),
          observe: (_target, onComplete) => {
            const pill = document.querySelector<HTMLElement>('[data-tour="agent-pill"]');
            const modelBtn = document.querySelector<HTMLElement>('[data-tour="model-picker"]');
            const handler = () => onComplete();
            modelBtn?.addEventListener("click", handler, { once: true });
            pill?.addEventListener("click", handler, { once: true });
            return () => {
              modelBtn?.removeEventListener("click", handler);
              pill?.removeEventListener("click", handler);
            };
          },
        },
      },
      {
        id: "rail-surfaces",
        target: '[data-tour="rail-surfaces"]',
        fallbackTarget: '[data-tour="mobile-tabbar"]',
        title: (t) => t("tour.core.surfaces.title"),
        description: (t) => t("tour.core.surfaces.desc"),
        placement: "right",
        padding: 6,
        radius: 12,
        beforeEnter: () => ensureDesktopChatSurface(),
      },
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
    version: 1,
    title: (t) => t("tour.workbench.title"),
    description: (t) => t("tour.workbench.description"),
    durationLabel: (t) => t("tour.workbench.duration"),
    steps: [
      {
        id: "studio",
        target: '[data-tour="rail-studio"]',
        title: (t) => t("tour.workbench.studio.title"),
        description: (t) => t("tour.workbench.studio.desc"),
        placement: "right",
        padding: 6,
        radius: 10,
        beforeEnter: () => ensureDesktopChatSurface(),
        when: () => isDesktopViewport(),
      },
      {
        id: "git",
        target: '[data-tour="rail-git"]',
        title: (t) => t("tour.workbench.git.title"),
        description: (t) => t("tour.workbench.git.desc"),
        placement: "right",
        padding: 6,
        radius: 10,
        beforeEnter: () => ensureDesktopChatSurface(),
        when: () => isDesktopViewport(),
      },
      {
        id: "re",
        target: '[data-tour="rail-re"]',
        title: (t) => t("tour.workbench.re.title"),
        description: (t) => t("tour.workbench.re.desc"),
        placement: "right",
        padding: 6,
        radius: 10,
        beforeEnter: () => ensureDesktopChatSurface(),
        when: () => isDesktopViewport(),
      },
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
