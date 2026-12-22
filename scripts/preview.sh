#!/usr/bin/env bash
# Renders images without a window (shot), or checks layouts (check) and colours (contrast).
set -euo pipefail
[ -f "$HOME/.cargo/env" ] && source "$HOME/.cargo/env"
cd "$(dirname "$0")/.."
XWIN_ACCEPT_LICENSE=1 cargo xwin build -q --release --target x86_64-pc-windows-msvc -p playvas-calendar-preview
exe=target/x86_64-pc-windows-msvc/release/playvas-calendar-preview.exe
# DirectWrite cannot open fonts from a WSL path, so they are copied to a Windows folder.
fonts="$(wslpath "$(cmd.exe /c 'echo %TEMP%' 2>/dev/null | tr -d '\r')")/playvas-calendar-fonts"
mkdir -p "$fonts"; cp -u assets/fonts/*.otf "$fonts/"
mode="$1"; shift
if [ "$mode" = shot ]; then out="$1"; shift; mkdir -p "$out"; "$exe" shot "$(wslpath -w "$fonts")" "$(wslpath -w "$out")" "$@"; else "$exe" "$mode" "$(wslpath -w "$fonts")"; fi
