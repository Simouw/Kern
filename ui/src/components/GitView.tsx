import { createEffect, createMemo, createSignal, For, onCleanup, onMount, Show } from "solid-js";
import {
  gitApi,
  type GitBranch,
  type GitCommit,
  type GitDiff,
  type GitFile,
  type GitStatus,
  type GitWorktree,
  type GithubIssue,
  type GithubRelease,
  type GithubStatus,
  type ModelInfo,
  type PullRequest,
} from "../api";
import type { T } from "../i18n";
import { confirmDialog } from "../dialog";
import { Icon } from "../kern/icons";
import { shortcut } from "../lib";

type Props = {
  t: T;
  path: string;
  sessionId?: string | null;
  models: ModelInfo[];
  onClose: () => void;
};

type Tab = "changes" | "history" | "branches" | "pulls" | "issues" | "releases";
type FileTone = "add" | "del" | "conflict" | "mod";

function fileBadge(file: GitFile, section: "staged" | "working"): { code: string; tone: FileTone } {
  if (section === "staged") {
    const code = (file.index && file.index !== " " ? file.index : "M").trim() || "M";
    return { code, tone: code === "A" ? "add" : code === "D" ? "del" : "mod" };
  }
  if (file.conflict) return { code: "U", tone: "conflict" };
  if (file.untracked) return { code: "?", tone: "add" };
  const code = (file.worktree && file.worktree !== " " ? file.worktree : "M").trim() || "M";
  return { code, tone: code === "D" ? "del" : "mod" };
}

function splitGitPath(path: string): { base: string; dir: string } {
  const slash = path.lastIndexOf("/");
  if (slash === -1) return { base: path, dir: "" };
  return { base: path.slice(slash + 1), dir: path.slice(0, slash) };
}

function countDiffLines(patch: string): { added: number; removed: number } {
  let added = 0;
  let removed = 0;
  for (const line of patch.split("\n")) {
    if (line.startsWith("+") && !line.startsWith("+++")) added += 1;
    else if (line.startsWith("-") && !line.startsWith("---")) removed += 1;
  }
  return { added, removed };
}

const DEMO_GIT_PATH = "__tour_demo__";

function demoGitDiffFor(path: string): GitDiff {
  if (path === "src/auth/session.ts") {
    return {
      path,
      staged: true,
      binary: false,
      patch: [
        "--- a/src/auth/session.ts",
        "+++ b/src/auth/session.ts",
        "@@ -12,6 +12,9 @@ export async function refreshToken(token: string) {",
        "   if (!token) return null;",
        "+  const res = await fetch(\"/api/auth/refresh\", { method: \"POST\" });",
        "+  if (!res.ok) throw new Error(\"session expired\");",
        "+  return res.json();",
        " }",
      ].join("\n"),
    };
  }
  return {
    path,
    staged: false,
    binary: false,
    patch: [
      "--- a/src/components/LoginButton.tsx",
      "+++ b/src/components/LoginButton.tsx",
      "@@ -8,4 +8,6 @@ export function LoginButton() {",
      "-  return <button>Sign in</button>;",
      "+  const [busy, setBusy] = createSignal(false);",
      "+  return <button disabled={busy()}>{busy() ? \"Signing in…\" : \"Sign in\"}</button>;",
      " }",
    ].join("\n"),
  };
}

export default function GitView(props: Props) {
  const [status, setStatus] = createSignal<GitStatus | null>(null);
  const [commits, setCommits] = createSignal<GitCommit[]>([]);
  const [branches, setBranches] = createSignal<GitBranch[]>([]);
  const [worktrees, setWorktrees] = createSignal<GitWorktree[]>([]);
  const [worktreeBranch, setWorktreeBranch] = createSignal("");
  const [diff, setDiff] = createSignal<GitDiff | null>(null);
  const [selected, setSelected] = createSignal<{ file: GitFile; staged: boolean } | null>(null);
  const [tab, setTab] = createSignal<Tab>("changes");
  const [message, setMessage] = createSignal("");
  const [error, setError] = createSignal("");
  const [notice, setNotice] = createSignal("");
  const [busy, setBusy] = createSignal(false);
  const [branchName, setBranchName] = createSignal("");
  const [github, setGithub] = createSignal<GithubStatus | null>(null);
  const [pulls, setPulls] = createSignal<PullRequest[]>([]);
  const [issues, setIssues] = createSignal<GithubIssue[]>([]);
  const [releases, setReleases] = createSignal<GithubRelease[]>([]);
  const [token, setToken] = createSignal("");
  const [prTitle, setPrTitle] = createSignal("");
  const [prBody, setPrBody] = createSignal("");
  const [prBase, setPrBase] = createSignal("main");

  onMount(() => {
    const onTourTab = (event: Event) => {
      const next = (event as CustomEvent<Tab>).detail;
      if (next) setTab(next);
    };
    window.addEventListener("kern:git-tab", onTourTab);
    onCleanup(() => window.removeEventListener("kern:git-tab", onTourTab));
  });

  const isDemo = () => props.path === DEMO_GIT_PATH;

  const stagedFiles = createMemo(() => (status()?.files ?? []).filter((file) => file.staged));
  const workingFiles = createMemo(() =>
    (status()?.files ?? []).filter((file) => file.unstaged || file.untracked || file.conflict),
  );
  const patchStats = createMemo(() => {
    const currentDiff = diff();
    if (!currentDiff || currentDiff.binary) return null;
    return countDiffLines(currentDiff.patch);
  });

  async function load() {
    setError("");
    if (isDemo()) {
      const files: GitFile[] = [
        { path: "src/auth/session.ts", index: "M", worktree: " ", staged: true, unstaged: false, untracked: false, conflict: false },
        { path: "src/components/LoginButton.tsx", index: " ", worktree: "M", staged: false, unstaged: true, untracked: false, conflict: false },
      ];
      setStatus({
        path: "/demo/kern-sample-app",
        name: "kern-sample-app",
        branch: "feat/auth-flow",
        detached: false,
        oid: "a1b2c3d4",
        upstream: "origin/feat/auth-flow",
        ahead: 1,
        behind: 0,
        dirty: true,
        state: "dirty",
        operation: null,
        counts: { staged: 1, unstaged: 1, untracked: 0, conflicts: 0, changed: 2 },
        files,
        github: null,
      });
      setCommits([
        { id: "a1b2c3d4e5f6", short: "a1b2c3d", subject: "feat(auth): refresh expired session tokens", author: "Kern Demo", email: "demo@kern.local", time: Math.floor(Date.now() / 1000) - 3600, parents: ["e5f6a7b8c9d0"] },
        { id: "e5f6a7b8c9d0", short: "e5f6a7b", subject: "ui: refine composer model selector", author: "Kern Demo", email: "demo@kern.local", time: Math.floor(Date.now() / 1000) - 86400, parents: [] },
      ]);
      setBranches([
        { name: "feat/auth-flow", current: true, remote: false, ahead: 1, behind: 0 },
        { name: "main", current: false, remote: false, ahead: 0, behind: 0 },
      ]);
      setWorktrees([]);
      setSelected({ file: files[1], staged: false });
      setDiff(demoGitDiffFor(files[1].path));
      return;
    }
    try {
      const [state, history, refs, trees, githubState] = await Promise.all([
        gitApi.status(props.path),
        gitApi.log(props.path, 60).catch(() => []),
        gitApi.branches(props.path).catch(() => []),
        gitApi.worktrees(props.path).catch(() => []),
        gitApi.githubStatus().catch(() => null),
      ]);
      setStatus(state);
      setCommits(history);
      setBranches(refs);
      setWorktrees(trees);
      setGithub(githubState);
      const current = selected();
      const still = current ? state.files.find((file) => file.path === current.file.path) : undefined;
      if (still && current) {
        const useStaged = current.staged ? still.staged : !(still.unstaged || still.untracked || still.conflict) && still.staged;
        void openDiff(still, useStaged);
      } else {
        const firstStaged = state.files.find((file) => file.staged);
        const firstWorking = state.files.find((file) => file.unstaged || file.untracked || file.conflict);
        if (firstWorking) {
          void openDiff(firstWorking, false);
        } else if (firstStaged) {
          void openDiff(firstStaged, true);
        } else {
          setSelected(null);
          setDiff(null);
        }
      }
    } catch (cause) {
      setError(String(cause));
    }
  }

  createEffect(() => {
    const path = props.path;
    setStatus(null);
    setSelected(null);
    setDiff(null);
    setTab("changes");
    setMessage("");
    if (path) void load();
  });

  async function run(action: () => Promise<unknown>, success = "") {
    if (isDemo()) {
      setNotice(success || props.t("git.tourDemoNotice"));
      return;
    }
    setBusy(true);
    setError("");
    setNotice("");
    try {
      await action();
      if (success) setNotice(success);
      await load();
    } catch (cause) {
      setError(String(cause));
    } finally {
      setBusy(false);
    }
  }

  async function openDiff(file: GitFile, useStaged = file.staged) {
    const targetStaged = file.untracked ? false : useStaged;
    setSelected({ file, staged: targetStaged });
    if (isDemo()) {
      setDiff(demoGitDiffFor(file.path));
      return;
    }
    setError("");
    try {
      setDiff(await gitApi.diff(props.path, targetStaged, file.path));
    } catch (cause) {
      setError(String(cause));
    }
  }

  async function generateMessage() {
    if (isDemo()) {
      setMessage("feat(auth): add loading state and auto token refresh");
      return;
    }
    setBusy(true);
    setError("");
    try {
      const result = await gitApi.aiMessage(props.path, props.sessionId ?? undefined);
      setMessage(result.message);
    } catch (cause) {
      setError(String(cause));
    } finally {
      setBusy(false);
    }
  }

  async function commitOnly() {
    if (!message().trim()) {
      setError(props.t("git.commitEmpty"));
      return;
    }
    await run(async () => {
      await gitApi.commit(props.path, message().trim());
      setMessage("");
    }, props.t("git.commitCreated"));
  }

  async function commitAndPush() {
    if (!message().trim()) {
      setError(props.t("git.commitEmpty"));
      return;
    }
    await run(async () => {
      await gitApi.commit(props.path, message().trim());
      await gitApi.push(props.path, status()?.branch ?? undefined);
      setMessage("");
    }, props.t("git.commitPushComplete"));
  }

  async function loadGithub(kind: Tab) {
    const repo = status()?.github;
    if (!repo) return;
    setError("");
    try {
      if (kind === "pulls") setPulls(await gitApi.pulls(repo));
      if (kind === "issues") setIssues(await gitApi.issues(repo));
      if (kind === "releases") setReleases(await gitApi.releases(repo));
    } catch (cause) {
      setError(String(cause));
    }
  }

  function selectTab(next: Tab) {
    setTab(next);
    if (next === "pulls" || next === "issues" || next === "releases") {
      void loadGithub(next);
    }
  }

  async function saveToken() {
    if (!token().trim()) return;
    await run(async () => {
      await gitApi.githubToken(token().trim());
      setToken("");
      setGithub(await gitApi.githubStatus());
    }, props.t("git.tokenSaved"));
  }

  return (
    <div class="gitview">
      <header class="git-head">
        <button class="btn ghost small" onClick={props.onClose}>
          <Icon name="arrow-left" size={14} /> {props.t("git.back")}
        </button>
        <div class="git-title">
          <h1 class="git-heading">{status()?.name ?? props.path}</h1>
          <p class="git-subline">
            <span class="git-branch-chip">
              <Icon name="git-branch" size={11} />
              {status()?.branch ?? props.t("git.detached")}
            </span>
            <Show when={status()?.upstream}>
              <span class="git-meta-text">{status()!.upstream}</span>
            </Show>
            <Show when={status() && (status()!.ahead > 0 || status()!.behind > 0)}>
              <span class="git-meta-text">↑{status()!.ahead} ↓{status()!.behind}</span>
            </Show>
          </p>
        </div>
        <span class={`rc-status-pill ${status()?.state === "synced" ? "ok" : status()?.dirty ? "warn" : ""}`}>
          {status()?.state ?? props.t("git.ready")}
        </span>
        <div class="git-head-actions">
          <select
            class="select"
            aria-label={props.t("git.branchSelectLabel")}
            value={status()?.branch ?? ""}
            onChange={(event) => {
              const branch = event.currentTarget.value;
              if (branch && branch !== status()?.branch) {
                void run(() => gitApi.checkout(props.path, branch));
              }
            }}
          >
            <Show when={!status()?.branch}>
              <option value="" disabled>{props.t("git.detached")}</option>
            </Show>
            <For each={branches().filter((branch) => !branch.remote)}>
              {(branch) => <option value={branch.name}>{branch.name}</option>}
            </For>
          </select>
          <button class="btn ghost small" disabled={busy()} onClick={() => void run(() => gitApi.fetch(props.path), props.t("git.fetchComplete"))}>
            {props.t("git.fetch")}
          </button>
          <button class="btn ghost small" disabled={busy()} onClick={() => void run(() => gitApi.pull(props.path), props.t("git.pullComplete"))}>
            {props.t("git.pull")}
          </button>
          <button class="btn small" disabled={busy()} onClick={() => void run(() => gitApi.push(props.path, status()?.branch ?? undefined), props.t("git.pushComplete"))}>
            {props.t("git.push")}
          </button>
          <button class="icon-btn" title={props.t("git.refresh")} aria-label={props.t("git.refresh")} onClick={() => void load()}>
            <Icon name="refresh-cw" size={14} />
          </button>
        </div>
      </header>

      <Show when={error()}>
        <p class="studio-error" role="alert">{error()}</p>
      </Show>
      <Show when={notice()}>
        <p class="git-notice">{notice()}</p>
      </Show>

      <nav class="git-tabs" data-tour="git-tabs" role="tablist" aria-label={props.t("git.changesHeading")}>
        <For
          each={
            [
              ["changes", props.t("git.changes"), "file-diff"],
              ["history", props.t("git.history"), "history"],
              ["branches", props.t("git.branches"), "git-branch"],
              ["pulls", props.t("git.pulls"), "git-pull-request"],
              ["issues", props.t("git.issues"), "circle-dot"],
              ["releases", props.t("git.releases"), "tag"],
            ] as [Tab, string, string][]
          }
        >
          {([value, label, icon]) => (
            <button
              type="button"
              role="tab"
              aria-selected={tab() === value}
              class="git-tab"
              classList={{ active: tab() === value }}
              onClick={() => selectTab(value)}
            >
              <Icon name={icon} size={15} /> {label}
            </button>
          )}
        </For>
      </nav>

      <Show
        when={status()}
        fallback={
          <div class="git-loading-state" role="status">
            <Icon name="refresh-cw" size={16} />
            <span>{props.t("git.loadingStatus")}</span>
          </div>
        }
      >
        {(state) => (
          <div class="git-body" classList={{ "git-body-changes": tab() === "changes" }}>
            <Show when={tab() === "changes"}>
              <div class="git-columns git-changes-columns">
                <aside class="git-changes-side">
                  <section class="git-files" data-tour="git-files">
                    <Show when={state().operation}>
                      <div class="git-operation">
                        <span>{props.t("git.operationInProgress", { kind: state().operation!.kind })}</span>
                        <button
                          class="btn ghost tiny"
                          onClick={() =>
                            void run(
                              () => gitApi.abort(props.path, state().operation?.kind ?? "merge"),
                              props.t("git.operationAborted"),
                            )
                          }
                        >
                          {props.t("git.abort")}
                        </button>
                      </div>
                    </Show>

                    <div class="git-group-head">
                      <h3>
                        {props.t("git.staged")} <span class="git-group-count">{state().counts.staged}</span>
                      </h3>
                      <Show when={state().counts.staged > 0}>
                        <button
                          class="btn ghost tiny"
                          disabled={busy()}
                          onClick={() => void run(() => gitApi.unstageAll(props.path))}
                        >
                          {props.t("git.unstageAll")}
                        </button>
                      </Show>
                    </div>
                    <For
                      each={stagedFiles()}
                      fallback={<p class="git-empty-inline">{props.t("git.nothingStaged")}</p>}
                    >
                      {(file) => {
                        const badge = fileBadge(file, "staged");
                        const parts = splitGitPath(file.path);
                        const active = () =>
                          selected()?.file.path === file.path && selected()?.staged === true;
                        return (
                          <div class="git-file" classList={{ active: active() }} title={file.path}>
                            <button class="git-file-name" onClick={() => void openDiff(file, true)}>
                              <span class={`git-code ${badge.tone}`}>{badge.code}</span>
                              <span class="git-file-label">
                                <span class="git-file-base">{parts.base}</span>
                                <Show when={parts.dir}>
                                  <span class="git-file-dir">{parts.dir}</span>
                                </Show>
                              </span>
                            </button>
                            <div class="git-row-actions">
                              <button
                                class="icon-btn git-file-act"
                                title={props.t("git.unstageFile")}
                                aria-label={`Unstage ${file.path}`}
                                disabled={busy()}
                                onClick={() => void run(() => gitApi.unstage(props.path, [file.path]))}
                              >
                                <Icon name="minus" size={13} />
                              </button>
                            </div>
                          </div>
                        );
                      }}
                    </For>

                    <div class="git-group-head" style={{ "margin-top": "14px" }}>
                      <h3>
                        {props.t("git.changesHeading")}{" "}
                        <span class="git-group-count">
                          {state().counts.unstaged + state().counts.untracked + state().counts.conflicts}
                        </span>
                      </h3>
                      <Show when={workingFiles().length > 0}>
                        <button
                          class="btn ghost tiny"
                          disabled={busy()}
                          onClick={() => void run(() => gitApi.stageAll(props.path))}
                        >
                          {props.t("git.stageAll")}
                        </button>
                      </Show>
                    </div>
                    <For
                      each={workingFiles()}
                      fallback={<p class="git-empty-inline">{props.t("git.workingClean")}</p>}
                    >
                      {(file) => {
                        const badge = fileBadge(file, "working");
                        const parts = splitGitPath(file.path);
                        const active = () =>
                          selected()?.file.path === file.path && selected()?.staged === false;
                        return (
                          <div class="git-file" classList={{ active: active() }} title={file.path}>
                            <button class="git-file-name" onClick={() => void openDiff(file, false)}>
                              <span class={`git-code ${badge.tone}`}>{badge.code}</span>
                              <span class="git-file-label">
                                <span class="git-file-base">{parts.base}</span>
                                <Show when={parts.dir}>
                                  <span class="git-file-dir">{parts.dir}</span>
                                </Show>
                              </span>
                            </button>
                            <div class="git-row-actions">
                              <button
                                class="icon-btn git-file-act"
                                title={props.t("git.stageFile")}
                                aria-label={`Stage ${file.path}`}
                                disabled={busy()}
                                onClick={() => void run(() => gitApi.stage(props.path, [file.path]))}
                              >
                                <Icon name="plus" size={13} />
                              </button>
                              <button
                                class="icon-btn git-file-act danger"
                                title={props.t("git.discardChanges")}
                                aria-label={`${props.t("git.discard")} ${file.path}`}
                                disabled={busy()}
                                onClick={async () => {
                                  const ok = await confirmDialog({
                                    title: props.t("git.discard"),
                                    message: props.t("git.discardConfirm", { path: file.path }),
                                    confirmLabel: props.t("git.discard"),
                                    tone: "danger",
                                  });
                                  if (!ok) return;
                                  void run(() => gitApi.discard(props.path, [file.path], file.untracked));
                                }}
                              >
                                <Icon name="undo-2" size={13} />
                              </button>
                            </div>
                          </div>
                        );
                      }}
                    </For>
                  </section>

                  <section class="git-commit" data-tour="git-commit">
                    <div class="git-commit-head">
                      <div class="git-commit-title-group">
                        <h3>{props.t("git.commit")}</h3>
                        <Show
                          when={state().counts.staged > 0}
                          fallback={
                            <Show
                              when={workingFiles().length > 0}
                              fallback={<span class="git-stage-pill">{props.t("git.clean")}</span>}
                            >
                              <button
                                type="button"
                                class="git-stage-pill warn"
                                disabled={busy()}
                                onClick={() => void run(() => gitApi.stageAll(props.path), props.t("git.stageAll"))}
                              >
                                {props.t("git.zeroStaged")}
                              </button>
                            </Show>
                          }
                        >
                          <span class="git-stage-pill ok">{props.t("git.stagedCount", { count: state().counts.staged })}</span>
                        </Show>
                      </div>
                      <button
                        class="btn ghost tiny"
                        disabled={busy() || state().files.length === 0}
                        onClick={() => void generateMessage()}
                      >
                        <Icon name="sparkles" size={12} /> {props.t("git.generateAI")}
                      </button>
                    </div>
                    <textarea
                      class="git-commit-input"
                      rows={3}
                      aria-label={props.t("git.commit")}
                      placeholder={props.t("git.commitPlaceholder")}
                      value={message()}
                      onInput={(event) => setMessage(event.currentTarget.value)}
                      onKeyDown={(event) => {
                        if ((event.metaKey || event.ctrlKey) && event.key === "Enter" && !busy() && message().trim()) {
                          event.preventDefault();
                          void commitOnly();
                        }
                      }}
                    />
                    <div class="git-commit-foot">
                      <span class="git-commit-hint">{shortcut("↵")} {props.t("git.toCommit")}</span>
                      <div class="git-commit-actions">
                        <button
                          class="btn small"
                          disabled={busy() || !message().trim()}
                          onClick={() => void commitOnly()}
                        >
                          {props.t("git.commitButton")}
                        </button>
                        <button
                          class="btn primary small"
                          disabled={busy() || !message().trim()}
                          onClick={() => void commitAndPush()}
                        >
                          {props.t("git.commitPush")}
                        </button>
                      </div>
                    </div>
                  </section>
                </aside>

                <section class="git-diff">
                  <Show
                    when={selected()}
                    fallback={
                      <div class="git-diff-empty">
                        <Icon name="file-diff" size={24} />
                        <p>
                          {state().files.length === 0
                            ? props.t("git.workingCleanInspect")
                            : props.t("git.selectFileDiff")}
                        </p>
                      </div>
                    }
                  >
                    {(sel) => {
                      const badge = () => fileBadge(sel().file, sel().staged ? "staged" : "working");
                      return (
                        <>
                          <header class="git-diff-head">
                            <div class="git-diff-title">
                              <span class={`git-code ${badge().tone}`}>{badge().code}</span>
                              <code class="git-diff-path">{sel().file.path}</code>
                              <span class="git-diff-scope">
                                {sel().staged ? props.t("git.stagedScope") : props.t("git.workingTreeScope")}
                              </span>
                            </div>
                            <div class="git-diff-meta">
                              <Show when={patchStats()}>
                                {(stats) => (
                                  <span class="git-diff-stats">
                                    <span class="add">+{stats().added}</span>
                                    <span class="del">−{stats().removed}</span>
                                  </span>
                                )}
                              </Show>
                              <Show
                                when={sel().staged}
                                fallback={
                                  <>
                                    <button
                                      class="btn small"
                                      disabled={busy()}
                                      onClick={() => void run(() => gitApi.stage(props.path, [sel().file.path]))}
                                    >
                                      <Icon name="plus" size={12} /> {props.t("git.stage")}
                                    </button>
                                    <button
                                      class="btn ghost small danger-text"
                                      disabled={busy()}
                                      onClick={async () => {
                                        const ok = await confirmDialog({
                                          title: props.t("git.discard"),
                                          message: props.t("git.discardConfirm", { path: sel().file.path }),
                                          confirmLabel: props.t("git.discard"),
                                          tone: "danger",
                                        });
                                        if (!ok) return;
                                        void run(() => gitApi.discard(props.path, [sel().file.path], sel().file.untracked));
                                      }}
                                    >
                                      {props.t("git.discard")}
                                    </button>
                                  </>
                                }
                              >
                                <button
                                  class="btn small"
                                  disabled={busy()}
                                  onClick={() => void run(() => gitApi.unstage(props.path, [sel().file.path]))}
                                >
                                  <Icon name="minus" size={12} /> {props.t("git.unstage")}
                                </button>
                              </Show>
                            </div>
                          </header>
                          <div class="git-diff-scroll">
                            <Show
                              when={diff()}
                              fallback={<p class="git-empty">{props.t("git.loadingDiff")}</p>}
                            >
                              {(value) => (
                                <Show
                                  when={!value().binary}
                                  fallback={<p class="git-empty">{props.t("git.binaryDiff")}</p>}
                                >
                                  <pre class="git-patch">
                                    <For each={value().patch.split("\n")}>
                                      {(line) => (
                                        <span
                                          class="git-line"
                                          classList={{
                                            add: line.startsWith("+") && !line.startsWith("+++"),
                                            del: line.startsWith("-") && !line.startsWith("---"),
                                            hunk: line.startsWith("@@"),
                                            meta:
                                              line.startsWith("diff ") ||
                                              line.startsWith("index ") ||
                                              line.startsWith("---") ||
                                              line.startsWith("+++"),
                                          }}
                                        >
                                          {line + "\n"}
                                        </span>
                                      )}
                                    </For>
                                  </pre>
                                </Show>
                              )}
                            </Show>
                          </div>
                        </>
                      );
                    }}
                  </Show>
                </section>
              </div>
            </Show>

            <Show when={tab() === "history"}>
              <section class="git-section-card">
                <div class="git-card-head">
                  <h3>{props.t("git.historyTitle", { count: commits().length })}</h3>
                </div>
                <div class="git-rows">
                  <For each={commits()} fallback={<p class="git-empty">{props.t("git.noCommits")}</p>}>
                    {(commit) => (
                      <div class="git-row-item">
                        <span class="git-hash">{commit.short}</span>
                        <span class="git-row-title">{commit.subject}</span>
                        <span class="git-meta-text">{commit.author}</span>
                        <span class="git-meta-text">
                          {new Date(commit.time * 1000).toLocaleDateString()}
                        </span>
                      </div>
                    )}
                  </For>
                </div>
              </section>
            </Show>

            <Show when={tab() === "branches"}>
              <div class="git-stack">
                <section class="git-section-card">
                  <div class="git-card-head">
                    <h3>{props.t("git.worktreesTitle", { count: worktrees().length })}</h3>
                  </div>
                  <div class="git-rows">
                    <For each={worktrees()} fallback={<p class="git-empty">{props.t("git.noWorktrees")}</p>}>
                      {(tree) => (
                        <div class="git-row-item">
                          <span class="git-row-icon"><Icon name="folder" size={14} /></span>
                          <span class="git-row-title">{tree.branch ?? props.t("git.detached")}</span>
                          <code class="git-path-code">{tree.path}</code>
                          <Show when={tree.path !== props.path}>
                            <button
                              class="btn ghost tiny"
                              onClick={() =>
                                void run(
                                  () => gitApi.worktreeRemove(props.path, tree.path, false),
                                  props.t("git.worktreeRemoved"),
                                )
                              }
                            >
                              {props.t("git.remove")}
                            </button>
                          </Show>
                        </div>
                      )}
                    </For>
                  </div>
                  <div class="git-inline-create">
                    <input
                      class="input"
                      placeholder={props.t("git.newWorktreeBranch")}
                      value={worktreeBranch()}
                      onInput={(event) => setWorktreeBranch(event.currentTarget.value)}
                    />
                    <button
                      class="btn small"
                      disabled={!worktreeBranch().trim()}
                      onClick={() =>
                        void run(async () => {
                          await gitApi.worktreeAdd(props.path, worktreeBranch().trim());
                          setWorktreeBranch("");
                        }, props.t("git.worktreeCreated"))
                      }
                    >
                      <Icon name="plus" size={13} /> {props.t("git.addWorktree")}
                    </button>
                  </div>
                </section>

                <section class="git-section-card">
                  <div class="git-card-head">
                    <h3>{props.t("git.branchesTitle", { count: branches().length })}</h3>
                  </div>
                  <div class="git-inline-create" style={{ "margin-bottom": "10px" }}>
                    <input
                      class="input"
                      placeholder={props.t("git.newBranchName")}
                      value={branchName()}
                      onInput={(event) => setBranchName(event.currentTarget.value)}
                    />
                    <button
                      class="btn primary small"
                      disabled={!branchName().trim()}
                      onClick={() =>
                        void run(async () => {
                          await gitApi.branchCreate(props.path, branchName().trim());
                          setBranchName("");
                        }, props.t("git.branchCreated"))
                      }
                    >
                      <Icon name="plus" size={13} /> {props.t("git.createBranch")}
                    </button>
                  </div>
                  <div class="git-rows">
                    <For each={branches()}>
                      {(branch) => (
                        <div class="git-row-item" classList={{ current: branch.current }}>
                          <span class="git-row-icon">
                            <Icon name={branch.current ? "check" : branch.remote ? "globe" : "git-branch"} size={14} />
                          </span>
                          <span class="git-row-title">{branch.name}</span>
                          <Show when={branch.current}>
                            <span class="rc-status-pill ok">{props.t("git.current")}</span>
                          </Show>
                          <Show when={branch.ahead > 0 || branch.behind > 0}>
                            <span class="git-meta-text">↑{branch.ahead} ↓{branch.behind}</span>
                          </Show>
                          <Show when={!branch.remote && !branch.current}>
                            <div class="git-row-actions">
                              <button
                                class="btn ghost tiny"
                                onClick={() => void run(() => gitApi.checkout(props.path, branch.name))}
                              >
                                {props.t("git.checkout")}
                              </button>
                              <button
                                class="btn ghost tiny"
                                onClick={() => void run(() => gitApi.merge(props.path, branch.name), props.t("git.mergeComplete"))}
                              >
                                {props.t("git.merge")}
                              </button>
                              <button
                                class="btn ghost tiny danger-text"
                                onClick={() => void run(() => gitApi.branchDelete(props.path, branch.name), props.t("git.branchDeleted"))}
                              >
                                {props.t("git.delete")}
                              </button>
                            </div>
                          </Show>
                        </div>
                      )}
                    </For>
                  </div>
                </section>
              </div>
            </Show>

            <Show when={tab() === "pulls" || tab() === "issues" || tab() === "releases"}>
              <section class="git-section-card">
                <Show
                  when={state().github}
                  fallback={<p class="git-empty">{props.t("git.noGithub")}</p>}
                >
                  {(repo) => (
                    <>
                      <div class="git-card-head">
                        <h3>{repo()}</h3>
                        <span class="git-meta-text">
                          {github()?.authenticated
                            ? `${github()!.source} · ${github()!.login ?? "connected"}`
                            : props.t("git.notConnected")}
                        </span>
                      </div>
                      <Show when={!github()?.authenticated}>
                        <div class="git-token">
                          <p class="git-meta-text">
                            {github()?.error ?? props.t("git.connectGithub")}
                          </p>
                          <div class="git-inline-create">
                            <input
                              class="input"
                              type="password"
                              placeholder="ghp_…"
                              value={token()}
                              onInput={(event) => setToken(event.currentTarget.value)}
                            />
                            <button class="btn primary small" onClick={() => void saveToken()}>
                              {props.t("git.saveToken")}
                            </button>
                          </div>
                        </div>
                      </Show>
                      <Show when={tab() === "pulls"}>
                        <details class="git-pr-create">
                          <summary>{props.t("git.newPr")}</summary>
                          <input
                            class="input"
                            placeholder={props.t("git.title")}
                            value={prTitle()}
                            onInput={(event) => setPrTitle(event.currentTarget.value)}
                          />
                          <textarea
                            class="git-commit-input"
                            rows={2}
                            placeholder={props.t("git.description")}
                            value={prBody()}
                            onInput={(event) => setPrBody(event.currentTarget.value)}
                          />
                          <div class="studio-actions">
                            <input
                              class="input"
                              placeholder={props.t("git.baseBranch")}
                              value={prBase()}
                              onInput={(event) => setPrBase(event.currentTarget.value)}
                            />
                            <button
                              class="btn primary small"
                              disabled={!prTitle().trim() || !state().branch}
                              onClick={() =>
                                void run(async () => {
                                  const pull = await gitApi.createPull(
                                    repo(),
                                    prTitle().trim(),
                                    prBody(),
                                    state().branch ?? "",
                                    prBase().trim() || "main",
                                  );
                                  setPulls((list) => [pull, ...list]);
                                  setPrTitle("");
                                  setPrBody("");
                                }, props.t("git.prCreated"))
                              }
                            >
                              {props.t("git.createPr")}
                            </button>
                          </div>
                        </details>
                        <div class="git-rows">
                          <For each={pulls()} fallback={<p class="git-empty">{props.t("git.noPulls")}</p>}>
                            {(pull) => (
                              <div class="git-row-item">
                                <span class="git-hash">#{pull.number}</span>
                                <span class="git-row-title">{pull.title}</span>
                                <span class="git-meta-text">{pull.head} → {pull.base}</span>
                                <div class="git-row-actions">
                                  <a class="btn ghost tiny" href={pull.url} target="_blank" rel="noreferrer">
                                    {props.t("git.open")}
                                  </a>
                                  <button
                                    class="btn ghost tiny"
                                    onClick={async () => {
                                      const ok = await confirmDialog({
                                        title: props.t("git.merge"),
                                        message: props.t("git.mergePrConfirm", { number: pull.number }),
                                        confirmLabel: props.t("git.merge"),
                                      });
                                      if (!ok) return;
                                      void run(
                                        () => gitApi.pullAction(repo(), pull.number, "merge", "", undefined, "merge"),
                                        props.t("git.prMerged"),
                                      );
                                    }}
                                  >
                                    {props.t("git.merge")}
                                  </button>
                                </div>
                              </div>
                            )}
                          </For>
                        </div>
                      </Show>
                      <Show when={tab() === "issues"}>
                        <div class="git-rows">
                          <For each={issues()} fallback={<p class="git-empty">{props.t("git.noIssues")}</p>}>
                            {(issue) => (
                              <div class="git-row-item">
                                <span class="git-hash">#{issue.number}</span>
                                <span class="git-row-title">{issue.title}</span>
                                <span class="git-meta-text">{issue.author}</span>
                                <a class="btn ghost tiny" href={issue.url} target="_blank" rel="noreferrer">
                                  {props.t("git.open")}
                                </a>
                              </div>
                            )}
                          </For>
                        </div>
                      </Show>
                      <Show when={tab() === "releases"}>
                        <div class="git-rows">
                          <For each={releases()} fallback={<p class="git-empty">{props.t("git.noReleases")}</p>}>
                            {(release) => (
                              <div class="git-row-item">
                                <span class="git-hash">{release.tag}</span>
                                <span class="git-row-title">{release.name}</span>
                                <span class="git-meta-text">
                                  {release.prerelease ? props.t("git.preRelease") : release.draft ? props.t("git.draft") : props.t("git.published")}
                                </span>
                                <a class="btn ghost tiny" href={release.url} target="_blank" rel="noreferrer">
                                  {props.t("git.open")}
                                </a>
                              </div>
                            )}
                          </For>
                        </div>
                      </Show>
                    </>
                  )}
                </Show>
              </section>
            </Show>
          </div>
        )}
      </Show>
    </div>
  );
}
