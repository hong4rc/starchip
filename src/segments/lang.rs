//! Language segments: shown when the current directory has a matching file, with the version of
//! the tool. Versions are cached by the tool's real path and modification time, so a version
//! manager that switches tools (mise, nvm, pyenv) is picked up on the next prompt: the cache key
//! also covers the version files those managers read.

use crate::cmd;
use crate::context::Ctx;
use std::path::Path;

pub struct Lang {
    pub name: &'static str,
    pub files: &'static [&'static str],
    pub exts: &'static [&'static str],
    pub folders: &'static [&'static str],
    /// The language is not shown when one of these files is present (node in a bun project).
    pub not_files: &'static [&'static str],
    pub commands: &'static [(&'static str, &'static [&'static str])],
    /// The version is the first number after this text in the command output.
    pub marker: &'static str,
    /// Environment variables that change which version a command reports.
    pub env: &'static [&'static str],
}

pub const LANGS: &[Lang] = &[
    Lang {
        name: "bun",
        files: &["bun.lockb", "bun.lock", "bunfig.toml"],
        exts: &[],
        folders: &[],
        not_files: &[],
        commands: &[("bun", &["--version"])],
        marker: "",
        env: &[],
    },
    Lang {
        name: "c",
        files: &[],
        exts: &["c", "h"],
        folders: &[],
        not_files: &[],
        commands: &[
            ("cc", &["--version"]),
            ("gcc", &["--version"]),
            ("clang", &["--version"]),
        ],
        marker: "",
        env: &[],
    },
    Lang {
        name: "elixir",
        files: &["mix.exs"],
        exts: &[],
        folders: &[],
        not_files: &[],
        commands: &[("elixir", &["--version"])],
        marker: "Elixir ",
        env: &[],
    },
    Lang {
        name: "elm",
        files: &["elm.json", "elm-package.json", ".elm-version"],
        exts: &["elm"],
        folders: &["elm-stuff"],
        not_files: &[],
        commands: &[("elm", &["--version"])],
        marker: "",
        env: &[],
    },
    Lang {
        name: "golang",
        files: &[
            "go.mod",
            "go.sum",
            "go.work",
            "glide.yaml",
            "Gopkg.yml",
            "Gopkg.lock",
            ".go-version",
        ],
        exts: &["go"],
        folders: &["Godeps"],
        not_files: &[],
        commands: &[("go", &["version"])],
        marker: "go version go",
        env: &["GOTOOLCHAIN"],
    },
    Lang {
        name: "gradle",
        files: &[
            "build.gradle",
            "build.gradle.kts",
            "settings.gradle",
            "settings.gradle.kts",
        ],
        exts: &["gradle"],
        folders: &["gradle"],
        not_files: &[],
        commands: &[("gradle", &["--version"])],
        marker: "Gradle ",
        env: &[],
    },
    Lang {
        name: "haskell",
        files: &["stack.yaml", "cabal.project"],
        exts: &["hs", "cabal", "hs-boot"],
        folders: &[],
        not_files: &[],
        commands: &[("ghc", &["--numeric-version"])],
        marker: "",
        env: &[],
    },
    Lang {
        name: "java",
        files: &[
            "pom.xml",
            "build.gradle.kts",
            "build.sbt",
            ".java-version",
            "deps.edn",
            "project.clj",
            "build.boot",
            ".sdkmanrc",
        ],
        exts: &["java", "class", "jar", "gradle", "clj", "cljc"],
        folders: &[],
        not_files: &[],
        commands: &[("java", &["-version"])],
        marker: "",
        env: &["JAVA_HOME"],
    },
    Lang {
        name: "julia",
        files: &["Project.toml", "Manifest.toml"],
        exts: &["jl"],
        folders: &[],
        not_files: &[],
        commands: &[("julia", &["--version"])],
        marker: "",
        env: &[],
    },
    Lang {
        name: "nodejs",
        files: &["package.json", ".node-version", ".nvmrc"],
        exts: &["js", "mjs", "cjs", "ts", "mts", "cts"],
        folders: &["node_modules"],
        not_files: &["bunfig.toml", "bun.lockb", "bun.lock"],
        commands: &[("node", &["--version"])],
        marker: "",
        env: &[],
    },
    Lang {
        name: "nim",
        files: &["nim.cfg"],
        exts: &["nim", "nims", "nimble"],
        folders: &[],
        not_files: &[],
        commands: &[("nim", &["--version"])],
        marker: "Version ",
        env: &[],
    },
    Lang {
        name: "python",
        files: &[
            "pyproject.toml",
            "requirements.txt",
            "setup.py",
            ".python-version",
            "Pipfile",
            "tox.ini",
            "__init__.py",
        ],
        exts: &["py", "ipynb"],
        folders: &[],
        not_files: &[],
        commands: &[("python", &["--version"]), ("python3", &["--version"])],
        marker: "",
        env: &["VIRTUAL_ENV", "PYENV_VERSION"],
    },
    Lang {
        name: "rust",
        files: &["Cargo.toml"],
        exts: &["rs"],
        folders: &[],
        not_files: &[],
        commands: &[("rustc", &["--version"])],
        marker: "",
        env: &["RUSTUP_TOOLCHAIN"],
    },
    Lang {
        name: "scala",
        files: &["build.sbt", ".scalaenv", ".sbtenv"],
        exts: &["scala", "sbt"],
        folders: &[".metals"],
        not_files: &[],
        commands: &[
            ("scala-cli", &["version", "--scala"]),
            ("scalac", &["-version"]),
        ],
        marker: "",
        env: &[],
    },
];

pub fn find(name: &str) -> Option<&'static Lang> {
    LANGS.iter().find(|l| l.name == name)
}

/// The first version number (`1.2` or `1.2.3`) after `marker` in `text`.
pub fn extract_version(text: &str, marker: &str) -> Option<String> {
    let start = if marker.is_empty() {
        0
    } else {
        text.find(marker)? + marker.len()
    };
    let s = &text[start..];
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() {
            let begin = i;
            while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
                i += 1;
            }
            let v = s[begin..i].trim_end_matches('.');
            if v.contains('.') {
                return Some(v.to_string());
            }
        } else {
            i += 1;
        }
    }
    None
}

/// The `channel` of the nearest rust-toolchain file, up to the repository root.
/// The nearest rust-toolchain file, up to the repository root: its `channel`, and whether it
/// names a toolchain `path` (a directory of programs inside the project).
fn rust_toolchain(ctx: &Ctx) -> Option<(String, bool)> {
    let stop = ctx.repo().map(|r| r.root.clone());
    for dir in ctx.cwd.ancestors() {
        for name in ["rust-toolchain.toml", "rust-toolchain"] {
            if let Some(src) = super::git::read_small(&dir.join(name), 16 * 1024) {
                let custom_path = src.lines().any(|l| l.trim_start().starts_with("path"));
                let line = src
                    .lines()
                    .find_map(|l| l.trim().strip_prefix("channel").map(str::to_string))
                    .unwrap_or_else(|| src.lines().next().unwrap_or("").to_string());
                let channel = line.trim().trim_start_matches('=').trim().trim_matches('"');
                return Some((channel.to_string(), custom_path));
            }
        }
        if Some(dir) == stop.as_deref() {
            break;
        }
    }
    None
}

fn rust_channel(ctx: &Ctx) -> Option<String> {
    rust_toolchain(ctx).map(|(c, _)| c)
}

/// Files that version managers (mise, asdf, pyenv, nodenv, jenv, goenv) read to pick a version.
/// With shims the tool's path stays the same, so these files are part of the cache key.
fn version_files(lang: &Lang) -> Vec<&'static str> {
    let mut files = vec![
        ".tool-versions",
        "mise.toml",
        ".mise.toml",
        "mise.local.toml",
        ".mise.local.toml",
    ];
    files.extend_from_slice(match lang.name {
        "python" => &[".python-version"][..],
        "nodejs" => &[".node-version", ".nvmrc"],
        "java" => &[".java-version", ".sdkmanrc"],
        "golang" => &[".go-version"],
        _ => &[],
    });
    files
}

fn version_files_key(lang: &Lang, ctx: &Ctx) -> String {
    let mut parts = Vec::new();
    for name in version_files(lang) {
        let found = ctx.cwd.ancestors().map(|d| d.join(name)).find_map(|p| {
            let m = p.metadata().ok()?;
            let t = m
                .modified()
                .ok()?
                .duration_since(std::time::UNIX_EPOCH)
                .ok()?;
            Some(format!("{}@{}", p.display(), t.as_nanos()))
        });
        if let Some(f) = found {
            parts.push(f);
        }
    }
    parts.join(",")
}

/// A version read from a project file, with no command to run.
fn file_version(lang: &Lang, ctx: &Ctx) -> Option<String> {
    match lang.name {
        "rust" => rust_channel(ctx).filter(|c| c.starts_with(|ch: char| ch.is_ascii_digit())),
        "gradle" => {
            let props = super::git::read_small(
                &ctx.cwd.join("gradle/wrapper/gradle-wrapper.properties"),
                64 * 1024,
            )?;
            let url = props
                .lines()
                .find_map(|l| l.trim().strip_prefix("distributionUrl="))?;
            extract_version(url, "gradle-")
        }
        _ => None,
    }
}

fn cache_key(lang: &Lang, program: &Path, ctx: &Ctx) -> String {
    let real = std::fs::canonicalize(program).unwrap_or_else(|_| program.to_path_buf());
    let mtime = real
        .metadata()
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let mut env: Vec<String> = lang
        .env
        .iter()
        .map(|e| std::env::var(e).unwrap_or_default())
        .collect();
    if lang.name == "rust" {
        // rustc is a rustup proxy whose version depends on the toolchain file of the project.
        env.push(rust_channel(ctx).unwrap_or_default());
    }
    env.push(version_files_key(lang, ctx));
    format!(
        "{}|{}|{}|{}",
        lang.name,
        real.display(),
        mtime,
        env.join("|")
    )
}

pub enum Version {
    Known(String),
    /// The tool is not installed: the segment shows its symbol only.
    NoTool,
    /// Not cached yet; the background render will find it.
    Pending,
}

pub fn version(lang: &Lang, ctx: &Ctx) -> Version {
    if let Some(v) = file_version(lang, ctx) {
        return Version::Known(v);
    }
    let Some((program, args)) = lang
        .commands
        .iter()
        .find_map(|(p, a)| cmd::which(p).map(|path| (path, *a)))
    else {
        return Version::NoTool;
    };
    if lang.name == "rust" && rust_toolchain(ctx).is_some_and(|(_, custom)| custom) {
        // A toolchain `path` points at programs inside the project; running them on cd would let
        // a downloaded project run code.
        return Version::NoTool;
    }
    let key = cache_key(lang, &program, ctx);
    if let Some(v) = ctx.cache.version(&key) {
        return if v.is_empty() {
            Version::NoTool
        } else {
            Version::Known(v)
        };
    }
    if !ctx.full {
        return Version::Pending;
    }
    let found = match cmd::run_checked(&program, args, &ctx.cwd, ctx.cfg.command_timeout) {
        // A slow first run (a cold JVM) may work next time: not remembered.
        Err(cmd::Failure::TimedOut) => return Version::NoTool,
        Err(cmd::Failure::NotRun) => None,
        Ok(o) => extract_version(&format!("{}\n{}", o.stdout, o.stderr), lang.marker),
    };
    // A failure is remembered too (as an empty version), so a stub such as macOS's
    // /usr/bin/java without a JDK is not run on every prompt.
    ctx.cache.put_version(&key, found.as_deref().unwrap_or(""));
    match found {
        Some(v) => Version::Known(v),
        None => Version::NoTool,
    }
}

pub fn detected(
    lang: &Lang,
    ctx: &Ctx,
    detect: Option<(Vec<String>, Vec<String>, Vec<String>)>,
) -> bool {
    let scan = ctx.scan();
    if lang.not_files.iter().any(|f| scan.files.contains(*f)) {
        return false;
    }
    match detect {
        Some((files, exts, folders)) => {
            files.iter().any(|f| scan.files.contains(f.as_str()))
                || exts.iter().any(|e| scan.exts.contains(e.as_str()))
                || folders.iter().any(|d| scan.dirs.contains(d.as_str()))
        }
        None => {
            lang.files.iter().any(|f| scan.files.contains(*f))
                || lang.exts.iter().any(|e| scan.exts.contains(*e))
                || lang.folders.iter().any(|d| scan.dirs.contains(*d))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_versions() {
        let cases = [
            ("rustc 1.91.1 (ed61e7d7e 2025-11-07)", "", "1.91.1"),
            (
                "go version go1.22.1 darwin/arm64",
                "go version go",
                "1.22.1",
            ),
            (
                "Apple clang version 17.0.0 (clang-1700.0.13.5)",
                "",
                "17.0.0",
            ),
            ("openjdk version \"21.0.1\" 2023-10-17", "", "21.0.1"),
            (
                "Erlang/OTP 26 [erts-14.1]\n\nElixir 1.15.7 (compiled with Erlang/OTP 26)",
                "Elixir ",
                "1.15.7",
            ),
            ("Python 3.12.1", "", "3.12.1"),
            ("v20.11.0", "", "20.11.0"),
            (
                "https://services.gradle.org/distributions/gradle-8.5-bin.zip",
                "gradle-",
                "8.5",
            ),
            (
                "Nim Compiler Version 2.0.0 [MacOSX: arm64]",
                "Version ",
                "2.0.0",
            ),
        ];
        for (text, marker, want) in cases {
            assert_eq!(
                extract_version(text, marker).as_deref(),
                Some(want),
                "{text}"
            );
        }
        assert_eq!(extract_version("no numbers 1 here", ""), None);
    }
}
