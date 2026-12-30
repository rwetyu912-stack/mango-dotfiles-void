# ryuper sebagai editor default
if not contains -- /home/topi/.local/bin $PATH
    set -gx PATH /home/topi/.local/bin $PATH
end
set -gx EDITOR ryuper
set -gx VISUAL ryuper
set -gx SUDO_EDITOR ryuper
