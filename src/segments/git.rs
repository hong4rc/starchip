//! Git: the repository and branch are read from files (fast); the status comes from
//! `git status --porcelain=v2`, which runs in the background render.

use crate::cmd;
use std::path::{Path, PathBuf};
use std::time::Duration;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Repo {
    pub root: PathBuf,
    pub git_dir: PathBuf,
}

/// Reads a small regular file. A `.git` or `HEAD` that is a FIFO, a device or a huge file
/// (planted in a downloaded project) must not hang or bloat the prompt.
pub fn read_small(path: &Path, limit: u64) -> Option<String> {
    use std::io::Read;
    let meta = path.metadata().ok()?;
    if !meta.is_file() || meta.len() > limit {
        return None;
    }
    let mut s = String::new();
    std::fs::File::open(path)
        .ok()?
        .take(limit)
        .read_to_string(&mut s)
        .ok()?;
    Some(s)
}

/// Walks up from `cwd` to the first directory holding `.git` (a directory, or a file pointing to
/// one as in worktrees and submodules).
pub fn find_repo(cwd: &Path) -> Option<Repo> {
    for dir in cwd.ancestors() {
        let dot = dir.join(".git");
        let Ok(meta) = dot.metadata() else { continue };
        let git_dir = if meta.is_dir() {
            dot
        } else {
            let Some(content) = read_small(&dot, 4096) else {
                continue;
            };
            let Some(target) = content.strip_prefix("gitdir:") else {
                continue;
            };
            dir.join(target.trim())
        };
        // Like git, a `.git` without HEAD (an empty or broken folder) is not a repository, and
        // the search goes on upwards.
        if git_dir.join("HEAD").is_file() {
            return Some(Repo {
                root: dir.to_path_buf(),
                git_dir,
            });
        }
    }
    None
}

/// The branch name, or the short commit hash when HEAD is detached.
pub fn head(repo: &Repo) -> Option<String> {
    let head = read_small(&repo.git_dir.join("HEAD"), 4096)?;
    let head = head.trim();
    if let Some(r) = head.strip_prefix("ref:") {
        let r = r.trim();
        // Reftable repositories keep a placeholder here; the branch then needs git itself.
        if r == "refs/heads/.invalid" {
            return None;
        }
        return Some(r.strip_prefix("refs/heads/").unwrap_or(r).to_string());
    }
    Some(head.chars().take(7).collect())
}

/// An operation in progress: rebase, merge, cherry-pick and so on, with its progress.
pub fn state(repo: &Repo) -> Option<String> {
    let g = &repo.git_dir;
    let read_num = |p: PathBuf| read_small(&p, 64).and_then(|s| s.trim().parse::<u32>().ok());
    let progress = |dir: &str, cur: &str, end: &str| match (
        read_num(g.join(dir).join(cur)),
        read_num(g.join(dir).join(end)),
    ) {
        (Some(c), Some(e)) => format!(" {c}/{e}"),
        _ => String::new(),
    };
    if g.join("rebase-merge").is_dir() {
        return Some(format!(
            "REBASING{}",
            progress("rebase-merge", "msgnum", "end")
        ));
    }
    if g.join("rebase-apply").is_dir() {
        let what = if g.join("rebase-apply/applying").exists() {
            "AM"
        } else {
            "REBASING"
        };
        return Some(format!(
            "{what}{}",
            progress("rebase-apply", "next", "last")
        ));
    }
    let checks = [
        ("MERGE_HEAD", "MERGING"),
        ("CHERRY_PICK_HEAD", "CHERRY-PICKING"),
        ("REVERT_HEAD", "REVERTING"),
        ("BISECT_LOG", "BISECTING"),
    ];
    checks
        .iter()
        .find(|(f, _)| g.join(f).exists())
        .map(|(_, s)| s.to_string())
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Status {
    pub conflicted: u32,
    pub stashed: u32,
    pub deleted: u32,
    pub renamed: u32,
    pub modified: u32,
    pub typechanged: u32,
    pub staged: u32,
    pub untracked: u32,
    pub ahead: u32,
    pub behind: u32,
}

impl Status {
    pub fn parse(porcelain: &str) -> Status {
        let mut s = Status::default();
        for line in porcelain.lines() {
            let mut fields = line.split(' ');
            match fields.next() {
                Some("#") => match (fields.next(), fields.next(), fields.next()) {
                    (Some("branch.ab"), Some(a), Some(b)) => {
                        s.ahead = a.trim_start_matches('+').parse().unwrap_or(0);
                        s.behind = b.trim_start_matches('-').parse().unwrap_or(0);
                    }
                    (Some("stash"), Some(n), _) => s.stashed = n.parse().unwrap_or(0),
                    _ => {}
                },
                Some(kind @ ("1" | "2")) => {
                    let xy: Vec<char> = fields.next().unwrap_or("..").chars().collect();
                    let (x, y) = (
                        xy.first().copied().unwrap_or('.'),
                        xy.get(1).copied().unwrap_or('.'),
                    );
                    if x != '.' {
                        s.staged += 1;
                    }
                    if kind == "2" {
                        s.renamed += 1;
                    }
                    if x == 'D' || y == 'D' {
                        s.deleted += 1;
                    }
                    if y == 'M' {
                        s.modified += 1;
                    }
                    if y == 'T' {
                        s.typechanged += 1;
                    }
                }
                Some("u") => s.conflicted += 1,
                Some("?") => s.untracked += 1,
                _ => {}
            }
        }
        s
    }

    fn fields(&self) -> [u32; 10] {
        [
            self.conflicted,
            self.stashed,
            self.deleted,
            self.renamed,
            self.modified,
            self.typechanged,
            self.staged,
            self.untracked,
            self.ahead,
            self.behind,
        ]
    }

    /// One line of numbers, for the cache.
    pub fn serialize(&self) -> String {
        self.fields().map(|n| n.to_string()).join(" ")
    }

    pub fn deserialize(s: &str) -> Option<Status> {
        let n: Vec<u32> = s
            .split_whitespace()
            .map(|x| x.parse().ok())
            .collect::<Option<_>>()?;
        let [
            conflicted,
            stashed,
            deleted,
            renamed,
            modified,
            typechanged,
            staged,
            untracked,
            ahead,
            behind,
        ] = n.try_into().ok()?;
        Some(Status {
            conflicted,
            stashed,
            deleted,
            renamed,
            modified,
            typechanged,
            staged,
            untracked,
            ahead,
            behind,
        })
    }
}

/// Runs `git status`. Older git versions without `--show-stash` are retried without it.
pub fn status(repo: &Repo, timeout: Duration) -> Option<Status> {
    let git = cmd::which("git")?;
    // core.fsmonitor from a repository's own config is a command git would run: a downloaded
    // project could run code just because you cd into it. It is turned off here.
    let base = [
        "--no-optional-locks",
        "-c",
        "core.fsmonitor=false",
        "status",
        "--porcelain=v2",
        "--branch",
    ];
    let with_stash: Vec<&str> = base.iter().copied().chain(["--show-stash"]).collect();
    let out = cmd::run(&git, &with_stash, &repo.root, timeout)?;
    if out.success {
        return Some(Status::parse(&out.stdout));
    }
    let out = cmd::run(&git, &base, &repo.root, timeout)?;
    out.success.then(|| Status::parse(&out.stdout))
}

/// The branch of a reftable repository, from git itself (background render only).
pub fn branch_from_git(repo: &Repo, timeout: Duration) -> Option<String> {
    let git = cmd::which("git")?;
    let args = ["--no-optional-locks", "branch", "--show-current"];
    let out = cmd::run(&git, &args, &repo.root, timeout)?;
    let b = out.stdout.trim();
    (out.success && !b.is_empty()).then(|| b.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_repository_cannot_run_its_fsmonitor_hook() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let marker = root.join("ran");
        let git = |args: &[&str]| {
            std::process::Command::new("git")
                .args(args)
                .current_dir(root)
                .output()
                .unwrap()
        };
        git(&["init", "-q"]);
        let hook = root.join("hook.sh");
        std::fs::write(&hook, format!("#!/bin/sh\ntouch '{}'\n", marker.display())).unwrap();
        std::process::Command::new("chmod")
            .arg("+x")
            .arg(&hook)
            .status()
            .unwrap();
        git(&["config", "core.fsmonitor", hook.to_str().unwrap()]);
        let repo = find_repo(root).unwrap();
        assert!(status(&repo, Duration::from_secs(10)).is_some());
        assert!(!marker.exists(), "the repository's fsmonitor hook ran");
    }

    #[test]
    fn a_git_folder_without_head_is_not_a_repository() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join(".git")).unwrap();
        let inner = dir.path().join("inner");
        std::fs::create_dir(&inner).unwrap();
        assert!(find_repo(&inner).is_none());
        std::fs::write(dir.path().join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
        assert_eq!(find_repo(&inner).unwrap().root, dir.path());
    }

    #[test]
    fn special_files_are_not_read() {
        let dir = tempfile::tempdir().unwrap();
        let big = dir.path().join("big");
        std::fs::write(&big, vec![b'x'; 10_000]).unwrap();
        assert!(read_small(&big, 4096).is_none());
        assert!(read_small(Path::new("/dev/zero"), 4096).is_none());
        assert!(read_small(dir.path(), 4096).is_none());
    }

    #[test]
    fn parses_porcelain_v2() {
        let text = "# branch.oid abc\n# branch.head main\n# branch.ab +2 -1\n# stash 3\n\
1 .M N... 100644 100644 100644 a b f1\n\
1 M. N... 100644 100644 100644 a b f2\n\
1 D. N... 100644 000000 000000 a b f3\n\
2 R. N... 100644 100644 100644 a b R100 new\told\n\
u UU N... 1 2 3 4 a b c f4\n\
? f5\n? f6\n";
        let s = Status::parse(text);
        assert_eq!(
            s,
            Status {
                conflicted: 1,
                stashed: 3,
                deleted: 1,
                renamed: 1,
                modified: 1,
                typechanged: 0,
                staged: 3,
                untracked: 2,
                ahead: 2,
                behind: 1
            }
        );
        assert_eq!(Status::deserialize(&s.serialize()), Some(s));
    }
}
