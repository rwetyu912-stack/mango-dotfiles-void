# bash completion for ryufetch

_ryufetch_modules() {
    ryufetch --list-modules 2>/dev/null \
        | sed -n 's/^[0-9][0-9]*)  *\([^ ]*\) *:.*/\1/p' \
        | tr '[:upper:]' '[:lower:]'
    printf '%s\n' custom
    seq 0 9 | sed 's/^/custom/'
}

_ryufetch_logos() {
    ryufetch --list-logos 2>/dev/null \
        | grep -o '"[^"]*"' \
        | tr -d '"'
    printf '%s\n' auto none
}

_ryufetch_colors() {
    printf '%s\n' black red green yellow blue magenta cyan white \
        gray bright_black bright_red bright_green bright_yellow \
        bright_blue bright_magenta bright_cyan bright_white
}

_ryufetch() {
    local cur prev words cword
    _init_completion 2>/dev/null || {
        cur="${COMP_WORDS[COMP_CWORD]}"
        prev="${COMP_WORDS[COMP_CWORD-1]}"
    }

    local opts="--help --version --version-raw --list-config-paths --list-modules --list-logos --print-logos --print-structure --json --config --gen-config --check --doctor --logo --no-logo --file --logo-width --logo-height --logo-protocol --logo-padding --logo-padding-left --logo-padding-right --logo-padding-top --logo-padding-bottom --structure --separator --key-type --key-width --pipe --accent --key-color --value-color --title-color --separator-color --logo-color -h -v -j -c -s -l"

    case "$prev" in
        -c|--config)
            COMPREPLY=( $(compgen -W "none" -- "$cur") $(compgen -f -- "$cur") )
            return 0
            ;;
        -l|--logo)
            COMPREPLY=( $(compgen -W "$(_ryufetch_logos)" -- "$cur") $(compgen -f -- "$cur") )
            return 0
            ;;
        --file)
            COMPREPLY=( $(compgen -f -- "$cur") )
            return 0
            ;;
        -s|--structure)
            local mods prefix=""
            mods="$(_ryufetch_modules)"
            if [[ "$cur" == *:* ]]; then
                prefix="${cur%:*}:"
                cur="${cur##*:}"
            fi
            COMPREPLY=( $(compgen -P "$prefix" -W "$mods" -- "$cur") )
            return 0
            ;;
        --key-type)
            COMPREPLY=( $(compgen -W "string icon both" -- "$cur") )
            return 0
            ;;
        --logo-protocol)
            COMPREPLY=( $(compgen -W "auto kitty off" -- "$cur") )
            return 0
            ;;
        --accent|--key-color|--value-color|--title-color|--separator-color|--logo-color)
            COMPREPLY=( $(compgen -W "$(_ryufetch_colors)" -- "$cur") )
            return 0
            ;;
        --separator|--logo-width|--logo-height|--logo-padding|--logo-padding-left|--logo-padding-right|--logo-padding-top|--logo-padding-bottom|--key-width)
            COMPREPLY=()
            return 0
            ;;
    esac

    if [[ "$cur" == --*=* ]]; then
        local name="${cur%%=*}" val="${cur#*=}"
        case "$name" in
            --key-type)
                COMPREPLY=( $(compgen -W "string icon both" -P "$name=" -- "$val") )
                return 0
                ;;
            --logo-protocol)
                COMPREPLY=( $(compgen -W "auto kitty off" -P "$name=" -- "$val") )
                return 0
                ;;
            --accent|--key-color|--value-color|--title-color|--separator-color|--logo-color)
                COMPREPLY=( $(compgen -W "$(_ryufetch_colors)" -P "$name=" -- "$val") )
                return 0
                ;;
            --logo)
                COMPREPLY=( $(compgen -W "$(_ryufetch_logos)" -P "$name=" -- "$val") )
                return 0
                ;;
            --structure)
                COMPREPLY=( $(compgen -W "$(_ryufetch_modules)" -P "$name=" -- "$val") )
                return 0
                ;;
            --json|--pipe)
                COMPREPLY=( $(compgen -W "true false" -P "$name=" -- "$val") )
                return 0
                ;;
        esac
    fi

    if [[ "$cur" == -* ]]; then
        COMPREPLY=( $(compgen -W "$opts" -- "$cur") )
        return 0
    fi

    COMPREPLY=( $(compgen -f -- "$cur") )
}

complete -F _ryufetch ryufetch
