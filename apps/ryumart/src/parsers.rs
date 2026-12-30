use crate::backend;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Source {
    Repo,
    Aur,
}

#[derive(Clone, Debug)]
pub struct Pkg {
    pub name: String,
    pub version: String,
    pub desc: String,
    pub repo: String,
    #[allow(dead_code)]
    pub source: Source,
}

#[derive(Clone, Debug)]
pub struct Update {
    pub name: String,
    pub old_version: String,
    pub new_version: String,
    #[allow(dead_code)]
    pub source: Source,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Category {
    All,
    Browser,
    Editor,
    Terminal,
    Filemgr,
    Dev,
    Graphics,
    Media,
    Game,
    System,
    Utility,
    Network,
    Security,
    Desktop,
    Launcher,
    Shell,
}

pub const CATEGORIES: [Category; 16] = [
    Category::All,
    Category::Browser,
    Category::Editor,
    Category::Terminal,
    Category::Filemgr,
    Category::Dev,
    Category::Graphics,
    Category::Media,
    Category::Game,
    Category::System,
    Category::Utility,
    Category::Network,
    Category::Security,
    Category::Desktop,
    Category::Launcher,
    Category::Shell,
];

pub fn category_label(cat: Category) -> &'static str {
    match cat {
        Category::All => "Semua",
        Category::Browser => "Browser",
        Category::Editor => "Editor",
        Category::Terminal => "Terminal",
        Category::Filemgr => "File Mgr",
        Category::Dev => "Dev",
        Category::Graphics => "Grafis",
        Category::Media => "Media",
        Category::Game => "Game",
        Category::System => "Sistem",
        Category::Utility => "Utilitas",
        Category::Network => "Jaringan",
        Category::Security => "Keamanan",
        Category::Desktop => "DE/WM",
        Category::Launcher => "Launcher",
        Category::Shell => "Shell",
    }
}

struct WordSet {
    names: &'static [&'static str],
    descs: &'static [&'static str],
}

fn category_rules(cat: Category) -> WordSet {
    match cat {
        Category::All => WordSet { names: &[], descs: &[] },
        Category::Browser => WordSet {
            names: &[
                "browser", "firefox", "librewolf", "chromium", "chrome", "brave", "vivaldi",
                "opera", "epiphany", "falkon", "qutebrowser", "midori", "luakit", "nyxt",
                "waterfox", "floorp", "tor-browser", "mullvad-browser",
            ],
            descs: &["web browser"],
        },
        Category::Editor => WordSet {
            names: &[
                "vim", "gvim", "nvim", "neovim", "emacs", "helix", "kakoune", "kak", "nano",
                "micro", "zed", "code", "code-oss", "codium", "vscodium", "geany", "mousepad",
                "leafpad", "gedit", "kate", "kwrite", "pluma", "xed", "medit", "textadept", "joe",
                "jed", "mcedit", "codeblocks", "lapce", "lite-xl", "graviton", "notepadqq",
                "featherpad", "l3afpad", "sublime-text",
            ],
            descs: &[
                "text editor", "code editor", "source code editor", "programming editor",
                "markdown editor", "hex editor", "penyunting teks", "penyunting",
            ],
        },
        Category::Terminal => WordSet {
            names: &[
                "terminal", "foot", "alacritty", "kitty", "wezterm", "konsole", "xterm", "ghostty",
                "terminator", "terminology", "termite", "urxvt", "rxvt", "sakura", "qterminal",
                "lxterminal", "mate-terminal", "gnome-terminal", "kgx", "ptyxis", "contour",
                "blackbox-terminal", "cool-retro-term", "tilix", "guake", "yakuake", "tilda", "st",
                "wterm", "rio", "tabby", "tmux", "screen", "zellij",
            ],
            descs: &["terminal emulator", "terminal multiplexer"],
        },
        Category::Filemgr => WordSet {
            names: &[
                "nautilus", "dolphin", "thunar", "nemo", "caja", "pcmanfm", "pcmanfm-qt", "ranger",
                "yazi", "lf", "joshuto", "nnn", "vifm", "mc", "broot", "felix", "xplr", "hunter",
                "sfm", "clifm", "filemanager", "spacefm", "rox", "worker",
            ],
            descs: &[
                "file manager", "file-manager", "filemanager", "file browser",
            ],
        },
        Category::Dev => WordSet {
            names: &[
                "gcc", "clang", "llvm", "rustc", "cargo", "rustup", "rust-analyzer", "zig", "go",
                "golang", "nodejs", "npm", "yarn", "pnpm", "bun", "deno", "java", "jdk", "openjdk",
                "dotnet-sdk", "cmake", "make", "ninja", "meson", "autoconf", "automake", "libtool",
                "pkgconf", "pkg-config", "gdb", "lldb", "valgrind", "strace", "ltrace", "git",
                "git-lfs", "subversion", "mercurial", "code", "codium", "vscodium",
                "visual-studio-code", "jetbrains-toolbox", "intellij-idea-community-edition",
                "pycharm-community-edition", "android-studio", "eclipse", "arduino-ide",
                "arduino-cli", "platformio", "python", "python2", "python3", "python-pip", "pipx",
                "uv", "poetry", "virtualenv", "pyenv", "perl", "ruby", "rbenv", "nvm", "asdf",
                "mise", "docker", "podman", "buildah", "kubectl", "k9s", "terraform", "ansible",
            ],
            descs: &[
                "compiler", "debugger", "programming language", "build system", "build tool",
                "version control system", "integrated development environment",
                "development environment", "toolchain", "sdk", "code editor",
                "programming editor", "pemrograman",
            ],
        },
        Category::Graphics => WordSet {
            names: &[
                "gimp", "krita", "inkscape", "blender", "darktable", "rawtherapee", "digikam",
                "shotwell", "eog", "gwenview", "feh", "sxiv", "nsxiv", "imv", "nomacs", "gthumb",
                "ristretto", "viewnior", "imagemagick", "graphicsmagick", "scribus", "aseprite",
                "pixelorama", "pinta", "mypaint", "karbon", "flameshot", "grim", "slurp", "spectacle",
                "scrot", "maim", "satty", "swappy", "peek", "gpick", "kcolorchooser", "freecad",
                "openscad", "kicad", "librecad", "solvespace", "cura",
            ],
            descs: &[
                "image editor", "photo editor", "graphics editor", "vector graphics editor",
                "3d model", "3d modeling", "3d creation", "image viewer", "photo manager",
                "photo management", "image manipulation", "raster graphics", "screenshot",
                "color picker", "drawing program", "painting program", "diagram editor",
                "cad program", "3d printing",
            ],
        },
        Category::Media => WordSet {
            names: &[
                "vlc", "mpv", "mplayer", "smplayer", "celluloid", "totem", "parole", "haruna",
                "dragon", "rhythmbox", "spotify", "audacious", "clementine", "strawberry",
                "deadbeef", "elisa", "lollypop", "cmus", "ncmpcpp", "moc", "mpd", "mpc", "obs",
                "obs-studio", "kdenlive", "shotcut", "openshot", "pitivi", "olive", "handbrake",
                "avidemux", "losslesscut", "ffmpeg", "ffplay", "ffprobe", "sox", "lame", "flac",
                "opus-tools", "pavucontrol", "pulsemixer", "alsamixer", "helvum", "qpwgraph",
                "easyeffects", "yt-dlp", "youtube-dl", "kodi", "jellyfin", "beets", "audacity",
                "ardour", "lmms", "musescore", "rosegarden", "hydrogen",
            ],
            descs: &[
                "media player", "music player", "video player", "audio player", "video editor",
                "audio editor", "music player daemon", "media center", "media server",
                "screen recorder", "audio recorder", "video recorder", "music tagger",
                "audio editing", "video editing", "audio workstation", "streaming client",
                "podcast client", "internet radio", "music library manager",
            ],
        },
        Category::Game => WordSet {
            names: &[
                "steam", "lutris", "heroic-games-launcher", "bottles", "wine", "winetricks",
                "proton-ge-custom", "protonup-qt", "mangohud", "gamemode", "gamescope", "retroarch",
                "dolphin-emu", "pcsx2", "rpcs3", "duckstation", "ppsspp", "mgba", "mupen64plus",
                "mednafen", "flycast", "citra", "yuzu", "ryujinx", "cemu", "0ad", "supertux",
                "supertuxkart", "minetest", "luanti", "xonotic", "wesnoth", "teeworlds",
                "openarena", "urbanterror", "sauerbraten", "redeclipse", "assaultcube", "gzdoom",
                "crispy-doom", "prboom-plus", "devilutionx", "openttd", "openra", "cataclysm-dda",
                "dwarf-fortress", "nethack", "angband", "mindustry", "prismlauncher", "multimc",
                "minecraft-launcher",
            ],
            descs: &[
                "game", "video game", "game launcher", "game emulator", "console emulator",
                "arcade emulator", "retro game", "gaming platform",
            ],
        },
        Category::System => WordSet {
            names: &[
                "linux", "kernel", "grub", "systemd", "pacman", "paru", "mkinitcpio", "dracut",
                "efibootmgr", "os-prober", "btrfs-progs", "xfsprogs", "e2fsprogs", "ntfs-3g",
                "exfatprogs", "dosfstools", "lvm2", "mdadm", "cryptsetup", "htop", "btop", "nvtop",
                "neofetch", "fastfetch", "inxi", "lsof", "sysstat", "iotop", "powertop", "tlp",
                "thermald", "lm_sensors", "smartmontools", "hdparm", "dmidecode", "lshw",
                "pciutils", "usbutils", "fdisk", "gdisk", "parted", "testdisk", "reflector", "kmod",
                "amd-ucode", "intel-ucode",
            ],
            descs: &[
                "kernel", "firmware", "driver", "filesystem", "file system", "boot loader",
                "bootloader", "system monitor", "process viewer", "performance monitoring",
                "benchmark", "package manager", "init system", "power management",
                "system information", "hardware information", "disk partitioning", "microcode",
            ],
        },
        Category::Utility => WordSet {
            names: &[
                "zip", "unzip", "7zip", "p7zip", "unrar", "unar", "ark", "file-roller", "xarchiver",
                "peazip", "engrampa", "lxqt-archiver", "ncdu", "duf", "dust", "gdu", "baobab",
                "qdirstat", "gparted", "partitionmanager", "timeshift", "deja-dup", "borg",
                "borgbackup", "restic", "rsync", "copyq", "cliphist", "wl-clipboard", "greenclip",
                "clipman", "galculator", "qalculate-gtk", "qalculate-qt", "gnome-calculator",
                "kcalc", "speedcrunch", "bc", "qalc", "numbat", "fzf", "ripgrep", "fd", "bat",
                "eza", "zoxide", "tree", "file", "fdupes", "jdupes", "rmlint", "trash-cli",
            ],
            descs: &[
                "calculator", "archiver", "archive manager", "file archiver",
                "compression utility", "clipboard manager", "clipboard history", "backup tool",
                "backup program", "disk usage", "disk usage analyzer", "partition editor",
                "file search", "file finder", "fuzzy finder", "duplicate file",
            ],
        },
        Category::Network => WordSet {
            names: &[
                "curl", "wget", "aria2", "transmission", "transmission-gtk", "transmission-qt",
                "qbittorrent", "deluge", "rtorrent", "ssh", "openssh", "sshfs", "mosh", "nmap",
                "netcat", "ncat", "socat", "tcpdump", "wireshark", "wireshark-qt", "tshark",
                "iperf", "iperf3", "speedtest-cli", "networkmanager", "nmtui", "wpa_supplicant",
                "iwd", "dhcpcd", "wireguard-tools", "openvpn", "tailscale", "zerotier-one", "tor",
                "torsocks", "proxychains-ng", "sing-box", "xray", "v2ray", "syncthing", "lftp", "ftp",
                "filezilla", "remmina", "freerdp", "wget2", "bwm-ng",
            ],
            descs: &[
                "network manager", "vpn client", "vpn server", "torrent client",
                "download manager", "download utility", "network scanner", "packet capture",
                "network analyzer", "network monitor", "bandwidth monitor", "remote desktop",
                "file transfer", "http client", "ftp client", "ssh client", "web server",
                "dns server", "proxy server", "port scanner", "traffic monitor",
            ],
        },
        Category::Security => WordSet {
            names: &[
                "keepassxc", "keepass", "bitwarden", "bitwarden-cli", "1password",
                "1password-cli", "pass", "gopass", "password-store", "seahorse", "kleopatra",
                "gnupg", "gpg", "gpg2", "openssl", "age", "sops", "veracrypt", "firejail", "ufw",
                "gufw", "firewalld", "nftables", "iptables", "fail2ban", "clamav", "rkhunter",
                "chkrootkit", "lynis", "yubikey-manager", "ykman", "yubioath-desktop",
                "nitrokey-app", "opensnitch", "john", "hashcat", "aircrack-ng", "burpsuite",
                "zaproxy", "sqlmap", "nikto", "wpscan", "hydra", "bettercap", "ettercap",
                "mitmproxy",
            ],
            descs: &[
                "password manager", "password store", "password safe", "key manager",
                "encryption tool", "disk encryption", "firewall", "firewall management",
                "antivirus", "vulnerability scanner", "security scanner", "penetration testing",
                "rootkit", "password cracker", "two-factor authentication", "2fa",
            ],
        },
        Category::Desktop => WordSet {
            names: &[
                "sway", "hyprland", "niri", "river", "mangowm", "mangowc", "bspwm", "dwm", "i3",
                "i3-wm", "i3-gaps", "openbox", "fluxbox", "icewm", "awesome", "xmonad",
                "herbstluftwm", "qtile", "spectrwm", "jwm", "fvwm", "fvwm3", "windowmaker",
                "enlightenment", "labwc", "wayfire", "weston", "cage", "gamescope", "mutter", "kwin",
                "xfwm4", "xfwm", "marco", "metacity", "muffin", "gnome-shell", "plasmashell",
                "plasma-desktop", "plasma-workspace", "budgie-desktop", "cinnamon",
                "cinnamon-session", "mate-session", "lxqt-session", "lxde-common", "xfce4-session",
                "deepin-session-shell", "sddm", "gdm", "lightdm", "ly", "greetd", "regreet",
                "waybar", "polybar", "i3status", "i3blocks", "yambar", "sfwbar", "tint2", "lxpanel",
                "xfce4-panel", "gnome-panel",
            ],
            descs: &[
                "window manager", "desktop environment", "wayland compositor", "x11 compositor",
                "display manager", "login manager", "tiling compositor", "tiling window manager",
                "stacking window manager", "status bar",
            ],
        },
        Category::Launcher => WordSet {
            names: &[
                "rofi", "rofi-wayland", "wofi", "fuzzel", "dmenu", "bemenu", "albert", "ulauncher",
                "walker", "tofi", "kupfer", "synapse", "xfce4-appfinder", "gnome-do",
            ],
            descs: &[
                "application launcher", "application menu", "program launcher", "run launcher",
                "fuzzy launcher", "menu launcher",
            ],
        },
        Category::Shell => WordSet {
            names: &[
                "bash", "zsh", "fish", "dash", "ash", "nushell", "nu", "elvish", "xonsh", "oil",
                "osh", "mksh", "ksh", "tcsh", "csh", "yash", "ion", "ion-shell", "starship",
                "oh-my-posh", "powerlevel10k", "zsh-autosuggestions", "zsh-syntax-highlighting",
            ],
            descs: &[
                "command shell", "command-line shell", "command line shell", "shell interpreter",
                "unix shell", "shell for", "shell prompt", "terminal prompt",
                "prompt for any shell", "prompt for your shell",
            ],
        },
    }
}

pub fn to_lower_ascii(c: u8) -> u8 {
    if c.is_ascii_uppercase() {
        c + 32
    } else {
        c
    }
}

pub fn contains_ignore_case(haystack: &str, needle: &str) -> bool {
    let h = haystack.as_bytes();
    let n = needle.as_bytes();
    if n.is_empty() {
        return true;
    }
    if n.len() > h.len() {
        return false;
    }
    (0..=h.len() - n.len()).any(|i| {
        n.iter()
            .enumerate()
            .all(|(j, &b)| to_lower_ascii(h[i + j]) == to_lower_ascii(b))
    })
}

fn is_word_char(ch: u8) -> bool {
    ch.is_ascii_alphanumeric() || ch == b'_'
}

/// Case-insensitive substring match that respects word boundaries.
pub fn contains_word(haystack: &str, needle: &str) -> bool {
    let h = haystack.as_bytes();
    let n = needle.as_bytes();
    if n.is_empty() {
        return true;
    }
    if n.len() > h.len() {
        return false;
    }
    for i in 0..=h.len() - n.len() {
        if n.iter()
            .enumerate()
            .all(|(j, &b)| to_lower_ascii(h[i + j]) == to_lower_ascii(b))
        {
            let before_ok = i == 0 || !is_word_char(h[i - 1]);
            let after = i + n.len();
            let after_ok = after >= h.len() || !is_word_char(h[after]);
            if before_ok && after_ok {
                return true;
            }
        }
    }
    false
}

fn matches_words(haystack: &str, words: &[&str]) -> bool {
    words.iter().any(|w| contains_word(haystack, w))
}

fn is_allowlisted_app(name: &str) -> bool {
    const ALLOW: &[&str] = &[
        "librewolf", "librecad", "libresprite", "libtool", "kmod", "bemenu", "python-pip",
        "python-poetry", "python-virtualenv", "python-pytest",
    ];
    ALLOW.contains(&name) || name.starts_with("libreoffice")
}

fn desc_looks_like_library(desc: &str) -> bool {
    if !contains_word(desc, "library") && !contains_word(desc, "libraries") {
        return false;
    }
    // Aplikasi seperti music library manager (beets/calibre) bukan code library.
    if contains_word(desc, "library manager") || contains_word(desc, "library management") {
        return false;
    }
    true
}

pub fn is_library_like(pkg: &Pkg) -> bool {
    let name = pkg.name.as_str();
    if is_allowlisted_app(name) {
        return false;
    }
    const BAD_PREFIXES: &[&str] = &[
        "lib", "python-", "perl-", "haskell-", "ruby-", "nodejs-", "php-", "lua-", "ocaml-",
        "ghc-", "gst-plugin-", "cargo-",
    ];
    if BAD_PREFIXES.iter().any(|pre| name.starts_with(pre)) {
        return true;
    }
    const BAD_SUFFIXES: &[&str] = &[
        "-docs", "-doc", "-devel", "-dev", "-static", "-headers", "-debug", "-libs", "-examples",
        "-tests", "-extension", "-plugin", "-plugins",
    ];
    if BAD_SUFFIXES.iter().any(|suf| name.ends_with(suf)) {
        return true;
    }
    desc_looks_like_library(&pkg.desc)
}

pub fn category_matches(cat: Category, pkg: &Pkg) -> bool {
    if cat == Category::All {
        return true;
    }
    if is_library_like(pkg) {
        return false;
    }
    let rules = category_rules(cat);
    if matches_words(&pkg.name, rules.names) {
        return true;
    }
    matches_words(&pkg.desc, rules.descs)
}

pub fn matches_query(pkg: &Pkg, query: &str) -> bool {
    query.split_whitespace().all(|token| {
        contains_ignore_case(&pkg.name, token)
            || contains_ignore_case(&pkg.desc, token)
            || contains_ignore_case(&pkg.repo, token)
    })
}

pub fn is_official_repo(repo: &str) -> bool {
    const EXACT: &[&str] = &[
        "void",
        "xbps",
        "core",
        "extra",
        "multilib",
        "testing",
        "staging",
        "core-testing",
        "extra-testing",
        "multilib-testing",
        "kde-unstable",
        "gnome-unstable",
        "multilib-staging",
    ];
    EXACT.contains(&repo) || repo.ends_with("-testing")
}

fn trim_line(s: &str) -> &str {
    s.trim_matches(|c| c == ' ' || c == '\t' || c == '\r')
}

fn trim_ascii_ws(s: &str) -> &str {
    s.trim_matches(|c| c == ' ' || c == '\t' || c == '\r' || c == '\n')
}

fn strip_xbps_prefix(line: &str) -> &str {
    let t = line.trim();
    if let Some(r) = t.strip_prefix("ii ") {
        return r.trim();
    }
    if let Some(r) = t.strip_prefix("[*] ") {
        return r.trim();
    }
    if let Some(r) = t.strip_prefix("[-] ") {
        return r.trim();
    }
    t
}

fn split_xbps_spec(spec: &str) -> Option<(&str, &str)> {
    let (name, version) = spec.trim().rsplit_once('-')?;
    if name.is_empty() || version.is_empty() {
        return None;
    }
    Some((name, version))
}

fn parse_xbps_pkg_line(line: &str, source: Source) -> Option<Pkg> {
    let t = strip_xbps_prefix(line);
    if t.is_empty() {
        return None;
    }
    let mut it = t.splitn(2, char::is_whitespace);
    let spec = it.next()?;
    let desc = it.next().unwrap_or("").trim();
    let (name, version) = split_xbps_spec(spec)?;
    Some(Pkg {
        name: name.to_string(),
        version: version.to_string(),
        desc: desc.to_string(),
        repo: "void".to_string(),
        source,
    })
}

/// Parse `xbps-query -Rs` output (`[*] pkg-ver  desc` / `[-] ...`).
pub fn parse_xbps_search(text: &str, source: Source) -> Vec<Pkg> {
    text.lines()
        .filter_map(|line| parse_xbps_pkg_line(line, source))
        .collect()
}

/// Parse `xbps-query -l` output (`ii pkg-ver  desc`).
pub fn parse_xbps_installed(text: &str, source: Source) -> Vec<Pkg> {
    text.lines()
        .filter(|line| line.trim_start().starts_with("ii "))
        .filter_map(|line| parse_xbps_pkg_line(line, source))
        .collect()
}

/// Parse `xbps-install -un` output (`pkg-old -> new`, optional prefixes).
pub fn parse_xbps_updates(text: &str, source: Source) -> Vec<Update> {
    let mut out = Vec::new();
    for raw in text.lines() {
        let line = strip_xbps_prefix(raw);
        let Some((left, right)) = line.split_once(" -> ") else {
            continue;
        };
        let Some(spec) = left.split_whitespace().next() else {
            continue;
        };
        let Some((name, old_ver)) = split_xbps_spec(spec) else {
            continue;
        };
        let new_ver = right
            .split_whitespace()
            .next()
            .unwrap_or("")
            .trim_matches(|c| c == '[' || c == ']');
        if name.is_empty() || new_ver.is_empty() {
            continue;
        }
        out.push(Update {
            name: name.to_string(),
            old_version: old_ver.to_string(),
            new_version: new_ver.to_string(),
            source,
        });
    }
    out
}

/// Parse `pacman -Ss` / `paru -Ss` output.
pub fn parse_search(text: &str, source: Source) -> Vec<Pkg> {
    if backend::is_void() {
        return parse_xbps_search(text, source);
    }
    let mut out = Vec::new();
    let lines: Vec<&str> = text
        .split('\n')
        .map(|raw| raw.trim_end_matches('\r'))
        .collect();
    let mut i = 0usize;
    while i < lines.len() {
        let line = lines[i];
        if line.is_empty() {
            i += 1;
            continue;
        }
        let first = line.as_bytes()[0];
        if first == b' ' || first == b'\t' || first == b':' {
            i += 1;
            continue;
        }
        let Some(slash) = line.find('/') else {
            i += 1;
            continue;
        };
        let repo = trim_line(&line[..slash]);
        if repo.is_empty() || repo.contains(' ') {
            i += 1;
            continue;
        }
        let rest = trim_line(&line[slash + 1..]);
        let Some(sp) = rest.find(|c| c == ' ' || c == '\t') else {
            i += 1;
            continue;
        };
        let name = trim_line(&rest[..sp]);
        let after_name = trim_line(&rest[sp + 1..]);
        if name.is_empty() || after_name.is_empty() {
            i += 1;
            continue;
        }
        let ver_end = after_name.find(|c| c == ' ' || c == '\t').unwrap_or(after_name.len());
        let version = &after_name[..ver_end];
        let mut desc = "";
        if i + 1 < lines.len() {
            let next = lines[i + 1];
            if !next.is_empty() && (next.starts_with(' ') || next.starts_with('\t')) {
                desc = trim_line(next);
                i += 1;
            }
        }
        let src = if repo == "aur" { Source::Aur } else { source };
        out.push(Pkg {
            name: name.to_string(),
            version: version.to_string(),
            desc: desc.to_string(),
            repo: repo.to_string(),
            source: src,
        });
        i += 1;
    }
    out
}

/// Parse `pacman -Qn` / `paru -Qm` output: "name version".
pub fn parse_installed(text: &str, source: Source) -> Vec<Pkg> {
    if backend::is_void() {
        return parse_xbps_installed(text, source);
    }
    let mut out = Vec::new();
    for raw in text.split('\n') {
        let line = trim_line(raw);
        if line.is_empty() {
            continue;
        }
        let Some(sp) = line.find(|c| c == ' ' || c == '\t') else {
            continue;
        };
        let name = trim_line(&line[..sp]);
        let version = trim_line(&line[sp + 1..]);
        if name.is_empty() {
            continue;
        }
        out.push(Pkg {
            name: name.to_string(),
            version: version.to_string(),
            desc: String::new(),
            repo: if source == Source::Aur { "aur".into() } else { "local".into() },
            source,
        });
    }
    out
}

/// Parse `checkupdates` / `paru -Qua` lines: "name old -> new".
pub fn parse_updates(text: &str, source: Source) -> Vec<Update> {
    if backend::is_void() {
        return parse_xbps_updates(text, source);
    }
    let mut out = Vec::new();
    for raw in text.split('\n') {
        let line = trim_line(raw);
        if line.is_empty() {
            continue;
        }
        let Some(arrow) = line.find(" -> ") else {
            continue;
        };
        let left = trim_line(&line[..arrow]);
        let right = trim_ascii_ws(&line[arrow + 4..]);
        let Some(sp) = left.find(|c| c == ' ' || c == '\t') else {
            continue;
        };
        let name = trim_line(&left[..sp]);
        let old_ver = trim_line(&left[sp + 1..]);
        let new_end = right.find(|c| c == ' ' || c == '\t').unwrap_or(right.len());
        let new_ver = trim_line(&right[..new_end]);
        if name.is_empty() || new_ver.is_empty() {
            continue;
        }
        out.push(Update {
            name: name.to_string(),
            old_version: old_ver.to_string(),
            new_version: new_ver.to_string(),
            source,
        });
    }
    out
}

pub fn sort_pkgs(list: &mut [Pkg]) {
    list.sort_by(|a, b| a.name.cmp(&b.name));
}

pub fn sort_updates(list: &mut [Update]) {
    list.sort_by(|a, b| a.name.cmp(&b.name));
}

pub fn format_update_summary(repo_count: usize, aur_count: usize) -> String {
    if repo_count > 0 && aur_count > 0 {
        format!("{repo_count} repo resmi, {aur_count} AUR")
    } else if repo_count > 0 {
        format!("{repo_count} repo resmi")
    } else if aur_count > 0 {
        format!("{aur_count} AUR")
    } else {
        String::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_pacman_search_output() {
        let text = "extra/neovim 0.13.0-1\n    Fork of Vim aiming to improve user experience, plugins, and GUIs\ncore/linux 6.12.1-1 [installed]\n    The Linux kernel and modules\naur/neovim-nightly-bin 0.14.0+dev-1 [+63 ~0.37]\n    Fork of Vim (nightly build)\n";
        let rows = parse_search(text, Source::Repo);
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].name, "neovim");
        assert_eq!(rows[0].repo, "extra");
        assert_eq!(rows[0].version, "0.13.0-1");
        assert_eq!(
            rows[0].desc,
            "Fork of Vim aiming to improve user experience, plugins, and GUIs"
        );
        assert_eq!(rows[0].source, Source::Repo);
        assert_eq!(rows[2].version, "0.14.0+dev-1");
        assert_eq!(rows[2].source, Source::Aur);
    }

    #[test]
    fn parse_installed_and_updates() {
        let installed = parse_installed("neovim 0.13.0-1\nfoot 1.20.0-1\n", Source::Repo);
        assert_eq!(installed.len(), 2);
        assert_eq!(installed[0].version, "0.13.0-1");

        let updates = parse_updates(
            "imagemagick 7.1.2.38-1 -> 7.1.2.39-1\nlinux 6.12 -> 6.13\n",
            Source::Repo,
        );
        assert_eq!(updates.len(), 2);
        assert_eq!(updates[0].name, "imagemagick");
        assert_eq!(updates[0].new_version, "7.1.2.39-1");
        assert_eq!(updates[1].name, "linux");
    }

    #[test]
    fn parse_xbps_outputs() {
        let search = parse_xbps_search(
            "[*] firefox-132.0_1  Fast, Private & Safe Web Browser\n[-] neovim-0.10.2_1  Vim-fork focused on extensibility\n",
            Source::Repo,
        );
        assert_eq!(search.len(), 2);
        assert_eq!(search[0].name, "firefox");
        assert_eq!(search[0].version, "132.0_1");
        assert_eq!(search[0].repo, "void");
        assert_eq!(search[1].desc, "Vim-fork focused on extensibility");

        let installed = parse_xbps_installed(
            "ii foot-1.20.2_1  Wayland terminal emulator\nii python3-pip-24.0_1  Package installer\n",
            Source::Repo,
        );
        assert_eq!(installed.len(), 2);
        assert_eq!(installed[1].name, "python3-pip");
        assert_eq!(installed[1].version, "24.0_1");

        let updates = parse_xbps_updates("firefox-132.0_1 -> 133.0_1\n", Source::Repo);
        assert_eq!(updates.len(), 1);
        assert_eq!(updates[0].name, "firefox");
        assert_eq!(updates[0].old_version, "132.0_1");
        assert_eq!(updates[0].new_version, "133.0_1");
    }

    #[test]
    fn official_repo_filter() {
        assert!(is_official_repo("core"));
        assert!(is_official_repo("extra"));
        assert!(is_official_repo("multilib-testing"));
        assert!(!is_official_repo("aur"));
        assert!(!is_official_repo("chaotic-aur"));
    }

    fn pkg(name: &str, desc: &str) -> Pkg {
        Pkg {
            name: name.into(),
            version: "1.0".into(),
            desc: desc.into(),
            repo: "extra".into(),
            source: Source::Repo,
        }
    }

    #[test]
    fn category_and_query_matching() {
        let p = pkg("firefox", "Fast web browser");
        assert!(category_matches(Category::Browser, &p));
        assert!(category_matches(Category::All, &p));
        assert!(!category_matches(Category::Game, &p));
        assert!(matches_query(&p, "web fire"));
        assert!(!matches_query(&p, "web terminal"));

        let p = pkg("mango-backup", "Backup utility for launcher configs");
        assert!(!category_matches(Category::Desktop, &p));
    }

    #[test]
    fn category_matching_rejects_substring_false_positives() {
        let cases: &[(&str, &str, Category, bool)] = &[
            ("amd-ucode", "Microcode update image for AMD CPUs", Category::Editor, false),
            ("autoconf", "A GNU tool for automatically configuring source code", Category::Editor, false),
            ("icu", "International Components for Unicode library", Category::Editor, false),
            ("libedit", "Command line editor library providing generic line editing, history, and tokenization functions", Category::Editor, false),
            ("libgcrypt", "General purpose cryptographic library based on the code from GnuPG", Category::Editor, false),
            ("libidn2", "Free software implementation of IDNA2008, Punycode and TR46", Category::Editor, false),
            ("libmicrohttpd", "a small C library that is supposed to make it easy to run an HTTP server as part of another application.", Category::Editor, false),
            ("broadcom-wl-dkms", "Broadcom 802.11 Linux STA wireless driver", Category::Desktop, false),
            ("bwm-ng", "A small and simple console-based live bandwidth monitor", Category::Desktop, false),
            ("cantor", "KDE Frontend to Mathematical Software", Category::Desktop, false),
            ("capitaine-cursors", "An X-cursor theme inspired by macOS and based on KDE Breeze", Category::Desktop, false),
            ("ccid", "A generic USB Chip/Smart Card Interface Devices driver", Category::Desktop, false),
            ("hsa-amd-aqlprofile", "Architected Queuing Language Profiling Library", Category::Launcher, false),
            ("python-osprofiler", "OpenStack Profiler Library", Category::Launcher, false),
            ("hdparm", "A shell utility for manipulating Linux IDE drive/driver parameters", Category::Shell, false),
            ("python-colorama", "Python API for cross-platform colored terminal text.", Category::Terminal, false),
            ("davfs2", "File system driver that allows you to mount a WebDAV folder", Category::Browser, false),
            ("libretro-dolphin", "Nintendo GC/Wii core", Category::Filemgr, false),
            ("librewolf", "Community-maintained fork of Firefox, focused on privacy, security and freedom", Category::Browser, true),
            ("neovim", "Fork of Vim aiming to improve user experience, plugins, and GUIs", Category::Editor, true),
            ("bspwm", "Tiling window manager based on binary space partitioning", Category::Desktop, true),
            ("budgie-desktop", "A familiar, modern desktop environment", Category::Desktop, true),
            ("cage", "A kiosk compositor for Wayland", Category::Desktop, true),
            ("ccid", "A generic USB Chip/Smart Card Interface Devices driver", Category::System, true),
            ("amd-ucode", "Microcode update image for AMD CPUs", Category::System, true),
            ("bwm-ng", "A small and simple console-based live bandwidth monitor", Category::Network, true),
            ("kmod", "Linux kernel module management tools and library", Category::System, true),
            ("beets", "Flexible music library manager and tagger", Category::Media, true),
            ("rofi", "A window switcher, application launcher and dmenu replacement", Category::Launcher, true),
            ("firefox", "Fast, Private & Safe Web Browser", Category::Browser, true),
            ("lf", "Terminal file manager", Category::Filemgr, true),
        ];
        for &(name, desc, cat, want) in cases {
            let p = pkg(name, desc);
            assert_eq!(category_matches(cat, &p), want, "case {name} / {cat:?}");
        }
        assert!(!contains_word("bandwidth monitor", "width"));
        assert!(!contains_word("bandwidth monitor", "band"));
        assert!(contains_word("network bandwidth monitor", "bandwidth"));
        assert!(!contains_word("wireless driver", "river"));
    }

    #[test]
    fn update_summary_format() {
        assert_eq!(format_update_summary(3, 2), "3 repo resmi, 2 AUR");
        assert_eq!(format_update_summary(0, 0), "");
    }
}
