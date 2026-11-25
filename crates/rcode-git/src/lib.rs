//! Git access for R-Code.
//!
//! Repository discovery, read-only status/history and the high-level operations
//! used by the Git view. `gix` provides the repository model and the worktree
//! status; operations that `gix` does not expose as a stable high-level API yet
//! (stage, commit, push, merge, stash) are delegated to the `git` executable.

pub mod github;
pub mod repo;

pub use github::{GithubClient, GithubError, GithubStatus, Issue, PullRequest, Release};
pub use repo::{
    discover, BranchInfo, CommitInfo, Counts, Diff, FileStatus, GitError, Operation, RepoInfo,
    RepoStatus, Result, WorktreeInfo,
};
