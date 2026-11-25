# Git view

The Git view is a full-screen, togglable surface outside Studio. It is opened
from the session header (**Git**) or from the Git shortcut next to a project.

## Local Git

- Repository scan (same skip rules as the app: `node_modules`, `target`, `dist`,
  `.git`, caches).
- Status from `gix`: branch, detached HEAD, upstream, ahead/behind, staged,
  unstaged, untracked and conflicted files.
- Diff per file, stage/unstage, discard with confirmation.
- Commit, amend, commit + push.
- Fetch, pull (`ff-only`, merge, rebase), push (never force unless
  `force-with-lease` and an explicit confirmation).
- Branch checkout/create/merge/rebase/delete.
- Stash list/push/pop/apply/drop, tags, operation abort, conflict resolve.

`gix` provides the repository model, status and revision data. Operations that
`gix` does not expose as a stable high-level API yet are executed through the
`git` executable, with `GIT_TERMINAL_PROMPT=0` and no editor.

## AI commit message

The **Message IA** button sends the staged (or unstaged) diff, changed files,
branch and recent commit subjects to the free utility model (`opencode-go/beam-free`,
falling back to another model whose id contains `free`). It never consumes the
chat model's quota. The model returns a Conventional Commits message; the user can
edit it before committing.

Only file names and diff text are sent. `.env`, keys, certificates and common
secret files are excluded before the prompt is built.

## GitHub

The GitHub tabs read pull requests, issues and releases for the repository's
`origin` remote.

Authentication, in order:

1. `gh` CLI installed and authenticated (`gh auth status`);
2. a personal access token saved by R-Code (Settings or the inline field in the
   Git view), stored through the credential manager;
3. `GITHUB_TOKEN` / `GH_TOKEN` environment variables.

`gh` is used when no R-Code token is saved; otherwise the REST API is called
directly. Tokens never reach the renderer after they are saved.

## HTTP API

| Method | Path | Purpose |
|---|---|---|
| GET | `/api/git/status?path=` | status |
| POST | `/api/git/discover` | scan roots |
| GET | `/api/git/log` / `branches` / `diff` | history, refs, patch |
| POST | `/api/git/stage` / `unstage` / `discard` | index |
| POST | `/api/git/commit` | commit |
| POST | `/api/git/ai-message` | generate a commit message |
| POST | `/api/git/fetch` / `pull` / `push` | remotes |
| POST | `/api/git/checkout` / `branch/*` / `merge` / `rebase` | branches |
| POST | `/api/git/stash` / `tags` / `abort` / `resolve` | advanced |
| GET | `/api/git/projects` | status for every R-Code project |
| GET | `/api/github/status` | gh/token state |
| GET | `/api/github/pulls` / `issues` / `releases` | GitHub lists |
| POST | `/api/github/pull` / `pull/{n}/action` | create/comment/review/merge |
| POST | `/api/github/token` | save a PAT |

## Agent tools

`git_status`, `git_diff`, `git_commit`, `git_push`, `git_branch`. Commit, push
and branch mutations require the normal permission approval.

## Limits

- No GitHub PR creation form yet; the API supports it, the UI exposes list and
  merge.
- `gix` handles read/status; network and history-mutating operations use `git`.
- No submodule UI, no LFS-specific flow, no commit graph rendering yet.

## Worktrees

The Branches tab lists Git worktrees and can create one with a new branch or
remove an existing one. The API is `/api/git/worktrees` (list),
`/api/git/worktree` (create) and `/api/git/worktree/remove`. The default target
is a sibling directory named `<repo>-<branch>`.
