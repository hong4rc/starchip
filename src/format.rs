//! The format strings of segments: `$name` inserts a variable, `( ... )` is a group that disappears
//! when every variable inside it is empty, and a backslash makes the next character literal.
//! The output is text for a zsh prompt: `%` is doubled and control characters are replaced.

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Val {
    /// Plain text, escaped for zsh when inserted.
    Text(String),
    /// A zsh prompt escape such as `%D{%H:%M}`, inserted as it is.
    Raw(String),
}

impl Val {
    pub fn text(s: impl Into<String>) -> Self {
        Val::Text(s.into())
    }
    fn is_empty(&self) -> bool {
        match self {
            Val::Text(s) | Val::Raw(s) => s.is_empty(),
        }
    }
}

/// Escapes text for a zsh prompt: `%` becomes `%%`, and control characters (which could move the
/// cursor or carry escape sequences from a directory or branch name) become `?`.
pub fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '%' => out.push_str("%%"),
            c if c.is_control() => out.push('?'),
            c => out.push(c),
        }
    }
    out
}

struct Part {
    out: String,
    used: bool,
    filled: bool,
}

/// Renders `fmt`. Returns `None` when the format uses variables and all of them are empty, which
/// hides the segment.
pub fn render(fmt: &str, get: &dyn Fn(&str) -> Option<Val>) -> Option<String> {
    let chars: Vec<char> = fmt.chars().collect();
    let mut i = 0;
    let part = parse(&chars, &mut i, get, false);
    if part.used && !part.filled {
        None
    } else {
        Some(part.out)
    }
}

fn parse(chars: &[char], i: &mut usize, get: &dyn Fn(&str) -> Option<Val>, nested: bool) -> Part {
    let mut p = Part {
        out: String::new(),
        used: false,
        filled: false,
    };
    let mut literal = String::new();
    while *i < chars.len() {
        let c = chars[*i];
        *i += 1;
        match c {
            '\\' if *i < chars.len() => {
                literal.push(chars[*i]);
                *i += 1;
            }
            '$' => {
                let start = *i;
                while *i < chars.len() && (chars[*i].is_ascii_alphanumeric() || chars[*i] == '_') {
                    *i += 1;
                }
                if start == *i {
                    literal.push('$');
                    continue;
                }
                p.out.push_str(&escape(&std::mem::take(&mut literal)));
                let name: String = chars[start..*i].iter().collect();
                p.used = true;
                if let Some(v) = get(&name).filter(|v| !v.is_empty()) {
                    p.filled = true;
                    match v {
                        Val::Text(s) => p.out.push_str(&escape(&s)),
                        Val::Raw(s) => p.out.push_str(&s),
                    }
                }
            }
            '(' => {
                p.out.push_str(&escape(&std::mem::take(&mut literal)));
                let sub = parse(chars, i, get, true);
                if !sub.used || sub.filled {
                    p.out.push_str(&sub.out);
                }
                p.used |= sub.used;
                p.filled |= sub.filled;
            }
            ')' if nested => break,
            c => literal.push(c),
        }
    }
    p.out.push_str(&escape(&literal));
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vars(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<Val> {
        let owned: Vec<(String, String)> = pairs
            .iter()
            .map(|(a, b)| (a.to_string(), b.to_string()))
            .collect();
        move |k| {
            owned
                .iter()
                .find(|(n, _)| n == k)
                .map(|(_, v)| Val::text(v.clone()))
        }
    }

    #[test]
    fn substitutes_and_escapes() {
        let get = vars(&[("branch", "50%-off")]);
        assert_eq!(
            render(" $symbol $branch ", &get).as_deref(),
            Some("  50%%-off ")
        );
    }

    #[test]
    fn hides_empty_groups_and_segments() {
        let get = vars(&[("symbol", "S"), ("version", "")]);
        assert_eq!(
            render(" $symbol ($version) ", &get).as_deref(),
            Some(" S  ")
        );
        let get = vars(&[("version", "v1")]);
        assert_eq!(render("($version)(+$venv)", &get).as_deref(), Some("v1"));
        let get = vars(&[]);
        assert_eq!(render("$all_status$ahead_behind ", &get), None);
        assert_eq!(render(" literal ", &get).as_deref(), Some(" literal "));
    }

    #[test]
    fn backslash_and_raw() {
        let get = |k: &str| (k == "t").then(|| Val::Raw("%D{%H:%M}".into()));
        assert_eq!(render(r"\($t\) \$", &get).as_deref(), Some("(%D{%H:%M}) $"));
    }

    #[test]
    fn control_characters_are_replaced() {
        assert_eq!(escape("a\x1b]0;x\x07b"), "a?]0;x?b");
    }
}
