//! Colors: parsing names, hex values and palette entries, and writing SGR escape sequences.

use toml::Table;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Color {
    Rgb(u8, u8, u8),
    Index(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorMode {
    TrueColor,
    Ansi256,
}

const NAMED: &[(&str, u8)] = &[
    ("black", 0),
    ("red", 1),
    ("green", 2),
    ("yellow", 3),
    ("blue", 4),
    ("magenta", 5),
    ("purple", 5),
    ("cyan", 6),
    ("white", 7),
    ("bright_black", 8),
    ("bright_red", 9),
    ("bright_green", 10),
    ("bright_yellow", 11),
    ("bright_blue", 12),
    ("bright_magenta", 13),
    ("bright_purple", 13),
    ("bright_cyan", 14),
    ("bright_white", 15),
];

/// Parses a color written directly: `#rrggbb`, `#rgb`, a number from 0 to 255, or an ANSI name.
pub fn parse_literal(s: &str) -> Option<Color> {
    let s = s.trim();
    if let Some(hex) = s.strip_prefix('#') {
        let expand = |c: char| c.to_digit(16).map(|d| (d * 17) as u8);
        return match hex.len() {
            6 => {
                let v = u32::from_str_radix(hex, 16).ok()?;
                Some(Color::Rgb((v >> 16) as u8, (v >> 8) as u8, v as u8))
            }
            3 => {
                let mut it = hex.chars();
                Some(Color::Rgb(
                    expand(it.next()?)?,
                    expand(it.next()?)?,
                    expand(it.next()?)?,
                ))
            }
            _ => None,
        };
    }
    if let Ok(n) = s.parse::<u8>() {
        return Some(Color::Index(n));
    }
    NAMED
        .iter()
        .find(|(name, _)| *name == s)
        .map(|(_, n)| Color::Index(*n))
}

/// Resolves a color that may name a palette entry. `none` and an empty string mean no color.
pub fn resolve(s: &str, palette: &Table) -> Result<Option<Color>, String> {
    let s = s.trim();
    if s.is_empty() || s == "none" {
        return Ok(None);
    }
    if let Some(v) = palette.get(s) {
        let Some(v) = v.as_str() else {
            return Err(format!("color `{s}` in [colors] must be a string"));
        };
        return parse_literal(v).map(Some).ok_or_else(|| {
            format!("[colors] {s} = \"{v}\" is not a color (use #rrggbb, 0-255 or an ANSI name)")
        });
    }
    parse_literal(s).map(Some).ok_or_else(|| {
        format!("unknown color `{s}`: not in [colors], and not #rrggbb, 0-255 or an ANSI name")
    })
}

fn to_256(c: Color) -> u8 {
    match c {
        Color::Index(n) => n,
        Color::Rgb(r, g, b) => {
            let level = |v: u8| -> u8 {
                if v < 48 {
                    0
                } else if v < 115 {
                    1
                } else {
                    (v - 35) / 40
                }
            };
            let (lr, lg, lb) = (level(r), level(g), level(b));
            let cube = 16 + 36 * lr + 6 * lg + lb;
            // A gray close to the color can be nearer than the cube entry.
            let avg = (r as u16 + g as u16 + b as u16) / 3;
            if lr == lg && lg == lb && avg > 3 && avg < 247 {
                let gray = ((avg.saturating_sub(8)) / 10).min(23) as u8;
                return 232 + gray;
            }
            cube
        }
    }
}

fn push_color(out: &mut String, c: Color, background: bool, mode: ColorMode) {
    let base = if background { 48 } else { 38 };
    match (c, mode) {
        (Color::Rgb(r, g, b), ColorMode::TrueColor) => {
            out.push_str(&format!(";{base};2;{r};{g};{b}"));
        }
        (Color::Index(n), _) if n < 8 => out.push_str(&format!(";{}", base - 8 + n)),
        (Color::Index(n), _) if n < 16 => out.push_str(&format!(";{}", base + 52 + n - 8)),
        (c, _) => out.push_str(&format!(";{base};5;{}", to_256(c))),
    }
}

/// The escape sequence that resets attributes and then sets these.
pub fn sgr(fg: Option<Color>, bg: Option<Color>, bold: bool, mode: ColorMode) -> String {
    let mut s = String::from("\x1b[0");
    if bold {
        s.push_str(";1");
    }
    if let Some(c) = fg {
        push_color(&mut s, c, false, mode);
    }
    if let Some(c) = bg {
        push_color(&mut s, c, true, mode);
    }
    s.push('m');
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_literals() {
        assert_eq!(parse_literal("#232634"), Some(Color::Rgb(0x23, 0x26, 0x34)));
        assert_eq!(parse_literal("#fff"), Some(Color::Rgb(255, 255, 255)));
        assert_eq!(parse_literal("208"), Some(Color::Index(208)));
        assert_eq!(parse_literal("bright_red"), Some(Color::Index(9)));
        assert_eq!(parse_literal("nope"), None);
    }

    #[test]
    fn resolves_palette_names() {
        let mut p = Table::new();
        p.insert("git".into(), "#e58d5d".into());
        assert_eq!(resolve("git", &p), Ok(Some(Color::Rgb(0xe5, 0x8d, 0x5d))));
        assert_eq!(resolve("none", &p), Ok(None));
        assert!(resolve("gti", &p).is_err());
    }

    #[test]
    fn writes_sgr() {
        let s = sgr(
            Some(Color::Rgb(1, 2, 3)),
            Some(Color::Index(1)),
            true,
            ColorMode::TrueColor,
        );
        assert_eq!(s, "\x1b[0;1;38;2;1;2;3;41m");
        let s = sgr(Some(Color::Rgb(255, 0, 0)), None, false, ColorMode::Ansi256);
        assert_eq!(s, "\x1b[0;38;5;196m");
    }
}
