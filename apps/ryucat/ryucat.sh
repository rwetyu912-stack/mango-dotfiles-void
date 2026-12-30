#!/usr/bin/env bash
set -u

APP="RyuCat"
version="1.0.0"
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd -P)"
if [[ -d "$SCRIPT_DIR/themes" ]]; then
    THEMES_DIR="$SCRIPT_DIR/themes"
else
    THEMES_DIR="${XDG_DATA_HOME:-$HOME/.local/share}/ryucat/themes"
fi
CONFIG_DIR="${XDG_CONFIG_HOME:-$HOME/.config}/ryufetch"
CONFIG_FILE="$CONFIG_DIR/config.toml"
LOGO_DIR="$CONFIG_DIR/logos"
DATA_DIR="${XDG_DATA_HOME:-$HOME/.local/share}/ryucat"
BACKUP_ROOT="$DATA_DIR/backups"
COLOR_ARGS=()
LOGO_ARGS=()
LOGO_PROTOCOL_NAME="auto"
if [[ -n "${RYUCAT_ACCENT:-}" ]]; then
    COLOR_ARGS=("--accent" "$RYUCAT_ACCENT")
fi

red='\e[1;31m'
yellow='\e[1;33m'
blue='\e[1;34m'
tp='\e[0m'
green='\e[0;32m'
bgreen='\033[1;32m'

require_ryufetch() {
    if ! command -v ryufetch >/dev/null 2>&1; then
        echo -e "${red}ryufetch belum ada di PATH!${tp}"
        echo -e "Install dulu ryufetch (misal build dari ~/Projects/ryufetch lalu copy ke ~/.local/bin)."
        exit 1
    fi
}

themes_in() {
    local category="$1"
    local dir="$THEMES_DIR/$category"
    [[ -d "$dir" ]] || return 0
    find "$dir" -mindepth 1 -maxdepth 1 -type d -printf '%f\n' | sort -f
}

category_label() {
    case "$1" in
        small) echo "Small Themes" ;;
        large) echo "Large Themes" ;;
        visuals) echo "Visuals Themes" ;;
        *) echo "$1" ;;
    esac
}

theme_exists() {
    local category="$1" theme="$2"
    [[ -d "$THEMES_DIR/$category/$theme" && -f "$THEMES_DIR/$category/$theme/config.toml" ]]
}

find_theme_ci() {
    local category="$1" want="${2,,}" cand
    while IFS= read -r cand; do
        if [[ "${cand,,}" == "$want" ]]; then
            printf '%s\n' "$cand"
            return 0
        fi
    done < <(themes_in "$category")
    return 1
}

resolve_theme_dir() {
    local category="$1" theme="$2"
    if theme_exists "$category" "$theme"; then
        printf '%s\n' "$theme"
        return 0
    fi
    find_theme_ci "$category" "$theme"
}

backup_config() {
    if [[ ! -d "$CONFIG_DIR" ]]; then
        return 0
    fi
    local stamp backup_dir
    stamp="$(date +%Y-%m-%d-%H%M%S)"
    backup_dir="$BACKUP_ROOT/Backup-$stamp"
    mkdir -p "$BACKUP_ROOT"
    if [[ -e "$backup_dir" ]]; then
        backup_dir="$backup_dir-$$"
    fi
    cp -a "$CONFIG_DIR" "$backup_dir"
    echo "$backup_dir"
}

backup_only() {
    local saved
    saved="$(backup_config)"
    if [[ -n "$saved" ]]; then
        echo -e "${green}Config ryufetch berhasil di-backup ke:${tp} $saved"
    else
        echo -e "${yellow}Belum ada config ryufetch untuk di-backup.${tp}"
    fi
}

loader() {
    [[ -t 1 ]] || return 0
    printf "\033[0m\n%s - Theme Pack untuk ryufetch!\n" "$APP"
    printf "[####################] 100%% selesai.\r"
    sleep 0.2
    printf "\n"
}

maybe_clear() {
    if [[ -t 1 ]]; then
        clear
    fi
}

apply_theme() {
    local category="$1" theme="$2"
    if ! theme_exists "$category" "$theme"; then
        echo -e "${red}Theme '$category/$theme' tidak ditemukan!${tp}"
        sleep 1
        return 1
    fi
    local src="$THEMES_DIR/$category/$theme"
    local saved
    saved="$(backup_config)"
    mkdir -p "$CONFIG_DIR" "$LOGO_DIR"
    cp "$src/config.toml" "$CONFIG_FILE"
    local logo_name
    logo_name="$(sed -n 's/^\(logo\|source\) = "\(ryucat-[^"]*\)"$/\2/p' "$src/config.toml" | head -n 1)"
    if [[ -n "$logo_name" && -f "$src/logo.png" ]]; then
        rm -f "$LOGO_DIR/$logo_name.txt"
        cp "$src/logo.png" "$LOGO_DIR/$logo_name.png"
    elif [[ -n "$logo_name" && -f "$src/logo.txt" ]]; then
        rm -f "$LOGO_DIR/$logo_name.png"
        cp "$src/logo.txt" "$LOGO_DIR/$logo_name.txt"
    fi
    maybe_clear
    loader
    if [[ -n "$saved" ]]; then
        echo -e "${yellow}Backup config lama:${tp} $saved"
    fi
    echo -e "${green}Theme aktif:${tp} $theme ($(category_label "$category"))"
    echo
    ryufetch ${COLOR_ARGS[@]+"${COLOR_ARGS[@]}"} ${LOGO_ARGS[@]+"${LOGO_ARGS[@]}"}
}

preview_theme() {
    local category="$1" theme="$2" pause="${3:-0}"
    local resolved
    if ! resolved="$(resolve_theme_dir "$category" "$theme")"; then
        echo -e "${red}Theme '$category/$theme' tidak ditemukan!${tp}"
        if [[ "$pause" == "1" ]]; then sleep 1; fi
        return 1
    fi
    theme="$resolved"
    local src="$THEMES_DIR/$category/$theme"
    local tmp_dir
    tmp_dir="$(mktemp -d)"
    mkdir -p "$tmp_dir/ryufetch/logos"
    cp "$src/config.toml" "$tmp_dir/config.toml"
    local logo_name
    logo_name="$(sed -n 's/^\(logo\|source\) = "\(ryucat-[^"]*\)"$/\2/p' "$src/config.toml" | head -n 1)"
    if [[ -n "$logo_name" ]]; then
        if [[ -f "$src/logo.png" ]]; then
            cp "$src/logo.png" "$tmp_dir/ryufetch/logos/$logo_name.png"
        elif [[ -f "$src/logo.txt" ]]; then
            cp "$src/logo.txt" "$tmp_dir/ryufetch/logos/$logo_name.txt"
        fi
    fi
    maybe_clear
    echo -e "\033[1;33m--- Preview Mode ($category/$theme, belum diterapkan) ---\033[0m"
    local rc=0
    XDG_CONFIG_HOME="$tmp_dir" ryufetch -c "$tmp_dir/config.toml" ${COLOR_ARGS[@]+"${COLOR_ARGS[@]}"} ${LOGO_ARGS[@]+"${LOGO_ARGS[@]}"} || rc=$?
    echo
    echo -e "\033[1;33m--- End of Preview ---\033[0m"
    if [[ "$pause" == "1" ]]; then
        echo -e "\033[0;36mTekan tombol apa saja buat balik ke menu...\033[0m"
        read -r -n1
    fi
    rm -rf "$tmp_dir"
    return $rc
}

random_theme() {
    local category="$1"
    local themes=()
    mapfile -t themes < <(themes_in "$category")
    if [[ ${#themes[@]} -eq 0 ]]; then
        echo -e "${red}Belum ada theme di kategori ini.${tp}"
        sleep 1
        return
    fi
    local pick="${themes[$((RANDOM % ${#themes[@]}))]}"
    echo -e "${yellow}Random pick:${tp} $pick"
    sleep 0.7
    apply_theme "$category" "$pick"
}

default_theme() {
    local saved
    saved="$(backup_config)"
    if [[ -n "$saved" ]]; then
        echo -e "${yellow}Backup config lama:${tp} $saved"
    fi
    rm -f "$CONFIG_FILE"
    maybe_clear
    loader
    echo -e "${green}Balik ke default bawaan ryufetch (tanpa config).${tp}"
    echo
    ryufetch ${COLOR_ARGS[@]+"${COLOR_ARGS[@]}"} ${LOGO_ARGS[@]+"${LOGO_ARGS[@]}"}
}

set_accent_interactive() {
    echo -e "${yellow}Accent warna buat preview/apply di sesi ini:${tp}"
    echo -e "  Contoh: red, bright_cyan, 38;5;210, #ff79c6"
    read -rp $'\e[0;36mKode warna (kosong = reset):\e[0m ' color
    if [[ -z "$color" ]]; then
        COLOR_ARGS=()
        echo -e "${green}Accent override dimatikan.${tp}"
    else
        COLOR_ARGS=("--accent" "$color")
        echo -e "${green}Accent aktif:${tp} $color"
    fi
    sleep 0.8
}

set_logo_protocol_interactive() {
    echo -e "${yellow}Protokol logo PNG buat preview/apply di sesi ini:${tp}"
    echo -e "  ${red}[1]${tp} auto   - deteksi otomatis (default)"
    echo -e "  ${red}[2]${tp} kitty  - paksa Kitty graphics (ryuway/kitty/wezterm/ghostty)"
    echo -e "  ${red}[3]${tp} off    - matiin gambar, pakai placeholder teks"
    read -rp $'\e[0;36mPilihan (1/2/3, Enter = auto):\e[0m ' pchoice
    case "$pchoice" in
        2|kitty|kitty-direct|iterm)
            LOGO_ARGS=("--logo-protocol" "kitty")
            LOGO_PROTOCOL_NAME="kitty"
            echo -e "${green}Protokol logo aktif:${tp} kitty"
            ;;
        3|off|none|text|sixel)
            LOGO_ARGS=("--logo-protocol" "off")
            LOGO_PROTOCOL_NAME="off"
            echo -e "${green}Protokol logo aktif:${tp} off (placeholder teks)"
            ;;
        *)
            LOGO_ARGS=()
            LOGO_PROTOCOL_NAME="auto"
            echo -e "${green}Protokol logo aktif:${tp} auto"
            ;;
    esac
    sleep 0.8
}

print_numbered_themes() {
    local category="$1"
    local themes=()
    mapfile -t themes < <(themes_in "$category")
    local i=1
    printf "\033[1;34m"
    for theme in "${themes[@]}"; do
        printf "  [%02d] %-20s" "$i" "$theme"
        if (( i % 4 == 0 )); then
            printf "\n"
        fi
        ((i++))
    done
    if (( (i - 1) % 4 != 0 )); then
        printf "\n"
    fi
    printf "\033[0m"
}

preview_loop() {
    local category="$1"
    local themes=()
    while true; do
        mapfile -t themes < <(themes_in "$category")
        clear
        echo -e "\033[1;33m--- Preview Mode ($(category_label "$category")) -------------------------------\033[0m"
        print_numbered_themes "$category"
        echo -e "\033[1;33m------------------------------------------------------------\033[0m"
        echo -e "\033[0;36mKetik nomor buat preview - [Q] balik ke menu\033[0m"
        echo -ne "\e[1;33mtopi\e[0;31m@\033[1;34mryucat \033[1;31m(preview)\n\e[0;31m↳\e[1;36m "
        read -r input
        case "$input" in
            Q|q) clear; break ;;
            ''|*[!0-9]*)
                echo -e "${red}Input nggak valid!${tp}"
                sleep 0.7 ;;
            *)
                local choice=$((10#$input))
                if (( choice >= 1 && choice <= ${#themes[@]} )); then
                    preview_theme "$category" "${themes[$((choice - 1))]}" 1
                else
                    echo -e "${red}Theme #$choice nggak ada!${tp}"
                    sleep 0.7
                fi ;;
        esac
    done
}

search_themes() {
    local category="$1"
    local themes=()
    mapfile -t themes < <(themes_in "$category")
    echo -e "${yellow}Cari theme:${tp}"
    read -rp $'\e[1;33mtopi\e[0;31m@\033[1;34mryucat\n\e[0;31m↳\e[1;36m ' query
    if [[ -z "$query" ]]; then
        echo -e "${red}Query kosong.${tp}"
        sleep 0.7
        return
    fi
    local matches=()
    local names=()
    local i=0
    for theme in "${themes[@]}"; do
        ((i++))
        if [[ "${theme,,}" == *"${query,,}"* ]]; then
            matches+=("$i")
            names+=("$theme")
        fi
    done
    if [[ ${#names[@]} -eq 0 ]]; then
        echo -e "${red}Nggak ada theme yang cocok sama '$query'.${tp}"
        sleep 1
        return
    fi
    echo -e "\033[1;34m--- Hasil Pencarian ---\033[0m"
    local j=0
    for theme in "${names[@]}"; do
        ((j++))
        echo -e "  \033[1;33m[$j]\033[0m $theme"
    done
    echo -e "\033[1;34m----------------------\033[0m"
    read -rp $'\033[0;36mKetik nomor buat apply, Enter buat balik:\033[0m ' pick
    if [[ -n "$pick" && "$pick" =~ ^[0-9]+$ ]]; then
        local idx=$((10#$pick - 1))
        if (( idx >= 0 && idx < ${#names[@]} )); then
            apply_theme "$category" "${names[$idx]}"
        else
            echo -e "${red}Nomor nggak valid!${tp}"
            sleep 0.7
        fi
    fi
}

category_menu() {
    local category="$1"
    local themes=()
    while true; do
        mapfile -t themes < <(themes_in "$category")
        clear
        echo -e "${bgreen}"
        cat <<'EOF'
  ____        _   _  ____      _
 |  _ \ _   _| | | |/ ___|__ _| |_
 | |_) | | | | | | | |   / _` | __|
 |  _ <| |_| | |_| | |__| (_| | |_
 |_| \_\__, |\___/ \____\__,_|\__|
        |___/
EOF
        echo -e "${tp}${bgreen}$(category_label "$category")${tp}"
        print_numbered_themes "$category"
        echo
        echo -e "${red}[P]${tp}Preview ${yellow}[S]${tp}Search ${yellow}[R]${tp}Random ${yellow}[C]${tp}Warna/Accent ${yellow}[T]${tp}Protokol(${LOGO_PROTOCOL_NAME}) ${yellow}[x]${tp}Exit ${yellow}[00]${tp}Menu ${yellow}[D]${tp}Default-Theme"
        echo -ne "\e[1;33mtopi\e[0;31m@\033[1;34mryucat\n\e[0;31m↳\e[1;36m "
        read -r islem
        case "$islem" in
            00) break ;;
            P|p) preview_loop "$category" ;;
            S|s) search_themes "$category" ;;
            R|r) random_theme "$category" ;;
            C|c) set_accent_interactive ;;
            T|t) set_logo_protocol_interactive ;;
            D|d) default_theme ;;
            X|x) clear; echo -e "${red}GoodBye${tp}"; exit 0 ;;
            ''|*[!0-9]*) echo -e "${red}Pilihan nggak dikenal!${tp}"; sleep 0.7 ;;
            *)
                local choice=$((10#$islem))
                if (( choice >= 1 && choice <= ${#themes[@]} )); then
                    apply_theme "$category" "${themes[$((choice - 1))]}"
                else
                    echo -e "${red}Nomor theme nggak ada!${tp}"
                    sleep 0.7
                fi ;;
        esac
    done
}

banner() {
    clear
    echo -e "\033[1;36m"
    echo '  ____        _   _  ____      _   '
    echo ' |  _ \ _   _| | | |/ ___|__ _| |_ '
    echo ' | |_) | | | | | | | |   / _` | __|'
    echo ' |  _ <| |_| | |_| | |__| (_| | |_ '
    echo ' |_| \_\__, |\___/ \____\__,_|\__|'
    echo '        |___/                     '
    echo -e "\033[0m"
    echo -e "${blue}###############################################################${tp}"
    echo -e "    ${green}RyuCat${tp}              : ${yellow}Theme pack buat ryufetch${tp}"
    echo -e "    ${green}Kategori${tp}           : ${red}[01]${tp} Small  ${red}[02]${tp} Large  ${red}[03]${tp} Visuals (PNG)"
    echo -e "    ${green}Lokasi theme${tp}       : ${red}${THEMES_DIR}${tp}"
    echo -e "    ${green}Config aktif${tp}       : ${red}${CONFIG_FILE}${tp}"
    echo -e "${blue}###############################################################${tp}"
    echo -e "\n${red}[A]${tp}About ${red}[B]${tp}Backup ${red}[L]${tp}List ${red}[X]${tp}Exit"
}

about() {
    clear
    echo -e "\033[1;36m"
    echo '  ____        _   _  ____      _   '
    echo ' |  _ \ _   _| | | |/ ___|__ _| |_ '
    echo ' | |_) | | | | | | | |   / _` | __|  Theme Pack untuk ryufetch!'
    echo ' |  _ <| |_| | |_| | |__| (_| | |_ '
    echo ' |_| \_\__, |\___/ \____\__,_|\__|'
    echo '        |___/'
    echo -e "\033[0m"
    echo -e "${blue}###############################################################${tp}"
    echo -e "    Project             : ryucat (port FastCat untuk ryufetch)"
    echo -e "    Base themes         : FastCat by m3tozz (MIT License)"
    echo -e "    Theme count         : $(themes_in small | wc -l) small, $(themes_in large | wc -l) large, $(themes_in visuals | wc -l) visuals (PNG)"
    echo -e "    Version             : ${version}"
    echo -e "    Backup              : ${BACKUP_ROOT}"
    echo -e "${blue}###############################################################${tp}"
    echo
    echo -e "${yellow}sumber theme:${tp} https://github.com/m3tozz/FastCat"
    echo -e "\nTekan tombol apa saja buat balik..."
    read -r -n1
}

list_themes() {
    local category theme
    for category in small large visuals; do
        echo "[$category]"
        while IFS= read -r theme; do
            echo "  $category/$theme"
        done < <(themes_in "$category")
    done
}

resolve_theme_arg() {
    local arg="${1#./}"
    local category theme resolved
    if [[ "$arg" == */* ]]; then
        category="${arg%%/*}"
        theme="${arg#*/}"
        case "${category,,}" in
            small|small-themes|small_themes) category="small" ;;
            large|large-themes|large_themes) category="large" ;;
            visuals|visual|visuals-themes|visuals_themes) category="visuals" ;;
            *) return 1 ;;
        esac
        if resolved="$(resolve_theme_dir "$category" "$theme")"; then
            echo "$category/$resolved"
            return 0
        fi
        return 1
    fi
    theme="$arg"
    for category in small large visuals; do
        if resolved="$(resolve_theme_dir "$category" "$theme")"; then
            echo "$category/$resolved"
            return 0
        fi
    done
    return 1
}

interactive_main() {
    require_ryufetch
    if [[ ! -d "$THEMES_DIR" ]]; then
        echo -e "${red}Folder themes nggak ketemu: $THEMES_DIR${tp}"
        echo -e "Jalankan install.sh dulu atau jalanin script dari folder repo ryucat."
        exit 1
    fi
    while true; do
        banner
        echo -ne "\e[1;33mtopi\e[0;31m@\033[1;34mryucat\n\e[0;31m↳\e[1;36m "
        read -r islem
        case "$islem" in
            1|01) category_menu small ;;
            2|02) category_menu large ;;
            3|03) category_menu visuals ;;
            a|A) about ;;
            b|B) backup_only ;;
            l|L) clear; list_themes; echo; read -rp "Tekan Enter buat lanjut..." ;;
            x|X) clear; echo -e "${red}GoodBye${tp}"; exit 0 ;;
            *) echo -e "${red}Pilihan nggak dikenal!${tp}"; sleep 0.7 ;;
        esac
    done
}

show_help() {
    cat <<EOF
$APP - Theme pack untuk ryufetch (port dari FastCat)

Pemakaian:
  ryucat                     buka menu interaktif
  ryucat --shell, -s         sama seperti di atas
  ryucat --list, -l          daftar semua theme (small/large/visuals)
  ryucat --apply <spec>      langsung apply theme, contoh: large/Anchor
                             atau visuals/Dragon (logo PNG)
  ryucat --preview <spec>    preview theme tanpa mengubah config
  ryucat --backup, -b        backup config ryufetch sekarang
  ryucat --default           kembali ke default bawaan ryufetch
  ryucat --version, -v       tampilkan versi
  ryucat --about             info project + kredit FastCat
  ryucat --help, -h          tampilkan bantuan ini

Opsi warna (bisa digabung dengan --apply / --preview):
  --accent <COLOR>           ganti accent key/title/separator (alias --color)
  --key-color <COLOR>        override warna semua key
  --value-color <COLOR>      override warna semua value
  --title-color <COLOR>      override warna title
  --separator-color <COLOR>  override warna separator
  --logo-color <COLOR>       override warna logo
  Format: red, bright_cyan, 38;5;210, 38;2;R;G;B, #ff79c6
  Atau set env RYUCAT_ACCENT buat override accent otomatis.

Opsi logo PNG (bisa digabung dengan --apply / --preview):
  --logo-protocol <MODE>     auto | kitty | off
  --logo-width <N>           lebar logo PNG dalam sel terminal
  --logo-height <N>          tinggi logo PNG dalam sel terminal

Contoh:
  ryucat --apply large/Anchor --accent '#ff79c6'
  ryucat --preview small/Blocks --accent 38;5;210
  ryucat --preview visuals/Dragon

Catatan logo PNG:
  Theme visuals pakai logo PNG lewat Kitty graphics protocol (ryuway/kitty/
  wezterm/ghostty). Di terminal tanpa dukungan, ryufetch nampilin placeholder teks.

Lokasi:
  Themes : $THEMES_DIR
  Config : $CONFIG_FILE
  Backup : $BACKUP_ROOT
EOF
}

is_valid_color_arg() {
    local val="$1" lower="${1,,}"
    local re_num='^[0-9;]+$' re_hex='^#[0-9a-fA-F]{6}$'
    if [[ -z "$val" ]]; then
        return 1
    fi
    case "$lower" in
        0|39|default|none|reset|black|red|green|yellow|blue|magenta|cyan|white|gray|grey|\
        bright_black|bright_red|bright_green|bright_yellow|bright_blue|bright_magenta|\
        bright_cyan|bright_white)
            return 0 ;;
    esac
    [[ "$val" =~ $re_num ]] && return 0
    [[ "$val" =~ $re_hex ]] && return 0
    return 1
}

add_color_arg() {
    local opt="$1" val="$2"
    if ! is_valid_color_arg "$val"; then
        echo -e "${red}Nilai warna tidak valid untuk $opt: '$val'${tp}" >&2
        echo -e "Format: nama ANSI, 38;5;N, 38;2;R;G;B, atau #RRGGBB." >&2
        exit 2
    fi
    COLOR_ARGS+=("$opt" "$val")
}

add_logo_arg() {
    local opt="$1" val="$2"
    case "$opt" in
        --logo-protocol)
            case "${val,,}" in
                auto)
                    val="auto" ;;
                kitty|kitty-direct|iterm|kitty-graphics|graphics)
                    val="kitty" ;;
                off|none|text|disable|disabled)
                    val="off" ;;
                *)
                    echo -e "${red}Protokol logo tidak valid: '$val' (auto|kitty|off)${tp}" >&2
                    exit 2 ;;
            esac
            if [[ "$val" == "kitty" ]]; then
                LOGO_PROTOCOL_NAME="kitty"
            elif [[ "$val" == "off" ]]; then
                LOGO_PROTOCOL_NAME="off"
            else
                LOGO_PROTOCOL_NAME="auto"
            fi
            ;;
        --logo-width|--logo-height)
            local re_dim='^[1-9][0-9]*$'
            if [[ ! "$val" =~ $re_dim ]]; then
                echo -e "${red}Nilai $opt harus angka >= 1: '$val'${tp}" >&2
                exit 2
            fi
            ;;
    esac
    LOGO_ARGS+=("$opt" "$val")
}

extract_color_args() {
    local -a args=("$@")
    local -a filtered=()
    local i=0
    while (( i < ${#args[@]} )); do
        local arg="${args[$i]}"
        local opt val
        case "$arg" in
            --accent|--color|--key-color|--value-color|--logo-color|--title-color|--separator-color)
                if (( i + 1 >= ${#args[@]} )); then
                    echo -e "${red}Opsi $arg butuh nilai warna.${tp}" >&2
                    exit 2
                fi
                opt="$arg"
                [[ "$opt" == "--color" ]] && opt="--accent"
                val="${args[$((i + 1))]}"
                add_color_arg "$opt" "$val"
                ((i += 2))
                ;;
            --accent=*|--color=*|--key-color=*|--value-color=*|--logo-color=*|--title-color=*|--separator-color=*)
                opt="${arg%%=*}"
                val="${arg#*=}"
                [[ "$opt" == "--color" ]] && opt="--accent"
                add_color_arg "$opt" "$val"
                ((i += 1))
                ;;
            --logo-protocol|--logo-width|--logo-height)
                if (( i + 1 >= ${#args[@]} )); then
                    echo -e "${red}Opsi $arg butuh nilai.${tp}" >&2
                    exit 2
                fi
                opt="$arg"
                val="${args[$((i + 1))]}"
                add_logo_arg "$opt" "$val"
                ((i += 2))
                ;;
            --logo-protocol=*|--logo-width=*|--logo-height=*)
                opt="${arg%%=*}"
                val="${arg#*=}"
                add_logo_arg "$opt" "$val"
                ((i += 1))
                ;;
            *)
                filtered+=("$arg")
                ((i += 1))
                ;;
        esac
    done
    set -- "${filtered[@]}"
    MAIN_ARGS=("$@")
}

MAIN_ARGS=("$@")
extract_color_args "$@"
set -- ${MAIN_ARGS[@]+"${MAIN_ARGS[@]}"}

normalized_arg="$(printf '%s' "${1:-}" | tr '[:upper:]' '[:lower:]')"
case "$normalized_arg" in
    ""|"--shell"|"-s")
        interactive_main ;;
    "--list"|"-l")
        list_themes ;;
    "--apply")
        require_ryufetch
        spec="$(resolve_theme_arg "${2:-}")" || {
            echo -e "${red}Theme '${2:-}' nggak ditemukan. Cek 'ryucat --list'.${tp}"
            exit 1
        }
        apply_theme "${spec%%/*}" "${spec#*/}" ;;
    "--preview")
        require_ryufetch
        spec="$(resolve_theme_arg "${2:-}")" || {
            echo -e "${red}Theme '${2:-}' nggak ditemukan. Cek 'ryucat --list'.${tp}"
            exit 1
        }
        preview_theme "${spec%%/*}" "${spec#*/}" ;;
    "--backup"|"-b")
        backup_only ;;
    "--default")
        require_ryufetch
        default_theme ;;
    "--about")
        about ;;
    "--version"|"-v")
        echo "$version" ;;
    "--help"|"-h")
        show_help ;;
    *)
        show_help
        exit 2 ;;
esac
