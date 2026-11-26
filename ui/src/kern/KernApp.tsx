import { Match, Show, Switch, createSignal, onCleanup, onMount } from "solid-js";
import { DialogHost } from "../dialog";
import { ToastStack } from "../toast";
import ChatStage from "./ChatStage";
import ModelPicker, { ModelCatalog } from "./ModelPicker";
import Missions from "./Missions";
import Problems from "./Problems";
import TerminalWindow from "./TerminalWindow";
import Notifications from "./Notifications";
import {
  FullAccessDialog,
  InfoWindow,
  MobileChats,
  MobileInbox,
  MobileSpaces,
  MobileTabBar,
  Onboarding,
  ProjectPicker,
  TokenGate,
} from "./Overlays";
import Sidebar from "./Sidebar";
import Spotlight from "./Spotlight";
import { GitShell, SettingsView, StudioShell } from "./ShellViews";
import {
  boot,
  closeGit,
  closeSettings,
  closeTab,
  current,
  error,
  infoOpen,
  hasToken,
  missionsOpen,
  setMissionsOpen,
  mobileTab,
  openSettings,
  openStudio,
  projectColor,
  problemsOpen,
  projectPickerOpen,
  ready,
  setError,
  setFullAccessConfirm,
  setInfoOpen,
  setMobileTab,
  setModelCatalogOpen,
  setModelPickerOpen,
  setNotifPanelOpen,
  setNotificationsOpen,
  setProjectPickerOpen,
  setProblemsOpen,
  setSpotlightOpen,
  setTerminalOpen,
  spaceId,
  terminalOpen,
  view,
  bootError,
  setReady,
  refreshStudioAttachments,
} from "./store";
import { Icon, KernMark } from "./icons";
import { createEffect } from "solid-js";

export default function KernApp() {
  const [mobile, setMobile] = createSignal(window.innerWidth <= 819);

  onMount(() => {
    if (hasToken()) void boot();
    const onResize = () => setMobile(window.innerWidth <= 819);
    const onSpotlight = () => setSpotlightOpen(true);
    const onMobileChats = () => setMobileTab("chats");
    window.addEventListener("resize", onResize);
    window.addEventListener("kern:spotlight", onSpotlight);
    window.addEventListener("kern:mobile-chats", onMobileChats);
    window.addEventListener("keydown", globalKeys);
    onCleanup(() => {
      window.removeEventListener("resize", onResize);
      window.removeEventListener("kern:spotlight", onSpotlight);
      window.removeEventListener("kern:mobile-chats", onMobileChats);
      window.removeEventListener("keydown", globalKeys);
    });
  });

  createEffect(() => {
    spaceId();
    void refreshStudioAttachments();
  });

  function globalKeys(event: KeyboardEvent) {
    const mod = event.metaKey || event.ctrlKey;
    if (mod && event.key.toLowerCase() === "k") {
      event.preventDefault();
      setSpotlightOpen((value) => !value);
      return;
    }
    if (mod && event.key.toLowerCase() === "n" && !event.shiftKey) {
      event.preventDefault();
      setProjectPickerOpen(true);
      return;
    }
    if (mod && event.key === ",") {
      event.preventDefault();
      openSettings("general");
      return;
    }
    if (mod && event.key.toLowerCase() === "w") {
      event.preventDefault();
      if (current()) closeTab(current()!.id);
      return;
    }
    if (mod && event.shiftKey && event.key.toLowerCase() === "d") {
      event.preventDefault();
      openStudio();
      return;
    }
    if (mod && event.shiftKey && event.key.toLowerCase() === "t") {
      event.preventDefault();
      setTerminalOpen((value) => !value);
      return;
    }
    if (event.key === "Escape") {
      if (view() === "settings") return closeSettings();
      if (view() === "git") return closeGit();
      if (mobileTab() === "chat" && window.innerWidth <= 819) {
        setMobileTab("chats");
        return;
      }
      setProjectPickerOpen(false);
      setModelCatalogOpen(false);
      setMissionsOpen(false);
      setTerminalOpen(false);
      setProblemsOpen(false);
      setModelPickerOpen(false);
      setInfoOpen(false);
      setFullAccessConfirm(false);
      setSpotlightOpen(false);
      setNotifPanelOpen(false);
      setNotificationsOpen(false);
    }
  }

  return (
    <Show when={hasToken()} fallback={<TokenGate />}>
      <Show when={ready()} fallback={<BootScreen />}>
        <div class="app" style={{ "--space-accent": projectColor(spaceId()) }}>
          <Sidebar />
          <main class="stage">
            <Show
              when={!mobile()}
              fallback={
                <Switch>
                  <Match when={mobileTab() === "chats"}>
                    <MobileChats />
                  </Match>
                  <Match when={mobileTab() === "chat"}>
                    <ChatStage />
                  </Match>
                  <Match when={mobileTab() === "inbox"}>
                    <MobileInbox />
                  </Match>
                  <Match when={mobileTab() === "spaces"}>
                    <MobileSpaces />
                  </Match>
                  <Match when={mobileTab() === "settings"}>
                    <MobileChats />
                  </Match>
                </Switch>
              }
            >
              <ChatStage />
            </Show>
            <Show when={error()}>
              <div class="rc-error-banner" role="alert">
                <Icon name="alert-triangle" size={14} />
                <span>{error()}</span>
                <button class="link-btn" onClick={() => setError("")}>Dismiss</button>
              </div>
            </Show>
          </main>

          <Show when={view() === "settings"}>
            <SettingsView />
          </Show>
          <Show when={view() === "git"}>
            <GitShell />
          </Show>

          <Notifications />
          <Spotlight />
          <ModelPicker />
          <ModelCatalog />
          <Show when={missionsOpen()}>
            <Missions />
          </Show>
          <Show when={terminalOpen() && current()}>
            <TerminalWindow session={current()!} />
          </Show>
          <Show when={problemsOpen() && current()}>
            <Problems />
          </Show>
          <Show when={infoOpen()}>
            <InfoWindow />
          </Show>
          <StudioShell />
          <Show when={projectPickerOpen()}>
            <ProjectPicker />
          </Show>
          <FullAccessDialog />
          <Onboarding />
          <MobileTabBar />
          <ToastStack />
          <DialogHost />
        </div>
      </Show>
    </Show>
  );
}

function BootScreen() {
  return (
    <div class="unlock">
      <div class="unlock-card">
        <KernMark size={64} />
        <h1>Kern</h1>
        <p>{bootError() || "Connecting to the local server…"}</p>
        <Show when={bootError()}>
          <button class="btn primary" onClick={() => { setReady(false); void boot(); }}>
            Retry
          </button>
        </Show>
      </div>
    </div>
  );
}

