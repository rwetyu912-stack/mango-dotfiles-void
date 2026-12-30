// Built-in ASCII logos. Lines are stored without trailing whitespace.
use crate::extra_logos::EXTRA_LOGOS;

#[derive(Clone, Copy)]
pub struct BuiltinLogo {
    pub name: &'static str,
    pub aliases: &'static [&'static str],
    pub lines: &'static str,
    pub color: &'static str,
}
const LOGO_ARCH: &str = r#"                  -`
                 .o+`
                `ooo/
               `+oooo:
              `+oooooo:
              -+oooooo+:
            `/:-:++oooo+:
           `/++++/+++++++:
          `/++++++++++++++:
         `/+++ooooooooooooo/`
        ./ooosssso++osssssso+`
       .oossssso-````/ossssss+`
      -osssssso.      :ssssssso.
     :osssssss/        osssso+++.
    /ossssssss/        +ssssooo/-
  `/ossssso+/:-        -:/+osssso+-
 `+sso+:-`                 `.-/+oso:
`++:.                           `-/+/
.`                                 `/"#;
const LOGO_ARCH_SMALL: &str = r#"      /\
     /  \
    /    \
   /      \
  /   ,,   \
 /   |  |   \
/_-''    ''-_\"#;
const LOGO_DEBIAN: &str = r#"        _,met$$$$$gg.
     ,g$$$$$$$$$$$$$$$P.
   ,g$$P""       """Y$$.".
  ,$$P'              `$$$.
',$$P       ,ggs.     `$$b:
`d$$'     ,"'   .    $$$
 $$P      d     ,    $$P
 $$:      $   -    ,d$$'
 $$;      Y._   _,d'
 Y$$.    `.`"Y$$$$P"'
 `$$b      "-.__
  `Y$$b
   `Y$$.
     `$$b.
       `Y$$b.
         `"Y$b._
             `"""""#;
const LOGO_UBUNTU: &str = r#"                             ....
              .',:clooo:  .:looooo:.
           .;looooooooc  .oooooooooo'
        .;looooool:,''.  :ooooooooooc
       ;looool;.         'oooooooooo,
      ;clool'             .cooooooc.  ,,
         ...                ......  .:oo,
  .;clol:,.                        .loooo'
 :ooooooooo,                        'ooool
'ooooooooooo.                        loooo.
'ooooooooool                         coooo.
 ,loooooooc.                        .loooo.
   .,;;;'.                          ;ooooc
       ...                         ,ooool.
    .cooooc.              ..',,'.  .cooo.
      ;ooooo:.           ;oooooooc.  :l.
       .coooooc,..      coooooooooo.
         .:ooooooolc:. .ooooooooooo'
           .':loooooo;  ,oooooooooc
               ..';::c'  .;loooo:'"#;
const LOGO_FEDORA: &str = r#"             .',;::::;,'.
         .';:cccccccccccc:;,.
      .;cccccccccccccccccccccc;.
    .:cccccccccccccccccccccccccc:.
  .;ccccccccccccc;.:dddl:.;ccccccc;.
 .:ccccccccccccc;OWMKOOXMWd;ccccccc:.
.:ccccccccccccc;KMMc;cc;xMMc;ccccccc:.
,cccccccccccccc;MMM.;cc;;WW:;cccccccc,
:cccccccccccccc;MMM.;cccccccccccccccc:
:ccccccc;oxOOOo;MMM000k.;cccccccccccc:
cccccc;0MMKxdd:;MMMkddc.;cccccccccccc;
ccccc;XMO';cccc;MMM.;cccccccccccccccc'
ccccc;MMo;ccccc;MMW.;ccccccccccccccc;
ccccc;0MNc.ccc.xMMd;ccccccccccccccc;
cccccc;dNMWXXXWM0:;cccccccccccccc:,
cccccccc;.:odl:.;cccccccccccccc:,.
ccccccccccccccccccccccccccccc:'.
:ccccccccccccccccccccccc:;,..
 ':cccccccccccccccc::;,."#;
const LOGO_MANJARO: &str = r#"██████████████████  ████████
██████████████████  ████████
██████████████████  ████████
██████████████████  ████████
████████            ████████
████████  ████████  ████████
████████  ████████  ████████
████████  ████████  ████████
████████  ████████  ████████
████████  ████████  ████████
████████  ████████  ████████
████████  ████████  ████████
████████  ████████  ████████
████████  ████████  ████████"#;
const LOGO_TUX: &str = r#"   .--.
  |o_o |
  |:_/ |
 //   \ \
(|     | )
/'\_   _/`\
\___)=(___/"#;
const LOGO_NIXOS: &str = r#"          ▗▄▄▄       ▗▄▄▄▄    ▄▄▄▖
          ▜███▙       ▜███▙  ▟███▛
           ▜███▙       ▜███▙▟███▛
            ▜███▙       ▜██████▛
     ▟█████████████████▙ ▜████▛     ▟▙
    ▟███████████████████▙ ▜███▙    ▟██▙
           ▄▄▄▄▖           ▜███▙  ▟███▛
          ▟███▛             ▜██▛ ▟███▛
         ▟███▛               ▜▛ ▟███▛
▟███████████▛                  ▟██████████▙
▜██████████▛                  ▟███████████▛
      ▟███▛ ▟▙               ▟███▛
     ▟███▛ ▟██▙             ▟███▛
    ▟███▛  ▜███▙           ▝▀▀▀▀
    ▜██▛    ▜███▙ ▜██████████████████▛
     ▜▛     ▟████▙ ▜████████████████▛
           ▟██████▙         ▜███▙
          ▟███▛▜███▙         ▜███▙
         ▟███▛  ▜███▙         ▜███▙
         ▝▀▀▀    ▀▀▀▀▘         ▀▀▀▘"#;
const LOGO_ALPINE: &str = r#"       .hddddddddddddddddddddddh.
      :dddddddddddddddddddddddddd:
     /dddddddddddddddddddddddddddd/
    +dddddddddddddddddddddddddddddd+
  `sdddddddddddddddddddddddddddddddds`
 `ydddddddddddd++hdddddddddddddddddddy`
.hddddddddddd+`  `+ddddh:-sdddddddddddh.
hdddddddddd+`      `+y:    .sddddddddddh
ddddddddh+`   `//`   `.`     -sddddddddd
ddddddh+`   `/hddh/`   `:s-    -sddddddd
ddddh+`   `/+/dddddh/`   `+s-    -sddddd
ddd+`   `/o` :dddddddh/`   `oy-    .yddd
hdddyo+ohddyosdddddddddho+oydddy++ohdddh
.hddddddddddddddddddddddddddddddddddddh.
 `yddddddddddddddddddddddddddddddddddy`
  `sdddddddddddddddddddddddddddddddds`
    +dddddddddddddddddddddddddddddd+
     /dddddddddddddddddddddddddddd/
      :dddddddddddddddddddddddddd:
       .hddddddddddddddddddddddh."#;
const LOGO_GENTOO: &str = r#"         -/oyddmdhs+:.
     -odNMMMMMMMMNNmhy+-`
   -yNMMMMMMMMMMMNNNmmdhy+-
 `omMMMMMMMMMMMMNmdmmmmddhhy/`
 omMMMMMMMMMMMNhhyyyohmdddhhhdo`
.ydMMMMMMMMMMdhs++so/smdddhhhhdm+`
 oyhdmNMMMMMMMNdyooydmddddhhhhyhNd.
  :oyhhdNNMMMMMMMNNNmmdddhhhhhyymMh
    .:+sydNMMMMMNNNmmmdddhhhhhhmMmy
       /mMMMMMMNNNmmmdddhhhhhmMNhs:
    `oNMMMMMMMNNNmmmddddhhdmMNhs+`
  `sNMMMMMMMMNNNmmmdddddmNMmhs/.
 /NMMMMMMMMNNNNmmmdddmNMNdso:`
+MMMMMMMNNNNNmmmmdmNMNdso/-
yMMNNNNNNNmmmmmNNMmhs+/-`
/hMMNNNNNNNNMNdhs++/-`
`/ohdmmddhys+++/:.`
  `-//////:--."#;
const LOGO_OPENSUSE: &str = r#"           .;ldkO0000Okdl;.
       .;d00xl:^''''''^:ok00d;.
     .d00l'                'o00d.
   .d0Kd'  Okxol:;,.          :O0d
  .OKKKK0kOKKKKKKKKKKOxo:,      lKO.
 ,0KKKKKKKKKKKKKKKK0P^,,,^dx:    ;00,
.OKKKKKKKKKKKKKKKKk'.oOPPb.'0k.   cKO.
:KKKKKKKKKKKKKKKKK: kKx..dd lKd   'OK:
dKKKKKKKKKKKOx0KKKd ^0KKKO' kKKc   dKd
dKKKKKKKKKKKK;.;oOKx,..^..;kKKK0.  dKd
:KKKKKKKKKKKK0o;...^cdxxOK0O/^^'  .0K:
 kKKKKKKKKKKKKKKK0x;,,......,;od  lKk
 '0KKKKKKKKKKKKKKKKKKKKK00KKOo^  c00'
  'kKKKOxddxkOO00000Okxoc;''   .dKk'
    l0Ko.                    .c00l'
     'l0Kk:.              .;xK0l'
        'lkK0xl:;,,,,;:ldO0kl'
            '^:ldxkkkkxdl:^'"#;
const LOGO_LINUXMINT: &str = r#"            _.-ppOOOOOOqq-._
         .oOOOOPPPPPPPPPPOOOOo.
      .oOOOO.=oOOOOOOOOOOo=.OOOOo.
    .:OOO.=oOOOOOOOOOOOOOOOOo=.OOO:.
   .OOO.OOOOOOOOOOOOOOOOOOOOOOOO.OOO.
  .OOO.OO    OOO:´   `::´    `:OOO.OO:
 .OOO.OOO    OO                OOO.OOO:
 OOO.OOOO    OO    oo    oo    OOOO.OOO
:OOO:OOOO    OO    OO    OO    OOOO:OOO:
:OOO:OOOO    OO    OO    OO    OOOO:OOO:
'OOO'OOOO    OO    OO    OO    OOOO'OOO'
 OOO'OOOO    OO____OO____OO    OOOO'OOO'
 'OOO'OOO    'OOOOOOOOOOOO'    OOOO'OOO
  'OOO'OOO                    .OOO'OOO'
   'OOO'OOOO:ooooooooooooooo:OOOO'OOO'
    ':OOOo'=OOOOOOOOOOOOOOOOO='oOOO:'
      ':OOOOo'=OOOOOOOOOOO='oOOOO:'
         ``-OOOOooooooooooOOOO-´´
             ```-=:OOOO:=-´´´"#;
const LOGO_POP: &str = r#"             /////////////
         /////////////////////
      ///////*767////////////////
    //////7676767676*//////////////
   /////76767//7676767//////////////
  /////767676///*76767///////////////
 ///////767676///76767.///7676*///////
/////////767676//76767///767676////////
//////////76767676767////76767/////////
///////////76767676//////7676//////////
////////////,7676,///////767///////////
/////////////*7676///////76////////////
///////////////7676////////////////////
 ///////////////7676///767////////////
  //////////////////////'////////////
   //////.7676767676767676767,//////
    /////767676767676767676767/////
      ///////////////////////////
         /////////////////////
             /////////////"#;
const LOGO_KALI: &str = r#"..............
            ..,;:ccc,.
          ......''';lxO.
.....''''..........,:ld;
           .';;;:::;,,.x,
      ..'''.            0Xxoc:,.  ...
  ....                ,ONkc;,;cokOdc',.
 .                   OMo           ':ddo.
                    dMc               :OO;
                    0M.                 .:o.
                    ;Wd
                     ;XO,
                       ,d0Odlc;,..
                           ..',;:cdOOd::,.
                                    .:d;.':;.
                                       'd,  .'
                                         ;l   ..
                                          .o
                                            c
                                            .'
                                             ."#;
const LOGO_VOID: &str = r#"                __.;=====;.__
            _.=+==++=++=+=+===;.
             -=+++=+===+=+=+++++=_
        .     -=:``     `--==+=++==.
       _vi,    `            --+=++++:
      .uvnvi.       _._       -==+==+.
     .vvnvnI`    .;==|==;.     :|=||=|.
+QmQQmpvvnv; _yYsyQQWUUQQQm #QmQ#:QQQWUVQm.
 -QQWQWpvvowZ?.wQQQE==<QWWQ/QWQW.QQWW(: jQWQE
  -QQQmmU'  jQQQ@+=<QWQQ)mQQQ.mQQQC+;jWQQ@'
   -Q8YnI:   QWQQwgQQWV`mWQQ.jQWQQgyyWW@!
     -1vvnvv.     `~+++`        ++|+++
      +vnvnnv,                 `-|===
       +vnvnvns.           .      :=-
        -Invnvvnsi..___..=sv=.     `
          +Invnvnvnnnnnnnnvvnn;.
            ~|Invnvnvvnvvvnnv}+`
               -~|{*l}*|~"#;
const LOGO_RASPBIAN: &str = r#"   `.::///+:/-.        --///+//-:`
 `+oooooooooooo:   `+oooooooooooo:
  /oooo++//ooooo:  ooooo+//+ooooo.
  `+ooooooo:-:oo-  +o+::/ooooooo:
   `:oooooooo+``    `.oooooooo+-
     `:++ooo/.        :+ooo+/.`
        ...`  `.----.` ``..
     .::::-``:::::::::.`-:::-`
    -:::-`   .:::::::-`  `-:::-
   `::.  `.--.`  `` `.---.``.::`
       .::::::::`  -::::::::` `
 .::` .:::::::::- `::::::::::``::.
-:::` ::::::::::.  ::::::::::.`:::-
::::  -::::::::.   `-::::::::  ::::
-::-   .-:::-.``....``.-::-.   -::-
 .. ``       .::::::::.     `..`..
   -:::-`   -::::::::::`  .:::::`
   :::::::` -::::::::::` :::::::.
   .:::::::  -::::::::. ::::::::
    `-:::::`   ..--.`   ::::::.
      `...`  `...--..`  `...`
            .::::::::::
             `.-::::-`"#;
const LOGO_ENDEAVOUR: &str = r##"                     ./o.
                   ./sssso-
                 `:osssssss+-
               `:+sssssssssso/.
             `-/ossssssssssssso/.
           `-/+sssssssssssssssso+:`
         `-:/+sssssssssssssssssso+/.
       `.://osssssssssssssssssssso++-
      .://+ssssssssssssssssssssssso++:
    .:///ossssssssssssssssssssssssso++:
  `:////ssssssssssssssssssssssssssso+++.
`-////+ssssssssssssssssssssssssssso++++-
 `..-+oosssssssssssssssssssssssso+++++/`
   ./++++++++++++++++++++++++++++++/:.
  `:::::::::::::::::::::::::------``"##;
const LOGO_CACHY: &str = r##"           .-------------------------:
          .+=========================.
         :++===++==================-       :++-
        :*++====+++++=============-        .==:
       -*+++=====+***++==========:
      =*++++========------------:
     =*+++++=====-                     ...
   .+*+++++=-===:                    .=+++=:
  :++++=====-==:                     -*****+
 :++========-=.                      .=+**+.
.+==========-.                          .
 :+++++++====-                                .--==-.
  :++==========.                             :+++++++:
   .-===========.                            =*****+*+
    .-===========:                           .+*****+:
      -=======++++:::::::::::::::::::::::::-:  .---:
       :======++++====+++******************=.
        :=====+++==========++++++++++++++*-
         .====++==============++++++++++*-
          .===+==================+++++++:
           .-=======================+++:
             .........................."##;
const LOGO_GARUDA: &str = r##"                   .%;888:8898898:
                 x;XxXB%89b8:b8%b88:
              .8Xxd                8X:.
            .8Xx;                    8x:.
          .tt8x          .d            x88;
       .@8x8;          .db:              xx@;
     ,tSXX°          .bbbbbbbbbbbbbbbbbbbB8x@;
   .SXxx            bBBBBBBBBBBBBBBBBBBBbSBX8;
 ,888S                                     pd!
8X88/                                       q
8X88/
GBB.
 x%88        d888@8@X@X@X88X@@XX@@X@8@X.
   dxXd    dB8b8b8B8B08bB88b998888b88x.
    dxx8o                      .@@;.
      dx88                   .t@x.
        d:SS@8ba89aa67a853Sxxad.
          .d988999889889899dd."##;
const LOGO_ARTIX: &str = r##"                   '
                  'o'
                 'ooo'
                'ooxoo'
               'ooxxxoo'
              'oookkxxoo'
             'oiioxkkxxoo'
            ':;:iiiioxxxoo'
               `'.;::ioxxoo'
          '-.      `':;jiooo'
         'oooio-..     `'i:io'
        'ooooxxxxoio:,.   `'-;'
       'ooooxxxxxkkxoooIi:-.  `'
      'ooooxxxxxkkkkxoiiiiiji'
     'ooooxxxxxkxxoiiii:'`     .i'
    'ooooxxxxxoi:::'`       .;ioxo'
   'ooooxooi::'`         .:iiixkxxo'
  'ooooi:'`                `'';ioxxo'
 'i:'`                          '':io'
'`                                   `'"##;
const LOGO_ARCO: &str = r##"                   /-
                  ooo:
                 yoooo/
                yooooooo
               yooooooooo
              yooooooooooo
            .yooooooooooooo
           .oooooooooooooooo
          .oooooooarcoooooooo
         .ooooooooo-oooooooooo
        .ooooooooo-  oooooooooo
       :ooooooooo.    :ooooooooo
      :ooooooooo.      :ooooooooo
     :oooarcooo         .oooarcooo
    :ooooooooy           .ooooooooo
   :ooooooooo   /ooooooooooooooooooo
  :ooooooooo      .-ooooooooooooooooo.
  ooooooooo-            -ooooooooooooo.
 ooooooooo-                .-oooooooooo.
ooooooooo.                    -ooooooooo"##;
const LOGO_NOBARA: &str = r##"⢀⣤⣴⣶⣶⣶⣦⣤⡀⠀⣀⣠⣤⣴⣶⣶⣶⣶⣶⣶⣶⣶⣤⣤⣀⡀
⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣶⣤⡀
⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣷⣄
⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣷⣄
⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣧
⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⠟⠋⠉⠁⠀⠀⠉⠉⠛⠿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣧
⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⠟⠁⠀⠀⠀⢀⣀⣀⡀⠀⠀⠀⠈⢻⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⡇
⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⡏⠀⠀⠀⢠⣾⣿⣿⣿⣿⣷⡄⠀⠀⠀⠻⠿⢿⣿⣿⣿⣿⣿⣿⣿⣿⣿
⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⠁⠀⠀⠀⣿⣿⣿⣿⣿⣿⣿⡇⠀⠀⠀⠀⠀⣀⣀⣬⣽⣿⣿⣿⣿⣿⣿
⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⠀⠀⠀⠀⠈⠻⢿⣿⣿⡿⠟⠁⠀⠀⠀⢸⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿
⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣇⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⢸⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿
⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣷⣤⣤⣄⣀⡀⠀⠀⠀⠀⠀⠀⠀⠀⢸⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿
⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣷⣄⠀⠀⠀⠀⠀⠀⢸⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿
⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣇⠀⠀⠀⠀⠀⢸⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿
⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⡿⠟⠛⠉⠉⠛⠛⢿⣿⣿⠀⠀⠀⠀⠀⠸⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⡿
⠘⢿⣿⣿⣿⣿⣿⣿⣿⡿⠋⠀⠀⠀⠀⠀⠀⠀⠀⠈⢿⠀⠀⠀⠀⠀⠀⠙⢿⣿⣿⣿⣿⣿⣿⣿⠟⠁
  ⠈⠙⠛⠛⠛⠋⠁⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠉⠛⠛⠛⠛⠉⠁"##;
const LOGO_ROCKY: &str = r##"          __wgliliiligw_,
       _williiiiiiliilililw,
     _%iiiiiilililiiiiiiiiiii_
   .Qliiiililiiiiiiililililiilm.
  _iiiiiliiiiiililiiiiiiiiiiliil,
 .lililiiilililiiiilililililiiiii,
_liiiiiiliiiiiiiliiiiiF{iiiiiilili,
jliililiiilililiiili@`  ~ililiiiiiL
iiiliiiiliiiiiiili>`      ~liililii
liliiiliiilililii`         -9liiiil
iiiiiliiliiiiii~             "4lili
4ililiiiiilil~|      -w,       )4lf
-liiiiililiF'       _liig,       )'
 )iiiliii@`       _QIililig,
  )iiii>`       .Qliliiiililw
   )<>~       .mliiiiiliiiiiil,
            _gllilililiililii~
           giliiiiiiiiiiiiT`
          -^~lilili@~~'"##;
const LOGO_ALMA: &str = r##"         'c:.
        lkkkx, ..       ..   ,cc,
        okkkk:ckkx'  .lxkkx.okkkkd
        .:llcokkx'  :kkkxkko:xkkd,
      .xkkkkdood:  ;kx,  .lkxlll;
       xkkx.       xk'     xkkkkk:
       'xkx.       xd      .....,.
      .. :xkl'     :c      ..''..
    .dkx'  .:ldl:'. '  ':lollldkkxo;
  .''lkkko'                     ckkkx.
'xkkkd:kkd.       ..  ;'        :kkxo.
,xkkkd;kk'      ,d;    ld.   ':dkd::cc,
 .,,.;xkko'.';lxo.      dx,  :kkk'xkkkkc
     'dkkkkkxo:.        ;kx  .kkk:;xkkd.
       .....   .;dk:.   lkk.  :;,
             :kkkkkkkdoxkkx
              ,c,,;;;:xkkd.
                ;kkkkl...
                ;kkkkl
                 ,od;"##;
const LOGO_CENTOS: &str = r##"                 ..
               .PLTJ.
              <><><><>
     KKSSV' 4KKK LJ KKKL.'VSSKK
     KKV' 4KKKKK LJ KKKKAL 'VKK
     V' ' 'VKKKK LJ KKKKV' ' 'V
     .4MA.' 'VKK LJ KKV' '.4Mb.
   . KKKKKA.' 'V LJ V' '.4KKKKK .
 .4D KKKKKKKA.'' LJ ''.4KKKKKKK FA.
<QDD ++++++++++++  ++++++++++++ GFD>
 'VD KKKKKKKK'.. LJ ..'KKKKKKKK FV
   ' VKKKKK'. .4 LJ K. .'KKKKKV '
      'VK'. .4KK LJ KKA. .'KV'
     A. . .4KKKK LJ KKKKA. . .4
     KKA. 'KKKKK LJ KKKKK' .4KK
     KKSSA. VKKK LJ KKKV .4SSKK
              <><><><>
               'MKKM'
                 ''"##;
const LOGO_DEEPIN: &str = r##"             ............
         .';;;;;.       .,;,.
      .,;;;;;;;.       ';;;;;;;.
    .;::::::::'     .,::;;,''''',.
   ,'.::::::::    .;;'.          ';
  ;'  'cccccc,   ,' :: '..        .:
 ,,    :ccccc.  ;: .c, '' :.       ,;
.l.     cllll' ., .lc  :; .l'       l.
.c       :lllc  ;cl:  .l' .ll.      :'
.l        'looc. .   ,o:  'oo'      c,
.o.         .:ool::coc'  .ooo'      o.
 ::            .....   .;dddo      ;c
  l:...            .';lddddo.     ,o
   lxxxxxdoolllodxxxxxxxxxc      :l
    ,dxxxxxxxxxxxxxxxxxxl.     'o,
      ,dkkkkkkkkkkkkko;.    .;o;
        .;okkkkkdl;.    .,cl:.
            .,:cccccccc:,."##;
const LOGO_DEVUAN: &str = r##"   ..,,;;;::;,..
           `':ddd;:,.
                 `'dPPd:,.
                     `:b$$b`.
                        'P$$`
                         .$$$$
                         ;$$$$
                      .:P$$$$$$`
                  .,:b$$$$$$'
             .,:dP$$$$$$$$b:'
      .,:;db$$$$$$$$$$Pd'`
 ,db$$$$$$$$$$$$$$b:'`
:$$$$$$$$$$$$b:'`
 `$$$$d:''`
   `'''`"##;
const LOGO_ELEMENTARY: &str = r##"         eeeeeeeeeeeeeeeee
      eeeeeeeeeeeeeeeeeeeeeee
    eeeee  eeeeeeeeeeee   eeeee
  eeee   eeeee       eee     eeee
 eeee   eeee          eee     eeee
eee    eee            eee       eee
eee   eee            eee        eee
ee    eee           eeee       eeee
ee    eee         eeeee      eeeeee
ee    eee       eeeee      eeeee ee
eee   eeee   eeeeee      eeeee  eee
eee    eeeeeeeeee     eeeeee    eee
 eeeeeeeeeeeeeeeeeeeeeeee    eeeee
  eeeeeeee eeeeeeeeeeee      eeee
    eeeee                 eeeee
      eeeeeee         eeeeeee
         eeeeeeeeeeeeeeeee"##;
const LOGO_KUBUNTU: &str = r##"           `.:/ossyyyysso/:.
        .:oyyyyyyyyyyyyyyyyyyo:`
      -oyyyyyyyodMMyyyyyyyysyyyyo-
    -syyyyyyyyyydMMyoyyyydmMMyyyyys-
   oyyysdMysyyyydMMMMMMMMMMMMMyyyyyyyo
 `oyyyydMMMMysyysoooooodMMMMyyyyyyyyyo`
 oyyyyyydMMMMyyyyyyyyyyyysdMMysssssyyyo
-yyyyyyyydMysyyyyyyyyyyyyyysdMMMMMysyyy-
oyyyysoodMyyyyyyyyyyyyyyyyyyydMMMMysyyyo
yyysdMMMMMyyyyyyyyyyyyyyyyyyysosyyyyyyyy
yyysdMMMMMyyyyyyyyyyyyyyyyyyyyyyyyyyyyyy
oyyyyysosdyyyyyyyyyyyyyyyyyyydMMMMysyyyo
-yyyyyyyydMysyyyyyyyyyyyyyysdMMMMMysyyy-
 oyyyyyydMMMysyyyyyyyyyyysdMMyoyyyoyyyo
 `oyyyydMMMysyyyoooooodMMMMyoyyyyyyyyo
   oyyysyyoyyyysdMMMMMMMMMMMyyyyyyyyo
    -syyyyyyyyydMMMysyyydMMMysyyyys-
      -oyyyyyyydMMyyyyyyysosyyyyo-
        ./oyyyyyyyyyyyyyyyyyyo/.
           `.:/oosyyyysso/:.`"##;
const LOGO_MX: &str = r##"MMMMMMMMMMMMMMMMMMMMMMMMMMMMMMNMMMMMMMMM
MMMMMMMMMMNs..yMMMMMMMMMMMMMm: +NMMMMMMM
MMMMMMMMMN+    :mMMMMMMMMMNo` -dMMMMMMMM
MMMMMMMMMMMs.   `oNMMMMMMh- `sNMMMMMMMMM
MMMMMMMMMMMMN/    -hMMMN+  :dMMMMMMMMMMM
MMMMMMMMMMMMMMh-    +ms. .sMMMMMMMMMMMMM
MMMMMMMMMMMMMMMN+`   `  +NMMMMMMMMMMMMMM
MMMMMMMMMMMMMMNMMd:    .dMMMMMMMMMMMMMMM
MMMMMMMMMMMMm/-hMd-     `sNMMMMMMMMMMMMM
MMMMMMMMMMNo`   -` :h/    -dMMMMMMMMMMMM
MMMMMMMMMd:       /NMMh-   `+NMMMMMMMMMM
MMMMMMMNo`         :mMMN+`   `-hMMMMMMMM
MMMMMMh.            `oNMMd:    `/mMMMMMM
MMMMm/                -hMd-      `sNMMMM
MMNs`                   -          :dMMM
Mm:                                 `oMM
MMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMM"##;
const LOGO_PARROT: &str = r##"  `:oho/-`
`mMMMMMMMMMMMNmmdhy-
 dMMMMMMMMMMMMMMMMMMs`
 +MMsohNMMMMMMMMMMMMMm/
 .My   .+dMMMMMMMMMMMMMh.
  +       :NMMMMMMMMMMMMNo
           `yMMMMMMMMMMMMMm:
             /NMMMMMMMMMMMMMy`
              .hMMMMMMMMMMMMMN+
                  ``-NMMMMMMMMMd-
                     /MMMMMMMMMMMs`
                      mMMMMMMMsyNMN/
                      +MMMMMMMo  :sNh.
                      `NMMMMMMm     -o/
                       oMMMMMMM.
                       `NMMMMMM+
                        +MMd/NMh
                         mMm -mN`
                         /MM  `h:
                          dM`   .
                          :M-
                           d:
                           -+
                            -"##;
const LOGO_SLACKWARE: &str = r##"                  :::::::::
            :::::::::::::::::::
         :::::::::::::::::::::::::
       ::::::::cllcccccllllllll::::::
    :::::::::lc               dc:::::::
   ::::::::cl   clllccllll    oc:::::::::
  :::::::::o   lc::::::::co   oc::::::::::
 ::::::::::o    cccclc:::::clcc::::::::::::
 :::::::::::lc        cclccclc:::::::::::::
::::::::::::::lcclcc          lc::::::::::::
::::::::::cclcc:::::lccclc     oc:::::::::::
::::::::::o    l::::::::::l    lc:::::::::::
 :::::cll:o     clcllcccll     o:::::::::::
 :::::occ:o                  clc:::::::::::
  ::::ocl:ccslclccclclccclclc:::::::::::::
   :::oclcccccccccccccllllllllllllll:::::
    ::lcc1lcccccccccccccccccccccccco::::
      ::::::::::::::::::::::::::::::::
        ::::::::::::::::::::::::::::
           ::::::::::::::::::::::
                ::::::::::::"##;
const LOGO_SOLUS: &str = r##"            -```````````
          `-+/------------.`
       .---:mNo---------------.
     .-----yMMMy:---------------.
   `------oMMMMMm/----------------`
  .------/MMMMMMMN+----------------.
 .------/NMMMMMMMMm-+/--------------.
`------/NMMMMMMMMMN-:mh/-------------`
.-----/NMMMMMMMMMMM:-+MMd//oso/:-----.
-----/NMMMMMMMMMMMM+--mMMMh::smMmyo:--
----+NMMMMMMMMMMMMMo--yMMMMNo-:yMMMMd/.
.--oMMMMMMMMMMMMMMMy--yMMMMMMh:-yMMMy-`
`-sMMMMMMMMMMMMMMMMh--dMMMMMMMd:/Ny+y.
`-/+osyhhdmmNNMMMMMm-/MMMMMMMmh+/ohm+
  .------------:://+-/++++++oshddys:
   -hhhhyyyyyyyyyyyhhhhddddhysssso-
    `:ossssssyysssssssssssssssso:`
      `:+ssssssssssssssssssss+-
         `-/+ssssssssssso+/-`
              `.-----..`"##;
const LOGO_XUBUNTU: &str = r##"             __ygg@@@@@@@@@ggy__
         _yg@@@@@@@@@@@@@@@@@@@@@gy_
      _a@@@@@@@@@@@@@@@@@@@@@@@@@@@@@y_
    _a@@@@@@@@@@@@@@@@@@@@@@@#@@@@@@@@@g_
   a@@@@@@@@@@@@@###@@@@@@@@##@@@@##@@@@@k
  g@@@@@@@###@@@#####@@@@@@@##@@###@@@@@@@k
 a@@@@@@@@#####@#####@@@@@@##@@###@@@@@@@@@k
j@@@@@@@@@############@@@@@##@###@@@@@@@@@@@k
g@@@@@@@@@#####################@@@@@@@@@@@@@@
@@@@@@@@@##########################@@@@@@@@@@
0@@@@@@@@###########################@@@@@@@@@
~@@@@@@@############################@@@@@@@@F
 9@@@@@@##########################@@@@@@@@@P
  4@@@@@@######################@@@@@@@@@@@P
   ~@@@@@@################@@@@@@@@@@@@@@@F
    `4@@@@@@#######@@@@@@@@@@@@@@@@@@@@P`
      `~@@@@@@@@@@@@@@@@@@@@@@@@@@@@@F`
         ~~4@@@@@@@@@@@@@@@@@@@@@P~~
             `~~=R@@@@@@@@@P=~~~"##;
const LOGO_ZORIN: &str = r##"        `osssssssssssssssssssso`
       .osssssssssssssssssssssso.
      .+oooooooooooooooooooooooo+.


  `::::::::::::::::::::::.         .:`
 `+ssssssssssssssssss+:.`     `.:+ssso`
.ossssssssssssssso/.       `-+ossssssso.
ssssssssssssso/-`      `-/osssssssssssss
.ossssssso/-`      .-/ossssssssssssssso.
 `+sss+:.      `.:+ssssssssssssssssss+`
  `:.         .::::::::::::::::::::::`


      .+oooooooooooooooooooooooo+.
       -osssssssssssssssssssssso-
        `osssssssssssssssssssso`"##;
const LOGO_LUBUNTU: &str = r##"           `.:/ossyyyysso/:.
        `.:yyyyyyyyyyyyyyyyyy:.`
      .:yyyyyyyyyyyyyyyyyyyyyyyy:.
    .:yyyyyyyyyyyyyyyyyyyyyyyyyyyy:.
   -yyyyyyyyyyyyyy+hNMMMNh+yyyyyyyyy-
  :yymNy+yyyyyyyy+Nmso++smMdhyysoo+yy:
 -yy+MMMmmyyyyyyyhhyyyyyyyyyyyyyyyyyyy-
.yyyyNMNyyshhsyyy+oyyyyyyyyyyyyyyyyyyyy."##;

pub const BUILTIN_LOGOS: &[BuiltinLogo] = &[
    BuiltinLogo { name: "Arch", aliases: &["archlinux"], lines: LOGO_ARCH, color: "36" },
    BuiltinLogo { name: "Arch_small", aliases: &["archsmall", "arch_small"], lines: LOGO_ARCH_SMALL, color: "36" },
    BuiltinLogo { name: "Debian", aliases: &["debian"], lines: LOGO_DEBIAN, color: "31" },
    BuiltinLogo { name: "Ubuntu", aliases: &["ubuntu"], lines: LOGO_UBUNTU, color: "31" },
    BuiltinLogo { name: "Fedora", aliases: &["fedora"], lines: LOGO_FEDORA, color: "34" },
    BuiltinLogo { name: "Manjaro", aliases: &["manjaro"], lines: LOGO_MANJARO, color: "32" },
    BuiltinLogo { name: "Tux", aliases: &["tux", "linux"], lines: LOGO_TUX, color: "33" },
    BuiltinLogo { name: "NixOS", aliases: &["nixos", "nix"], lines: LOGO_NIXOS, color: "34" },
    BuiltinLogo { name: "Alpine", aliases: &["alpine"], lines: LOGO_ALPINE, color: "34" },
    BuiltinLogo { name: "Gentoo", aliases: &["gentoo"], lines: LOGO_GENTOO, color: "35" },
    BuiltinLogo { name: "openSUSE", aliases: &["opensuse", "suse"], lines: LOGO_OPENSUSE, color: "32" },
    BuiltinLogo { name: "LinuxMint", aliases: &["linuxmint", "mint"], lines: LOGO_LINUXMINT, color: "32" },
    BuiltinLogo { name: "Pop", aliases: &["pop", "popos", "pop!_os"], lines: LOGO_POP, color: "36" },
    BuiltinLogo { name: "Kali", aliases: &["kali"], lines: LOGO_KALI, color: "34" },
    BuiltinLogo { name: "Void", aliases: &["void"], lines: LOGO_VOID, color: "32" },
    BuiltinLogo { name: "Raspbian", aliases: &["raspbian", "raspberrypi"], lines: LOGO_RASPBIAN, color: "31" },
BuiltinLogo { name: "EndeavourOS", aliases: &["endeavour", "endeavouros", "eos"], lines: LOGO_ENDEAVOUR, color: "36" },
    BuiltinLogo { name: "CachyOS", aliases: &["cachy", "cachyos"], lines: LOGO_CACHY, color: "36" },
    BuiltinLogo { name: "Garuda", aliases: &["garuda", "garuda-linux", "garudalinux"], lines: LOGO_GARUDA, color: "35" },
    BuiltinLogo { name: "artix", aliases: &["artix", "artixlinux"], lines: LOGO_ARTIX, color: "36" },
    BuiltinLogo { name: "arco", aliases: &["arco", "arcolinux"], lines: LOGO_ARCO, color: "34" },
    BuiltinLogo { name: "nobara", aliases: &["nobara", "nobaralinux"], lines: LOGO_NOBARA, color: "31" },
    BuiltinLogo { name: "rocky", aliases: &["rocky", "rockylinux", "rocky-linux"], lines: LOGO_ROCKY, color: "32" },
    BuiltinLogo { name: "Almalinux", aliases: &["alma", "almalinux"], lines: LOGO_ALMA, color: "32" },
    BuiltinLogo { name: "CentOS", aliases: &["centos", "centosstream"], lines: LOGO_CENTOS, color: "35" },
    BuiltinLogo { name: "Deepin", aliases: &["deepin"], lines: LOGO_DEEPIN, color: "34" },
    BuiltinLogo { name: "Devuan", aliases: &["devuan"], lines: LOGO_DEVUAN, color: "35" },
    BuiltinLogo { name: "Elementary", aliases: &["elementary", "elementaryos"], lines: LOGO_ELEMENTARY, color: "36" },
    BuiltinLogo { name: "Kubuntu", aliases: &["kubuntu", "kubuntu-linux", "kde-ubuntu"], lines: LOGO_KUBUNTU, color: "34" },
    BuiltinLogo { name: "MX", aliases: &["mx", "mxlinux", "mx-linux"], lines: LOGO_MX, color: "34" },
    BuiltinLogo { name: "Parrot", aliases: &["parrot", "parrotos"], lines: LOGO_PARROT, color: "32" },
    BuiltinLogo { name: "Slackware", aliases: &["slackware"], lines: LOGO_SLACKWARE, color: "34" },
    BuiltinLogo { name: "Solus", aliases: &["solus", "solus-linux"], lines: LOGO_SOLUS, color: "36" },
    BuiltinLogo { name: "Xubuntu", aliases: &["xubuntu"], lines: LOGO_XUBUNTU, color: "34" },
    BuiltinLogo { name: "Zorin", aliases: &["zorin", "zorinos"], lines: LOGO_ZORIN, color: "34" },
    BuiltinLogo { name: "lubuntu", aliases: &["lubuntu"], lines: LOGO_LUBUNTU, color: "34" },
];

pub fn all_builtin_logos() -> Vec<&'static BuiltinLogo> {
    let mut logos: Vec<&'static BuiltinLogo> =
        BUILTIN_LOGOS.iter().chain(EXTRA_LOGOS.iter()).collect();
    logos.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then_with(|| a.name.cmp(b.name))
    });
    logos
}

pub fn find_builtin(name: &str) -> Option<&'static BuiltinLogo> {
    let needle = name.trim();
    if needle.is_empty() {
        return None;
    }
    BUILTIN_LOGOS
        .iter()
        .chain(EXTRA_LOGOS.iter())
        .find(|logo| {
            logo.name.eq_ignore_ascii_case(needle)
                || logo.aliases.iter().any(|alias| alias.eq_ignore_ascii_case(needle))
        })
}

fn normalize_id(value: &str) -> String {
    value
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

pub fn auto_logo_for_distro(os_id: &str, id_like: &str) -> &'static str {
    let id = os_id.trim().to_ascii_lowercase();
    match id.as_str() {
        "arch" | "archarm" => "Arch",
        "endeavouros" => "EndeavourOS",
        "cachyos" => "CachyOS",
        "garuda" => "Garuda",
        "artix" => "artix",
        "arcolinux" => "arco",
        "manjaro" => "Manjaro",
        "debian" => "Debian",
        "devuan" => "Devuan",
        "ubuntu" => "Ubuntu",
        "kubuntu" => "Kubuntu",
        "xubuntu" => "Xubuntu",
        "lubuntu" => "lubuntu",
        "linuxmint" | "lmde" => "LinuxMint",
        "pop" => "Pop",
        "elementary" | "elementaryos" => "Elementary",
        "zorin" => "Zorin",
        "mx" | "mxlinux" => "MX",
        "kali" => "Kali",
        "parrot" => "Parrot",
        "raspbian" => "Raspbian",
        "deepin" => "Deepin",
        "fedora" => "Fedora",
        "nobara" => "nobara",
        "rhel" | "centos" | "centosstream" => "CentOS",
        "almalinux" | "alma" => "Almalinux",
        "rocky" | "rockylinux" => "rocky",
        "alpine" => "Alpine",
        "nixos" => "NixOS",
        "gentoo" => "Gentoo",
        "solus" => "Solus",
        "slackware" => "Slackware",
        "opensuse" | "opensuse-leap" | "opensuse-tumbleweed" | "suse" | "sles" => "openSUSE",
        "void" => "Void",
        _ => {
            if let Some(logo) = find_builtin(&id) {
                return logo.name;
            }
            let norm = normalize_id(&id);
            if !norm.is_empty() {
                if let Some(logo) = all_builtin_logos().into_iter().find(|logo| {
                    normalize_id(logo.name) == norm
                        || logo.aliases.iter().any(|a| normalize_id(a) == norm)
                }) {
                    return logo.name;
                }
            }
            let likes: Vec<&str> = id_like.split_whitespace().collect();
            for token in &likes {
                if let Some(logo) = find_builtin(token) {
                    return logo.name;
                }
            }
            if likes.contains(&"arch") { return "Arch"; }
            if likes.contains(&"debian") { return "Debian"; }
            if likes.contains(&"ubuntu") { return "Ubuntu"; }
            if likes.contains(&"fedora") || likes.contains(&"rhel") { return "Fedora"; }
            if likes.contains(&"suse") || likes.contains(&"opensuse") { return "openSUSE"; }
            if likes.contains(&"alpine") { return "Alpine"; }
            "Tux"
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn all_builtin_logos_are_unique_sorted_and_resolvable() {
        let mut seen = HashSet::new();
        let mut prev: Option<String> = None;
        for logo in all_builtin_logos() {
            assert!(!logo.lines.trim().is_empty(), "logo kosong: {}", logo.name);
            assert!(
                seen.insert(logo.name.to_ascii_lowercase()),
                "nama logo duplikat: {}",
                logo.name
            );
            let key = logo.name.to_lowercase();
            if let Some(last) = &prev {
                assert!(last <= &key, "logo tidak urut abjad: {last} > {key}");
            }
            prev = Some(key);
            assert!(
                find_builtin(logo.name).is_some_and(|found| found.name == logo.name),
                "logo gagal di-resolve: {}",
                logo.name
            );
        }
        assert!(seen.len() >= 500);
    }

    #[test]
    fn auto_logo_matches_known_and_extra_distros() {
        assert_eq!(auto_logo_for_distro("arch", ""), "Arch");
        assert_eq!(auto_logo_for_distro("endeavouros", ""), "EndeavourOS");
        assert_eq!(auto_logo_for_distro("cachyos", ""), "CachyOS");
        assert_eq!(auto_logo_for_distro("unknown", "arch"), "Arch");
    }
}
