# RyuWay shell integration (fish): OSC 7 cwd, OSC 133 prompt marks, dynamic title.
if not set -q RYUWAY_SHELL_INTEGRATION
    set -gx RYUWAY_SHELL_INTEGRATION 1
end

function __ryuway_emit_prompt --on-event fish_prompt
    set -l host (hostname 2>/dev/null)
    test -n "$host"; or set host localhost
    set -l user "$USER"
    test -n "$user"; or set user (id -un 2>/dev/null)
    set -l short_host (string split -m1 . -- "$host")[1]
    set -l shown "$PWD"
    if set -q HOME; and test -n "$HOME"
        set shown (string replace -- "$HOME" "~" "$PWD")
    end
    printf '\e]7;file://%s%s\a' "$host" (string escape --style=url -- "$PWD")
    printf '\e]133;A\a'
    printf '\e]2;%s@%s: %s\a' "$user" "$short_host" "$shown"
end

function __ryuway_emit_preexec --on-event fish_preexec
    printf '\e]133;C\a'
end

function __ryuway_emit_postexec --on-event fish_postexec
    set -l st $status
    printf '\e]133;D;%s\a' "$st"
end
