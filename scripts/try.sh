#!/usr/bin/env bash
# Starts the built calendar with its own test entries (start), stops it (stop), or drives it (anything else, see drive.ps1).
set -euo pipefail
cd "$(dirname "$0")/.."
T="$(wslpath "$(cmd.exe /c 'echo %TEMP%' 2>/dev/null | tr -d '\r')")/playvas-calendar-test"; mkdir -p "$T"; W="$(wslpath -w "$T")"
cp scripts/drive.ps1 "$T/"
run() { powershell.exe -NoProfile -ExecutionPolicy Bypass "$@" 2>&1 | tr -d '\r'; }
drive() { run -File "$W\\drive.ps1" -Folder "$W" -Steps "$1"; }
case "$1" in
  start) cp target/publish/x86_64-pc-windows-msvc/release/PlayvasCalendar.exe "$T/"
    run -Command "\$p = Start-Process '$W\\PlayvasCalendar.exe' -ArgumentList '--data','$W\\data' -PassThru; \$p.Id | Set-Content '$W\\pid.txt'; Start-Sleep -Milliseconds 700; if (\$p.HasExited) { 'exited' } else { \"running \$(\$p.Id)\" }" ;;
  stop) # The regular way out, so that a stop is also a test of leaving cleanly
    drive "hub 16 0 0" || true
    run -Command "\$i = Get-Content '$W\\pid.txt'; Start-Sleep -Milliseconds 300; if (Get-Process -Id \$i -ErrorAction SilentlyContinue) { 'still running' } else { 'stopped' }" ;;
  *) drive "$1" ;;
esac
