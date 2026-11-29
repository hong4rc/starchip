# starchip zsh integration, printed by `starchip init zsh`.
# The prompt is drawn at once from fast facts (directory, branch, cached git status), then a
# background render (git status, versions) replaces it when it differs. Typing is never blocked.

zmodload zsh/datetime zsh/system 2>/dev/null
autoload -Uz add-zsh-hook add-zle-hook-widget
setopt prompt_subst prompt_percent

typeset -g __starchip_bin=${commands[starchip]:-'__STARCHIP_EXE__'}
typeset -gi __starchip_osc=__STARCHIP_OSC__ __starchip_transient_on=__STARCHIP_TRANSIENT__
typeset -gi __starchip_seq=0 __starchip_fd=-1 __starchip_pid=0 __starchip_status=0
typeset -g __starchip_start='' __starchip_last='' __starchip_keymap=main
typeset -g __starchip_ins='%~ %# ' __starchip_cmd='%~ %# ' __starchip_transient='%# '
typeset -g __starchip_left='%~ %# ' __starchip_rprompt=''
typeset -ga __starchip_args=()

# The prompt reads variables, so text inside them (a branch called `$(x)`) is never run.
PROMPT='${__starchip_left}'
RPROMPT='${__starchip_rprompt}'

__starchip_select() {
  if [[ $__starchip_keymap == vicmd ]]; then
    __starchip_left=$__starchip_cmd
  else
    __starchip_left=$__starchip_ins
  fi
}

__starchip_apply() {
  [[ -n $1 ]] || return 1
  local -a f
  f=("${(@ps:\x1f:)1}")
  (( ${#f} >= 4 )) || return 1
  __starchip_ins=$f[1] __starchip_cmd=$f[2] __starchip_rprompt=$f[3] __starchip_transient=$f[4]
  __starchip_select
}

# Stops listening to the background render. With `kill`, also stops it and the git or version
# commands it started (it leads its own process group); without, it finishes and fills the cache.
__starchip_async_stop() {
  (( __starchip_fd >= 0 )) || return 0
  zle -F $__starchip_fd 2>/dev/null
  exec {__starchip_fd}<&-
  __starchip_fd=-1
  if [[ $1 == kill ]] && (( __starchip_pid > 0 )); then
    kill -TERM -- -$__starchip_pid $__starchip_pid 2>/dev/null
  fi
  __starchip_pid=0
}

__starchip_async_done() {
  local fd=$1 data
  IFS= read -r -d $'\x1e' -u $fd data
  zle -F $fd 2>/dev/null
  exec {fd}<&-
  (( fd == __starchip_fd )) && __starchip_fd=-1 __starchip_pid=0
  [[ ${data%%$'\x1f'*} == $__starchip_seq ]] || return 0
  data=${data#*$'\x1f'}
  [[ -n $data && $data != $__starchip_last ]] || return 0
  __starchip_last=$data
  __starchip_apply "$data" || return 0
  zle reset-prompt
  zle -R
}
zle -N __starchip_async_done

# The render writes its whole result in one go, so the fd turns readable only when it is done
# and reading it never blocks typing.
__starchip_async_start() {
  __starchip_async_stop kill
  (( ++__starchip_seq ))
  exec {__starchip_fd}< <(exec "$__starchip_bin" prompt --full --seq=$__starchip_seq "${__starchip_args[@]}" 2>/dev/null)
  __starchip_pid=${sysparams[procsubstpid]:-0}
  zle -F -w $__starchip_fd __starchip_async_done
}

__starchip_preexec() {
  __starchip_start=$EPOCHREALTIME
  __starchip_async_stop
  (( __starchip_osc )) && print -rn -- $'\e]133;C\a'
}

__starchip_precmd() {
  local st=$?
  # The instant prompt's own hook runs first; this covers a ~/.zshrc that replaced precmd_functions.
  (( $+functions[__starchip_instant_finish] )) && __starchip_instant_finish
  __starchip_status=$st
  __starchip_args=(--status=$st --jobs=${(%):-%j})
  if [[ -n $__starchip_start ]]; then
    local -i ms
    (( ms = (EPOCHREALTIME - __starchip_start) * 1000 ))
    __starchip_args+=(--duration=$ms)
    __starchip_start=''
  fi
  # The directory report (OSC 7) is part of the prompt itself, percent-encoded by starchip.
  (( __starchip_osc )) && print -rn -- $'\e]133;D;'"$st"$'\a'
  __starchip_keymap=main
  local out
  out="$("$__starchip_bin" prompt "${__starchip_args[@]}" 2>/dev/null)"
  __starchip_apply "$out" && __starchip_last=$out
  __starchip_async_start
  return $st
}

__starchip_keymap_select() {
  __starchip_keymap=$KEYMAP
  local old=$__starchip_left
  __starchip_select
  [[ $old == $__starchip_left ]] || { zle reset-prompt; zle -R }
}

__starchip_line_init() {
  __starchip_keymap=$KEYMAP
  local old=$__starchip_left
  __starchip_select
  [[ $old == $__starchip_left ]] || zle reset-prompt
}

__starchip_line_finish() {
  (( __starchip_transient_on )) || return 0
  __starchip_left=$__starchip_transient __starchip_rprompt=''
  zle reset-prompt
}

add-zsh-hook precmd __starchip_precmd
add-zsh-hook preexec __starchip_preexec
add-zle-hook-widget keymap-select __starchip_keymap_select
add-zle-hook-widget line-init __starchip_line_init
add-zle-hook-widget line-finish __starchip_line_finish
