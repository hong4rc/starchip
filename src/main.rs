mod cache;
mod cmd;
mod color;
mod config;
mod context;
mod format;
mod glyphs;
mod render;
mod segments;

use clap::{Parser, Subcommand, ValueEnum};
use config::{Config, THEMES};
use context::Ctx;
use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;
use toml::Table;

#[derive(Parser)]
#[command(
    name = "starchip",
    version,
    about = "A fast, async, easy-to-theme prompt for zsh"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Clone, Copy, ValueEnum)]
enum Shell {
    Zsh,
}

#[derive(Subcommand)]
enum Command {
    /// Print the shell integration: add `eval "$(starchip init zsh)"` to the end of ~/.zshrc
    Init { shell: Shell },
    /// Render the prompt (run by the shell integration)
    Prompt {
        /// Also do the slow work: git status and version commands
        #[arg(long)]
        full: bool,
        #[arg(long, default_value_t = 0, allow_hyphen_values = true)]
        status: i32,
        /// Milliseconds the last command took (a negative value, after a clock change, is ignored)
        #[arg(long, allow_hyphen_values = true)]
        duration: Option<i64>,
        #[arg(long, default_value_t = 0)]
        jobs: u32,
        /// Set by the background render: prefix the output with this number and end it with
        /// \x1e, so the shell can drop results of an older prompt
        #[arg(long)]
        seq: Option<u64>,
    },
    /// Show the prompt with sample data, to try a theme or a style
    Preview {
        /// A built-in theme name or a theme file
        #[arg(long)]
        theme: Option<String>,
        /// powerline, arrow, rounded, slanted or plain
        #[arg(long)]
        style: Option<String>,
        /// nerd, unicode or ascii
        #[arg(long)]
        icons: Option<String>,
    },
    /// List the built-in themes, each with a preview
    Themes,
    /// How long each segment takes in the current directory
    Timings,
    /// Print every icon of the three icon sets, to check your font
    Glyphs,
    /// Create, check or locate your config file
    Config {
        #[command(subcommand)]
        command: ConfigCommand,
    },
}

#[derive(Subcommand)]
enum ConfigCommand {
    /// Write a starter config with every option explained
    Init {
        #[arg(long)]
        theme: Option<String>,
        /// Replace an existing config
        #[arg(long)]
        force: bool,
    },
    /// Report mistakes in your config
    Check,
    /// Print the path of the config file
    Path,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match cli.command {
        Command::Init { shell: Shell::Zsh } => init_zsh(),
        Command::Prompt {
            full,
            status,
            duration,
            jobs,
            seq,
        } => prompt(
            full,
            status,
            duration.and_then(|d| u64::try_from(d).ok()),
            jobs,
            seq,
        ),
        Command::Preview {
            theme,
            style,
            icons,
        } => preview(theme, style, icons),
        Command::Themes => themes(),
        Command::Timings => timings(),
        Command::Glyphs => glyphs_table(),
        Command::Config { command } => match command {
            ConfigCommand::Init { theme, force } => config_init(theme, force),
            ConfigCommand::Check => config_check(),
            ConfigCommand::Path => {
                println!("{}", config::config_path().display());
                ExitCode::SUCCESS
            }
        },
    }
}

/// The directory as the shell names it ($PWD keeps symlinks, as `cd` used them).
fn current_dir() -> PathBuf {
    let physical = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("/"));
    match std::env::var_os("PWD").map(PathBuf::from) {
        Some(pwd) if pwd.is_absolute() && same_file(&pwd, &physical) => pwd,
        _ => physical,
    }
}

fn same_file(a: &std::path::Path, b: &std::path::Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    match (a.metadata(), b.metadata()) {
        (Ok(x), Ok(y)) => x.dev() == y.dev() && x.ino() == y.ino(),
        _ => false,
    }
}

fn init_zsh() -> ExitCode {
    let loaded = config::load(None, Table::new());
    let cfg = &loaded.config;
    let exe = std::env::current_exe()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| "starchip".into());
    let script = include_str!("init.zsh")
        .replace("__STARCHIP_EXE__", &exe.replace('\'', ""))
        .replace(
            "__STARCHIP_OSC__",
            if render::integration_on(cfg) {
                "1"
            } else {
                "0"
            },
        )
        .replace(
            "__STARCHIP_TRANSIENT__",
            if cfg.transient { "1" } else { "0" },
        );
    // The instant prompt snippet lives in the cache, so ~/.zshrc can source it without starting a
    // program; it is refreshed here on every shell start.
    let dir = cache::cache_dir();
    let snippet = dir.join("instant.zsh");
    if cfg.instant {
        let _ = std::fs::create_dir_all(&dir);
        if std::fs::read_to_string(&snippet).ok().as_deref() != Some(include_str!("instant.zsh")) {
            cache::write_atomic(&snippet, include_str!("instant.zsh"));
        }
    } else {
        let _ = std::fs::remove_file(&snippet);
        cache::clear_instant(&dir.join("instant"));
    }
    let _ = std::io::stdout().lock().write_all(script.as_bytes());
    ExitCode::SUCCESS
}

fn segments_used(cfg: &Config) -> Vec<&str> {
    cfg.left
        .iter()
        .chain(&cfg.right)
        .flat_map(|b| b.segments.iter().map(String::as_str))
        .collect()
}

fn prompt(full: bool, status: i32, duration: Option<u64>, jobs: u32, seq: Option<u64>) -> ExitCode {
    if seq.is_some() {
        // The background render leads its own process group, so the shell can stop it and every
        // command it started (git, version commands) with one signal when a newer prompt begins.
        // SAFETY: setpgid(0, 0) only changes this process's group.
        unsafe {
            libc::setpgid(0, 0);
        }
    }
    let loaded = config::load(None, Table::new());
    let cfg = &loaded.config;
    let mut ctx = Ctx::new(cfg, current_dir(), full);
    ctx.status = status;
    ctx.duration_ms = duration;
    ctx.jobs = jobs;
    if full {
        // The slow parts run side by side; segments then read the results.
        let used = segments_used(cfg);
        std::thread::scope(|s| {
            if used.contains(&"git_status") && ctx.repo().is_some() {
                s.spawn(|| ctx.git_status());
            }
            for lang in segments::languages_in(&used) {
                let ctx = &ctx;
                s.spawn(move || {
                    if segments::lang::detected(lang, ctx, None) {
                        segments::lang::version(lang, ctx);
                    }
                });
            }
        });
    }
    let mut p = render::render(&ctx);
    if let Some(err) = &loaded.error {
        let warn = format!(
            "%{{\x1b[0;1;41;97m%}} starchip: config error, run `starchip config check` %{{\x1b[0m%}} {}",
            format::escape(err.lines().next().unwrap_or(""))
        );
        p.left_insert = format!("{warn}\n{}", p.left_insert);
        p.left_normal = format!("{warn}\n{}", p.left_normal);
    }
    if full {
        ctx.cache.flush();
        if cfg.instant {
            ctx.cache.put_instant(&ctx.cwd, &p.left_insert);
        }
    }
    let out = match seq {
        Some(n) => format!("{n}\x1f{}\x1e", p.to_fields()),
        None => p.to_fields(),
    };
    // One write: the shell reads the result only once it is complete. A shell that stopped
    // listening (a newer prompt) closes the pipe; that error is expected and ignored.
    let _ = std::io::stdout().lock().write_all(out.as_bytes());
    ExitCode::SUCCESS
}

fn demo_ctx(cfg: &Config) -> Ctx<'_> {
    let home = config::home();
    let mut ctx = Ctx::new(cfg, home.join("project/starchip"), true);
    ctx.demo = true;
    ctx.status = 1;
    ctx.duration_ms = Some(4_200);
    ctx.jobs = 1;
    let _ = ctx.repo.set(Some(segments::git::Repo {
        root: ctx.cwd.clone(),
        git_dir: ctx.cwd.join(".git"),
    }));
    ctx
}

/// Prints a prompt as the terminal would show it, with the right side aligned to `width`.
fn show(p: &render::Prompt, width: usize) {
    let left = render::to_terminal(&p.left_insert);
    let right = render::to_terminal(&p.right);
    let (before, last) = left
        .rsplit_once('\n')
        .map(|(a, b)| (Some(a), b))
        .unwrap_or((None, left.as_str()));
    if let Some(b) = before {
        println!("{b}");
    }
    let used = render::visible_width(last) + render::visible_width(&right);
    let gap = width.saturating_sub(used).max(1);
    if right.is_empty() {
        println!("{last}\x1b[0m");
    } else {
        println!("{last}{}{right}\x1b[0m", " ".repeat(gap));
    }
}

fn term_width() -> usize {
    std::env::var("COLUMNS")
        .ok()
        .and_then(|c| c.parse().ok())
        .unwrap_or(80)
}

fn preview(theme: Option<String>, style: Option<String>, icons: Option<String>) -> ExitCode {
    let mut overrides = Table::new();
    if let Some(s) = style {
        overrides.insert("style".into(), s.into());
    }
    if let Some(i) = icons {
        overrides.insert("icons".into(), i.into());
    }
    let loaded = config::load(theme.as_deref(), overrides);
    if let Some(e) = &loaded.error {
        eprintln!("starchip: {e}");
        return ExitCode::FAILURE;
    }
    let ctx = demo_ctx(&loaded.config);
    let p = render::render(&ctx);
    show(&p, term_width());
    println!();
    println!(
        "Used prompts shrink to: {}\x1b[0m",
        render::to_terminal(&p.transient)
    );
    ExitCode::SUCCESS
}

fn themes() -> ExitCode {
    let current = config::load(None, Table::new());
    let current_name = std::fs::read_to_string(config::config_path())
        .ok()
        .and_then(|s| s.parse::<Table>().ok())
        .and_then(|t| t.get("theme").and_then(|v| v.as_str()).map(str::to_string))
        .unwrap_or_else(|| config::DEFAULT_THEME.to_string());
    drop(current);
    for (name, src) in THEMES {
        let marker = if *name == current_name {
            " (yours)"
        } else {
            ""
        };
        println!(
            "\x1b[1m{name}\x1b[0m{marker} - {}",
            config::theme_description(src)
        );
        let table = config::merged(Table::new(), Some(name)).expect("built-in theme");
        let (cfg, _) = config::build(table).expect("built-in theme");
        show(&render::render(&demo_ctx(&cfg)), term_width());
        println!();
    }
    println!(
        "Try one: starchip preview --theme <name>. Use it: put theme = \"<name>\" in {}",
        config::config_path().display()
    );
    ExitCode::SUCCESS
}

fn timings() -> ExitCode {
    let loaded = config::load(None, Table::new());
    let cfg = &loaded.config;
    let ctx = Ctx::new(cfg, current_dir(), true);
    let mut rows = Vec::new();
    for name in segments_used(cfg) {
        let start = Instant::now();
        let out = segments::render(name, &ctx, context::Keymap::Insert);
        let took = start.elapsed();
        let text = out
            .map(|o| render::to_terminal(&o.text))
            .unwrap_or_else(|| "(hidden)".into());
        rows.push((took, name, text));
    }
    ctx.cache.flush();
    rows.sort_by_key(|r| std::cmp::Reverse(r.0));
    for (took, name, text) in rows {
        println!("{:>9.2}ms  {name:<15} {text}", took.as_secs_f64() * 1000.0);
    }
    println!(
        "\nTimes are for the background render; the prompt itself shows at once with cached values."
    );
    ExitCode::SUCCESS
}

fn glyphs_table() -> ExitCode {
    println!("{:<16} {:<6} {:<8} ascii", "name", "nerd", "unicode");
    for (name, nerd, uni, ascii) in glyphs::all() {
        println!("{name:<16} {nerd:<6} {uni:<8} {ascii}");
    }
    println!(
        "\nSeparators: \u{e0b0} \u{e0b2} \u{e0b4} \u{e0b6} \u{e0b8} \u{e0ba} \u{e0bc} \u{e0be}"
    );
    println!(
        "If the nerd column shows boxes or question marks, install a Nerd Font or set icons = \"unicode\"."
    );
    ExitCode::SUCCESS
}

const TEMPLATE: &str = r##"# starchip config. Every line is optional: delete what you do not change.
# See all themes with `starchip themes`; try one with `starchip preview --theme neon`.
theme = "__THEME__"

# style = "powerline"   # powerline | arrow | rounded | slanted | plain
# icons = "nerd"        # nerd | unicode | ascii (unicode and ascii need no Nerd Font)
# two_lines = false     # the prompt character on a line of its own
# blank_line = true     # an empty line before each prompt
# transient = true      # prompts already used shrink to the prompt character
# instant = true        # the prompt shows while ~/.zshrc is still loading

# The blocks of the prompt, left to right. A block is one colored chunk.
# Blocks: user, directory, git, languages, docker, time, status, duration, jobs,
# or the name of any segment on its own (for example "git_branch").
# left = ["user", "directory", "git", "languages", "docker", "time"]
# right = ["status", "duration"]

# Change a color everywhere it is used.
# [colors]
# git = "#e58d5d"

# What a block holds and its colors.
# [blocks.git]
# segments = ["git_branch", "git_status"]
# color = "git"          # background: a name from [colors] or "#rrggbb"
# text = "text"          # text color

# Options of one segment.
# [directory]
# truncate = 3
# [git_status]
# show_counts = true
# [time]
# format = " ♥ $time "
"##;

fn config_init(theme: Option<String>, force: bool) -> ExitCode {
    let path = config::config_path();
    if path.exists() && !force {
        eprintln!(
            "starchip: {} already exists (pass --force to replace it)",
            path.display()
        );
        return ExitCode::FAILURE;
    }
    let theme = theme.unwrap_or_else(|| config::DEFAULT_THEME.to_string());
    if let Err(e) = config::merged(Table::new(), Some(&theme)).and_then(config::build) {
        eprintln!("starchip: {e}");
        return ExitCode::FAILURE;
    }
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    match std::fs::write(&path, TEMPLATE.replace("__THEME__", &theme)) {
        Ok(()) => {
            println!("Wrote {}", path.display());
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("starchip: {}: {e}", path.display());
            ExitCode::FAILURE
        }
    }
}

fn config_check() -> ExitCode {
    let path = config::config_path();
    let loaded = config::load(None, Table::new());
    if let Some(e) = loaded.error {
        eprintln!("\x1b[31merror\x1b[0m {e}");
        eprintln!("Until it is fixed the prompt uses the default theme and shows a warning.");
        return ExitCode::FAILURE;
    }
    for w in &loaded.warnings {
        eprintln!("\x1b[33mwarning\x1b[0m {w}");
    }
    if path.exists() {
        println!(
            "{} is fine{}",
            path.display(),
            if loaded.warnings.is_empty() {
                "."
            } else {
                " apart from the warnings above."
            }
        );
    } else {
        println!(
            "No config at {}: the default theme is used. `starchip config init` writes one.",
            path.display()
        );
    }
    ExitCode::SUCCESS
}
