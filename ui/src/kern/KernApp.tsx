import { Match, Show, Suspense, Switch, createSignal, lazy, onCleanup, onMount } from "solid-js";
import { DialogHost } from "../dialog";
import { ToastStack } from "../toast";
import ChatStage from "./ChatStage";
import ContextMenu from "./ContextMenu";
import { FolderPickerModal } from "./FolderPickerModal";
import ModelPicker, { ModelCatalog } from "./ModelPicker";
import Missions from "./Missions";
import Problems from "./Problems";
const TerminalWindow = lazy(() => import("./TerminalWindow"));
import Notifications from "./Notifications";
import FilePeek from "./FilePeek";
import StickiesDrawer from "./StickiesDrawer";
import {
  FullAccessDialog,
  InfoWindow,
  MobileChats,
  MobileInbox,
  MobileSpaces,
  MobileTabBar,
  ProjectPicker,
  TokenGate,
} from "./Overlays";
import { TourOverlay, WelcomeModal } from "./tour/TourOverlay";
import Sidebar from "./Sidebar";
import KernShell from "./KernShell";
import Spotlight from "./Spotlight";
import { initGlobalMotionEffects } from "./effects";
import { initThemeSync } from "./themePrefs";
import { GitShell, SettingsView, StudioShell } from "./ShellViews";
import {
  boot,
  closeGit,
  closeSettings,
  closeTab,
  current,
  error,
  filePeek,
  infoOpen,
  hasToken,
  lang,
  missionsOpen,
  setMissionsOpen,
  mobileTab,
  openGit,
  openSettings,
  openStudio,
  projectColor,
  problemsOpen,
  projectPickerOpen,
  ready,
  sendPromptToComposer,
  setError,
  setFilePeek,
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
  setStickiesOpen,
  setTerminalOpen,
  spaceId,
  stickiesOpen,
  t,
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
  initThemeSync();

  onMount(() => {
    if (hasToken()) void boot();
    const stopMotion = initGlobalMotionEffects();
    const onResize = () => setMobile(window.innerWidth <= 819);
    const onSpotlight = () => setSpotlightOpen(true);
    const onMobileChats = () => setMobileTab("chats");
    window.addEventListener("resize", onResize);
    window.addEventListener("kern:spotlight", onSpotlight);
    window.addEventListener("kern:mobile-chats", onMobileChats);
    window.addEventListener("keydown", globalKeys);
    onCleanup(() => {
      stopMotion();
      window.removeEventListener("resize", onResize);
      window.removeEventListener("kern:spotlight", onSpotlight);
      window.removeEventListener("kern:mobile-chats", onMobileChats);
      window.removeEventListener("keydown", globalKeys);
    });
  });

  createEffect(() => {
    document.documentElement.lang = lang();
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
      openSettings("appearance");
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
      setStickiesOpen(false);
      setFilePeek(null);
      setNotifPanelOpen(false);
      setNotificationsOpen(false);
    }
  }

  return (
    <Show when={hasToken()} fallback={<TokenGate />}>
      <Show when={ready()} fallback={<BootScreen />}>
        <Show
          when={!mobile()}
          fallback={
            <div class="app" style={{ "--space-accent": projectColor(spaceId()) }}>
              <Sidebar />
              <main class="stage">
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
                <Show when={error()}>
                  <div class="rc-error-banner" role="alert">
                    <Icon name="alert-triangle" size={14} />
                    <span>{error()}</span>
                    <button class="link-btn" onClick={() => setError("")}>{t("kern.dismiss")}</button>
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
              <StickiesDrawer
                open={stickiesOpen()}
                onClose={() => setStickiesOpen(false)}
                onSendPrompt={(text) => sendPromptToComposer(text)}
              />
              <Show when={missionsOpen()}>
                <Missions />
              </Show>
              <Show when={terminalOpen() && current()}>
                <Suspense fallback={<div class="terminal-shell" aria-busy="true" />}>
                  <TerminalWindow session={current()!} />
                </Suspense>
              </Show>
              <Show when={problemsOpen() && current()}>
                <Problems />
              </Show>
              <StudioShell />
              <MobileTabBar />
            </div>
          }
        >
          <KernShell />
        </Show>

        <Spotlight />
        <ContextMenu />
        <FilePeek
          target={filePeek()}
          onClose={() => setFilePeek(null)}
          onMention={(refText) => sendPromptToComposer(refText)}
          onOpenGit={() => current() && openGit(current()!.directory)}
        />
        <ModelPicker />
        <ModelCatalog />
        <InfoWindow />
        <ProjectPicker />
        <FolderPickerModal />
        <FullAccessDialog />
        <WelcomeModal />
        <TourOverlay />
        <ToastStack />
        <DialogHost />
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
        <p>{bootError() || t("kern.connecting")}</p>
        <Show when={bootError()}>
          <button class="btn primary" onClick={() => { setReady(false); void boot(); }}>
            {t("kern.retry")}
          </button>
        </Show>
      </div>
    </div>
  );
}

