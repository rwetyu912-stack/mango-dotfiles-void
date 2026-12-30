# cliphist integration
if status is-interactive
    # wl-paste daemon
    if not pgrep -x wl-paste >/dev/null
        wl-paste --type text --watch cliphist store &
    end
    # keybind: SUPER+v -> cliphist list via fuzzel
    # (butuh bind di config mango/fish, lihat di bawah)
end
