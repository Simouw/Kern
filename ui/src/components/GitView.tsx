import { createEffect, createSignal, For, Show } from "solid-js";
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
import { Icon } from "../kern/icons";

type Props = {
  t: T;
  path: string;
  sessionId?: string | null;
  models: ModelInfo[];
  onClose: () => void;
};

type Tab = "changes" | "history" | "branches" | "pulls" | "issues" | "releases";

export default function GitView(props: Props) {
  const [status, setStatus] = createSignal<GitStatus | null>(null);
  const [commits, setCommits] = createSignal<GitCommit[]>([]);
  const [branches, setBranches] = createSignal<GitBranch[]>([]);
  const [worktrees, setWorktrees] = createSignal<GitWorktree[]>([]);
  const [worktreeBranch, setWorktreeBranch] = createSignal("");
  const [diff, setDiff] = createSignal<GitDiff | null>(null);
  const [selected, setSelected] = createSignal<GitFile | null>(null);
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

  async function load() {
    setError("");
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
      if (current) {
        const still = state.files.find((file) => file.path === current.path);
        if (!still) {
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

  async function openDiff(file: GitFile) {
    setSelected(file);
    setError("");
    try {
      if (file.untracked) {
        const result = await gitApi.diff(props.path, false, file.path);
        setDiff(result);
        return;
      }
      setDiff(await gitApi.diff(props.path, file.staged, file.path));
    } catch (cause) {
      setError(String(cause));
    }
  }

  async function generateMessage() {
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

  async function commitAndPush() {
    if (!message().trim()) {
      setError("Le message de commit est vide.");
      return;
    }
    await run(async () => {
      await gitApi.commit(props.path, message().trim());
      await gitApi.push(props.path, status()?.branch ?? undefined);
      setMessage("");
    }, "Commit and push complete.");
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
    }, "GitHub token saved.");
  }

  return (
    <div class="gitview">
      <header class="git-head">
        <button class="btn ghost small" onClick={props.onClose}>
          <Icon name="arrow-left" size={14} /> Back
        </button>
        <div class="git-title">
          <p class="micro">GIT</p>
          <h2>{status()?.name ?? props.path}</h2>
          <p class="micro faint">
            {status()?.branch ?? "detached"}
            <Show when={status()?.upstream}>
              {" · "}
              {status()!.upstream}
            </Show>
            <Show when={status() && (status()!.ahead > 0 || status()!.behind > 0)}>
              {" · "}↑{status()!.ahead} ↓{status()!.behind}
            </Show>
          </p>
        </div>
        <span class="badge" classList={{ live: status()?.state === "synced", warn: status()?.dirty }}>
          {status()?.state ?? "—"}
        </span>
        <div class="git-head-actions">
          <select
            class="select"
            value={status()?.branch ?? ""}
            onChange={(event) => {
              const branch = event.currentTarget.value;
              if (branch && branch !== status()?.branch) {
                void run(() => gitApi.checkout(props.path, branch));
              }
            }}
          >
            <For each={branches().filter((branch) => !branch.remote)}>
              {(branch) => <option value={branch.name}>{branch.name}</option>}
            </For>
          </select>
          <button class="btn ghost small" disabled={busy()} onClick={() => void run(() => gitApi.fetch(props.path), "Fetch complete.")}>
            Fetch
          </button>
          <button class="btn ghost small" disabled={busy()} onClick={() => void run(() => gitApi.pull(props.path), "Pull complete.")}>
            Pull
          </button>
          <button class="btn small" disabled={busy()} onClick={() => void run(() => gitApi.push(props.path, status()?.branch ?? undefined), "Push complete.")}>
            Push
          </button>
          <button class="btn ghost small" onClick={() => void load()}>
            <Icon name="refresh-cw" size={13} /> Refresh
          </button>
        </div>
      </header>

      <Show when={error()}>
        <p class="studio-error" role="alert">{error()}</p>
      </Show>
      <Show when={notice()}>
        <p class="git-notice">{notice()}</p>
      </Show>

      <nav class="git-tabs" role="tablist">
        <For
          each={
            [
              ["changes", "Changes", "file-diff"],
              ["history", "History", "history"],
              ["branches", "Branches", "git-branch"],
              ["pulls", "Pull requests", "git-pull-request"],
              ["issues", "Issues", "circle-dot"],
              ["releases", "Releases", "tag"],
            ] as [Tab, string, string][]
          }
        >
          {([value, label, icon]) => (
            <button
              class="git-tab"
              classList={{ active: tab() === value }}
              onClick={() => selectTab(value)}
            >
              <Icon name={icon} size={15} /> {label}
            </button>
          )}
        </For>
      </nav>

      <Show when={status()}>
        {(state) => (
          <div class="git-body">
            <Show when={tab() === "changes"}>
              <section class="git-commit">
                <div class="section-head">
                  <p class="micro">COMMIT</p>
                  <button class="btn ghost small" disabled={busy()} onClick={() => void generateMessage()}>
                    AI message
                  </button>
                </div>
                <textarea
                  class="studio-note"
                  rows={3}
                  placeholder="type(scope): summary"
                  value={message()}
                  onInput={(event) => setMessage(event.currentTarget.value)}
                />
                <div class="studio-actions">
                  <button
                    class="btn small"
                    disabled={busy() || !message().trim()}
                    onClick={() => void run(async () => {
                      await gitApi.commit(props.path, message().trim());
                      setMessage("");
                    }, "Commit created.")}
                  >
                    Commit
                  </button>
                  <button
                    class="btn primary small"
                    disabled={busy() || !message().trim()}
                    onClick={() => void commitAndPush()}
                  >
                    Commit & push
                  </button>
                </div>
              </section>

              <div class="git-columns">
                <section class="git-files">
                  <Show when={state().operation}>
                    <div class="git-operation">
                      <p class="micro">{state().operation!.kind.toUpperCase()} IN PROGRESS</p>
                      <button
                        class="btn ghost small"
                        onClick={() =>
                          void run(
                            () => gitApi.abort(props.path, state().operation?.kind ?? "merge"),
                            "Operation aborted.",
                          )
                        }
                      >
                        Abort
                      </button>
                    </div>
                  </Show>

                  <div class="section-head">
                    <p class="micro">STAGED · {state().counts.staged}</p>
                    <button class="studio-link" onClick={() => void run(() => gitApi.unstageAll(props.path))}>
                      Unstage all
                    </button>
                  </div>
                  <For
                    each={state().files.filter((file) => file.staged)}
                    fallback={<p class="micro faint">No staged files.</p>}
                  >
                    {(file) => (
                      <div class="git-file" classList={{ active: selected()?.path === file.path }}>
                        <button class="git-file-name" onClick={() => void openDiff(file)}>
                          <span class="git-code">{file.index}</span>
                          <span class="git-path">{file.path}</span>
                        </button>
                        <button
                          class="studio-link"
                          onClick={() => void run(() => gitApi.unstage(props.path, [file.path]))}
                        >
                          Unstage
                        </button>
                      </div>
                    )}
                  </For>

                  <div class="section-head">
                    <p class="micro">CHANGES · {state().counts.unstaged + state().counts.untracked}</p>
                    <button class="studio-link" onClick={() => void run(() => gitApi.stageAll(props.path))}>
                      Stage all
                    </button>
                  </div>
                  <For
                    each={state().files.filter((file) => file.unstaged || file.untracked || file.conflict)}
                    fallback={<p class="micro faint">No changes.</p>}
                  >
                    {(file) => (
                      <div class="git-file" classList={{ active: selected()?.path === file.path }}>
                        <button class="git-file-name" onClick={() => void openDiff(file)}>
                          <span class="git-code">{file.conflict ? "U" : file.untracked ? "?" : "M"}</span>
                          <span class="git-path">{file.path}</span>
                        </button>
                        <button
                          class="studio-link"
                          onClick={() => void run(() => gitApi.stage(props.path, [file.path]))}
                        >
                          Stage
                        </button>
                        <button
                          class="studio-link"
                          onClick={() => {
                            if (!window.confirm(`Discard changes in ${file.path}?`)) return;
                            void run(() => gitApi.discard(props.path, [file.path], file.untracked));
                          }}
                        >
                          Discard
                        </button>
                      </div>
                    )}
                  </For>
                </section>

                <section class="git-diff">
                  <Show when={diff()} fallback={<p class="micro faint">Select a file.</p>}>
                    {(value) => (
                      <Show
                        when={!value().binary}
                        fallback={<p class="micro faint">Binary file.</p>}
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
                </section>
              </div>

            </Show>

            <Show when={tab() === "history"}>
              <section class="git-list">
                <For each={commits()} fallback={<p class="micro faint">Aucun commit.</p>}>
                  {(commit) => (
                    <div class="git-commit-row">
                      <span class="mono-id">{commit.short}</span>
                      <span>{commit.subject}</span>
                      <span class="micro faint">{commit.author}</span>
                      <span class="micro faint">
                        {new Date(commit.time * 1000).toLocaleDateString()}
                      </span>
                    </div>
                  )}
                </For>
              </section>
            </Show>

            <Show when={tab() === "branches"}>
              <section class="git-list">
                <div class="section-head">
                  <p class="micro">WORKTREES · {worktrees().length}</p>
                </div>
                <For each={worktrees()} fallback={<p class="micro faint">No worktrees.</p>}>
                  {(tree) => (
                    <div class="git-branch-row">
                      <span class="git-code">{tree.branch ? "○" : "◇"}</span>
                      <span>{tree.branch ?? tree.path}</span>
                      <span class="micro faint">{tree.path}</span>
                      <Show when={tree.path !== props.path}>
                        <button
                          class="studio-link"
                          onClick={() =>
                            void run(
                              () => gitApi.worktreeRemove(props.path, tree.path, false),
                              "Worktree removed.",
                            )
                          }
                        >
                          remove
                        </button>
                      </Show>
                    </div>
                  )}
                </For>
                <div class="git-branch-create">
                  <input
                    class="input"
                    placeholder="new worktree branch"
                    value={worktreeBranch()}
                    onInput={(event) => setWorktreeBranch(event.currentTarget.value)}
                  />
                  <button
                    class="btn ghost small"
                    disabled={!worktreeBranch().trim()}
                    onClick={() =>
                      void run(async () => {
                        await gitApi.worktreeAdd(props.path, worktreeBranch().trim());
                        setWorktreeBranch("");
                      }, "Worktree created.")
                    }
                  >
                    Add worktree
                  </button>
                </div>
                <div class="section-head">
                  <p class="micro">BRANCHES · {branches().length}</p>
                </div>
                <div class="git-branch-create">
                  <input
                    class="input"
                    placeholder="new branch"
                    value={branchName()}
                    onInput={(event) => setBranchName(event.currentTarget.value)}
                  />
                  <button
                    class="btn ghost small"
                    disabled={!branchName().trim()}
                    onClick={() =>
                      void run(async () => {
                        await gitApi.branchCreate(props.path, branchName().trim());
                        setBranchName("");
                      }, "Branch created.")
                    }
                  >
                    Create
                  </button>
                </div>
                <For each={branches()}>
                  {(branch) => (
                    <div class="git-branch-row">
                      <span class="git-code">{branch.current ? "●" : branch.remote ? "◇" : "○"}</span>
                      <span>{branch.name}</span>
                      <Show when={branch.ahead > 0 || branch.behind > 0}>
                        <span class="micro faint">
                          ↑{branch.ahead} ↓{branch.behind}
                        </span>
                      </Show>
                      <Show when={!branch.remote && !branch.current}>
                        <button
                          class="studio-link"
                          onClick={() => void run(() => gitApi.checkout(props.path, branch.name))}
                        >
                          checkout
                        </button>
                        <button
                          class="studio-link"
                          onClick={() => void run(() => gitApi.merge(props.path, branch.name), "Merge complete.")}
                        >
                          merge
                        </button>
                        <button
                          class="studio-link"
                          onClick={() => void run(() => gitApi.branchDelete(props.path, branch.name), "Branch deleted.")}
                        >
                          supprimer
                        </button>
                      </Show>
                    </div>
                  )}
                </For>
              </section>
            </Show>

            <Show when={tab() === "pulls" || tab() === "issues" || tab() === "releases"}>
              <section class="git-list">
                <Show
                  when={state().github}
                  fallback={
                    <p class="micro faint">
                      No GitHub remote detected on this repository.
                    </p>
                  }
                >
                  {(repo) => (
                    <>
                      <div class="section-head">
                        <p class="micro">{repo()}</p>
                        <span class="micro faint">
                          {github()?.authenticated
                            ? `${github()!.source} · ${github()!.login ?? "connected"}`
                            : "not connected"}
                        </span>
                      </div>
                      <Show when={!github()?.authenticated}>
                        <div class="git-token">
                          <p class="micro faint">
                            {github()?.error ?? "Connectez gh ou collez un token GitHub."}
                          </p>
                          <input
                            class="input"
                            type="password"
                            placeholder="ghp_…"
                            value={token()}
                            onInput={(event) => setToken(event.currentTarget.value)}
                          />
                          <button class="btn ghost small" onClick={() => void saveToken()}>
                            Enregistrer
                          </button>
                        </div>
                      </Show>
                      <Show when={tab() === "pulls"}>
                        <details class="git-pr-create">
                          <summary class="micro">NOUVELLE PULL REQUEST</summary>
                          <input
                            class="input"
                            placeholder="Titre"
                            value={prTitle()}
                            onInput={(event) => setPrTitle(event.currentTarget.value)}
                          />
                          <textarea
                            class="studio-note"
                            rows={2}
                            placeholder="Description"
                            value={prBody()}
                            onInput={(event) => setPrBody(event.currentTarget.value)}
                          />
                          <div class="studio-actions">
                            <input
                              class="input"
                              placeholder="base"
                              value={prBase()}
                              onInput={(event) => setPrBase(event.currentTarget.value)}
                            />
                            <button
                              class="btn ghost small"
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
                                }, "Pull request created.")
                              }
                            >
                              Create
                            </button>
                          </div>
                        </details>
                        <For each={pulls()} fallback={<p class="micro faint">Aucune pull request.</p>}>
                          {(pull) => (
                            <div class="git-commit-row">
                              <span class="mono-id">#{pull.number}</span>
                              <span>{pull.title}</span>
                              <span class="micro faint">
                                {pull.head} → {pull.base}
                              </span>
                              <a class="studio-link" href={pull.url} target="_blank" rel="noreferrer">
                                ouvrir
                              </a>
                              <button
                                class="studio-link"
                                onClick={() => {
                                  if (!window.confirm(`Merger la PR #${pull.number} ?`)) return;
                                  void run(
                                    () => gitApi.pullAction(repo(), pull.number, "merge", "", undefined, "merge"),
                                    "Pull request merged.",
                                  );
                                }}
                              >
                                merger
                              </button>
                            </div>
                          )}
                        </For>
                      </Show>
                      <Show when={tab() === "issues"}>
                        <For each={issues()} fallback={<p class="micro faint">Aucune issue.</p>}>
                          {(issue) => (
                            <div class="git-commit-row">
                              <span class="mono-id">#{issue.number}</span>
                              <span>{issue.title}</span>
                              <span class="micro faint">{issue.author}</span>
                              <a class="studio-link" href={issue.url} target="_blank" rel="noreferrer">
                                ouvrir
                              </a>
                            </div>
                          )}
                        </For>
                      </Show>
                      <Show when={tab() === "releases"}>
                        <For each={releases()} fallback={<p class="micro faint">Aucune release.</p>}>
                          {(release) => (
                            <div class="git-commit-row">
                              <span class="mono-id">{release.tag}</span>
                              <span>{release.name}</span>
                              <span class="micro faint">
                                {release.prerelease ? "pre-release" : release.draft ? "draft" : "published"}
                              </span>
                              <a class="studio-link" href={release.url} target="_blank" rel="noreferrer">
                                ouvrir
                              </a>
                            </div>
                          )}
                        </For>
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
