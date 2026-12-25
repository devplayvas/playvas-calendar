#!/usr/bin/env bash
# Renders images without a window (shot), or checks layouts (check) and colours (contrast).
set -euo pipefail
[ -f "$HOME/.cargo/env" ] && source "$HOME/.cargo/env"
cd "$(dirname "$0")/.."
XWIN_ACCEPT_LICENSE=1 cargo xwin build -q --release --target x86_64-pc-windows-msvc -p playvas-calendar-preview
exe=target/x86_64-pc-windows-msvc/release/playvas-calendar-preview.exe
mode="$1"; shift
if [ "$mode" = shot ] || [ "$mode" = icon ] || [ "$mode" = panel ]; then out="$1"; shift; mkdir -p "$out"; "$exe" "$mode" "$(wslpath -w "$out")" "$@"; elif [ "$mode" = check ]; then
  # Every theme on its own, at the same time
  jobs=(); for n in 0 1 2 3 4 5; do "$exe" check $n & jobs+=($!); done
  bad=0; for j in "${jobs[@]}"; do wait "$j" || bad=1; done; exit $bad
elif [ "$mode" = faces ]; then
  # <folder with the typefaces> <output folder>: all free ones and those of this computer, six at a time
  mkdir -p "$2"; jobs=(); for n in 0 1 2 3 4 5; do "$exe" faces "$(wslpath -w "$1")" "$(wslpath -w "$2")" $n 6 & jobs+=($!); done
  bad=0; for j in "${jobs[@]}"; do wait "$j" || bad=1; done; exit $bad
else "$exe" "$mode"; fi
