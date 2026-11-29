# starchip

A prompt for zsh, written in Rust. It shows at once and never makes you wait for git: the
directory and branch draw in about 2 ms, and the git status and tool versions fill in a moment
later from a background process. A theme is a short file, and your own config only lists what
you change.

```
 you  …/project/starchip   main $!?⇡   v1.91.1  ♥ 00:42
```

- **Fast and never blocking.** The first draw reads files only (2.2 ms against 19.8 ms for
  starship in the same repository). `git status` and `node --version` run in the background and
  the prompt updates only if something changed. Versions are cached by the tool's path and the
  project's version files (`.tool-versions`, `.python-version`, `.nvmrc` and so on), so switching
  versions with mise, nvm or pyenv shows up on the next prompt.
- **Easy to theme.** Colors are named once in `[colors]`; the prompt is a list of blocks
  (`left = ["user", "directory", "git", "time"]`); separator colors are worked out for you, so an
  empty block never leaves a stray piece of color.
- **15 built-in themes**, from minimal to neon, and five separator styles: powerline, arrow,
  rounded capsules, slanted and plain.
- **Nerd Font, Unicode or ASCII icons**, switched with one line.
- **Instant prompt**: the prompt shows while `~/.zshrc` is still loading.
- **Transient prompt**: used prompts shrink to `❯`, so scrollback stays readable.
- **vi mode**: an icon shows in normal mode.
- **Shell integration**: OSC 133 prompt marks and OSC 7 directory reports, for terminal
  multiplexers such as arcade and for terminals that jump between prompts.

## Install

```sh
brew tap hong4rc/tap
brew trust --tap hong4rc/tap
brew install hong4rc/tap/starchip
```

Or from source: `cargo install --git https://github.com/hong4rc/starchip`.

Then add this line at the **end** of `~/.zshrc`:

```zsh
eval "$(starchip init zsh)"
```

For the instant prompt, also add this line at the **top** of `~/.zshrc` (it does nothing until
the first shell has started with starchip). A line that runs `exec` (such as `exec tmux`) must
come before it:

```zsh
[[ -r ${XDG_CACHE_HOME:-$HOME/.cache}/starchip/instant.zsh ]] && source ${XDG_CACHE_HOME:-$HOME/.cache}/starchip/instant.zsh
```

Icons need a [Nerd Font](https://www.nerdfonts.com/) in your terminal; without one, set
`icons = "unicode"` or use the `plain` or `retro` theme.

## Choose a theme

```sh
starchip themes                     # every theme with a preview
starchip preview --theme pastel     # one theme
starchip preview --style slanted    # your config with another style
starchip config init --theme neon   # write ~/.config/starchip/config.toml
```

| Theme | Look |
|---|---|
| `frappe-powerline` (default) | Catppuccin Frappe powerline, one line |
| `modern` | the same colors, two lines, exit status and duration on the right |
| `minimal` | no backgrounds, colored words only |
| `neon`, `sunset` | loud colors: neon with slanted edges, sunset as a warm gradient |
| `pastel` | soft colors in rounded capsules |
| `mono` | shades of gray |
| `retro`, `plain` | no Nerd Font needed |
| `catppuccin-mocha`, `catppuccin-macchiato`, `catppuccin-latte`, `tokyo-night`, `gruvbox`, `nord` | the well-known palettes |

## Configure

A whole config can be three lines:

```toml
theme = "tokyo-night"
style = "rounded"
right = ["status", "duration"]
```

Everything else is optional. See [docs/config.md](docs/config.md) for every block, segment and
option, and run `starchip config check` after an edit: it points at the line and suggests the
name you probably meant.

## Commands

| Command | What it does |
|---|---|
| `starchip init zsh` | the shell integration (in `~/.zshrc`) |
| `starchip themes` | list themes with previews |
| `starchip preview` | show your prompt with sample data |
| `starchip config init` / `check` / `path` | create, check or locate the config |
| `starchip timings` | how long each segment takes here |
| `starchip glyphs` | every icon, to check your font |

To switch it off for one shell, start it with `STARCHIP_INSTANT=0` (instant prompt only), or
remove the `eval` line.

## Shells

zsh only for now; bash and fish are planned.

## License

MIT
