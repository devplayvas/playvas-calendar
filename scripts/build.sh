#!/usr/bin/env bash
# Builds PlayvasCalendar.exe for Windows and makes sure that it holds no path of the computer it was built on.
set -euo pipefail
[ -f "$HOME/.cargo/env" ] && source "$HOME/.cargo/env"
cd "$(dirname "$0")/.."
export XWIN_ACCEPT_LICENSE=1
export RUSTFLAGS="--remap-path-prefix=$PWD=calendar --remap-path-prefix=$HOME/.cargo=cargo --remap-path-prefix=$HOME=home"
cargo xwin build -q --release --target x86_64-pc-windows-msvc --target-dir target/publish -p playvas-calendar
exe=target/publish/x86_64-pc-windows-msvc/release/PlayvasCalendar.exe
if grep -aqiE "$(basename "$HOME")|/home/" "$exe" || iconv -f utf-16le -t utf-8 -c "$exe" | grep -aqiE "/home/"; then
  echo "the program contains a path of this computer" >&2; exit 1
fi
echo "$exe"
