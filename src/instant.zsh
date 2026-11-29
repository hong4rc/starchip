# starchip instant prompt, written by `starchip init zsh`. Source it at the very top of ~/.zshrc:
#   [[ -r ${XDG_CACHE_HOME:-$HOME/.cache}/starchip/instant.zsh ]] && source ${XDG_CACHE_HOME:-$HOME/.cache}/starchip/instant.zsh
# It prints the prompt saved for this directory at once, holds back anything the rest of
# ~/.zshrc prints, and puts both in place at the first real prompt. Set STARCHIP_INSTANT=0
# before it to skip it (for example when a banner such as fastfetch draws at startup).
# A line that runs `exec` (for example `exec tmux`) must come before this one: the program it
# starts would otherwise write into the held-back output.
() {
  emulate -L zsh -o no_prompt_subst
  # Only a shell that will draw a prompt: not `zsh -ic 'cmd'` or `zsh -i script`.
  [[ -o interactive && -z $ZSH_EXECUTION_STRING && -z $ZSH_SCRIPT && -t 0 && -t 1 && -t 2 ]] || return 0
  [[ ${STARCHIP_INSTANT:-1} == 1 && $TERM != dumb && -z $__starchip_instant_out ]] || return 0
  local dir=${XDG_CACHE_HOME:-$HOME/.cache}/starchip/instant
  local file=$dir/${${PWD//\%/%%}//\//%}
  [[ -r $file ]] || return 0
  local p="$(<$file)"
  [[ -n $p ]] || return 0
  print -rnP -- $p
  typeset -gi __starchip_instant_lines=${#${p//[^$'\n']/}}
  typeset -g __starchip_instant_out=$dir/.out.$$
  typeset -gi __starchip_instant_fd1 __starchip_instant_fd2
  exec {__starchip_instant_fd1}>&1 {__starchip_instant_fd2}>&2 1>|$__starchip_instant_out 2>&1

  __starchip_instant_finish() {
    local st=$?
    precmd_functions=(${precmd_functions:#__starchip_instant_finish})
    exec 1>&$__starchip_instant_fd1 2>&$__starchip_instant_fd2
    exec {__starchip_instant_fd1}>&- {__starchip_instant_fd2}>&-
    # Back to where the instant prompt started; the real prompt is drawn there.
    print -n '\r'
    (( __starchip_instant_lines > 0 )) && print -n "\e[${__starchip_instant_lines}A"
    print -n '\e[J'
    if [[ -s $__starchip_instant_out ]]; then
      print -r -- "$(<$__starchip_instant_out)"
    fi
    zmodload -F zsh/files b:zf_rm 2>/dev/null && zf_rm -f -- $__starchip_instant_out
    unset __starchip_instant_out __starchip_instant_lines __starchip_instant_fd1 __starchip_instant_fd2
    unfunction __starchip_instant_finish
    return $st
  }
  precmd_functions=(__starchip_instant_finish $precmd_functions)

  # A shell that exits before its first prompt (`exit` in ~/.zshrc) gives its output back too.
  __starchip_instant_exit() {
    (( $+functions[__starchip_instant_finish] )) && __starchip_instant_finish
  }
  zshexit_functions+=(__starchip_instant_exit)
}
