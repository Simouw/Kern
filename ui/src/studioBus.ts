export type StudioCommand =
  | "toggle-select"
  | "refresh"
  | "open-tab"
  | "start"
  | "stop"
  | "toggle-chat"
  | "toggle-focus"
  | "analyze";

const EVENT = "rcode:studio-command";

/**
 * The Studio panel lives inside the preview surface while its controls live in
 * the Studio rail, so the rail publishes intents instead of owning the state.
 */
export function studioCommand(command: StudioCommand) {
  window.dispatchEvent(new CustomEvent<StudioCommand>(EVENT, { detail: command }));
}

export function onStudioCommand(listener: (command: StudioCommand) => void) {
  const handler = (event: Event) => listener((event as CustomEvent<StudioCommand>).detail);
  window.addEventListener(EVENT, handler);
  return () => window.removeEventListener(EVENT, handler);
}
