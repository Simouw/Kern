import { createSignal } from "solid-js";
import type { Session } from "../../api";
import {
  activeProject,
  closeGit,
  closeRe,
  closeSettings,
  closeStudio,
  current,
  gitPath,
  openGit,
  openRe,
  openSession,
  openSettings,
  openStudio,
  projects,
  setCurrent,
  settingsSection,
  studioOpen,
  view,
} from "../store";
import { TOURS } from "./tours";
import { resetTourDemoSignals } from "./tourSignals";
import type { OnboardingPersistedState, TourDefinition, TourId, TourStep } from "./types";

export const ONBOARDING_VERSION = 2;
const STORAGE_KEY = "kern.onboarding.v2";

type ViewSnapshot = {
  view: "chat" | "settings" | "git" | "re";
  settingsSection: string;
  studioOpen: boolean;
  session: Session | null;
  gitPath: string;
};

function defaultState(): OnboardingPersistedState {
  return {
    version: ONBOARDING_VERSION,
    welcomeStatus: "pending",
    completedTours: [],
    activeTour: null,
  };
}

export function readOnboardingState(): OnboardingPersistedState {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (!raw) return defaultState();
    const parsed = JSON.parse(raw) as Partial<OnboardingPersistedState>;
    const welcomeStatus =
      parsed.welcomeStatus === "skipped" || parsed.welcomeStatus === "completed"
        ? parsed.welcomeStatus
        : "pending";
    const completedTours = Array.isArray(parsed.completedTours)
      ? parsed.completedTours.filter((id): id is TourId => id === "core" || id === "models" || id === "workbench")
      : [];
    return {
      version: typeof parsed.version === "number" ? parsed.version : ONBOARDING_VERSION,
      welcomeStatus,
      completedTours,
      activeTour: parsed.activeTour ?? null,
    };
  } catch {
    return defaultState();
  }
}

function writeOnboardingState(next: OnboardingPersistedState) {
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(next));
  } catch {
    // Ignore storage quota or private-mode failures.
  }
}

const [persisted, setPersisted] = createSignal<OnboardingPersistedState>(readOnboardingState());
const [welcomeOpen, setWelcomeOpen] = createSignal(false);
const [activeTourId, setActiveTourId] = createSignal<TourId | null>(null);
const [activeSteps, setActiveSteps] = createSignal<TourStep[]>([]);
const [stepIndex, setStepIndex] = createSignal(0);
const [targetEl, setTargetEl] = createSignal<HTMLElement | null>(null);
const [interactiveDone, setInteractiveDone] = createSignal(false);
const [resolvingStep, setResolvingStep] = createSignal(false);

let snapshot: ViewSnapshot | null = null;
let interactiveCleanup: (() => void) | null = null;
let transitionSeq = 0;

export {
  welcomeOpen,
  activeTourId,
  activeSteps,
  stepIndex,
  targetEl,
  interactiveDone,
  resolvingStep,
  persisted,
};

export function currentTour(): TourDefinition | null {
  const id = activeTourId();
  return id ? TOURS[id] ?? null : null;
}

export function currentStep(): TourStep | null {
  return activeSteps()[stepIndex()] ?? null;
}

export function isTourCompleted(id: TourId): boolean {
  return persisted().completedTours.includes(id);
}

function updatePersisted(patch: (prev: OnboardingPersistedState) => OnboardingPersistedState) {
  const next = patch(persisted());
  setPersisted(next);
  writeOnboardingState(next);
}

/** Called once on app boot after initial data is loaded. */
export function initOnboardingOnBoot() {
  const state = readOnboardingState();
  setPersisted(state);
  if (state.welcomeStatus === "pending") {
    setWelcomeOpen(true);
  }
}

export function openWelcome() {
  if (activeTourId()) closeTour({ restore: false });
  setWelcomeOpen(true);
}

export function skipWelcome() {
  setWelcomeOpen(false);
  updatePersisted((prev) => ({
    ...prev,
    welcomeStatus: prev.welcomeStatus === "completed" ? "completed" : "skipped",
    activeTour: null,
  }));
}

function clearInteractive() {
  if (interactiveCleanup) {
    try {
      interactiveCleanup();
    } catch {
      // ignore cleanup error
    }
    interactiveCleanup = null;
  }
  setInteractiveDone(false);
}

function captureSnapshot() {
  snapshot = {
    view: view(),
    settingsSection: settingsSection(),
    studioOpen: studioOpen(),
    session: current(),
    gitPath: gitPath(),
  };
}

function restoreSnapshot() {
  const snap = snapshot;
  snapshot = null;
  if (!snap) return;

  if (snap.session) {
    if (current()?.id !== snap.session.id) {
      void openSession(snap.session);
    }
  } else if (current()) {
    setCurrent(null);
  }

  if (snap.studioOpen) {
    openStudio();
  } else {
    closeStudio();
  }

  if (snap.view === "settings") {
    closeGit();
    closeRe();
    openSettings(snap.settingsSection);
  } else if (snap.view === "git") {
    closeSettings();
    closeRe();
    const dir =
      snap.gitPath || snap.session?.directory || activeProject()?.worktree || projects()[0]?.worktree || "";
    if (dir) openGit(dir);
    else closeGit();
  } else if (snap.view === "re") {
    closeSettings();
    closeGit();
    openRe();
  } else {
    closeSettings();
    closeGit();
    closeRe();
  }
}

function queryVisibleElement(selector: string): HTMLElement | null {
  const nodes = document.querySelectorAll<HTMLElement>(selector);
  for (const el of nodes) {
    const rect = el.getBoundingClientRect();
    const style = window.getComputedStyle(el);
    if (
      rect.width > 0 &&
      rect.height > 0 &&
      style.display !== "none" &&
      style.visibility !== "hidden"
    ) {
      return el;
    }
  }
  return null;
}

async function waitForStepTarget(step: TourStep, seq: number): Promise<HTMLElement | null> {
  const resolvePrimary = () => {
    const primary = typeof step.target === "function" ? step.target() : step.target;
    return queryVisibleElement(primary);
  };
  const resolveFallback = () =>
    step.fallbackTarget ? queryVisibleElement(step.fallbackTarget) : null;

  const immediate = resolvePrimary();
  if (immediate) return immediate;

  return new Promise((resolvePromise) => {
    let settled = false;
    let observer: MutationObserver | null = null;
    let raf = 0;

    const finish = (el: HTMLElement | null) => {
      if (settled) return;
      settled = true;
      observer?.disconnect();
      if (raf) cancelAnimationFrame(raf);
      window.clearTimeout(timer);
      resolvePromise(el);
    };

    const probe = () => {
      if (seq !== transitionSeq) {
        finish(null);
        return;
      }
      const found = resolvePrimary();
      if (found) finish(found);
    };

    observer = new MutationObserver(() => {
      if (raf) cancelAnimationFrame(raf);
      raf = requestAnimationFrame(probe);
    });
    observer.observe(document.body, {
      childList: true,
      subtree: true,
      attributes: true,
      attributeFilter: ["class", "style", "hidden", "aria-hidden", "data-open"],
    });

    const timer = window.setTimeout(() => {
      finish(resolvePrimary() ?? resolveFallback());
    }, 1500);
  });
}

async function activateStep(index: number) {
  const steps = activeSteps();
  const prevStep = currentStep();
  prevStep?.onExit?.();
  clearInteractive();

  const clamped = Math.max(0, Math.min(index, steps.length - 1));
  const step = steps[clamped];
  if (!step) return;

  const seq = ++transitionSeq;
  setResolvingStep(true);
  setStepIndex(clamped);

  if (step.beforeEnter) {
    try {
      await step.beforeEnter();
    } catch {
      // Continue gracefully even if step navigation setup throws.
    }
  }
  if (seq !== transitionSeq) return;

  const found = await waitForStepTarget(step, seq);
  if (seq !== transitionSeq) return;

  setTargetEl(found);
  setResolvingStep(false);

  if (found) {
    found.scrollIntoView({ block: "nearest", inline: "nearest" });
    if (step.interactive) {
      interactiveCleanup = step.interactive.observe(found, () => {
        setInteractiveDone(true);
      });
    }
  }

  const id = activeTourId();
  if (id) {
    updatePersisted((prev) => ({
      ...prev,
      activeTour: { id, stepId: step.id },
    }));
  }
}

export async function startTour(tourId: TourId = "core", startIndex = 0) {
  const def = TOURS[tourId];
  if (!def) return;

  setWelcomeOpen(false);
  captureSnapshot();

  const eligible = def.steps.filter((step) => (step.when ? step.when() : true));
  if (eligible.length === 0) return;

  setActiveTourId(tourId);
  setActiveSteps(eligible);
  updatePersisted((prev) => ({
    ...prev,
    welcomeStatus: "completed",
  }));
  await activateStep(startIndex);
}

export async function nextTourStep() {
  const total = activeSteps().length;
  if (total === 0) return;
  if (stepIndex() + 1 >= total) {
    finishTour();
    return;
  }
  await activateStep(stepIndex() + 1);
}

export async function prevTourStep() {
  if (stepIndex() <= 0) return;
  await activateStep(stepIndex() - 1);
}

export function finishTour() {
  const id = activeTourId();
  currentStep()?.onExit?.();
  clearInteractive();
  resetTourDemoSignals();
  transitionSeq++;
  setActiveTourId(null);
  setActiveSteps([]);
  setTargetEl(null);
  setResolvingStep(false);

  if (id) {
    updatePersisted((prev) => ({
      ...prev,
      version: ONBOARDING_VERSION,
      welcomeStatus: "completed",
      completedTours: prev.completedTours.includes(id)
        ? prev.completedTours
        : [...prev.completedTours, id],
      activeTour: null,
    }));
  }
  restoreSnapshot();
}

export function closeTour(options: { restore?: boolean; markSkipped?: boolean } = {}) {
  const shouldRestore = options.restore ?? true;
  currentStep()?.onExit?.();
  clearInteractive();
  resetTourDemoSignals();
  transitionSeq++;
  setActiveTourId(null);
  setActiveSteps([]);
  setTargetEl(null);
  setResolvingStep(false);

  updatePersisted((prev) => ({
    ...prev,
    welcomeStatus:
      options.markSkipped && prev.welcomeStatus === "pending"
        ? "skipped"
        : prev.welcomeStatus === "pending"
          ? "skipped"
          : prev.welcomeStatus,
    activeTour: null,
  }));

  if (shouldRestore) {
    restoreSnapshot();
  }
}

/** Used in tests or diagnostics to reset persisted onboarding state. */
export function resetOnboardingState() {
  const fresh = defaultState();
  setPersisted(fresh);
  writeOnboardingState(fresh);
}
