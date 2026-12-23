# DDayOS shell: a short prompt, useful defaults, and one line of help. Read from ~/.bashrc
case $- in *i*) ;; *) return;; esac
HISTCONTROL=ignoreboth HISTSIZE=5000; shopt -s checkwinsize autocd cdspell globstar 2>/dev/null
alias ls='ls --color=auto' ll='ls -lh' la='ls -lhA' grep='grep --color=auto' bat=batcat fd=fdfind df='df -h' free='free -h' ..='cd ..'
alias rm='rm -I' cp='cp -i' mv='mv -i'; export EDITOR=nano LESS=-R BAT_THEME=ansi
[ -r /usr/share/doc/fzf/examples/key-bindings.bash ] && . /usr/share/doc/fzf/examples/key-bindings.bash
_dday_ps() { local e=$?; [ $e = 0 ] && e= || e="\[\e[31m\]$e "; PS1="\n$e\[\e[1;32m\]\w\[\e[0m\]$(git branch --show-current 2>/dev/null | sed 's/^/ \\[\\e[2m\\]/; s/$/\\[\\e[0m\\]/')\n\[\e[1;32m\]D▸\[\e[0m\] "; }
PROMPT_COMMAND=_dday_ps
_dday() { local c=${COMP_WORDS[COMP_CWORD]}; case $COMP_CWORD:${COMP_WORDS[1]} in 1:*) COMPREPLY=($(compgen -W "start guides card run docs tools disks save help" -- "$c"));; 2:run) COMPREPLY=($(compgen -f -- "$c"));; 2:docs) COMPREPLY=($(compgen -W "$(grep -v '^#' /usr/share/ddayos/runtimes.txt | cut -d'|' -f3)" -- "$c"));; 2:card) COMPREPLY=($(compgen -W "water $(ls /media/ddayos/docs/cards 2>/dev/null | sed -n 's/^card-\(.*\)\.txt/\1/p')" -- "$c"));; esac; }
complete -F _dday dday
[ -n "$DDAY_QUIET" ] || printf '\e[1;32mDDayOS\e[0m  Type \e[1mdday\e[0m to see what this terminal can do. Files here vanish when you switch off, except in \e[1m/media/ddayos/my-files\e[0m.\n'
