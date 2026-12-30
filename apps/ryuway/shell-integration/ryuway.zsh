# RyuWay shell integration (zsh): OSC 7 cwd, OSC 133 prompt marks, dynamic title.
if [ -n "${ZSH_VERSION:-}" ]; then
    autoload -Uz add-zsh-hook

    __ryuway_osc7() {
        printf '\033]7;file://%s%s\033\\' "${HOST:-$(hostname 2>/dev/null || echo localhost)}" "$PWD"
    }

    __ryuway_precmd() {
        local st=$?
        printf '\033]133;D;%s\033\\' "$st"
        printf '\033]133;A\033\\'
        __ryuway_osc7
        printf '\033]2;%s@%s: %s\033\\' "${USER:-user}" "${HOST%%.*}" "$PWD"
    }

    __ryuway_preexec() {
        printf '\033]133;C\033\\'
    }

    add-zsh-hook precmd __ryuway_precmd
    add-zsh-hook preexec __ryuway_preexec
fi
