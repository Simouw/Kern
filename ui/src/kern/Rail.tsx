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
  t,
} from "./store";

export default function Rail() {
  const isWorking = createMemo(
    () =>
      busy() ||
      inbox().some((entry) => entry.state?.state === "working"),
  );

  const brandLabel = () => {
    if (!kernLiveLogo()) return t("kern.staticEmblem");
    return isWorking() ? t("kern.workingEmblem") : t("kern.idleEmblem");
  };

  return (
    <nav class="kern-rail" aria-label={t("kern.primary")} onPointerOver={() => warmTooltips()}>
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
        aria-label={t("kern.chats")}
        data-tooltip={t("kern.chatsTooltip")}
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
        aria-label={t("kern.studioTooltip")}
        data-tooltip={t("kern.studioTooltip")}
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
        aria-label={t("kern.terminalTooltip")}
        data-tooltip={t("kern.terminalTooltip")}
        onClick={() => setTerminalOpen((v) => !v)}
      >
        <Icon name="terminal" size={19} />
      </button>

      <button
        type="button"
        class="rail-item has-tooltip"
        classList={{ active: missionsOpen() }}
        aria-label={t("kern.missions")}
        data-tooltip={t("kern.missions")}
        onClick={() => setMissionsOpen((v) => !v)}
      >
        <Icon name="target" size={19} />
      </button>

      <button
        type="button"
        class="rail-item has-tooltip"
        classList={{ active: stickiesOpen() }}
        aria-label={t("kern.scratchpadTitle")}
        data-tooltip={t("kern.scratchpadTooltip")}
        data-warm-tip=""
        onClick={() => setStickiesOpen((v) => !v)}
      >
        <Icon name="pin" size={19} />
      </button>

      <button
        type="button"
        class="rail-item has-tooltip"
        classList={{ active: problemsOpen() }}
        aria-label={t("kern.problems")}
        data-tooltip={t("kern.problems")}
        onClick={() => setProblemsOpen((v) => !v)}
      >
        <Icon name="alert-triangle" size={19} />
      </button>

      <div class="rail-spacer" />

      <button
        type="button"
        class="rail-item has-tooltip"
        classList={{ active: view() === "settings" }}
        aria-label={t("kern.settingsTooltip")}
        data-tooltip={t("kern.settingsTooltip")}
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
        aria-label={t("kern.engineConnected")}
        data-tooltip={t("kern.engineConnected")}
        onClick={() => openSettings("connection")}
      >
        <Icon name="circle-check" size={14} />
      </button>
    </nav>
  );
}
