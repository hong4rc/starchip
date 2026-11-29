//! Loading the configuration: the built-in `base` theme, then the chosen theme (and the themes it
//! extends), then the user's file, merged key by key. Lists such as `left` are replaced, tables
//! are merged.

use crate::color::{self, Color, ColorMode};
use crate::glyphs::{self, Icons, Separators};
use crate::segments;
use std::path::{Path, PathBuf};
use std::time::Duration;
use toml::{Table, Value};

pub const DEFAULT_THEME: &str = "frappe-powerline";

/// Built-in themes: (name, file contents). The first line of each file is its description.
pub const THEMES: &[(&str, &str)] = &[
    (
        "frappe-powerline",
        include_str!("../themes/frappe-powerline.toml"),
    ),
    ("modern", include_str!("../themes/modern.toml")),
    ("minimal", include_str!("../themes/minimal.toml")),
    ("neon", include_str!("../themes/neon.toml")),
    ("sunset", include_str!("../themes/sunset.toml")),
    ("pastel", include_str!("../themes/pastel.toml")),
    ("mono", include_str!("../themes/mono.toml")),
    ("retro", include_str!("../themes/retro.toml")),
    ("plain", include_str!("../themes/plain.toml")),
    (
        "catppuccin-mocha",
        include_str!("../themes/catppuccin-mocha.toml"),
    ),
    (
        "catppuccin-macchiato",
        include_str!("../themes/catppuccin-macchiato.toml"),
    ),
    (
        "catppuccin-latte",
        include_str!("../themes/catppuccin-latte.toml"),
    ),
    ("tokyo-night", include_str!("../themes/tokyo-night.toml")),
    ("gruvbox", include_str!("../themes/gruvbox.toml")),
    ("nord", include_str!("../themes/nord.toml")),
];
const BASE: &str = include_str!("../themes/base.toml");

pub fn theme_description(src: &str) -> &str {
    src.lines()
        .next()
        .unwrap_or("")
        .trim_start_matches('#')
        .trim()
}

#[derive(Clone, Debug)]
pub struct Block {
    pub segments: Vec<String>,
    pub bg: Option<Color>,
    pub fg: Option<Color>,
    pub bold: bool,
}

pub struct Config {
    pub icons: Icons,
    pub color_mode: ColorMode,
    pub two_lines: bool,
    pub blank_line: bool,
    pub transient: bool,
    pub instant: bool,
    pub shell_integration: bool,
    pub command_timeout: Duration,
    pub git_timeout: Duration,
    pub left: Vec<Block>,
    pub right: Vec<Block>,
    pub separators: Separators,
    pub palette: Table,
    /// The merged table, read by segments for their own options.
    pub raw: Table,
}

impl Config {
    pub fn opts(&self, segment: &str) -> Opts<'_> {
        Opts(self.raw.get(segment).and_then(Value::as_table))
    }

    pub fn color(&self, name: &str) -> Option<Color> {
        color::resolve(name, &self.palette).ok().flatten()
    }
}

/// The options of one segment, with defaults for missing or mistyped values (`config check`
/// reports those).
#[derive(Clone, Copy)]
pub struct Opts<'a>(pub Option<&'a Table>);

impl<'a> Opts<'a> {
    fn get(&self, key: &str) -> Option<&'a Value> {
        self.0.and_then(|t| t.get(key))
    }
    pub fn str(&self, key: &str, default: &str) -> String {
        self.get(key)
            .and_then(Value::as_str)
            .unwrap_or(default)
            .to_string()
    }
    pub fn opt_str(&self, key: &str) -> Option<String> {
        self.get(key).and_then(Value::as_str).map(str::to_string)
    }
    pub fn bool(&self, key: &str, default: bool) -> bool {
        self.get(key).and_then(Value::as_bool).unwrap_or(default)
    }
    pub fn int(&self, key: &str, default: i64) -> i64 {
        self.get(key).and_then(Value::as_integer).unwrap_or(default)
    }
    pub fn table(&self, key: &str) -> Option<&'a Table> {
        self.get(key).and_then(Value::as_table)
    }
    pub fn list(&self, key: &str) -> Option<Vec<String>> {
        self.get(key).and_then(Value::as_array).map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect()
        })
    }
}

pub fn config_path() -> PathBuf {
    if let Some(p) = std::env::var_os("STARCHIP_CONFIG").filter(|p| !p.is_empty()) {
        return PathBuf::from(p);
    }
    config_dir().join("config.toml")
}

fn config_dir() -> PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|p| !p.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| home().join(".config"));
    base.join("starchip")
}

pub fn home() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/"))
}

fn parse_toml(src: &str, origin: &str) -> Result<Table, String> {
    src.parse::<Table>()
        .map_err(|e| format!("{origin}: {}", e.to_string().trim_end()))
}

fn merge(base: &mut Table, over: Table) {
    for (k, v) in over {
        match (base.get_mut(&k), v) {
            (Some(Value::Table(b)), Value::Table(o)) => merge(b, o),
            (_, v) => {
                base.insert(k, v);
            }
        }
    }
}

fn theme_source(name: &str) -> Result<(String, String), String> {
    if name == "base" {
        return Ok((BASE.to_string(), "theme base".into()));
    }
    if let Some((_, src)) = THEMES.iter().find(|(n, _)| *n == name) {
        return Ok((src.to_string(), format!("theme {name}")));
    }
    if name.contains('/') || name.ends_with(".toml") {
        let path = match name.strip_prefix("~/") {
            Some(rest) => home().join(rest),
            None if Path::new(name).is_relative() => config_dir().join(name),
            None => PathBuf::from(name),
        };
        let src = std::fs::read_to_string(&path)
            .map_err(|e| format!("theme file {}: {e}", path.display()))?;
        return Ok((src, path.display().to_string()));
    }
    let names: Vec<&str> = THEMES.iter().map(|t| t.0).collect();
    Err(format!(
        "unknown theme `{name}`; built-in themes: {}",
        names.join(", ")
    ))
}

/// The theme `name` with everything it extends merged under it.
fn theme_table(name: &str, depth: u8) -> Result<Table, String> {
    if depth > 8 {
        return Err(format!(
            "theme `{name}`: `extends` goes more than 8 levels deep"
        ));
    }
    let (src, origin) = theme_source(name)?;
    let mut table = parse_toml(&src, &origin)?;
    let parent = match table.remove("extends") {
        Some(Value::String(p)) => Some(p),
        Some(_) => return Err(format!("{origin}: `extends` must be a theme name")),
        None if name == "base" => None,
        None => Some("base".to_string()),
    };
    match parent {
        Some(p) => {
            let mut merged = theme_table(&p, depth + 1)?;
            merge(&mut merged, table);
            Ok(merged)
        }
        None => Ok(table),
    }
}

/// Merges the theme named in `user` (or the default theme) with `user` on top.
pub fn merged(mut user: Table, theme_override: Option<&str>) -> Result<Table, String> {
    let theme = match (theme_override, user.remove("theme")) {
        (Some(t), _) => t.to_string(),
        (None, Some(Value::String(t))) => t,
        (None, Some(_)) => return Err("`theme` must be a string".into()),
        (None, None) => DEFAULT_THEME.to_string(),
    };
    user.remove("extends");
    let mut table = theme_table(&theme, 0)?;
    merge(&mut table, user);
    Ok(table)
}

pub struct Loaded {
    pub config: Config,
    /// Set when the user's config could not be used; the default theme is used instead.
    pub error: Option<String>,
    pub warnings: Vec<String>,
}

/// Reads the user's config. `overrides` (from `starchip preview` flags) replace keys of the file.
pub fn load(theme_override: Option<&str>, overrides: Table) -> Loaded {
    let path = config_path();
    let user = match std::fs::read_to_string(&path) {
        Ok(src) => parse_toml(&src, &path.display().to_string()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Table::new()),
        Err(e) => Err(format!("{}: {e}", path.display())),
    };
    let attempt = user.and_then(|mut u| {
        merge(&mut u, overrides);
        let table = merged(u, theme_override)?;
        build(table)
    });
    match attempt {
        Ok((config, warnings)) => Loaded {
            config,
            error: None,
            warnings,
        },
        Err(error) => {
            let table = merged(Table::new(), None).expect("built-in theme parses");
            let (config, _) = build(table).expect("built-in theme is valid");
            Loaded {
                config,
                error: Some(error),
                warnings: Vec::new(),
            }
        }
    }
}

const TOP_KEYS: &[&str] = &[
    "style",
    "icons",
    "two_lines",
    "blank_line",
    "transient",
    "instant",
    "shell_integration",
    "color_mode",
    "bold",
    "command_timeout",
    "git_timeout",
    "left",
    "right",
    "colors",
    "blocks",
    "separators",
    "character",
];

fn type_name(v: &Value) -> &'static str {
    match v {
        Value::String(_) => "a string",
        Value::Integer(_) => "a number",
        Value::Float(_) => "a decimal number",
        Value::Boolean(_) => "true or false",
        Value::Datetime(_) => "a date",
        Value::Array(_) => "a list",
        Value::Table(_) => "a table",
    }
}

fn want_str<'a>(t: &'a Table, key: &str, ctx: &str) -> Result<Option<&'a str>, String> {
    match t.get(key) {
        None => Ok(None),
        Some(Value::String(s)) => Ok(Some(s)),
        Some(v) => Err(format!("{ctx}{key} must be a string, not {}", type_name(v))),
    }
}

fn want_bool(t: &Table, key: &str, default: bool) -> Result<bool, String> {
    match t.get(key) {
        None => Ok(default),
        Some(Value::Boolean(b)) => Ok(*b),
        Some(v) => Err(format!("{key} must be true or false, not {}", type_name(v))),
    }
}

fn want_ms(t: &Table, key: &str, default: u64) -> Result<Duration, String> {
    match t.get(key) {
        None => Ok(Duration::from_millis(default)),
        Some(Value::Integer(n)) if *n > 0 => Ok(Duration::from_millis(*n as u64)),
        Some(v) => Err(format!(
            "{key} must be a positive number of milliseconds, not {v}"
        )),
    }
}

fn want_list(t: &Table, key: &str, ctx: &str) -> Result<Vec<String>, String> {
    match t.get(key) {
        None => Ok(Vec::new()),
        Some(Value::Array(a)) => a
            .iter()
            .map(|v| {
                v.as_str()
                    .map(str::to_string)
                    .ok_or_else(|| format!("{ctx}{key}: every item must be a string, found {v}"))
            })
            .collect(),
        Some(v) => Err(format!(
            "{ctx}{key} must be a list such as [\"git\", \"time\"], not {}",
            type_name(v)
        )),
    }
}

fn closest<'a>(name: &str, options: impl Iterator<Item = &'a str>) -> String {
    let best = options
        .map(|o| (distance(name, o), o))
        .min_by_key(|(d, _)| *d)
        .filter(|(d, o)| *d <= 2.max(o.len() / 3));
    match best {
        Some((_, o)) => format!(" (did you mean `{o}`?)"),
        None => String::new(),
    }
}

fn distance(a: &str, b: &str) -> usize {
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

fn build_blocks(
    names: &[String],
    blocks: &Table,
    palette: &Table,
    bold: bool,
    side: &str,
) -> Result<Vec<Block>, String> {
    let mut out = Vec::new();
    for name in names {
        let def = blocks.get(name.as_str()).and_then(Value::as_table);
        let (segs, bg, fg, b) = match def {
            Some(d) => {
                let ctx = format!("[blocks.{name}] ");
                let segs = want_list(d, "segments", &ctx)?;
                if segs.is_empty() {
                    return Err(format!("[blocks.{name}] needs segments = [...]"));
                }
                for s in &segs {
                    if !segments::is_segment(s) {
                        return Err(format!(
                            "[blocks.{name}] unknown segment `{s}`{}",
                            closest(s, segments::NAMES.iter().copied())
                        ));
                    }
                }
                let bg = want_str(d, "color", &ctx)?.unwrap_or("info").to_string();
                let fg = want_str(d, "text", &ctx)?.unwrap_or("text").to_string();
                let b = match d.get("bold") {
                    None => bold,
                    Some(Value::Boolean(v)) => *v,
                    Some(v) => {
                        return Err(format!(
                            "[blocks.{name}] bold must be true or false, not {v}"
                        ));
                    }
                };
                (segs, bg, fg, b)
            }
            None if segments::is_segment(name) => {
                let bg = if palette.contains_key(name.as_str()) {
                    name.clone()
                } else {
                    "info".into()
                };
                (vec![name.clone()], bg, "text".to_string(), bold)
            }
            None => {
                let options = blocks
                    .keys()
                    .map(String::as_str)
                    .chain(segments::NAMES.iter().copied());
                return Err(format!(
                    "{side}: `{name}` is neither a block in [blocks] nor a segment{}",
                    closest(name, options)
                ));
            }
        };
        let ctx = |e: String| format!("[blocks.{name}] {e}");
        out.push(Block {
            segments: segs,
            bg: color::resolve(&bg, palette).map_err(ctx)?,
            fg: color::resolve(&fg, palette).map_err(ctx)?,
            bold: b,
        });
    }
    Ok(out)
}

/// Builds a config from a merged table. Returns warnings for things that are ignored.
pub fn build(raw: Table) -> Result<(Config, Vec<String>), String> {
    let mut warnings = Vec::new();
    let palette = match raw.get("colors") {
        None => Table::new(),
        Some(Value::Table(t)) => t.clone(),
        Some(_) => return Err("[colors] must be a table of name = \"#rrggbb\"".into()),
    };
    for name in palette.keys() {
        color::resolve(name, &palette)?;
    }
    let style = want_str(&raw, "style", "")?.unwrap_or("powerline");
    let icons_name = want_str(&raw, "icons", "")?.unwrap_or("nerd");
    let icons = Icons::parse(icons_name)
        .ok_or_else(|| format!("icons = \"{icons_name}\": use nerd, unicode or ascii"))?;
    let mut separators = glyphs::separators(style, icons).ok_or_else(|| {
        format!(
            "style = \"{style}\"{}: use one of {}",
            closest(style, glyphs::STYLES.iter().copied()),
            glyphs::STYLES.join(", ")
        )
    })?;
    if let Some(sep) = raw.get("separators").and_then(Value::as_table) {
        let keys = [
            "left_start",
            "left_middle",
            "left_end",
            "right_start",
            "right_middle",
            "right_end",
        ];
        for (i, key) in keys.iter().enumerate() {
            if let Some(v) = want_str(sep, key, "[separators] ")? {
                let side = if i < 3 {
                    &mut separators.left
                } else {
                    &mut separators.right
                };
                side[i % 3] = v.to_string();
            }
        }
        for k in sep.keys() {
            if !keys.contains(&k.as_str()) {
                warnings.push(format!(
                    "[separators] unknown key `{k}`; known: {}",
                    keys.join(", ")
                ));
            }
        }
    }
    let color_mode = match want_str(&raw, "color_mode", "")?.unwrap_or("auto") {
        "truecolor" => ColorMode::TrueColor,
        "256" => ColorMode::Ansi256,
        "auto" => {
            let apple = std::env::var("TERM_PROGRAM").is_ok_and(|t| t == "Apple_Terminal");
            if apple {
                ColorMode::Ansi256
            } else {
                ColorMode::TrueColor
            }
        }
        other => {
            return Err(format!(
                "color_mode = \"{other}\": use auto, truecolor or 256"
            ));
        }
    };
    let bold = want_bool(&raw, "bold", true)?;
    let blocks = match raw.get("blocks") {
        None => Table::new(),
        Some(Value::Table(t)) => t.clone(),
        Some(_) => return Err("[blocks] must be a table".into()),
    };
    let left = build_blocks(
        &want_list(&raw, "left", "")?,
        &blocks,
        &palette,
        bold,
        "left",
    )?;
    let right = build_blocks(
        &want_list(&raw, "right", "")?,
        &blocks,
        &palette,
        bold,
        "right",
    )?;

    for (key, value) in &raw {
        if TOP_KEYS.contains(&key.as_str()) && key != "character" {
            continue;
        }
        if segments::is_segment(key) || key == "character" {
            let Some(t) = value.as_table() else {
                return Err(format!("[{key}] must be a table of options"));
            };
            segments::check_options(key, t, &palette, &mut warnings);
        } else {
            let options = TOP_KEYS
                .iter()
                .copied()
                .chain(segments::NAMES.iter().copied());
            warnings.push(format!("unknown key `{key}`{}", closest(key, options)));
        }
    }

    let config = Config {
        icons,
        color_mode,
        two_lines: want_bool(&raw, "two_lines", false)?,
        blank_line: want_bool(&raw, "blank_line", true)?,
        transient: want_bool(&raw, "transient", true)?,
        instant: want_bool(&raw, "instant", true)?,
        shell_integration: want_bool(&raw, "shell_integration", true)?,
        command_timeout: want_ms(&raw, "command_timeout", 1000)?,
        git_timeout: want_ms(&raw, "git_timeout", 5000)?,
        left,
        right,
        separators,
        palette,
        raw,
    };
    Ok((config, warnings))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_user(src: &str) -> Result<(Config, Vec<String>), String> {
        build(merged(src.parse::<Table>().unwrap(), None)?)
    }

    #[test]
    fn every_builtin_theme_is_valid() {
        for (name, _) in THEMES {
            let table = merged(Table::new(), Some(name)).unwrap();
            let (_, warnings) = build(table).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert!(warnings.is_empty(), "{name}: {warnings:?}");
        }
    }

    #[test]
    fn user_values_override_the_theme() {
        let (c, _) = build_user(
            "theme = \"nord\"\nleft = [\"directory\", \"git\"]\n[colors]\ngit = \"#010203\"",
        )
        .unwrap();
        assert_eq!(c.left.len(), 2);
        assert_eq!(c.left[1].bg, Some(Color::Rgb(1, 2, 3)));
    }

    #[test]
    fn a_segment_name_is_a_block_of_its_own() {
        let (c, _) = build_user("left = [\"jobs\", \"directory\"]").unwrap();
        assert_eq!(c.left[0].segments, vec!["jobs".to_string()]);
        assert_eq!(c.left[1].segments, vec!["directory".to_string()]);
    }

    #[test]
    fn mistakes_are_reported_with_suggestions() {
        let e = build_user("left = [\"directroy\"]").err().unwrap();
        assert!(e.contains("did you mean `directory`"), "{e}");
        let e = build_user("style = \"rounde\"").err().unwrap();
        assert!(e.contains("did you mean `rounded`"), "{e}");
        let e = build_user("[blocks.git]\ncolor = \"gti\"").err().unwrap();
        assert!(e.contains("unknown color"), "{e}");
        let (_, w) = build_user("[directory]\ntruncat = 2").unwrap();
        assert!(
            w.iter().any(|w| w.contains("did you mean `truncate`")),
            "{w:?}"
        );
        let (_, w) = build_user("two_line = true").unwrap();
        assert!(
            w.iter().any(|w| w.contains("did you mean `two_lines`")),
            "{w:?}"
        );
    }
}
