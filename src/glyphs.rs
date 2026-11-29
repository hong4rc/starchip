//! Icons for the three icon sets: Nerd Font glyphs, plain Unicode, and ASCII.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icons {
    Nerd,
    Unicode,
    Ascii,
}

impl Icons {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "nerd" => Some(Icons::Nerd),
            "unicode" => Some(Icons::Unicode),
            "ascii" => Some(Icons::Ascii),
            _ => None,
        }
    }
}

/// (name, nerd, unicode, ascii). The Nerd Font glyphs of the languages, git and docker are the
/// ones of the starship config this project started from.
const TABLE: &[(&str, &str, &str, &str)] = &[
    ("bun", "\u{e76f}", "bun", "bun"),
    ("c", "\u{e61e} ", "C", "C"),
    ("elixir", "\u{e275} ", "ex", "ex"),
    ("elm", "\u{e62c} ", "elm", "elm"),
    ("golang", "\u{e627} ", "go", "go"),
    ("gradle", "\u{e660} ", "gradle", "gradle"),
    ("haskell", "\u{e777} ", "λ", "hs"),
    ("java", "\u{e256} ", "java", "java"),
    ("julia", "\u{e624} ", "jl", "jl"),
    ("nodejs", "\u{e718}", "node", "node"),
    ("nim", "\u{f01a5} ", "nim", "nim"),
    ("python", "\u{e235} ", "py", "py"),
    ("rust", "\u{e7a8}", "rs", "rs"),
    ("scala", "\u{e737} ", "scala", "scala"),
    ("docker_context", "\u{f308} ", "docker", "docker"),
    ("git_branch", "\u{f418}", "⎇", "git:"),
    ("vimode", "\u{e62b}", "N", "N"),
    ("status", "\u{f00d}", "✘", "x"),
    ("duration", "\u{f252} ", "⧗ ", ""),
    ("jobs", "\u{f013} ", "✦", "&"),
    ("hostname", "@", "@", "@"),
    ("read_only", " \u{f033e}", " ⊘", " RO"),
    ("character", "❯", "❯", ">"),
    ("character_vicmd", "❮", "❮", "<"),
    ("os_macos", "\u{f179}", "mac", "mac"),
    ("os_linux", "\u{f17c}", "linux", "linux"),
    ("os_ubuntu", "\u{f31b}", "ubuntu", "ubuntu"),
    ("os_debian", "\u{f306}", "debian", "debian"),
    ("os_arch", "\u{f303}", "arch", "arch"),
    ("os_fedora", "\u{f30a}", "fedora", "fedora"),
    ("os_alpine", "\u{f300}", "alpine", "alpine"),
    ("os_nixos", "\u{f313}", "nixos", "nixos"),
];

pub fn icon(name: &str, set: Icons) -> &'static str {
    TABLE
        .iter()
        .find(|row| row.0 == name)
        .map(|row| match set {
            Icons::Nerd => row.1,
            Icons::Unicode => row.2,
            Icons::Ascii => row.3,
        })
        .unwrap_or("")
}

/// Every icon, for `starchip glyphs`.
pub fn all() -> impl Iterator<Item = (&'static str, &'static str, &'static str, &'static str)> {
    TABLE.iter().copied()
}

/// Separator glyphs of a prompt style: (start, middle, end) for each side, and whether every
/// block is drawn as a separate capsule.
pub struct Separators {
    pub left: [String; 3],
    pub right: [String; 3],
    pub capsule: bool,
}

pub fn separators(style: &str, set: Icons) -> Option<Separators> {
    let s = |a: &str, b: &str, c: &str| [a.to_string(), b.to_string(), c.to_string()];
    let (left, right, capsule) = match style {
        "powerline" => (
            s("\u{e0b6}", "\u{e0b0}", "\u{e0b0}"),
            s("\u{e0b2}", "\u{e0b2}", "\u{e0b4}"),
            false,
        ),
        "arrow" => (
            s("", "\u{e0b0}", "\u{e0b0}"),
            s("\u{e0b2}", "\u{e0b2}", ""),
            false,
        ),
        "rounded" => (
            s("\u{e0b6}", "", "\u{e0b4}"),
            s("\u{e0b6}", "", "\u{e0b4}"),
            true,
        ),
        "slanted" => (
            s("\u{e0ba}", "\u{e0bc}", "\u{e0bc}"),
            s("\u{e0be}", "\u{e0be}", "\u{e0b8}"),
            false,
        ),
        "plain" => (s("", "", ""), s("", "", ""), false),
        _ => return None,
    };
    if set != Icons::Nerd {
        // Powerline shapes exist only in Nerd Fonts: blocks simply touch, and capsules get a gap.
        return Some(Separators {
            left: s("", "", ""),
            right: s("", "", ""),
            capsule,
        });
    }
    Some(Separators {
        left,
        right,
        capsule,
    })
}

pub const STYLES: &[&str] = &["powerline", "arrow", "rounded", "slanted", "plain"];
