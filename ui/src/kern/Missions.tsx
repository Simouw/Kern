import { For, Show, createEffect, createMemo, createSignal, onCleanup, onMount } from "solid-js";
import { api, missionApi, type MissionDiff, type MissionInfo } from "../api";
import { confirmDialog } from "../dialog";
import { notify } from "../toast";
import { Icon } from "./icons";
import { current, openSession, setMissionsOpen, spaceId } from "./store";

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
    const timer = window.setInterval(() => void load(false), 2500);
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
      notify("Mission created.", { tone: "success", timeout: 1800 });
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
      notify("Mission started.", { tone: "success", timeout: 1800 });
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
      title: "Merge this mission?",
      message: `${value?.modified ?? 0} modified, ${value?.added ?? 0} added, ${value?.deleted ?? 0} deleted.\n\nA backup is written to .rcode-backup/mission-${mission.id}.`,
      confirmLabel: "Merge into project",
      tone: "danger",
    });
    if (!confirmed) return;
    setBusy(true);
    try {
      const result = await missionApi.merge(mission.id);
      await load(false);
      notify(
        `Merged ${result.written} file(s), removed ${result.removed}. Backup: ${result.backups} file(s).`,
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
      title: "Delete this mission?",
      message: "The isolated workspace and its mission record are removed. The project is untouched.",
      confirmLabel: "Delete mission",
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
    <div class="missions-shell" role="dialog" aria-modal="true" aria-label="Studio missions">
      <button class="icon-btn missions-close" onClick={() => setMissionsOpen(false)} aria-label="Close missions">
        <Icon name="x" size={16} />
      </button>
      <aside class="missions-side">
        <header class="missions-side-head">
          <div>
            <p class="micro">STUDIO</p>
            <h2>Missions</h2>
          </div>
          <button class="icon-btn" onClick={() => void load(true)} aria-label="Refresh missions">
            <Icon name="refresh-cw" size={14} />
          </button>
        </header>
        <div class="missions-create">
          <input
            class="input"
            placeholder="Mission title"
            value={title()}
            onInput={(event) => setTitle(event.currentTarget.value)}
          />
          <textarea
            class="studio-note"
            rows={2}
            placeholder="Optional first prompt"
            value={prompt()}
            onInput={(event) => setPrompt(event.currentTarget.value)}
          />
          <button class="btn primary small" disabled={busy() || !title().trim()} onClick={() => void create()}>
            <Icon name="plus" size={13} /> New mission
          </button>
        </div>
        <div class="missions-list">
          <For each={items()} fallback={<p class="notification-empty">No missions in this project.</p>}>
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
                  <span>{item.running ? "Running" : item.mission.status}</span>
                </span>
              </button>
            )}
          </For>
        </div>
      </aside>

      <main class="missions-main">
        <Show when={error()}>
          <p class="studio-error" role="alert">{error()}</p>
        </Show>
        <Show when={active()} fallback={<p class="notification-empty">Create or select a mission.</p>}>
          {(mission) => (
            <>
              <header class="missions-head">
                <div>
                  <h1>{mission().title}</h1>
                  <p class="micro faint">{mission().workspace}</p>
                </div>
                <span class={`mission-badge ${missionTone(mission().status)}`}>{mission().status}</span>
              </header>

              <div class="missions-actions">
                <Show when={mission().sessionId}>
                  <button class="btn small" onClick={() => void openChat()}>
                    <Icon name="message-square" size={13} /> Open chat
                  </button>
                </Show>
                <button class="btn small" disabled={busy()} onClick={() => void merge()}>
                  <Icon name="git-merge" size={13} /> Merge
                </button>
                <button class="btn ghost small" disabled={busy()} onClick={() => void archive()}>
                  <Icon name="archive" size={13} /> Archive
                </button>
                <button class="btn ghost small danger-text" disabled={busy()} onClick={() => void remove()}>
                  <Icon name="trash-2" size={13} /> Delete
                </button>
              </div>

              <section class="missions-run">
                <div class="section-head">
                  <p class="micro">RUN MISSION</p>
                </div>
                <textarea
                  class="studio-note"
                  rows={3}
                  placeholder="Describe the mission objective…"
                  value={runPrompt()}
                  onInput={(event) => setRunPrompt(event.currentTarget.value)}
                />
                <button
                  class="btn primary small"
                  disabled={busy() || !runPrompt().trim() || selectedInfo()?.running}
                  onClick={() => void run()}
                >
                  <Icon name="play" size={13} /> Run
                </button>
              </section>

              <section class="missions-diff">
                <div class="section-head">
                  <p class="micro">DIFF</p>
                  <span class="micro faint">
                    {diff()?.modified ?? 0} modified · {diff()?.added ?? 0} added · {diff()?.deleted ?? 0} deleted
                  </span>
                  <button class="icon-btn" onClick={() => void loadDiff(mission().id)} aria-label="Refresh diff">
                    <Icon name="refresh-cw" size={12} />
                  </button>
                </div>
                <Show
                  when={diff()?.files.length}
                  fallback={<p class="micro faint">No file changes yet.</p>}
                >
                  <div class="mission-diff-list">
                    <For each={diff()!.files}>
                      {(file) => (
                        <div class="mission-diff-row">
                          <span class={`mission-diff-status ${file.status}`}>{file.status}</span>
                          <code>{file.path}</code>
                          <span class="micro faint">{file.bytes} B</span>
                        </div>
                      )}
                    </For>
                  </div>
                </Show>
              </section>
            </>
          )}
        </Show>
      </main>
    </div>
  );
}
