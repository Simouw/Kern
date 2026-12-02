import type { Placement } from "@floating-ui/dom";
import type { T } from "../../i18n";

export type TourId = "core" | "models" | "workbench";

export type TourInteractive = {
  hint: (t: T) => string;
  observe: (target: HTMLElement, onComplete: () => void) => () => void;
};

export type TourStep = {
  id: string;
  target: string | (() => string);
  fallbackTarget?: string;
  title: (t: T) => string;
  description: (t: T) => string;
  placement?: Placement;
  padding?: number;
  radius?: number;
  /** Optional predicate; steps returning false are cleanly skipped. */
  when?: () => boolean;
  /** Optional navigation/view preparation before searching for target. */
  beforeEnter?: () => Promise<void> | void;
  /** Optional cleanup executed when leaving this step. */
  onExit?: () => void;
  /** Optional interactive completion hook attached to the highlighted element. */
  interactive?: TourInteractive;
};

export type TourDefinition = {
  id: TourId;
  version: number;
  title: (t: T) => string;
  description: (t: T) => string;
  durationLabel: (t: T) => string;
  steps: TourStep[];
};

export type WelcomeStatus = "pending" | "skipped" | "completed";

export type OnboardingPersistedState = {
  version: number;
  welcomeStatus: WelcomeStatus;
  completedTours: TourId[];
  activeTour?: {
    id: TourId;
    stepId: string;
  } | null;
};
