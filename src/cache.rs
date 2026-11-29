//! Small files under ~/.cache/starchip: language versions, the last git status of each
//! repository (shown at once, then replaced by the background render), and the instant prompt.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, SystemTime};

pub struct Cache {
    pub dir: PathBuf,
    versions: OnceLock<HashMap<String, String>>,
    added: Mutex<Vec<(String, String)>>,
}

const VERSIONS_FILE: &str = "versions";
const MAX_VERSION_LINES: usize = 400;

pub fn cache_dir() -> PathBuf {
    let base = std::env::var_os("XDG_CACHE_HOME")
        .filter(|p| !p.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| crate::config::home().join(".cache"));
    base.join("starchip")
}

/// FNV-1a, stable across Rust versions (the standard hasher is not).
pub fn hash(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in bytes {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn clean(s: &str) -> String {
    s.chars()
        .map(|c| if c == '\t' || c == '\n' { ' ' } else { c })
        .collect()
}

/// The instant prompt file of a directory: the path with `%` doubled and `/` replaced by `%`,
/// which the zsh snippet computes the same way without running a program.
pub fn instant_name(cwd: &Path) -> Option<String> {
    let name = cwd.to_str()?.replace('%', "%%").replace('/', "%");
    (name.len() <= 240).then_some(name)
}

impl Cache {
    pub fn new() -> Self {
        Cache {
            dir: cache_dir(),
            versions: OnceLock::new(),
            added: Mutex::new(Vec::new()),
        }
    }

    fn versions(&self) -> &HashMap<String, String> {
        self.versions.get_or_init(|| {
            let src = std::fs::read_to_string(self.dir.join(VERSIONS_FILE)).unwrap_or_default();
            src.lines()
                .filter_map(|l| l.split_once('\t'))
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect()
        })
    }

    pub fn version(&self, key: &str) -> Option<String> {
        if let Some((_, v)) = self.added.lock().ok()?.iter().find(|(k, _)| k == key) {
            return Some(v.clone());
        }
        self.versions().get(key).cloned()
    }

    pub fn put_version(&self, key: &str, version: &str) {
        if let Ok(mut added) = self.added.lock() {
            added.push((clean(key), clean(version)));
        }
    }

    /// Appends versions found during this render; rewrites the file when it grows too long.
    pub fn flush(&self) {
        let added = match self.added.lock() {
            Ok(a) if !a.is_empty() => a.clone(),
            _ => return,
        };
        let _ = std::fs::create_dir_all(&self.dir);
        let path = self.dir.join(VERSIONS_FILE);
        let mut lines: Vec<String> = std::fs::read_to_string(&path)
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect();
        lines.retain(|l| {
            !added
                .iter()
                .any(|(k, _)| l.split_once('\t').is_some_and(|(lk, _)| lk == k))
        });
        lines.extend(added.iter().map(|(k, v)| format!("{k}\t{v}")));
        if lines.len() > MAX_VERSION_LINES {
            lines.drain(..lines.len() - MAX_VERSION_LINES / 2);
        }
        write_atomic(&path, &(lines.join("\n") + "\n"));
    }

    fn git_path(&self, root: &Path) -> PathBuf {
        self.dir.join("git").join(format!(
            "{:016x}",
            hash(root.as_os_str().as_encoded_bytes())
        ))
    }

    pub fn git(&self, root: &Path) -> Option<String> {
        std::fs::read_to_string(self.git_path(root)).ok()
    }

    pub fn put_git(&self, root: &Path, value: &str) {
        let path = self.git_path(root);
        if std::fs::read_to_string(&path).is_ok_and(|old| old == value) {
            return;
        }
        let _ = std::fs::create_dir_all(path.parent().unwrap_or(&self.dir));
        write_atomic(&path, value);
    }

    pub fn instant_dir(&self) -> PathBuf {
        self.dir.join("instant")
    }

    /// Saves the prompt of `cwd` for the next shell that starts there.
    pub fn put_instant(&self, cwd: &Path, prompt: &str) {
        let Some(name) = instant_name(cwd) else {
            return;
        };
        let dir = self.instant_dir();
        let path = dir.join(name);
        if std::fs::read_to_string(&path).is_ok_and(|old| old == prompt) {
            // Mark it as used, so pruning keeps prompts of directories visited every day.
            if let Ok(f) = std::fs::File::options().append(true).open(&path) {
                let _ = f.set_modified(SystemTime::now());
            }
            return;
        }
        let _ = std::fs::create_dir_all(&dir);
        write_atomic(&path, prompt);
        self.prune_instant(&dir);
    }

    /// Once a day, removes instant prompts of directories not visited for 30 days, and output
    /// held back for shells that have ended (a shell that `exec`s another program never gets
    /// to delete its own).
    fn prune_instant(&self, dir: &Path) {
        let stamp = dir.join(".pruned");
        let day = Duration::from_secs(86_400);
        let fresh = |p: &Path, age: Duration| {
            p.metadata()
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| SystemTime::now().duration_since(t).ok())
                .is_some_and(|d| d < age)
        };
        if fresh(&stamp, day) {
            return;
        }
        let _ = std::fs::write(&stamp, "");
        if let Ok(entries) = std::fs::read_dir(dir) {
            for e in entries.flatten() {
                let p = e.path();
                let name = e.file_name().to_string_lossy().into_owned();
                if let Some(pid) = name
                    .strip_prefix(".out.")
                    .and_then(|n| n.parse::<i32>().ok())
                {
                    if !process_alive(pid) {
                        let _ = std::fs::remove_file(p);
                    }
                } else if !name.starts_with('.') && !fresh(&p, day * 30) {
                    let _ = std::fs::remove_file(p);
                }
            }
        }
    }
}

fn process_alive(pid: i32) -> bool {
    // SAFETY: signal 0 only checks that the process exists.
    let rc = unsafe { libc::kill(pid, 0) };
    rc == 0 || std::io::Error::last_os_error().raw_os_error() != Some(libc::ESRCH)
}

/// Removes the saved instant prompts (not the output a running shell is holding back).
pub fn clear_instant(dir: &Path) {
    if let Ok(entries) = std::fs::read_dir(dir) {
        for e in entries.flatten() {
            if !e.file_name().to_string_lossy().starts_with('.') {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
}

/// Writes through a temporary file and a rename, so a reader never sees half a file.
pub fn write_atomic(path: &Path, contents: &str) {
    let tmp = path.with_extension(format!("tmp{}", std::process::id()));
    if std::fs::write(&tmp, contents).is_ok() && std::fs::rename(&tmp, path).is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instant_names_do_not_collide() {
        let a = instant_name(Path::new("/a%b")).unwrap();
        let b = instant_name(Path::new("/a/b")).unwrap();
        assert_ne!(a, b);
        assert_eq!(b, "%a%b");
    }
}
