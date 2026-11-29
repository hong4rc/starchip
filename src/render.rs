//! Turns blocks of segments into the zsh prompt strings. Separator colors are computed from the
//! blocks around them, so an empty block never leaves a stray piece of color behind.

use crate::color::{Color, sgr};
use crate::config::Block;
use crate::context::{Ctx, Keymap};
use crate::format;
use crate::glyphs;
use crate::segments;

pub struct Prompt {
    pub left_insert: String,
    pub left_normal: String,
    pub right: String,
    pub transient: String,
}

/// Zero-width text for zsh.
fn zw(s: &str) -> String {
    format!("%{{{s}%}}")
}

const RESET: &str = "\x1b[0m";
const MARK_START: &str = "\x1b]133;A\x07";
const MARK_END: &str = "\x1b]133;B\x07";

impl Prompt {
    /// The fields the zsh integration reads, separated by the ASCII unit separator.
    pub fn to_fields(&self) -> String {
        [
            &self.left_insert,
            &self.left_normal,
            &self.right,
            &self.transient,
        ]
        .map(|s| s.as_str())
        .join("\x1f")
    }
}

/// The OSC 7 report of the current directory: `file://host/path`, with every byte outside
/// `[A-Za-z0-9/._~-]` percent-encoded, so no name can smuggle control characters through it.
pub fn osc7(cwd: &std::path::Path) -> String {
    fn encode(url: &mut String, bytes: &[u8]) {
        for b in bytes {
            match b {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'/' | b'.' | b'_' | b'~' | b'-' => {
                    url.push(*b as char)
                }
                _ => url.push_str(&format!("%{b:02X}")),
            }
        }
    }
    let mut url = String::from("\x1b]7;file://");
    encode(
        &mut url,
        segments::host_name().unwrap_or_default().as_bytes(),
    );
    encode(&mut url, cwd.as_os_str().as_encoded_bytes());
    url.push('\x07');
    url
}

/// Terminals such as the Emacs shell set TERM=dumb and would print escape sequences as text.
pub fn integration_on(cfg: &crate::config::Config) -> bool {
    cfg.shell_integration && std::env::var("TERM").map_or(true, |t| t != "dumb")
}

pub fn render(ctx: &Ctx) -> Prompt {
    let cfg = ctx.cfg;
    let integration = integration_on(cfg);
    let dir_report = if integration && !ctx.demo {
        // Only ESC and BEL are control characters here, and they must reach the terminal; the
        // percent signs of the encoding are doubled for zsh.
        zw(&osc7(&ctx.cwd).replace('%', "%%"))
    } else {
        String::new()
    };
    let wrap = |inner: String| -> String {
        if integration {
            format!("{}{dir_report}{inner}{}", zw(MARK_START), zw(MARK_END))
        } else {
            inner
        }
    };
    let left = |km: Keymap| -> String {
        let blocks = side(ctx, &cfg.left, km, false);
        let mut s = if cfg.blank_line {
            "\n".to_string()
        } else {
            String::new()
        };
        s.push_str(&blocks);
        let character = cfg.opts("character").bool("enabled", false);
        if cfg.two_lines {
            s.push('\n');
        } else if !blocks.is_empty() {
            s.push(' ');
        }
        if character {
            s.push_str(&character_piece(ctx, km));
            s.push(' ');
        }
        wrap(s)
    };
    let transient = wrap(format!("{} ", character_piece(ctx, Keymap::Insert)));
    Prompt {
        left_insert: left(Keymap::Insert),
        left_normal: left(Keymap::Normal),
        right: side(ctx, &cfg.right, Keymap::Insert, true),
        transient,
    }
}

fn character_piece(ctx: &Ctx, km: Keymap) -> String {
    let o = ctx.cfg.opts("character");
    let icons = ctx.cfg.icons;
    let symbol = o.str("symbol", glyphs::icon("character", icons));
    let (sym, color) = match km {
        Keymap::Normal => (
            o.str("vicmd_symbol", glyphs::icon("character_vicmd", icons)),
            o.str("vicmd_color", "user"),
        ),
        Keymap::Insert if ctx.status == 0 => (symbol, o.str("ok_color", "ok")),
        Keymap::Insert => (o.str("error_symbol", &symbol), o.str("err_color", "err")),
    };
    let fg = ctx.cfg.color(&color);
    format!(
        "{}{}{}",
        zw(&sgr(fg, None, true, ctx.cfg.color_mode)),
        format::escape(&sym),
        zw(RESET)
    )
}

fn glyph(ctx: &Ctx, g: &str, fg: Option<Color>, bg: Option<Color>) -> String {
    if g.is_empty() {
        return String::new();
    }
    format!(
        "{}{}",
        zw(&sgr(fg, bg, false, ctx.cfg.color_mode)),
        format::escape(g)
    )
}

fn side(ctx: &Ctx, blocks: &[Block], km: Keymap, right: bool) -> String {
    let mode = ctx.cfg.color_mode;
    let filled: Vec<(&Block, String)> = blocks
        .iter()
        .filter_map(|b| {
            let mut s = String::new();
            for name in &b.segments {
                if let Some(out) = segments::render(name, ctx, km) {
                    let fg = out.fg.or(b.fg);
                    s.push_str(&zw(&sgr(fg, b.bg, out.bold.unwrap_or(b.bold), mode)));
                    s.push_str(&out.text);
                }
            }
            (!s.is_empty()).then_some((b, s))
        })
        .collect();
    if filled.is_empty() {
        return String::new();
    }
    let seps = &ctx.cfg.separators;
    let [start, middle, end] = if right { &seps.right } else { &seps.left };
    let mut out = String::new();
    if seps.capsule {
        for (i, (b, text)) in filled.iter().enumerate() {
            if i > 0 {
                out.push_str(&zw(RESET));
                out.push(' ');
            }
            out.push_str(&glyph(ctx, start, b.bg, None));
            out.push_str(text);
            out.push_str(&glyph(ctx, end, b.bg, None));
        }
    } else {
        out.push_str(&glyph(ctx, start, filled[0].0.bg, None));
        for (i, (b, text)) in filled.iter().enumerate() {
            if i > 0 {
                let prev = filled[i - 1].0.bg;
                // A right-pointing separator takes the color of the block before it; on the right
                // side the separators point left and take the color of the block after them.
                let piece = if right {
                    glyph(ctx, middle, b.bg, prev)
                } else {
                    glyph(ctx, middle, prev, b.bg)
                };
                out.push_str(&piece);
            }
            out.push_str(text);
        }
        out.push_str(&glyph(ctx, end, filled[filled.len() - 1].0.bg, None));
    }
    out.push_str(&zw(RESET));
    out
}

/// Converts a zsh prompt string to what the terminal shows, for `preview` and `timings`.
pub fn to_terminal(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('%') {
        out.push_str(&rest[..i]);
        let after = &rest[i + 1..];
        if let Some(r) = after.strip_prefix('{') {
            rest = r;
        } else if let Some(r) = after.strip_prefix('}') {
            rest = r;
        } else if let Some(r) = after.strip_prefix('%') {
            out.push('%');
            rest = r;
        } else if let Some(r) = after.strip_prefix("D{") {
            let end = r.find('}').unwrap_or(r.len());
            out.push_str(&strftime(&r[..end]));
            rest = r.get(end + 1..).unwrap_or("");
        } else {
            out.push('%');
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

fn strftime(fmt: &str) -> String {
    let Ok(cfmt) = std::ffi::CString::new(fmt) else {
        return String::new();
    };
    let mut buf = [0u8; 128];
    // SAFETY: time(NULL) and localtime_r with valid pointers; strftime writes at most buf.len().
    unsafe {
        let now = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&now, &mut tm);
        let n = libc::strftime(buf.as_mut_ptr().cast(), buf.len(), cfmt.as_ptr(), &tm);
        String::from_utf8_lossy(&buf[..n]).into_owned()
    }
}

/// The number of columns `s` takes in the terminal (escape sequences take none).
pub fn visible_width(s: &str) -> usize {
    let mut width = 0;
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            match chars.peek() {
                Some('[') => {
                    for c in chars.by_ref() {
                        if c.is_ascii_alphabetic() {
                            break;
                        }
                    }
                }
                Some(']') => {
                    for c in chars.by_ref() {
                        if c == '\x07' {
                            break;
                        }
                    }
                }
                _ => {}
            }
        } else if !c.is_control() {
            width += 1;
        }
    }
    width
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{build, merged};
    use toml::Table;

    fn ctx_render(src: &str, f: impl FnOnce(&Ctx) -> String) -> String {
        let (cfg, _) = build(merged(src.parse::<Table>().unwrap(), None).unwrap()).unwrap();
        let mut ctx = Ctx::new(&cfg, std::path::PathBuf::from("/tmp"), false);
        ctx.demo = true;
        f(&ctx)
    }

    #[test]
    fn separators_skip_empty_blocks() {
        // `jobs` is empty (no jobs), so the separator joins `directory` straight to `time`.
        let src = "left = [\"directory\", \"jobs\", \"time\"]\nshell_integration = false\n\
                   [colors]\ndir = \"#000001\"\ntime = \"#000003\"\ninfo = \"#000002\"";
        let out = ctx_render(src, |c| render(c).left_insert);
        let term = to_terminal(&out);
        assert!(term.contains("38;2;0;0;1;48;2;0;0;3m\u{e0b0}"), "{term:?}");
        assert!(!term.contains("0;0;2"), "{term:?}");
    }

    #[test]
    fn marks_wrap_the_prompt() {
        let out = ctx_render("", |c| render(c).left_insert);
        assert!(out.starts_with("%{\x1b]133;A\x07%}"));
        assert!(out.ends_with("%{\x1b]133;B\x07%}"));
    }

    #[test]
    fn vi_normal_mode_changes_the_prompt() {
        let p = ctx_render("", |c| {
            let p = render(c);
            format!("{}\n{}", p.left_insert, p.left_normal)
        });
        let (ins, normal) = p.split_once('\n').unwrap();
        assert!(!ins.contains('\u{e62b}'));
        assert!(normal.contains('\u{e62b}'));
    }

    #[test]
    fn directory_report_encodes_every_unsafe_byte() {
        let path = std::path::Path::new("/tmp/a b\x1b]0;X\x07/é%");
        let out = osc7(path);
        let url = out.rsplit_once("file://").unwrap().1;
        assert!(
            url.ends_with("/tmp/a%20b%1B%5D0%3BX%07/%C3%A9%25\x07"),
            "{out:?}"
        );
        assert_eq!(out.matches('\x1b').count(), 1);
    }

    #[test]
    fn terminal_conversion() {
        assert_eq!(to_terminal("%{\x1b[0m%}50%% done"), "\x1b[0m50% done");
        assert_eq!(visible_width("\x1b[1;38;2;1;2;3mab\x1b]133;A\x07c"), 3);
    }
}
