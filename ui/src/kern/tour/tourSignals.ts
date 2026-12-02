import { createSignal } from "solid-js";
import type { Session } from "../../api";

export type TourStudioDemoMode = "off" | "launch" | "preview";

/** Safe read-only placeholder session used when the product tour opens Studio before any thread exists. */
export const TOUR_DEMO_SESSION: Session = {
  id: "",
  projectId: "",
  slug: "tour-preview",
  directory: "",
  title: "Live App Preview",
  cost: 0,
  tokens: { input: 0, output: 0, reasoning: 0, cacheRead: 0, cacheWrite: 0 },
  readOnly: false,
  timeCreated: 0,
  timeUpdated: 0,
};

const [tourStudioDemoMode, setTourStudioDemoMode] = createSignal<TourStudioDemoMode>("off");
const [tourGitDemoMode, setTourGitDemoMode] = createSignal(false);

export {
  tourStudioDemoMode,
  setTourStudioDemoMode,
  tourGitDemoMode,
  setTourGitDemoMode,
};

export function resetTourDemoSignals() {
  setTourStudioDemoMode("off");
  setTourGitDemoMode(false);
}
