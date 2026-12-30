if status is-interactive
    # Abbr essensial — trigger 1 karakter, sesingkat mungkin
    abbr -a i 'paru -S'             # install (repo + AUR)
    abbr -a r 'paru -Rns'           # hapus
    abbr -a u 'paru'                # update sistem + AUR
    abbr -a s 'paru -Ss'            # cari paket (repo + AUR)
    abbr -a o 'paru -c'             # bersihkan orphan
    abbr -a c clear
    abbr -a l 'ls -la'
    abbr -a g git
    abbr -a m ryuper
    abbr -a pm ryudo
    abbr -a cm 'cmatrix -C yellow'
    abbr -a rf 'ryufetch'
    abbr -a f 'fetch'
    abbr -a oc opencode
    abbr -a rr ryuper
    abbr -a rc ryucat
    abbr -a rv ryuiv
    abbr -a rp mpv
    abbr -a db distrobox
end

# Terminal default
set -gx TERMINAL ryuway


# Added by Antigravity CLI installer
set -gx PATH "/home/topi/.local/bin" $PATH


# === Yazi wrapper: keluar dari yazi otomatis cd ke folder terakhir ===
function y
    set tmp (mktemp -t "yazi-cwd.XXXXXX")
    yazi $argv --cwd-file="$tmp"
    if set cwd (command cat -- "$tmp"); and [ -n "$cwd" ]; and [ "$cwd" != "$PWD" ]
        builtin cd -- "$cwd"
    end
    rm -f -- "$tmp"
end

# Warna prompt/sintaks (digenerate set-wallpaper dari palet wallpaper)
test -f ~/.config/fish/colors.fish; and source ~/.config/fish/colors.fish

# Default tema gelap untuk aplikasi GUI (GTK/Qt)
set -gx GTK_THEME Adwaita:dark
set -gx QT_QPA_PLATFORMTHEME gtk3
set -gx QT_STYLE_OVERRIDE Fusion
