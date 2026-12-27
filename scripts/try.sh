#!/usr/bin/env bash
# With BUILD=test it is the one that was built with TEST_SERVER (see build.sh).
# With TWIN=-2 it is a second one, as on another computer. With ASIDE=1 the calendar is started and driven on a desktop that is never shown.
# Starts the built calendar with its own test entries (start), or as the user does (open), stops it (stop), answers its notifications (toast, see toast.ps1), or drives it (anything else, see drive.ps1).
set -euo pipefail
cd "$(dirname "$0")/.."
T="$(wslpath "$(cmd.exe /c 'echo %TEMP%' 2>/dev/null | tr -d '\r')")/playvas-calendar-test${TWIN:-}"; mkdir -p "$T"; W="$(wslpath -w "$T")"
cp scripts/drive.ps1 "$T/"
run() { powershell.exe -NoProfile -ExecutionPolicy Bypass "$@" 2>&1 | tr -d '\r'; }
drive() { if [ -n "${ASIDE:-}" ]; then cp scripts/aside.ps1 "$T/"; printf '%s' "$1" > "$T/steps.txt"
    run -File "$W\\aside.ps1" -Line "cmd /c powershell -NoProfile -ExecutionPolicy Bypass -Command \"& '$W\\drive.ps1' -Folder '$W' -Steps (Get-Content -Raw -Encoding UTF8 '$W\\steps.txt')\" > \"$W\\said.txt\" 2>&1" -Out "$W\\said.txt"; return; fi
  run -File "$W\\drive.ps1" -Folder "$W" -Steps "$1"; }
case "$1" in
  start) cp target/${BUILD:-publish}/x86_64-pc-windows-msvc/release/PlayvasCalendar.exe "$T/"
    if [ -n "${ASIDE:-}" ]; then cp scripts/aside.ps1 "$T/"; run -File "$W\\aside.ps1" -Leave -Line "\"$W\\PlayvasCalendar.exe\" --data \"$W\\data\"" | tee "$T/pid.txt"; exit; fi
    run -Command "\$p = Start-Process '$W\\PlayvasCalendar.exe' -ArgumentList '--data','$W\\data' -PassThru; \$p.Id | Set-Content '$W\\pid.txt'; Start-Sleep -Milliseconds 700; if (\$p.HasExited) { 'exited' } else { \"running \$(\$p.Id)\" }" ;;
  open) # Through Explorer, as the user starts it. Programs started from packaged apps get a registry and folders of their own.
    cp target/${BUILD:-publish}/x86_64-pc-windows-msvc/release/PlayvasCalendar.exe "$T/"
    run -Command "\$l = (New-Object -ComObject WScript.Shell).CreateShortcut('$W\\test.lnk'); \$l.TargetPath = '$W\\PlayvasCalendar.exe'; \$l.Arguments = '--data $W\\data'; \$l.Save(); explorer.exe '$W\\test.lnk'; Start-Sleep -Milliseconds 1500; \$p = Get-Process PlayvasCalendar | Where-Object Path -eq '$W\\PlayvasCalendar.exe'; \$p.Id | Set-Content '$W\\pid.txt'; \"running \$(\$p.Id)\"" ;;
  toast) cp scripts/toast.ps1 "$T/"; run -File "$W\\toast.ps1" "${@:2}" ;;
  stop) # The regular way out, so that a stop is also a test of leaving cleanly
    drive "hub 16 0 0" || true
    run -Command "\$i = Get-Content '$W\\pid.txt'; Start-Sleep -Milliseconds 300; if (Get-Process -Id \$i -ErrorAction SilentlyContinue) { 'still running' } else { 'stopped' }" ;;
  *) drive "$1" ;;
esac
