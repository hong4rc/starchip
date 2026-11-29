//! Segments: each one turns facts about the shell into text through its `format`.

pub mod git;
pub mod lang;

use crate::color::{self, Color};
use crate::config::Opts;
use crate::context::{Ctx, Keymap};
use crate::format::{self, Val};
use crate::glyphs::{self, Icons};
use toml::{Table, Value};

pub const NAMES: &[&str] = &[
    "vimode",
    "os",
    "username",
    "hostname",
    "directory",
    "git_branch",
    "git_status",
    "git_state",
    "time",
    "status",
    "duration",
    "jobs",
    "docker_context",
    "bun",
    "c",
    "elixir",
    "elm",
    "golang",
    "gradle",
    "haskell",
    "java",
    "julia",
    "nodejs",
    "nim",
    "python",
    "rust",
    "scala",
];

pub fn is_segment(name: &str) -> bool {
    NAMES.contains(&name)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Str,
    Bool,
    Int,
    List,
    Table,
}

const COMMON: &[(&str, Kind)] = &[
    ("format", Kind::Str),
    ("symbol", Kind::Str),
    ("disabled", Kind::Bool),
    ("color", Kind::Str),
    ("bold", Kind::Bool),
];

const GIT_SYMBOLS: &[&str] = &[
    "conflicted",
    "stashed",
    "deleted",
    "renamed",
    "modified",
    "typechanged",
    "staged",
    "untracked",
    "ahead",
    "behind",
    "diverged",
];

fn extra_options(segment: &str) -> Vec<(&'static str, Kind)> {
    match segment {
        "username" => vec![("show_always", Kind::Bool)],
        "hostname" => vec![("ssh_only", Kind::Bool)],
        "directory" => vec![
            ("truncate", Kind::Int),
            ("truncation_symbol", Kind::Str),
            ("truncate_to_repo", Kind::Bool),
            ("home_symbol", Kind::Str),
            ("substitutions", Kind::Table),
            ("read_only_symbol", Kind::Str),
        ],
        "git_status" => {
            let mut v: Vec<(&str, Kind)> = GIT_SYMBOLS.iter().map(|s| (*s, Kind::Str)).collect();
            v.push(("show_counts", Kind::Bool));
            v
        }
        "time" => vec![("time_format", Kind::Str)],
        "duration" => vec![("min_time", Kind::Int)],
        "docker_context" => vec![
            ("only_with_files", Kind::Bool),
            ("detect_files", Kind::List),
        ],
        "character" => vec![
            ("enabled", Kind::Bool),
            ("error_symbol", Kind::Str),
            ("vicmd_symbol", Kind::Str),
            ("ok_color", Kind::Str),
            ("err_color", Kind::Str),
            ("vicmd_color", Kind::Str),
        ],
        s if lang::find(s).is_some() => {
            vec![
                ("detect_files", Kind::List),
                ("detect_extensions", Kind::List),
                ("detect_folders", Kind::List),
            ]
        }
        _ => vec![],
    }
}

/// Adds a warning for every unknown or mistyped option of `segment`.
pub fn check_options(segment: &str, options: &Table, palette: &Table, warnings: &mut Vec<String>) {
    let known: Vec<(&str, Kind)> = COMMON
        .iter()
        .copied()
        .chain(extra_options(segment))
        .collect();
    for (key, value) in options {
        let Some((_, kind)) = known.iter().find(|(k, _)| k == key) else {
            let names = known.iter().map(|(k, _)| *k).collect::<Vec<_>>();
            let hint = names
                .iter()
                .map(|n| (strsim(key, n), *n))
                .filter(|(d, n)| *d <= 2.max(n.len() / 3))
                .min_by_key(|(d, _)| *d)
                .map(|(_, n)| format!(" (did you mean `{n}`?)"))
                .unwrap_or_default();
            warnings.push(format!(
                "[{segment}] unknown option `{key}`{hint}; options: {}",
                names.join(", ")
            ));
            continue;
        };
        let ok = match kind {
            Kind::Str => value.is_str(),
            Kind::Bool => value.is_bool(),
            Kind::Int => value.is_integer(),
            Kind::List => value
                .as_array()
                .is_some_and(|a| a.iter().all(Value::is_str)),
            Kind::Table => value.is_table(),
        };
        if !ok {
            let want = match kind {
                Kind::Str => "a string",
                Kind::Bool => "true or false",
                Kind::Int => "a number",
                Kind::List => "a list of strings",
                Kind::Table => "a table",
            };
            warnings.push(format!("[{segment}] {key} must be {want}; it is ignored"));
        } else if key.ends_with("color")
            && let Some(Err(e)) = value.as_str().map(|c| color::resolve(c, palette))
        {
            warnings.push(format!("[{segment}] {key}: {e}"));
        }
    }
}

fn strsim(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut prev = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let cur = row[j + 1];
            row[j + 1] = (prev + (ca != *cb) as usize).min(row[j] + 1).min(cur + 1);
            prev = cur;
        }
    }
    row[b.len()]
}

pub struct Out {
    pub text: String,
    pub fg: Option<Color>,
    pub bold: Option<bool>,
}

type Vars = Vec<(&'static str, Val)>;

fn t(s: impl Into<String>) -> Val {
    Val::text(s)
}

pub fn render(name: &str, ctx: &Ctx, keymap: Keymap) -> Option<Out> {
    let o = ctx.cfg.opts(name);
    if o.bool("disabled", name == "os") {
        return None;
    }
    let icons = ctx.cfg.icons;
    let symbol = o.str("symbol", glyphs::icon(name, icons));
    let (vars, default_format): (Vars, &str) = match name {
        "vimode" => {
            if keymap != Keymap::Normal {
                return None;
            }
            (vec![("symbol", t(symbol))], "$symbol ")
        }
        "os" => (
            vec![("symbol", t(o.str("symbol", glyphs::icon(os_icon(), icons))))],
            " $symbol ",
        ),
        "username" => username(o)?,
        "hostname" => hostname(o, symbol)?,
        "directory" => directory(ctx, o)?,
        "git_branch" => {
            let branch = if ctx.demo {
                "main".to_string()
            } else {
                let repo = ctx.repo()?;
                match git::head(repo) {
                    Some(b) => b,
                    None if ctx.full => git::branch_from_git(repo, ctx.cfg.command_timeout)?,
                    None => return None,
                }
            };
            (
                vec![("symbol", t(symbol)), ("branch", t(branch))],
                " $symbol $branch ",
            )
        }
        "git_status" => git_status(ctx, o, icons)?,
        "git_state" => {
            let state = if ctx.demo {
                return None;
            } else {
                git::state(ctx.repo()?)?
            };
            (vec![("state", t(state))], " $state ")
        }
        "time" => {
            let fmt = o.str("time_format", "%H:%M").replace('}', "");
            (vec![("time", Val::Raw(format!("%D{{{fmt}}}")))], " $time ")
        }
        "status" => {
            if ctx.status == 0 {
                return None;
            }
            (
                vec![("symbol", t(symbol)), ("status", t(ctx.status.to_string()))],
                " $symbol $status ",
            )
        }
        "duration" => {
            let ms = ctx.duration_ms?;
            if ms < o.int("min_time", 2000).max(0) as u64 {
                return None;
            }
            (
                vec![("symbol", t(symbol)), ("duration", t(human_duration(ms)))],
                " $symbol$duration ",
            )
        }
        "jobs" => {
            if ctx.jobs == 0 {
                return None;
            }
            (
                vec![("symbol", t(symbol)), ("count", t(ctx.jobs.to_string()))],
                " $symbol$count ",
            )
        }
        "docker_context" => docker(ctx, o, symbol)?,
        _ => language(name, ctx, o, symbol)?,
    };
    let fmt = o.str("format", default_format);
    let text = format::render(&fmt, &|k| {
        vars.iter().find(|(n, _)| *n == k).map(|(_, v)| v.clone())
    })?;
    Some(Out {
        text,
        fg: o.opt_str("color").and_then(|c| ctx.cfg.color(&c)),
        bold: o.0.and_then(|t| t.get("bold")).and_then(Value::as_bool),
    })
}

fn os_icon() -> &'static str {
    if cfg!(target_os = "macos") {
        return "os_macos";
    }
    let release = std::fs::read_to_string("/etc/os-release").unwrap_or_default();
    let id = release
        .lines()
        .find_map(|l| l.strip_prefix("ID="))
        .unwrap_or("")
        .trim_matches('"')
        .to_string();
    match id.as_str() {
        "ubuntu" => "os_ubuntu",
        "debian" => "os_debian",
        "arch" => "os_arch",
        "fedora" => "os_fedora",
        "alpine" => "os_alpine",
        "nixos" => "os_nixos",
        _ => "os_linux",
    }
}

fn is_ssh() -> bool {
    std::env::var_os("SSH_CONNECTION").is_some() || std::env::var_os("SSH_TTY").is_some()
}

fn username(o: Opts) -> Option<(Vars, &'static str)> {
    let user = std::env::var("USER")
        .or_else(|_| std::env::var("LOGNAME"))
        .unwrap_or_default();
    // SAFETY: geteuid has no preconditions.
    let root = unsafe { libc::geteuid() } == 0;
    if !(o.bool("show_always", false) || root || is_ssh()) {
        return None;
    }
    Some((vec![("user", t(user))], " $user "))
}

/// The host name, without the domain.
pub fn host_name() -> Option<String> {
    let mut buf = [0u8; 256];
    // SAFETY: the buffer is valid for its length; the result is NUL-terminated or truncated.
    let rc = unsafe { libc::gethostname(buf.as_mut_ptr().cast(), buf.len()) };
    if rc != 0 {
        return None;
    }
    let end = buf.iter().position(|b| *b == 0).unwrap_or(buf.len());
    let host = String::from_utf8_lossy(&buf[..end]);
    Some(host.split('.').next().unwrap_or("").to_string())
}

fn hostname(o: Opts, symbol: String) -> Option<(Vars, &'static str)> {
    if o.bool("ssh_only", true) && !is_ssh() {
        return None;
    }
    Some((
        vec![("symbol", t(symbol)), ("host", t(host_name()?))],
        " $symbol$host ",
    ))
}

fn directory(ctx: &Ctx, o: Opts) -> Option<(Vars, &'static str)> {
    let path = display_path(ctx, o);
    let readonly = if ctx.demo {
        false
    } else {
        let c = std::ffi::CString::new(ctx.cwd.as_os_str().as_encoded_bytes()).ok()?;
        // SAFETY: `c` is a valid NUL-terminated path.
        unsafe { libc::access(c.as_ptr(), libc::W_OK) != 0 }
    };
    let ro = if readonly {
        o.str("read_only_symbol", glyphs::icon("read_only", ctx.cfg.icons))
    } else {
        String::new()
    };
    Some((
        vec![("path", t(path)), ("read_only", t(ro))],
        " $path$read_only ",
    ))
}

pub fn display_path(ctx: &Ctx, o: Opts) -> String {
    let keep = o.int("truncate", 3).max(0) as usize;
    let symbol = o.str("truncation_symbol", "…/");
    let home_symbol = o.str("home_symbol", "~");
    let names = |p: &std::path::Path| -> Vec<String> {
        p.components()
            .filter_map(|c| match c {
                std::path::Component::Normal(s) => Some(s.to_string_lossy().into_owned()),
                _ => None,
            })
            .collect()
    };
    let repo_base = ctx
        .repo()
        .filter(|r| o.bool("truncate_to_repo", true) && r.root != ctx.home)
        .and_then(|r| r.root.parent().map(|p| p.to_path_buf()));
    let (parts, mut cut, absolute) = if let Some(base) = repo_base {
        let rel = ctx
            .cwd
            .strip_prefix(&base)
            .map(names)
            .unwrap_or_else(|_| names(&ctx.cwd));
        (rel, base.parent().is_some(), false)
    } else if let Some(rest) = ctx
        .cwd
        .strip_prefix(&ctx.home)
        .ok()
        .filter(|_| ctx.home.parent().is_some())
    {
        let mut p = vec![home_symbol];
        p.extend(names(rest));
        (p, false, false)
    } else {
        (names(&ctx.cwd), false, true)
    };
    let shown = if keep > 0 && parts.len() > keep {
        cut = true;
        &parts[parts.len() - keep..]
    } else {
        &parts[..]
    };
    let mut path = shown.join("/");
    if cut {
        path = format!("{symbol}{path}");
    } else if absolute {
        path = format!("/{path}");
    }
    if let Some(subs) = o.table("substitutions") {
        for (from, to) in subs {
            if let Some(to) = to.as_str() {
                path = path.replace(from.as_str(), to);
            }
        }
    }
    path
}

fn git_status(ctx: &Ctx, o: Opts, icons: Icons) -> Option<(Vars, &'static str)> {
    let s = if ctx.demo {
        git::Status {
            modified: 2,
            untracked: 1,
            ahead: 1,
            ..Default::default()
        }
    } else {
        ctx.repo()?;
        ctx.git_status()?.clone()
    };
    let ascii = icons == Icons::Ascii;
    let defaults = [
        ("conflicted", "="),
        ("stashed", "$"),
        ("deleted", if ascii { "x" } else { "✘" }),
        ("renamed", if ascii { ">" } else { "»" }),
        ("modified", "!"),
        ("typechanged", ""),
        ("staged", "+"),
        ("untracked", "?"),
        ("ahead", if ascii { "^" } else { "⇡" }),
        ("behind", if ascii { "v" } else { "⇣" }),
        ("diverged", if ascii { "<>" } else { "⇕" }),
    ];
    let counts = o.bool("show_counts", false);
    let sym = |k: &str| {
        o.str(
            k,
            defaults
                .iter()
                .find(|(n, _)| *n == k)
                .map(|(_, v)| *v)
                .unwrap_or(""),
        )
    };
    let item = |k: &str, n: u32| -> String {
        match (n, counts) {
            (0, _) => String::new(),
            (n, true) => format!("{}{n}", sym(k)),
            (_, false) => sym(k),
        }
    };
    let parts = [
        ("conflicted", s.conflicted),
        ("stashed", s.stashed),
        ("deleted", s.deleted),
        ("renamed", s.renamed),
        ("modified", s.modified),
        ("typechanged", s.typechanged),
        ("staged", s.staged),
        ("untracked", s.untracked),
    ];
    let all: String = parts.iter().map(|(k, n)| item(k, *n)).collect();
    let ahead_behind = match (s.ahead, s.behind) {
        (0, 0) => String::new(),
        (a, 0) => item("ahead", a),
        (0, b) => item("behind", b),
        (a, b) if counts => format!(
            "{}{}{}",
            sym("diverged"),
            item("ahead", a),
            item("behind", b)
        ),
        _ => sym("diverged"),
    };
    let mut vars: Vars = parts.iter().map(|(k, n)| (*k, t(item(k, *n)))).collect();
    vars.push(("ahead", t(item("ahead", s.ahead))));
    vars.push(("behind", t(item("behind", s.behind))));
    vars.push(("all_status", t(all)));
    vars.push(("ahead_behind", t(ahead_behind)));
    Some((vars, "$all_status$ahead_behind "))
}

pub fn human_duration(ms: u64) -> String {
    let s = ms / 1000;
    let (h, m, s) = (s / 3600, (s % 3600) / 60, s % 60);
    match (h, m) {
        (0, 0) if ms < 10_000 => format!("{}.{}s", s, (ms % 1000) / 100),
        (0, 0) => format!("{s}s"),
        (0, _) => format!("{m}m{s}s"),
        _ => format!("{h}h{m}m{s}s"),
    }
}

fn docker(ctx: &Ctx, o: Opts, symbol: String) -> Option<(Vars, &'static str)> {
    if o.bool("only_with_files", true) {
        let files = o.list("detect_files").unwrap_or_else(|| {
            [
                "docker-compose.yml",
                "docker-compose.yaml",
                "compose.yml",
                "compose.yaml",
                "Dockerfile",
            ]
            .map(String::from)
            .to_vec()
        });
        let scan = ctx.scan();
        if !files.iter().any(|f| scan.files.contains(f.as_str())) {
            return None;
        }
    }
    let context = match std::env::var("DOCKER_CONTEXT") {
        Ok(c) if !c.is_empty() => c,
        _ => {
            let dir = std::env::var_os("DOCKER_CONFIG")
                .map(std::path::PathBuf::from)
                .unwrap_or_else(|| ctx.home.join(".docker"));
            let src = git::read_small(&dir.join("config.json"), 1024 * 1024)?;
            let json: serde_json::Value = serde_json::from_str(&src).ok()?;
            json.get("currentContext")?.as_str()?.to_string()
        }
    };
    if context.is_empty() || context == "default" {
        return None;
    }
    Some((
        vec![("symbol", t(symbol)), ("context", t(context))],
        " $symbol $context ",
    ))
}

fn language(name: &str, ctx: &Ctx, o: Opts, symbol: String) -> Option<(Vars, &'static str)> {
    let lang = lang::find(name)?;
    let custom = match (
        o.list("detect_files"),
        o.list("detect_extensions"),
        o.list("detect_folders"),
    ) {
        (None, None, None) => None,
        (f, e, d) => Some((
            f.unwrap_or_default(),
            e.unwrap_or_default(),
            d.unwrap_or_default(),
        )),
    };
    if !ctx.demo && !lang::detected(lang, ctx, custom) {
        return None;
    }
    if ctx.demo && !matches!(name, "rust" | "nodejs") {
        return None;
    }
    let version = if ctx.demo {
        if name == "rust" {
            "1.91.1".to_string()
        } else {
            "22.11.0".to_string()
        }
    } else {
        match lang::version(lang, ctx) {
            lang::Version::Known(v) => v,
            lang::Version::NoTool => String::new(),
            lang::Version::Pending => return None,
        }
    };
    let version = if version.is_empty() {
        version
    } else {
        format!("v{version}")
    };
    let mut vars: Vars = vec![("symbol", t(symbol)), ("version", t(version))];
    if name == "python" {
        let venv = std::env::var("VIRTUAL_ENV")
            .ok()
            .and_then(|p| {
                std::path::Path::new(&p)
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
            })
            .or_else(|| std::env::var("CONDA_DEFAULT_ENV").ok())
            .unwrap_or_default();
        vars.push(("virtualenv", t(venv)));
    }
    Some((vars, " $symbol ($version) "))
}

/// Language segments that the background render should prepare in parallel.
pub fn languages_in(names: &[&str]) -> Vec<&'static lang::Lang> {
    lang::LANGS
        .iter()
        .filter(|l| names.contains(&l.name))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations_read_naturally() {
        assert_eq!(human_duration(3_250), "3.2s");
        assert_eq!(human_duration(42_000), "42s");
        assert_eq!(human_duration(125_000), "2m5s");
        assert_eq!(human_duration(3_725_000), "1h2m5s");
    }
}
