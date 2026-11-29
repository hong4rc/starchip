#!/usr/bin/env bash
# End-to-end test of the zsh integration in a private tmux server: the prompt shows, the
# background render fills in git status, vi normal mode changes the prompt, used prompts shrink,
# the instant prompt draws while a slow ~/.zshrc loads, no starchip process is left behind,
# `zsh -ic` output is not held back, and typing is not blocked by a slow background render.
# usage: scripts/test-zsh.sh [path/to/starchip]
set -euo pipefail
cd "$(dirname "$0")/.."
BIN=$(cd "$(dirname "${1:-target/release/starchip}")" && pwd)/$(basename "${1:-target/release/starchip}")
[ -x "$BIN" ] || { echo "build first: cargo build --release" >&2; exit 2; }

WORK=$(mktemp -d)
SOCK="sc$$"
TMUX_BIN=$(command -v tmux)
cleanup() { "$TMUX_BIN" -L "$SOCK" kill-server 2>/dev/null || true; rm -rf "$WORK"; }
trap cleanup EXIT

mkdir -p "$WORK/bin" "$WORK/zdot" "$WORK/cache" "$WORK/config/starchip" "$WORK/repo"
# A wrapper, so a test can make the background render slow.
cat > "$WORK/bin/starchip" <<EOF
#!/bin/sh
case " \$* " in *" --full "*) [ -n "\$STARCHIP_TEST_SLOW" ] && sleep 3 ;; esac
exec "$BIN" "\$@"
EOF
chmod +x "$WORK/bin/starchip"
git -C "$WORK/repo" init -q -b main
git -C "$WORK/repo" -c user.email=t@t -c user.name=t commit -q --allow-empty -m init
echo x > "$WORK/repo/untracked.txt"

cat > "$WORK/config/starchip/config.toml" <<'EOF'
theme = "frappe-powerline"
EOF

cat > "$WORK/zdot/.zshrc" <<EOF
[[ -r \$XDG_CACHE_HOME/starchip/instant.zsh ]] && source \$XDG_CACHE_HOME/starchip/instant.zsh
export PATH="$WORK/bin:\$PATH"
[[ -n \$SLOW_RC ]] && sleep 1.5
bindkey -v
KEYTIMEOUT=1
eval "\$(starchip init zsh)"
EOF

run_tmux() { "$TMUX_BIN" -L "$SOCK" -f /dev/null "$@"; }
screen() { run_tmux capture-pane -p -t t; }
fail() { echo "FAIL: $*" >&2; echo "--- screen:" >&2; screen >&2; exit 1; }
wait_for() { # wait_for <pattern> <what>
  for _ in $(seq 1 60); do screen | grep -q -- "$1" && return 0; sleep 0.1; done
  fail "$2"
}

start_shell() { # start_shell <dir> [env...]
  local dir=$1; shift
  run_tmux kill-session -t t 2>/dev/null || true
  run_tmux new-session -d -s t -x 120 -y 30 -c "$dir" \
    env -i HOME="$HOME" TERM=xterm-256color PATH=/usr/bin:/bin:/usr/sbin:/sbin:/opt/homebrew/bin \
    skip_global_compinit=1 ZDOTDIR="$WORK/zdot" XDG_CACHE_HOME="$WORK/cache" XDG_CONFIG_HOME="$WORK/config" "$@" zsh -i
}

echo "1. the prompt shows"
start_shell "$WORK/repo"
wait_for "repo" "no prompt with the directory"

echo "2. the background render adds the git status"
wait_for "main ?" "git status (untracked ?) never appeared"

echo "3. vi normal mode shows its icon, insert mode hides it"
run_tmux send-keys -t t Escape
wait_for $'' "no vi normal mode icon"
run_tmux send-keys -t t i
for _ in $(seq 1 30); do screen | grep -q $'' || break; sleep 0.1; done
screen | grep -q $'' && fail "vi icon stayed after going back to insert mode"

echo "4. a used prompt shrinks to the prompt character"
run_tmux send-keys -t t "echo marker-one" Enter
wait_for "^❯ echo marker-one" "the used prompt did not shrink"

echo "5. exit status is passed on (prompt character turns red, not checked by color here)"
run_tmux send-keys -t t "false" Enter
wait_for "^❯ false" "second command missing"

echo "6. error output still reaches the terminal"
run_tmux send-keys -t t "echo to-stderr-marker >&2" Enter
wait_for "^to-stderr-marker" "stderr was lost (redirected by the integration)"

echo "7. no starchip process is left running"
sleep 0.5
left=$(pgrep -f "$BIN prompt" || true)
[ -z "$left" ] || fail "starchip processes still running: $left"

echo "8. the instant prompt draws while a slow ~/.zshrc loads"
ls "$WORK/cache/starchip/instant/" | grep -q repo || fail "no instant prompt was saved"
start_shell "$WORK/repo" SLOW_RC=1
sleep 0.4
screen | grep -q "repo" || fail "no instant prompt during the slow startup"
wait_for "main ?" "the real prompt did not replace the instant prompt"
lines=$(screen | grep -c "repo" || true)
[ "$lines" = 1 ] || fail "the instant prompt was left on screen ($lines prompt lines)"

echo "9. zsh -ic prints its output (the instant prompt does not hold it back)"
run_tmux send-keys -t t "zsh -ic 'echo from-c-marker'" Enter
wait_for "^from-c-marker" "zsh -ic output was swallowed"
sleep 0.3
if ls -A "$WORK/cache/starchip/instant/" | grep -q '^\.out\.'; then
  fail "held-back output files were left behind"
fi

echo "10. typing shows at once while the background render is slow"
start_shell "$WORK/repo" STARCHIP_TEST_SLOW=1
wait_for "repo" "no prompt with the slow render"
run_tmux send-keys -t t "echo typed-early"
sleep 0.6
screen | grep -q "typed-early" || fail "typing was blocked by the background render"

echo "all zsh tests passed"
