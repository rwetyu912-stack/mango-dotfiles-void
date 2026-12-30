# RyuWay shell integration (bash): OSC 7 cwd, OSC 133 prompt marks, dynamic title.
if [ -n "${BASH_VERSION:-}" ]; then
    __ryuway_osc7() {
        printf '\033]7;file://%s%s\007' "${HOSTNAME:-localhost}" "$PWD"
    }

    __ryuway_precmd() {
        local st=$?
        printf '\033]133;D;%s\007' "$st"
        printf '\033]133;A\007'
        __ryuway_osc7
        printf '\033]2;%s@%s: %s\007' "${USER:-user}" "${HOSTNAME%%.*}" "$PWD"
    }

    __ryuway_preexec() {
        printf '\033]133;C\007'
    }

    case ";${PROMPT_COMMAND:-};" in
        *";__ryuway_precmd;"*) ;;
        *) PROMPT_COMMAND="__ryuway_precmd${PROMPT_COMMAND:+;$PROMPT_COMMAND}" ;;
    esac
    case "${PS1:-}" in
        *"133;B"*) ;;
        *) PS1='\[\033]133;B\007\]'"${PS1:-}" ;;
    esac
    case "${PS0:-}" in
        *"133;C"*) ;;
        *) PS0='\[\033]133;C\007\]'"${PS0:-}" ;;
    esac
fi
