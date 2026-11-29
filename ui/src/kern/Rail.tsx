import { createMemo } from "solid-js";
import { Icon, KernMark } from "./icons";
import { warmTooltips } from "./effects";
import { kernLiveLogo } from "./themePrefs";
import {
  busy,
  closeGit,
  closeSettings,
  current,
  inbox,
  missionsOpen,
  openGit,
  openSettings,
  openStudio,
  problemsOpen,
  setMissionsOpen,
  setProblemsOpen,
  setStickiesOpen,
  setTerminalOpen,
  stickiesOpen,
  studioOpen,
  terminalOpen,
  view,
} from "./store";

export default function Rail() {
  const isWorking = createMemo(
    () =>
      busy() ||
      inbox().some((entry) => entry.state?.state === "working"),
  );

  const brandLabel = () => {
    if (!kernLiveLogo()) return "Kern · Static emblem";
    return isWorking() ? "Kern · Working — agents active" : "Kern · Idle — nothing working";
  };

  return (
    <nav class="kern-rail" aria-label="Primary" onPointerOver={() => warmTooltips()}>
      <button
        type="button"
        class="rail-brand has-tooltip"
        aria-label={brandLabel()}
        data-tooltip={brandLabel()}
        data-warm-tip=""
        onClick={() => {
          closeSettings();
          closeGit();
        }}
      >
        <span class="rail-logo-wrap" classList={{ working: isWorking() && kernLiveLogo() }}>
          <KernMark size={30} working={isWorking()} live={kernLiveLogo()} />
        </span>
      </button>

      <button
        type="button"
        class="rail-item has-tooltip"
        classList={{ active: view() === "chat" && !studioOpen() && !terminalOpen() }}
        aria-label="Chats (⌘1)"
        data-tooltip="Chats · ⌘1"
        onClick={() => {
          closeSettings();
          closeGit();
        }}
      >
        <Icon name="message-square" size={19} />
      </button>

      <button
        type="button"
        class="rail-item has-tooltip"
        classList={{ active: studioOpen() }}
        aria-label="Studio (⌘⇧D)"
        data-tooltip="Studio · ⌘⇧D"
        onClick={() => openStudio()}
      >
        <Icon name="columns" size={19} />
      </button>

      <button
        type="button"
        class="rail-item has-tooltip"
        classList={{ active: view() === "git" }}
        aria-label="Git"
        data-tooltip="Git"
        onClick={() => {
          const dir = current()?.directory;
          if (dir) openGit(dir);
        }}
      >
        <Icon name="git-branch" size={19} />
      </button>

      <button
        type="button"
        class="rail-item has-tooltip"
        classList={{ active: terminalOpen() }}
        aria-label="Terminal (⌘⇧T)"
        data-tooltip="Terminal · ⌘⇧T"
        onClick={() => setTerminalOpen((v) => !v)}
      >
        <Icon name="terminal" size={19} />
      </button>

      <button
        type="button"
        class="rail-item has-tooltip"
        classList={{ active: missionsOpen() }}
        aria-label="Missions"
        data-tooltip="Missions"
        onClick={() => setMissionsOpen((v) => !v)}
      >
        <Icon name="target" size={19} />
      </button>

      <button
        type="button"
        class="rail-item has-tooltip"
        classList={{ active: stickiesOpen() }}
        aria-label="Space Scratchpad"
        data-tooltip="Scratchpad · Stickies"
        data-warm-tip=""
        onClick={() => setStickiesOpen((v) => !v)}
      >
        <Icon name="pin" size={19} />
      </button>

      <button
        type="button"
        class="rail-item has-tooltip"
        classList={{ active: problemsOpen() }}
        aria-label="Problems"
        data-tooltip="Problems"
        onClick={() => setProblemsOpen((v) => !v)}
      >
        <Icon name="alert-triangle" size={19} />
      </button>

      <div class="rail-spacer" />

      <button
        type="button"
        class="rail-item has-tooltip"
        classList={{ active: view() === "settings" }}
        aria-label="Settings (⌘,)"
        data-tooltip="Settings · ⌘,"
        onClick={() => {
          if (view() === "settings") closeSettings();
          else openSettings("appearance");
        }}
      >
        <Icon name="settings" size={19} />
      </button>

      <button
        type="button"
        class="rail-conn-btn has-tooltip"
        aria-label="Engine connected"
        data-tooltip="Local engine · connected"
        onClick={() => openSettings("connection")}
      >
        <span class="rail-conn-dot" />
      </button>
    </nav>
  );
}
