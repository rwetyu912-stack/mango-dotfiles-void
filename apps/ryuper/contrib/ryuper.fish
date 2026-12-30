# fish completion for ryuper
complete -c ryuper -f
complete -c ryuper -s h -l help -d 'Tampilkan bantuan'
complete -c ryuper -s v -l version -d 'Tampilkan versi'
complete -c ryuper -l no-linenos -d 'Paksa tanpa nomor baris untuk sesi ini'
complete -c ryuper -l syntax -x -a 'auto off c cpp rust python go javascript typescript json shell markdown make' -d 'Paksa bahasa sintaks'
complete -c ryuper -n 'not string match -q -- "-*" (commandline -ct)' -F
