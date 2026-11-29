# Configuring starchip

The config file is `~/.config/starchip/config.toml` (or `$STARCHIP_CONFIG`). Every key is
optional. Settings are merged in this order, each one overriding the one before:

1. the built-in defaults (`themes/base.toml`),
2. the theme you pick with `theme = "..."`, and the themes it `extends`,
3. your file.

Lists such as `left` are replaced as a whole; tables such as `[colors]` are merged key by key.
Run `starchip config check` after an edit. While the file has an error, the prompt uses the
default theme and shows a red warning line.

## Top-level settings

| Key | Default | Meaning |
|---|---|---|
| `theme` | `"frappe-powerline"` | a built-in theme (`starchip themes`) or a path to a theme file |
| `style` | `"powerline"` | separators: `powerline`, `arrow`, `rounded`, `slanted`, `plain` |
| `icons` | `"nerd"` | `nerd`, `unicode` or `ascii` |
| `two_lines` | `false` | the prompt character on a line of its own |
| `blank_line` | `true` | an empty line before each prompt |
| `transient` | `true` | used prompts shrink to the prompt character |
| `instant` | `true` | draw the saved prompt while `~/.zshrc` loads |
| `shell_integration` | `true` | OSC 133 prompt marks and OSC 7 directory reports |
| `color_mode` | `"auto"` | `truecolor`, `256`, or `auto` (256 colors in Apple Terminal) |
| `bold` | `true` | bold text in blocks |
| `command_timeout` | `1000` | milliseconds allowed for a version command |
| `git_timeout` | `5000` | milliseconds allowed for `git status` (runs in the background) |
| `left`, `right` | see below | the blocks of each side, in order |

## Colors

`[colors]` names colors once; blocks and segments refer to them by name. A color is a name from
`[colors]`, `#rrggbb`, `#rgb`, a number from 0 to 255, an ANSI name (`red`, `bright_blue`, ...),
or `none`.

```toml
[colors]
text = "#232634"   # text on blocks
user = "#b58ed6"
dir = "#7b9ae0"
git = "#e58d5d"
lang = "#6fb3cf"
docker = "#93c573"
time = "#a4a5e8"
info = "#e5c890"   # duration and jobs
ok = "#a6d189"     # prompt character after success
err = "#e78284"    # exit status, prompt character after failure
```

## Blocks

A block is one colored chunk of the prompt holding one or more segments. Built-in blocks:

| Block | Segments | Color |
|---|---|---|
| `user` | `vimode`, `os`, `username`, `hostname` | `user` |
| `directory` | `directory` | `dir` |
| `git` | `git_branch`, `git_status`, `git_state` | `git` |
| `languages` | every language segment | `lang` |
| `docker` | `docker_context` | `docker` |
| `time` | `time` | `time` |
| `status` | `status` | `err` |
| `duration` | `duration` | `info` |
| `jobs` | `jobs` | `info` |

Any segment name also works as a block of its own: `left = ["directory", "git_branch"]`.
Change a block or make a new one under `[blocks.<name>]`:

```toml
[blocks.git]
segments = ["git_branch", "git_status"]
color = "git"   # background; "none" for no background
text = "text"   # text color
bold = false

[blocks.where]
segments = ["hostname", "directory"]
color = "#334455"
```

A block with nothing to show is left out, and the separators around it join its neighbors.

## Separators

`style` picks a set; `[separators]` replaces single pieces:

```toml
[separators]
left_start = ""
left_middle = ""
left_end = ""
right_start = ""
right_middle = ""
right_end = ""
```

## Segments

Each segment has its options in a table named after it. Every segment accepts:

| Option | Meaning |
|---|---|
| `format` | the text, with `$variables`; `( ... )` disappears when every variable inside is empty; `\` makes the next character literal |
| `symbol` | the icon (the default depends on `icons`) |
| `color` | text color for this segment only |
| `bold` | bold for this segment only |
| `disabled` | `true` hides it |

A segment whose variables are all empty is hidden.

| Segment | Variables | Options and notes |
|---|---|---|
| `vimode` | `symbol` | shown in vi normal mode only |
| `os` | `symbol` | disabled by default |
| `username` | `user` | `show_always` (default `false`: only as root or over SSH) |
| `hostname` | `symbol`, `host` | `ssh_only` (default `true`) |
| `directory` | `path`, `read_only` | `truncate` (3; 0 keeps everything), `truncation_symbol` (`…/`), `truncate_to_repo` (`true`: start at the repository), `home_symbol` (`~`), `read_only_symbol`, `[directory.substitutions]` (text to replace, such as `Documents = "󰈙 "`) |
| `git_branch` | `symbol`, `branch` | the short commit hash when detached |
| `git_status` | `all_status`, `ahead_behind`, and each of `conflicted`, `stashed`, `deleted`, `renamed`, `modified`, `typechanged`, `staged`, `untracked`, `ahead`, `behind` | a symbol per kind (`modified = "!"`, ...), `diverged`, `show_counts` (adds the numbers) |
| `git_state` | `state` | `REBASING 2/5`, `MERGING`, `CHERRY-PICKING`, `REVERTING`, `BISECTING`, `AM` |
| `time` | `time` | `time_format` (strftime, default `%H:%M`) |
| `status` | `symbol`, `status` | shown when the last command failed |
| `duration` | `symbol`, `duration` | `min_time` in milliseconds (2000) |
| `jobs` | `symbol`, `count` | shown when background jobs exist |
| `docker_context` | `symbol`, `context` | `only_with_files` (`true`), `detect_files`; hidden for the `default` context |
| `bun`, `c`, `elixir`, `elm`, `golang`, `gradle`, `haskell`, `java`, `julia`, `nodejs`, `nim`, `python`, `rust`, `scala` | `symbol`, `version` (and `virtualenv` for python) | `detect_files`, `detect_extensions`, `detect_folders` |

## The prompt character

```toml
[character]
enabled = true        # shown after the blocks (or on the second line with two_lines)
symbol = "❯"
error_symbol = "✗"
vicmd_symbol = "❮"
ok_color = "ok"
err_color = "err"
vicmd_color = "user"
```

The transient prompt uses the same character and colors.

## Writing a theme

A theme file has the same keys as a config, plus `extends` to start from another theme:

```toml
# ~/.config/starchip/my-theme.toml
extends = "modern"
style = "rounded"

[colors]
dir = "#ff8800"
```

Use it with `theme = "my-theme.toml"` (a relative path is looked up next to the config).

## Instant prompt and banners

The instant prompt holds back what `~/.zshrc` prints and shows it with the first real prompt. A
program that draws pictures straight to the terminal at startup, such as fastfetch, should run
without it: set `STARCHIP_INSTANT=0` before the instant prompt line in that case, for example

```zsh
[[ $TERM_PROGRAM == ghostty ]] && STARCHIP_INSTANT=0
[[ -r ${XDG_CACHE_HOME:-$HOME/.cache}/starchip/instant.zsh ]] && source ${XDG_CACHE_HOME:-$HOME/.cache}/starchip/instant.zsh
```

Put any line that runs `exec` (such as `exec tmux`) above the instant prompt line: the program it
starts would otherwise write into the held-back output. `zsh -ic 'command'` and `zsh -i script`
skip the instant prompt by themselves.

## Safety in downloaded projects

Entering a directory runs `git status` and version commands in the background. starchip turns off
`core.fsmonitor` (a command a repository's own config could name), does not run a Rust toolchain
that a project's `rust-toolchain.toml` points at with `path`, reads `.git` and `HEAD` only when
they are small regular files, and percent-encodes the directory it reports to the terminal.
