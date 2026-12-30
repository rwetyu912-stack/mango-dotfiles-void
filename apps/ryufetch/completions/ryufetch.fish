# fish completion for ryufetch

function __ryufetch_modules
    ryufetch --list-modules 2>/dev/null \
        | string replace -r '^\s*\d+\)\s+(\S+)\s*:.*' '$1' \
        | string lower
    printf '%s\n' custom
    for i in (seq 0 9)
        printf 'custom%s\n' $i
    end
end

function __ryufetch_logos
    ryufetch --list-logos 2>/dev/null \
        | string match -ra '"[^"]+"' \
        | string trim -c '"'
    printf '%s\n' auto none
end

function __ryufetch_colors
    printf '%s\n' black red green yellow blue magenta cyan white \
        gray bright_black bright_red bright_green bright_yellow \
        bright_blue bright_magenta bright_cyan bright_white
end

function __ryufetch_structure
    set -l token (commandline -ct)
    set -l prefix ''
    if string match -q '*:*' -- $token
        set prefix (string replace -r '[^:]*$' '' -- $token)
    end
    for mod in (__ryufetch_modules)
        printf '%s%s\n' $prefix $mod
    end
end

complete -c ryufetch -f

complete -c ryufetch -s h -l help -d 'Tampilkan bantuan'
complete -c ryufetch -s v -l version -d 'Tampilkan versi'
complete -c ryufetch -l version-raw -d 'Tampilkan versi mentah'
complete -c ryufetch -l list-config-paths -d 'Tampilkan path pencarian config'
complete -c ryufetch -l list-modules -d 'Tampilkan modul yang didukung'
complete -c ryufetch -l list-logos -d 'Tampilkan logo bawaan + custom'
complete -c ryufetch -l print-logos -d 'Cetak semua logo'
complete -c ryufetch -l print-structure -d 'Tampilkan struktur modul default'

complete -c ryufetch -s j -l json -d 'Output JSON'
complete -c ryufetch -s c -l config -r -F -a 'none' -d 'Pakai file config TOML'
complete -c ryufetch -l gen-config -r -F -d 'Generate config TOML'
complete -c ryufetch -l check -d 'Cek config, modul, logo, dan warna'
complete -c ryufetch -l doctor -d 'Alias untuk --check'

complete -c ryufetch -s l -l logo -r -F -a '(__ryufetch_logos)' -d 'Nama logo bawaan, file, auto, atau none'
complete -c ryufetch -l no-logo -d 'Sembunyikan logo'
complete -c ryufetch -l file -r -F -d 'Path file logo'
complete -c ryufetch -l logo-width -x -d 'Lebar logo PNG (sel)'
complete -c ryufetch -l logo-height -x -d 'Tinggi logo PNG (sel)'
complete -c ryufetch -l logo-protocol -x -a 'auto kitty off' -d 'Protokol logo PNG'
complete -c ryufetch -l logo-padding -x -d 'Padding kiri & kanan logo'
complete -c ryufetch -l logo-padding-left -x -d 'Padding kiri logo'
complete -c ryufetch -l logo-padding-right -x -d 'Padding kanan logo'
complete -c ryufetch -l logo-padding-top -x -d 'Padding atas logo'
complete -c ryufetch -l logo-padding-bottom -x -d 'Padding bawah logo'

complete -c ryufetch -s s -l structure -r -a '(__ryufetch_structure)' -d 'Pilih/urutkan modul (pisah dengan :)'
complete -c ryufetch -l separator -x -d 'Separator key-value'
complete -c ryufetch -l key-type -x -a 'string icon both' -d 'Tipe label key'
complete -c ryufetch -l key-width -x -d 'Lebar kolom key (0 = otomatis)'
complete -c ryufetch -l pipe -d 'Matikan warna untuk pipe/script'

complete -c ryufetch -l accent -x -a '(__ryufetch_colors)' -d 'Warna accent utama'
complete -c ryufetch -l key-color -x -a '(__ryufetch_colors)' -d 'Override warna key'
complete -c ryufetch -l value-color -x -a '(__ryufetch_colors)' -d 'Override warna value'
complete -c ryufetch -l title-color -x -a '(__ryufetch_colors)' -d 'Override warna title'
complete -c ryufetch -l separator-color -x -a '(__ryufetch_colors)' -d 'Override warna separator'
complete -c ryufetch -l logo-color -x -a '(__ryufetch_colors)' -d 'Override warna logo'
