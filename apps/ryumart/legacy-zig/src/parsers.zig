const std = @import("std");
const Allocator = std.mem.Allocator;
const ArrayList = std.ArrayList;

pub const Source = enum { repo, aur };

pub const Pkg = struct {
    name: []u8,
    version: []u8,
    desc: []u8,
    repo: []u8,
    source: Source,
};

pub const Update = struct {
    name: []u8,
    old_version: []u8,
    new_version: []u8,
    source: Source,
};

pub const Category = enum {
    all,
    browser,
    editor,
    terminal,
    filemgr,
    dev,
    graphics,
    media,
    game,
    system,
    utility,
    network,
    security,
    desktop,
    launcher,
    shell,
};

pub const categories = [_]Category{
    .all,
    .browser,
    .editor,
    .terminal,
    .filemgr,
    .dev,
    .graphics,
    .media,
    .game,
    .system,
    .utility,
    .network,
    .security,
    .desktop,
    .launcher,
    .shell,
};

pub fn categoryLabel(cat: Category) []const u8 {
    return switch (cat) {
        .all => "Semua",
        .browser => "Browser",
        .editor => "Editor",
        .terminal => "Terminal",
        .filemgr => "File Mgr",
        .dev => "Dev",
        .graphics => "Grafis",
        .media => "Media",
        .game => "Game",
        .system => "Sistem",
        .utility => "Utilitas",
        .network => "Jaringan",
        .security => "Keamanan",
        .desktop => "DE/WM",
        .launcher => "Launcher",
        .shell => "Shell",
    };
}

const WordSet = struct {
    names: []const []const u8 = &.{},
    descs: []const []const u8 = &.{},
};

fn categoryRules(cat: Category) WordSet {
    return switch (cat) {
        .all => .{},
        .browser => .{
            .names = &.{ "browser", "firefox", "librewolf", "chromium", "chrome", "brave", "vivaldi", "opera", "epiphany", "falkon", "qutebrowser", "midori", "luakit", "nyxt", "waterfox", "floorp", "tor-browser", "mullvad-browser" },
            .descs = &.{"web browser"},
        },
        .editor => .{
            .names = &.{ "vim", "gvim", "nvim", "neovim", "emacs", "helix", "kakoune", "kak", "nano", "micro", "zed", "code", "code-oss", "codium", "vscodium", "geany", "mousepad", "leafpad", "gedit", "kate", "kwrite", "pluma", "xed", "medit", "textadept", "joe", "jed", "mcedit", "codeblocks", "lapce", "lite-xl", "graviton", "notepadqq", "featherpad", "l3afpad", "sublime-text" },
            .descs = &.{ "text editor", "code editor", "source code editor", "programming editor", "markdown editor", "hex editor", "penyunting teks", "penyunting" },
        },
        .terminal => .{
            .names = &.{ "terminal", "foot", "alacritty", "kitty", "wezterm", "konsole", "xterm", "ghostty", "terminator", "terminology", "termite", "urxvt", "rxvt", "sakura", "qterminal", "lxterminal", "mate-terminal", "gnome-terminal", "kgx", "ptyxis", "contour", "blackbox-terminal", "cool-retro-term", "tilix", "guake", "yakuake", "tilda", "st", "wterm", "rio", "tabby", "tmux", "screen", "zellij" },
            .descs = &.{ "terminal emulator", "terminal multiplexer" },
        },
        .filemgr => .{
            .names = &.{ "nautilus", "dolphin", "thunar", "nemo", "caja", "pcmanfm", "pcmanfm-qt", "ranger", "yazi", "lf", "joshuto", "nnn", "vifm", "mc", "broot", "felix", "xplr", "hunter", "sfm", "clifm", "filemanager", "spacefm", "rox", "worker" },
            .descs = &.{ "file manager", "file-manager", "filemanager", "file browser" },
        },
        .dev => .{
            .names = &.{ "gcc", "clang", "llvm", "rustc", "cargo", "rustup", "rust-analyzer", "zig", "go", "golang", "nodejs", "npm", "yarn", "pnpm", "bun", "deno", "java", "jdk", "openjdk", "dotnet-sdk", "cmake", "make", "ninja", "meson", "autoconf", "automake", "libtool", "pkgconf", "pkg-config", "gdb", "lldb", "valgrind", "strace", "ltrace", "git", "git-lfs", "subversion", "mercurial", "code", "codium", "vscodium", "visual-studio-code", "jetbrains-toolbox", "intellij-idea-community-edition", "pycharm-community-edition", "android-studio", "eclipse", "arduino-ide", "arduino-cli", "platformio", "python", "python2", "python3", "python-pip", "pipx", "uv", "poetry", "virtualenv", "pyenv", "perl", "ruby", "rbenv", "nvm", "asdf", "mise", "docker", "podman", "buildah", "kubectl", "k9s", "terraform", "ansible" },
            .descs = &.{ "compiler", "debugger", "programming language", "build system", "build tool", "version control system", "integrated development environment", "development environment", "toolchain", "sdk", "code editor", "programming editor", "pemrograman" },
        },
        .graphics => .{
            .names = &.{ "gimp", "krita", "inkscape", "blender", "darktable", "rawtherapee", "digikam", "shotwell", "eog", "gwenview", "feh", "sxiv", "nsxiv", "imv", "nomacs", "gthumb", "ristretto", "viewnior", "imagemagick", "graphicsmagick", "scribus", "aseprite", "pixelorama", "pinta", "mypaint", "karbon", "flameshot", "grim", "slurp", "spectacle", "scrot", "maim", "satty", "swappy", "peek", "gpick", "kcolorchooser", "freecad", "openscad", "kicad", "librecad", "solvespace", "cura" },
            .descs = &.{ "image editor", "photo editor", "graphics editor", "vector graphics editor", "3d model", "3d modeling", "3d creation", "image viewer", "photo manager", "photo management", "image manipulation", "raster graphics", "screenshot", "color picker", "drawing program", "painting program", "diagram editor", "cad program", "3d printing" },
        },
        .media => .{
            .names = &.{ "vlc", "mpv", "mplayer", "smplayer", "celluloid", "totem", "parole", "haruna", "dragon", "rhythmbox", "spotify", "audacious", "clementine", "strawberry", "deadbeef", "elisa", "lollypop", "cmus", "ncmpcpp", "moc", "mpd", "mpc", "obs", "obs-studio", "kdenlive", "shotcut", "openshot", "pitivi", "olive", "handbrake", "avidemux", "losslesscut", "ffmpeg", "ffplay", "ffprobe", "sox", "lame", "flac", "opus-tools", "pavucontrol", "pulsemixer", "alsamixer", "helvum", "qpwgraph", "easyeffects", "yt-dlp", "youtube-dl", "kodi", "jellyfin", "beets", "audacity", "ardour", "lmms", "musescore", "rosegarden", "hydrogen" },
            .descs = &.{ "media player", "music player", "video player", "audio player", "video editor", "audio editor", "music player daemon", "media center", "media server", "screen recorder", "audio recorder", "video recorder", "music tagger", "audio editing", "video editing", "audio workstation", "streaming client", "podcast client", "internet radio", "music library manager" },
        },
        .game => .{
            .names = &.{ "steam", "lutris", "heroic-games-launcher", "bottles", "wine", "winetricks", "proton-ge-custom", "protonup-qt", "mangohud", "gamemode", "gamescope", "retroarch", "dolphin-emu", "pcsx2", "rpcs3", "duckstation", "ppsspp", "mgba", "mupen64plus", "mednafen", "flycast", "citra", "yuzu", "ryujinx", "cemu", "0ad", "supertux", "supertuxkart", "minetest", "luanti", "xonotic", "wesnoth", "teeworlds", "openarena", "urbanterror", "sauerbraten", "redeclipse", "assaultcube", "gzdoom", "crispy-doom", "prboom-plus", "devilutionx", "openttd", "openra", "cataclysm-dda", "dwarf-fortress", "nethack", "angband", "mindustry", "prismlauncher", "multimc", "minecraft-launcher" },
            .descs = &.{ "game", "video game", "game launcher", "game emulator", "console emulator", "arcade emulator", "retro game", "gaming platform" },
        },
        .system => .{
            .names = &.{ "linux", "kernel", "grub", "systemd", "pacman", "paru", "mkinitcpio", "dracut", "efibootmgr", "os-prober", "btrfs-progs", "xfsprogs", "e2fsprogs", "ntfs-3g", "exfatprogs", "dosfstools", "lvm2", "mdadm", "cryptsetup", "htop", "btop", "nvtop", "neofetch", "fastfetch", "inxi", "lsof", "sysstat", "iotop", "powertop", "tlp", "thermald", "lm_sensors", "smartmontools", "hdparm", "dmidecode", "lshw", "pciutils", "usbutils", "fdisk", "gdisk", "parted", "testdisk", "reflector", "kmod", "amd-ucode", "intel-ucode" },
            .descs = &.{ "kernel", "firmware", "driver", "filesystem", "file system", "boot loader", "bootloader", "system monitor", "process viewer", "performance monitoring", "benchmark", "package manager", "init system", "power management", "system information", "hardware information", "disk partitioning", "microcode" },
        },
        .utility => .{
            .names = &.{ "zip", "unzip", "7zip", "p7zip", "unrar", "unar", "ark", "file-roller", "xarchiver", "peazip", "engrampa", "lxqt-archiver", "ncdu", "duf", "dust", "gdu", "baobab", "qdirstat", "gparted", "partitionmanager", "timeshift", "deja-dup", "borg", "borgbackup", "restic", "rsync", "copyq", "cliphist", "wl-clipboard", "greenclip", "clipman", "galculator", "qalculate-gtk", "qalculate-qt", "gnome-calculator", "kcalc", "speedcrunch", "bc", "qalc", "numbat", "fzf", "ripgrep", "fd", "bat", "eza", "zoxide", "tree", "file", "fdupes", "jdupes", "rmlint", "trash-cli" },
            .descs = &.{ "calculator", "archiver", "archive manager", "file archiver", "compression utility", "clipboard manager", "clipboard history", "backup tool", "backup program", "disk usage", "disk usage analyzer", "partition editor", "file search", "file finder", "fuzzy finder", "duplicate file" },
        },
        .network => .{
            .names = &.{ "curl", "wget", "aria2", "transmission", "transmission-gtk", "transmission-qt", "qbittorrent", "deluge", "rtorrent", "ssh", "openssh", "sshfs", "mosh", "nmap", "netcat", "ncat", "socat", "tcpdump", "wireshark", "wireshark-qt", "tshark", "iperf", "iperf3", "speedtest-cli", "networkmanager", "nmtui", "wpa_supplicant", "iwd", "dhcpcd", "wireguard-tools", "openvpn", "tailscale", "zerotier-one", "tor", "torsocks", "proxychains-ng", "sing-box", "xray", "v2ray", "syncthing", "lftp", "ftp", "filezilla", "remmina", "freerdp", "wget2", "bwm-ng" },
            .descs = &.{ "network manager", "vpn client", "vpn server", "torrent client", "download manager", "download utility", "network scanner", "packet capture", "network analyzer", "network monitor", "bandwidth monitor", "remote desktop", "file transfer", "http client", "ftp client", "ssh client", "web server", "dns server", "proxy server", "port scanner", "traffic monitor" },
        },
        .security => .{
            .names = &.{ "keepassxc", "keepass", "bitwarden", "bitwarden-cli", "1password", "1password-cli", "pass", "gopass", "password-store", "seahorse", "kleopatra", "gnupg", "gpg", "gpg2", "openssl", "age", "sops", "veracrypt", "firejail", "ufw", "gufw", "firewalld", "nftables", "iptables", "fail2ban", "clamav", "rkhunter", "chkrootkit", "lynis", "yubikey-manager", "ykman", "yubioath-desktop", "nitrokey-app", "opensnitch", "john", "hashcat", "aircrack-ng", "burpsuite", "zaproxy", "sqlmap", "nikto", "wpscan", "hydra", "bettercap", "ettercap", "mitmproxy" },
            .descs = &.{ "password manager", "password store", "password safe", "key manager", "encryption tool", "disk encryption", "firewall", "firewall management", "antivirus", "vulnerability scanner", "security scanner", "penetration testing", "rootkit", "password cracker", "two-factor authentication", "2fa" },
        },
        .desktop => .{
            .names = &.{ "sway", "hyprland", "niri", "river", "mangowm", "mangowc", "bspwm", "dwm", "i3", "i3-wm", "i3-gaps", "openbox", "fluxbox", "icewm", "awesome", "xmonad", "herbstluftwm", "qtile", "spectrwm", "jwm", "fvwm", "fvwm3", "windowmaker", "enlightenment", "labwc", "wayfire", "weston", "cage", "gamescope", "mutter", "kwin", "xfwm4", "xfwm", "marco", "metacity", "muffin", "gnome-shell", "plasmashell", "plasma-desktop", "plasma-workspace", "budgie-desktop", "cinnamon", "cinnamon-session", "mate-session", "lxqt-session", "lxde-common", "xfce4-session", "deepin-session-shell", "sddm", "gdm", "lightdm", "ly", "greetd", "regreet", "waybar", "polybar", "i3status", "i3blocks", "yambar", "sfwbar", "tint2", "lxpanel", "xfce4-panel", "gnome-panel" },
            .descs = &.{ "window manager", "desktop environment", "wayland compositor", "x11 compositor", "display manager", "login manager", "tiling compositor", "tiling window manager", "stacking window manager", "status bar" },
        },
        .launcher => .{
            .names = &.{ "rofi", "rofi-wayland", "wofi", "fuzzel", "dmenu", "bemenu", "albert", "ulauncher", "walker", "tofi", "kupfer", "synapse", "xfce4-appfinder", "gnome-do" },
            .descs = &.{ "application launcher", "application menu", "program launcher", "run launcher", "fuzzy launcher", "menu launcher" },
        },
        .shell => .{
            .names = &.{ "bash", "zsh", "fish", "dash", "ash", "nushell", "nu", "elvish", "xonsh", "oil", "osh", "mksh", "ksh", "tcsh", "csh", "yash", "ion", "ion-shell", "starship", "oh-my-posh", "powerlevel10k", "zsh-autosuggestions", "zsh-syntax-highlighting" },
            .descs = &.{ "command shell", "command-line shell", "command line shell", "shell interpreter", "unix shell", "shell for", "shell prompt", "terminal prompt", "prompt for any shell", "prompt for your shell" },
        },
    };
}

pub fn toLowerAscii(c: u8) u8 {
    return if (c >= 'A' and c <= 'Z') c + 32 else c;
}

pub fn containsIgnoreCase(haystack: []const u8, needle: []const u8) bool {
    if (needle.len == 0) return true;
    if (needle.len > haystack.len) return false;
    var i: usize = 0;
    while (i + needle.len <= haystack.len) : (i += 1) {
        var j: usize = 0;
        while (j < needle.len) : (j += 1) {
            if (toLowerAscii(haystack[i + j]) != toLowerAscii(needle[j])) break;
        } else return true;
    }
    return false;
}

fn isWordChar(ch: u8) bool {
    return (ch >= 'a' and ch <= 'z') or (ch >= 'A' and ch <= 'Z') or (ch >= '0' and ch <= '9') or ch == '_';
}

/// Case-insensitive substring match that respects word boundaries.
pub fn containsWord(haystack: []const u8, needle: []const u8) bool {
    if (needle.len == 0) return true;
    if (needle.len > haystack.len) return false;
    var i: usize = 0;
    while (i + needle.len <= haystack.len) : (i += 1) {
        var j: usize = 0;
        while (j < needle.len) : (j += 1) {
            if (toLowerAscii(haystack[i + j]) != toLowerAscii(needle[j])) break;
        } else {
            const before_ok = i == 0 or !isWordChar(haystack[i - 1]);
            const after = i + needle.len;
            const after_ok = after >= haystack.len or !isWordChar(haystack[after]);
            if (before_ok and after_ok) return true;
        }
    }
    return false;
}

fn matchesWords(haystack: []const u8, words: []const []const u8) bool {
    for (words) |w| {
        if (containsWord(haystack, w)) return true;
    }
    return false;
}

fn isAllowlistedApp(name: []const u8) bool {
    const allow = [_][]const u8{
        "librewolf", "librecad",   "libresprite",   "libtool",           "kmod",
        "bemenu",    "python-pip", "python-poetry", "python-virtualenv", "python-pytest",
    };
    for (allow) |a| {
        if (std.mem.eql(u8, name, a)) return true;
    }
    return std.mem.startsWith(u8, name, "libreoffice");
}

fn descLooksLikeLibrary(desc: []const u8) bool {
    if (!containsWord(desc, "library") and !containsWord(desc, "libraries")) return false;
    // Aplikasi seperti music library manager (beets/calibre) bukan code library.
    if (containsWord(desc, "library manager") or containsWord(desc, "library management")) return false;
    return true;
}

pub fn isLibraryLike(pkg: *const Pkg) bool {
    const name = pkg.name;
    if (isAllowlistedApp(name)) return false;
    const bad_prefixes = [_][]const u8{
        "lib",  "python-", "perl-", "haskell-",    "ruby-",  "nodejs-", "php-",
        "lua-", "ocaml-",  "ghc-",  "gst-plugin-", "cargo-",
    };
    for (bad_prefixes) |pre| {
        if (std.mem.startsWith(u8, name, pre)) return true;
    }
    const bad_suffixes = [_][]const u8{
        "-docs", "-doc",      "-devel", "-dev",       "-static", "-headers", "-debug",
        "-libs", "-examples", "-tests", "-extension", "-plugin", "-plugins",
    };
    for (bad_suffixes) |suf| {
        if (std.mem.endsWith(u8, name, suf)) return true;
    }
    if (descLooksLikeLibrary(pkg.desc)) return true;
    return false;
}

pub fn categoryMatches(cat: Category, pkg: *const Pkg) bool {
    if (cat == .all) return true;
    if (isLibraryLike(pkg)) return false;
    const rules = categoryRules(cat);
    if (matchesWords(pkg.name, rules.names)) return true;
    return matchesWords(pkg.desc, rules.descs);
}

pub fn matchesQuery(pkg: *const Pkg, query: []const u8) bool {
    var it = std.mem.tokenizeAny(u8, query, " \t\r\n");
    var any = false;
    while (it.next()) |token| {
        any = true;
        if (!containsIgnoreCase(pkg.name, token) and
            !containsIgnoreCase(pkg.desc, token) and
            !containsIgnoreCase(pkg.repo, token))
            return false;
    }
    return any or true;
}

pub fn isOfficialRepo(repo: []const u8) bool {
    const exact = [_][]const u8{
        "core",             "extra",         "multilib",         "testing",      "staging",
        "core-testing",     "extra-testing", "multilib-testing", "kde-unstable", "gnome-unstable",
        "multilib-staging",
    };
    for (exact) |r| {
        if (std.mem.eql(u8, repo, r)) return true;
    }
    return std.mem.endsWith(u8, repo, "-testing");
}

fn trimLine(s: []const u8) []const u8 {
    return std.mem.trim(u8, s, " \t\r");
}

fn splitLines(text: []const u8) std.mem.SplitIterator(u8, .scalar) {
    return std.mem.splitScalar(u8, text, '\n');
}

fn dupe(alloc: Allocator, s: []const u8) ![]u8 {
    return try alloc.dupe(u8, trimLine(s));
}

/// Parse `pacman -Ss` / `paru -Ss` output.
pub fn parseSearch(alloc: Allocator, text: []const u8, source: Source) !ArrayList(Pkg) {
    var out: ArrayList(Pkg) = .empty;
    errdefer deinitPkgs(alloc, &out);
    var lines: ArrayList([]const u8) = .empty;
    defer lines.deinit(alloc);
    var it = splitLines(text);
    while (it.next()) |raw| {
        try lines.append(alloc, std.mem.trimEnd(u8, raw, "\r"));
    }
    var i: usize = 0;
    while (i < lines.items.len) : (i += 1) {
        const line = lines.items[i];
        if (line.len == 0) continue;
        if (line[0] == ' ' or line[0] == '\t' or line[0] == ':') continue;
        const slash = std.mem.indexOfScalar(u8, line, '/') orelse continue;
        const repo = trimLine(line[0..slash]);
        if (repo.len == 0 or std.mem.indexOfScalar(u8, repo, ' ') != null) continue;
        const rest = trimLine(line[slash + 1 ..]);
        const sp = std.mem.indexOfAny(u8, rest, " \t") orelse continue;
        const name = trimLine(rest[0..sp]);
        const after_name = trimLine(rest[sp + 1 ..]);
        if (name.len == 0 or after_name.len == 0) continue;
        const ver_end = std.mem.indexOfAny(u8, after_name, " \t") orelse after_name.len;
        const version = after_name[0..ver_end];
        var desc: []const u8 = "";
        if (i + 1 < lines.items.len) {
            const next = lines.items[i + 1];
            if (next.len > 0 and (next[0] == ' ' or next[0] == '\t')) {
                desc = trimLine(next);
                i += 1;
            }
        }
        const src: Source = if (std.mem.eql(u8, repo, "aur")) .aur else source;
        try out.append(alloc, .{
            .name = try alloc.dupe(u8, name),
            .version = try alloc.dupe(u8, version),
            .desc = try alloc.dupe(u8, desc),
            .repo = try alloc.dupe(u8, repo),
            .source = src,
        });
    }
    return out;
}

/// Parse `pacman -Qn` / `paru -Qm` output: "name version".
pub fn parseInstalled(alloc: Allocator, text: []const u8, source: Source) !ArrayList(Pkg) {
    var out: ArrayList(Pkg) = .empty;
    errdefer deinitPkgs(alloc, &out);
    var it = splitLines(text);
    while (it.next()) |raw| {
        const line = trimLine(raw);
        if (line.len == 0) continue;
        const sp = std.mem.indexOfAny(u8, line, " \t") orelse continue;
        const name = trimLine(line[0..sp]);
        const version = trimLine(line[sp + 1 ..]);
        if (name.len == 0) continue;
        try out.append(alloc, .{
            .name = try alloc.dupe(u8, name),
            .version = try alloc.dupe(u8, version),
            .desc = try alloc.dupe(u8, ""),
            .repo = try alloc.dupe(u8, if (source == .aur) "aur" else "local"),
            .source = source,
        });
    }
    return out;
}

/// Parse `checkupdates` / `paru -Qua` lines: "name old -> new".
pub fn parseUpdates(alloc: Allocator, text: []const u8, source: Source) !ArrayList(Update) {
    var out: ArrayList(Update) = .empty;
    errdefer deinitUpdates(alloc, &out);
    var it = splitLines(text);
    while (it.next()) |raw| {
        const line = trimLine(raw);
        if (line.len == 0) continue;
        const arrow = std.mem.indexOf(u8, line, " -> ") orelse continue;
        const left = trimLine(line[0..arrow]);
        const right = trimLine(line[arrow + 4 ..]);
        const sp = std.mem.indexOfAny(u8, left, " \t") orelse continue;
        const name = trimLine(left[0..sp]);
        const old_ver = trimLine(left[sp + 1 ..]);
        const new_end = std.mem.indexOfAny(u8, right, " \t") orelse right.len;
        const new_ver = trimLine(right[0..new_end]);
        if (name.len == 0 or new_ver.len == 0) continue;
        try out.append(alloc, .{
            .name = try alloc.dupe(u8, name),
            .old_version = try alloc.dupe(u8, old_ver),
            .new_version = try alloc.dupe(u8, new_ver),
            .source = source,
        });
    }
    return out;
}

pub fn deinitPkgs(alloc: Allocator, list: *ArrayList(Pkg)) void {
    for (list.items) |p| {
        alloc.free(p.name);
        alloc.free(p.version);
        alloc.free(p.desc);
        alloc.free(p.repo);
    }
    list.deinit(alloc);
}

pub fn deinitUpdates(alloc: Allocator, list: *ArrayList(Update)) void {
    for (list.items) |u| {
        alloc.free(u.name);
        alloc.free(u.old_version);
        alloc.free(u.new_version);
    }
    list.deinit(alloc);
}

fn lessPkgByName(_: void, a: Pkg, b: Pkg) bool {
    return std.mem.order(u8, a.name, b.name) == .lt;
}

fn lessUpdateByName(_: void, a: Update, b: Update) bool {
    return std.mem.order(u8, a.name, b.name) == .lt;
}

pub fn sortPkgs(list: *ArrayList(Pkg)) void {
    std.mem.sort(Pkg, list.items, {}, lessPkgByName);
}

pub fn sortUpdates(list: *ArrayList(Update)) void {
    std.mem.sort(Update, list.items, {}, lessUpdateByName);
}

pub fn formatUpdateSummary(alloc: Allocator, repo_count: usize, aur_count: usize) ![]u8 {
    if (repo_count > 0 and aur_count > 0)
        return std.fmt.allocPrint(alloc, "{d} repo resmi, {d} AUR", .{ repo_count, aur_count });
    if (repo_count > 0) return std.fmt.allocPrint(alloc, "{d} repo resmi", .{repo_count});
    if (aur_count > 0) return std.fmt.allocPrint(alloc, "{d} AUR", .{aur_count});
    return alloc.dupe(u8, "");
}

test "parse pacman search output" {
    var arena = std.heap.ArenaAllocator.init(std.testing.allocator);
    defer arena.deinit();
    const a = arena.allocator();
    const text =
        \\extra/neovim 0.13.0-1
        \\    Fork of Vim aiming to improve user experience, plugins, and GUIs
        \\core/linux 6.12.1-1 [installed]
        \\    The Linux kernel and modules
        \\aur/neovim-nightly-bin 0.14.0+dev-1 [+63 ~0.37]
        \\    Fork of Vim (nightly build)
        \\
    ;
    const rows = try parseSearch(a, text, .repo);
    try std.testing.expectEqual(@as(usize, 3), rows.items.len);
    try std.testing.expectEqualStrings("neovim", rows.items[0].name);
    try std.testing.expectEqualStrings("extra", rows.items[0].repo);
    try std.testing.expectEqualStrings("0.13.0-1", rows.items[0].version);
    try std.testing.expectEqualStrings("Fork of Vim aiming to improve user experience, plugins, and GUIs", rows.items[0].desc);
    try std.testing.expectEqual(Source.repo, rows.items[0].source);
    try std.testing.expectEqualStrings("0.14.0+dev-1", rows.items[2].version);
    try std.testing.expectEqual(Source.aur, rows.items[2].source);
}

test "parse installed and updates" {
    var arena = std.heap.ArenaAllocator.init(std.testing.allocator);
    defer arena.deinit();
    const a = arena.allocator();
    const installed = try parseInstalled(a, "neovim 0.13.0-1\nfoot 1.20.0-1\n", .repo);
    try std.testing.expectEqual(@as(usize, 2), installed.items.len);
    try std.testing.expectEqualStrings("0.13.0-1", installed.items[0].version);

    const updates = try parseUpdates(a, "imagemagick 7.1.2.38-1 -> 7.1.2.39-1\nlinux 6.12 -> 6.13\n", .repo);
    try std.testing.expectEqual(@as(usize, 2), updates.items.len);
    try std.testing.expectEqualStrings("imagemagick", updates.items[0].name);
    try std.testing.expectEqualStrings("7.1.2.39-1", updates.items[0].new_version);
    try std.testing.expectEqualStrings("linux", updates.items[1].name);
}

test "official repo filter" {
    try std.testing.expect(isOfficialRepo("core"));
    try std.testing.expect(isOfficialRepo("extra"));
    try std.testing.expect(isOfficialRepo("multilib-testing"));
    try std.testing.expect(!isOfficialRepo("aur"));
    try std.testing.expect(!isOfficialRepo("chaotic-aur"));
}

test "category and query matching" {
    var pkg = Pkg{
        .name = @constCast("firefox"),
        .version = @constCast("1.0"),
        .desc = @constCast("Fast web browser"),
        .repo = @constCast("extra"),
        .source = .repo,
    };
    try std.testing.expect(categoryMatches(.browser, &pkg));
    try std.testing.expect(categoryMatches(.all, &pkg));
    try std.testing.expect(!categoryMatches(.game, &pkg));
    try std.testing.expect(matchesQuery(&pkg, "web fire"));
    try std.testing.expect(!matchesQuery(&pkg, "web terminal"));

    pkg.name = @constCast("mango-backup");
    pkg.desc = @constCast("Backup utility for launcher configs");
    try std.testing.expect(!categoryMatches(.desktop, &pkg));
}

test "category matching rejects substring false positives" {
    const cases = [_]struct { name: []const u8, desc: []const u8, cat: Category, want: bool }{
        .{ .name = "amd-ucode", .desc = "Microcode update image for AMD CPUs", .cat = .editor, .want = false },
        .{ .name = "autoconf", .desc = "A GNU tool for automatically configuring source code", .cat = .editor, .want = false },
        .{ .name = "icu", .desc = "International Components for Unicode library", .cat = .editor, .want = false },
        .{ .name = "libedit", .desc = "Command line editor library providing generic line editing, history, and tokenization functions", .cat = .editor, .want = false },
        .{ .name = "libgcrypt", .desc = "General purpose cryptographic library based on the code from GnuPG", .cat = .editor, .want = false },
        .{ .name = "libidn2", .desc = "Free software implementation of IDNA2008, Punycode and TR46", .cat = .editor, .want = false },
        .{ .name = "libmicrohttpd", .desc = "a small C library that is supposed to make it easy to run an HTTP server as part of another application.", .cat = .editor, .want = false },
        .{ .name = "broadcom-wl-dkms", .desc = "Broadcom 802.11 Linux STA wireless driver", .cat = .desktop, .want = false },
        .{ .name = "bwm-ng", .desc = "A small and simple console-based live bandwidth monitor", .cat = .desktop, .want = false },
        .{ .name = "cantor", .desc = "KDE Frontend to Mathematical Software", .cat = .desktop, .want = false },
        .{ .name = "capitaine-cursors", .desc = "An X-cursor theme inspired by macOS and based on KDE Breeze", .cat = .desktop, .want = false },
        .{ .name = "ccid", .desc = "A generic USB Chip/Smart Card Interface Devices driver", .cat = .desktop, .want = false },
        .{ .name = "hsa-amd-aqlprofile", .desc = "Architected Queuing Language Profiling Library", .cat = .launcher, .want = false },
        .{ .name = "python-osprofiler", .desc = "OpenStack Profiler Library", .cat = .launcher, .want = false },
        .{ .name = "hdparm", .desc = "A shell utility for manipulating Linux IDE drive/driver parameters", .cat = .shell, .want = false },
        .{ .name = "python-colorama", .desc = "Python API for cross-platform colored terminal text.", .cat = .terminal, .want = false },
        .{ .name = "davfs2", .desc = "File system driver that allows you to mount a WebDAV folder", .cat = .browser, .want = false },
        .{ .name = "libretro-dolphin", .desc = "Nintendo GC/Wii core", .cat = .filemgr, .want = false },
        .{ .name = "librewolf", .desc = "Community-maintained fork of Firefox, focused on privacy, security and freedom", .cat = .browser, .want = true },
        .{ .name = "neovim", .desc = "Fork of Vim aiming to improve user experience, plugins, and GUIs", .cat = .editor, .want = true },
        .{ .name = "bspwm", .desc = "Tiling window manager based on binary space partitioning", .cat = .desktop, .want = true },
        .{ .name = "budgie-desktop", .desc = "A familiar, modern desktop environment", .cat = .desktop, .want = true },
        .{ .name = "cage", .desc = "A kiosk compositor for Wayland", .cat = .desktop, .want = true },
        .{ .name = "ccid", .desc = "A generic USB Chip/Smart Card Interface Devices driver", .cat = .system, .want = true },
        .{ .name = "amd-ucode", .desc = "Microcode update image for AMD CPUs", .cat = .system, .want = true },
        .{ .name = "bwm-ng", .desc = "A small and simple console-based live bandwidth monitor", .cat = .network, .want = true },
        .{ .name = "kmod", .desc = "Linux kernel module management tools and library", .cat = .system, .want = true },
        .{ .name = "beets", .desc = "Flexible music library manager and tagger", .cat = .media, .want = true },
        .{ .name = "rofi", .desc = "A window switcher, application launcher and dmenu replacement", .cat = .launcher, .want = true },
        .{ .name = "firefox", .desc = "Fast, Private & Safe Web Browser", .cat = .browser, .want = true },
        .{ .name = "lf", .desc = "Terminal file manager", .cat = .filemgr, .want = true },
    };
    for (cases) |tc| {
        var pkg = Pkg{
            .name = @constCast(tc.name),
            .version = @constCast("1.0"),
            .desc = @constCast(tc.desc),
            .repo = @constCast("extra"),
            .source = .repo,
        };
        try std.testing.expectEqual(tc.want, categoryMatches(tc.cat, &pkg));
    }
    try std.testing.expect(!containsWord("bandwidth monitor", "width"));
    try std.testing.expect(!containsWord("bandwidth monitor", "band")); // prefix bukan kata utuh
    try std.testing.expect(containsWord("network bandwidth monitor", "bandwidth"));
    try std.testing.expect(!containsWord("wireless driver", "river"));
}

test "update summary format" {
    const a = std.testing.allocator;
    const s1 = try formatUpdateSummary(a, 3, 2);
    defer a.free(s1);
    try std.testing.expectEqualStrings("3 repo resmi, 2 AUR", s1);
    const s2 = try formatUpdateSummary(a, 0, 0);
    defer a.free(s2);
    try std.testing.expectEqualStrings("", s2);
}
