#!/usr/bin/env bash
# Builds PlayvasCalendar.exe for Windows and makes sure that it holds no path of the computer it was built on.
# What Google knows the program by is read from .env (see .env.example). With TEST_SERVER=<address>:8099 it is built
# into target/test instead, and asks only that server for everything. Such a program is never given to anybody.
set -euo pipefail
[ -f "$HOME/.cargo/env" ] && source "$HOME/.cargo/env"
cd "$(dirname "$0")/.."
export XWIN_ACCEPT_LICENSE=1
export RUSTFLAGS="--remap-path-prefix=$PWD=calendar --remap-path-prefix=$HOME/.cargo=cargo --remap-path-prefix=$HOME=home"
target=target/publish
unset PLAYVAS_CALENDAR_TEST_SERVER PLAYVAS_CALENDAR_GOOGLE_CLIENT_ID PLAYVAS_CALENDAR_GOOGLE_CLIENT_SECRET
if [ -n "${TEST_SERVER:-}" ]; then
  target=target/test
  export PLAYVAS_CALENDAR_TEST_SERVER="$TEST_SERVER" PLAYVAS_CALENDAR_GOOGLE_CLIENT_ID=test.example PLAYVAS_CALENDAR_GOOGLE_CLIENT_SECRET=test
elif [ -f .env ]; then
  while read -r line || [ -n "$line" ]; do
    name="${line%%=*}"; value="${line#*=}"; value="${value%$'\r'}"
    case "$name" in PLAYVAS_CALENDAR_GOOGLE_CLIENT_ID | PLAYVAS_CALENDAR_GOOGLE_CLIENT_SECRET) export "$name=$value" ;; esac
  done < .env
  # Whoever uses Google Drive already would lose it with such a program
  for name in PLAYVAS_CALENDAR_GOOGLE_CLIENT_ID PLAYVAS_CALENDAR_GOOGLE_CLIENT_SECRET; do
    [[ "${!name:-}" =~ ^[A-Za-z0-9._-]+$ ]] || { echo ".env: $name is missing or not a plain value" >&2; exit 1; }
  done
else
  echo "without .env: built without Google Drive" >&2
fi
cargo xwin build -q --release --target x86_64-pc-windows-msvc --target-dir "$target" -p playvas-calendar
exe=$target/x86_64-pc-windows-msvc/release/PlayvasCalendar.exe
if grep -aqiE "$(basename "$HOME")|/home/" "$exe" || iconv -f utf-16le -t utf-8 -c "$exe" | grep -aqiE "/home/"; then
  echo "the program contains a path of this computer" >&2; exit 1
fi
echo "$exe"
