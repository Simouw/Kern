import { For, Show, createEffect, createMemo, createSignal, onCleanup, onMount } from "solid-js";
import { api, missionApi, type MissionDiff, type MissionInfo } from "../api";
import { confirmDialog } from "../dialog";
import { notify } from "../toast";
import { Icon } from "./icons";
import { current, openSession, setMissionsOpen, spaceId, t } from "./store";

function missionStatus(status: string) {
  switch (status) {
    case "draft":
      return t("mission.draft");
    case "running":
      return t("mission.running");
    case "review":
      return t("mission.review");
    case "merged":
      return t("mission.merged");
    case "archived":
      return t("mission.archived");
    default:
      return status;
  }
}

function missionTone(status: string) {
  if (status === "running") return "working";
  if (status === "review") return "attention";
  if (status === "merged") return "success";
  if (status === "archived") return "idle";
  return "idle";
}

export default function Missions() {
  const [items, setItems] = createSignal<MissionInfo[]>([]);
  const [selected, setSelected] = createSignal<string | null>(null);
  const [diff, setDiff] = createSignal<MissionDiff | null>(null);
  const [title, setTitle] = createSignal("");
  const [prompt, setPrompt] = createSignal("");
  const [runPrompt, setRunPrompt] = createSignal("");
  const [busy, setBusy] = createSignal(false);
  const [error, setError] = createSignal("");

  const selectedInfo = createMemo(() => items().find((item) => item.mission.id === selected()) ?? null);
  const active = () => selectedInfo()?.mission;

  async function load(selectFirst = false) {
    const project = spaceId();
    if (!project) {
      setItems([]);
      return;
    }
    try {
      const list = await missionApi.list(project);
      setItems(list);
      setError("");
      const currentId = selected();
      if (selectFirst || !currentId || !list.some((item) => item.mission.id === currentId)) {
        setSelected(list[0]?.mission.id ?? null);
      }
    } catch (cause) {
      setError(String(cause));
    }
  }

  async function loadDiff(id: string) {
    try {
      setDiff(await missionApi.diff(id));
    } catch {
      setDiff(null);
    }
  }

  createEffect(() => {
    spaceId();
    void load(true);
  });

  createEffect(() => {
    const id = selected();
    if (!id) {
      setDiff(null);
      return;
    }
    void loadDiff(id);
  });

  onMount(() => {
    const timer = window.setInterval(() => {
      if (!document.hidden) void load(false);
    }, 2500);
    onCleanup(() => window.clearInterval(timer));
  });

  async function create() {
    const project = spaceId();
    if (!project || !title().trim()) return;
    setBusy(true);
    setError("");
    try {
      const created = await missionApi.create({
        projectId: project,
        title: title().trim(),
        prompt: prompt().trim() || undefined,
        sessionId: current()?.id,
      });
      setTitle("");
      setPrompt("");
      await load(false);
      setSelected(created.mission.id);
      notify(t("kern.missionCreated"), { tone: "success", timeout: 1800 });
    } catch (cause) {
      setError(String(cause));
    } finally {
      setBusy(false);
    }
  }

  async function run() {
    const mission = active();
    if (!mission || !runPrompt().trim()) return;
    setBusy(true);
    setError("");
    try {
      await missionApi.run(mission.id, runPrompt().trim(), current()?.id);
      setRunPrompt("");
      await load(false);
      notify(t("kern.missionStarted"), { tone: "success", timeout: 1800 });
    } catch (cause) {
      setError(String(cause));
    } finally {
      setBusy(false);
    }
  }

  async function merge() {
    const mission = active();
    if (!mission) return;
    const value = diff();
    const confirmed = await confirmDialog({
      title: t("kern.mergeConfirm"),
      message: `${value?.modified ?? 0} modified, ${value?.added ?? 0} added, ${value?.deleted ?? 0} deleted.\n\nA backup is written to .kern-backup/mission-${mission.id}.`,
      confirmLabel: t("kern.mergeInto"),
      tone: "danger",
    });
    if (!confirmed) return;
    setBusy(true);
    try {
      const result = await missionApi.merge(mission.id);
      await load(false);
      notify(
        t("kern.mergedFiles", {
          written: result.written,
          removed: result.removed,
          backups: result.backups,
        }),
        { tone: "success", timeout: 3000 },
      );
    } catch (cause) {
      setError(String(cause));
    } finally {
      setBusy(false);
    }
  }

  async function archive() {
    const mission = active();
    if (!mission) return;
    await missionApi.archive(mission.id).catch((cause) => setError(String(cause)));
    await load(false);
  }

  async function remove() {
    const mission = active();
    if (!mission) return;
    const confirmed = await confirmDialog({
      title: t("kern.deleteConfirm"),
      message: t("kern.deleteMissionMessage"),
      confirmLabel: t("kern.deleteMission"),
      tone: "danger",
    });
    if (!confirmed) return;
    await missionApi.delete(mission.id).catch((cause) => setError(String(cause)));
    setSelected(null);
    await load(true);
  }

  async function openChat() {
    const mission = active();
    if (!mission?.sessionId) return;
    try {
      const session = await api.session(mission.sessionId);
      await openSession(session);
      setMissionsOpen(false);
    } catch (cause) {
      setError(String(cause));
    }
  }

  return (
    <div class="missions-shell" role="dialog" aria-modal="true" aria-label={t("kern.studioMissions")}>
      <button class="icon-btn missions-close" onClick={() => setMissionsOpen(false)} aria-label={t("kern.close")}>
        <Icon name="x" size={16} />
      </button>
      <aside class="missions-side">
        <header class="missions-side-head">
          <div>
            <h2>{t("kern.missions")}</h2>
          </div>
          <button class="icon-btn" onClick={() => void load(true)} aria-label={t("kern.refresh")}>
            <Icon name="refresh-cw" size={14} />
          </button>
        </header>
        <div class="missions-create">
          <input
            class="input"
            aria-label={t("kern.missionTitle")}
            placeholder={t("kern.missionTitle")}
            value={title()}
            onInput={(event) => setTitle(event.currentTarget.value)}
          />
          <textarea
            class="studio-note"
            rows={2}
            aria-label={t("kern.optionalPrompt")}
            placeholder={t("kern.optionalPrompt")}
            value={prompt()}
            onInput={(event) => setPrompt(event.currentTarget.value)}
          />
          <button class="btn primary small" disabled={busy() || !title().trim()} onClick={() => void create()}>
            <Icon name="plus" size={13} /> {t("kern.newMissionBtn")}
          </button>
        </div>
        <div class="missions-list">
          <For each={items()} fallback={<p class="notification-empty">{t("kern.noMissions")}</p>}>
            {(item) => (
              <button
                class="mission-row"
                classList={{ active: selected() === item.mission.id }}
                onClick={() => setSelected(item.mission.id)}
              >
                <span class={`notification-icon ${missionTone(item.running ? "running" : item.mission.status)}`}>
                  <Icon name={item.running ? "pencil" : item.mission.status === "merged" ? "check" : "target"} size={12} />
                </span>
                <span class="mission-row-copy">
                  <b>{item.mission.title}</b>
                  <span>{item.running ? t("mission.running") : missionStatus(item.mission.status)}</span>
                </span>
              </button>
            )}
          </For>
        </div>
      </aside>

      <section class="missions-main" aria-label={t("kern.missions")}>
        <Show when={error()}>
          <p class="studio-error" role="alert">{error()}</p>
        </Show>
        <Show when={active()} fallback={<p class="notification-empty">{t("kern.createOrSelect")}</p>}>
          {(mission) => (
            <>
              <header class="missions-head">
                <div>
                  <h1>{mission().title}</h1>
                  <p class="mission-workspace-path">{mission().workspace}</p>
                </div>
                <span class={`mission-badge ${missionTone(mission().status)}`}>{mission().status}</span>
              </header>

              <div class="missions-actions">
                <Show when={mission().sessionId}>
                  <button class="btn small" onClick={() => void openChat()}>
                    <Icon name="message-square" size={13} /> {t("kern.openChatBtn")}
                  </button>
                </Show>
                <button class="btn small" disabled={busy()} onClick={() => void merge()}>
                  <Icon name="git-merge" size={13} /> {t("kern.mergeBtn")}
                </button>
                <button class="btn ghost small" disabled={busy()} onClick={() => void archive()}>
                  <Icon name="archive" size={13} /> {t("kern.archiveBtn")}
                </button>
                <button class="btn ghost small danger-text" disabled={busy()} onClick={() => void remove()}>
                  <Icon name="trash-2" size={13} /> {t("kern.deleteBtn")}
                </button>
              </div>

              <section class="missions-run">
                <div class="section-head">
                  <p class="micro">{t("kern.runMission")}</p>
                </div>
                <textarea
                  class="studio-note"
                  rows={3}
                  aria-label={t("kern.missionObjective")}
                  placeholder={t("kern.missionObjective")}
                  value={runPrompt()}
                  onInput={(event) => setRunPrompt(event.currentTarget.value)}
                />
                <button
                  class="btn primary small"
                  disabled={busy() || !runPrompt().trim() || selectedInfo()?.running}
                  onClick={() => void run()}
                >
                  <Icon name="play" size={13} /> {t("kern.runBtn")}
                </button>
              </section>

              <section class="missions-diff">
                <div class="section-head">
                  <p class="micro">{t("kern.changes")}</p>
                  <span class="mission-diff-summary">
                    {diff()?.modified ?? 0} modified · {diff()?.added ?? 0} added · {diff()?.deleted ?? 0} deleted
                  </span>
                  <button class="icon-btn" onClick={() => void loadDiff(mission().id)} aria-label={t("kern.refresh")}>
                    <Icon name="refresh-cw" size={12} />
                  </button>
                </div>
                <Show
                  when={diff()?.files.length}
                  fallback={<p class="mission-diff-empty">{t("kern.noChanges")}</p>}
                >
                  <div class="mission-diff-list">
                    <For each={diff()!.files}>
                      {(file) => (
                        <div class="mission-diff-row">
                          <span class={`mission-diff-status ${file.status}`}>{file.status}</span>
                          <code>{file.path}</code>
                          <span class="mission-diff-bytes">{file.bytes} B</span>
                        </div>
                      )}
                    </For>
                  </div>
                </Show>
              </section>
            </>
          )}
        </Show>
      </section>
    </div>
  );
}
