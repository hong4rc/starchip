//! What one render knows: the directory, the last command, and lazily computed facts (the git
//! repository, the files of the directory, versions) shared by every segment.

use crate::cache::Cache;
use crate::config::Config;
use crate::segments::git::{self, Repo, Status};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keymap {
    Insert,
    Normal,
}

#[derive(Default)]
pub struct DirScan {
    pub files: HashSet<String>,
    pub exts: HashSet<String>,
    pub dirs: HashSet<String>,
}

/// At most this many directory entries are looked at, so a huge directory cannot slow the prompt.
const SCAN_LIMIT: usize = 5000;

pub struct Ctx<'a> {
    pub cfg: &'a Config,
    pub cwd: PathBuf,
    pub home: PathBuf,
    pub status: i32,
    pub duration_ms: Option<u64>,
    pub jobs: u32,
    /// The background render: slow work (git status, version commands) is done.
    pub full: bool,
    pub cache: Cache,
    pub repo: OnceLock<Option<Repo>>,
    pub scan: OnceLock<DirScan>,
    pub git: OnceLock<Option<Status>>,
    /// Set by `starchip preview` to show made-up data.
    pub demo: bool,
}

impl<'a> Ctx<'a> {
    pub fn new(cfg: &'a Config, cwd: PathBuf, full: bool) -> Self {
        Ctx {
            cfg,
            cwd,
            home: crate::config::home(),
            status: 0,
            duration_ms: None,
            jobs: 0,
            full,
            cache: Cache::new(),
            repo: OnceLock::new(),
            scan: OnceLock::new(),
            git: OnceLock::new(),
            demo: false,
        }
    }

    pub fn repo(&self) -> Option<&Repo> {
        self.repo.get_or_init(|| git::find_repo(&self.cwd)).as_ref()
    }

    pub fn scan(&self) -> &DirScan {
        self.scan.get_or_init(|| {
            let mut scan = DirScan::default();
            let Ok(entries) = std::fs::read_dir(&self.cwd) else {
                return scan;
            };
            for entry in entries.flatten().take(SCAN_LIMIT) {
                let name = entry.file_name().to_string_lossy().into_owned();
                if entry.file_type().is_ok_and(|t| t.is_dir()) {
                    scan.dirs.insert(name);
                } else {
                    if let Some((_, ext)) =
                        name.rsplit_once('.').filter(|(stem, _)| !stem.is_empty())
                    {
                        scan.exts.insert(ext.to_string());
                    }
                    scan.files.insert(name);
                }
            }
            scan
        })
    }

    /// The git status: computed in the background render, the cached one otherwise.
    pub fn git_status(&self) -> Option<&Status> {
        self.git
            .get_or_init(|| {
                let repo = self.repo()?;
                if self.full {
                    let status = git::status(repo, self.cfg.git_timeout)?;
                    self.cache.put_git(&repo.root, &status.serialize());
                    Some(status)
                } else {
                    Status::deserialize(&self.cache.git(&repo.root)?)
                }
            })
            .as_ref()
    }
}
