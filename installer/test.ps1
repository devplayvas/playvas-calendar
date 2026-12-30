# Installs, uses, installs again over a calendar that runs, and removes the program. Only for the computers of GitHub, which are thrown away afterwards.
param([string]$Setup)
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted') { throw 'not a computer of GitHub' }
function check($what, $ok) { if ($ok) { "ok      $what" } else { throw "FAILED  $what" } }
function wait($what, $for) { for ($i = 0; $i -lt 100; $i++) { if (& $for) { "ok      $what"; return }; Start-Sleep -Milliseconds 200 }; throw "FAILED  $what" }
function install($options) { $p = Start-Process $Setup -ArgumentList $options -PassThru -Wait; $p.ExitCode }
$dir = "$env:LOCALAPPDATA\Programs\Playvas Calendar"; $exe = "$dir\PlayvasCalendar.exe"; $db = "$env:LOCALAPPDATA\Playvas\Calendar\calendar.db"
$entry = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\PlayvasCalendar'; $run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$link = "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Playvas Calendar.lnk"
function started { (Get-ItemProperty $run -ErrorAction SilentlyContinue).PlayvasCalendar }

check 'installs' ((install '/S') -eq 0)
check 'files' ((Test-Path $exe) -and (Test-Path "$dir\LICENSE") -and (Test-Path "$dir\THIRD-PARTY-NOTICES.txt"))
$version = (Get-Item $exe).VersionInfo.FileVersion
check "version $version is entered" ((Get-ItemProperty $entry).DisplayVersion -eq $version)
check 'link in the start menu' ((New-Object -ComObject WScript.Shell).CreateShortcut($link).TargetPath -eq $exe)
check 'nothing to quit' ((Start-Process $exe -ArgumentList '--quit' -PassThru -Wait).ExitCode -eq 0)

$first = Start-Process $exe -PassThru
wait 'the calendar stores its entries' { Test-Path $db }
Start-Sleep 3
check 'the calendar runs' (-not $first.HasExited)
New-Item $run -Force -ErrorAction SilentlyContinue | Out-Null
Set-ItemProperty $run PlayvasCalendar "`"$exe`""
check 'installs over a calendar that runs' ((install '/S') -eq 0)
check 'the calendar has left' $first.HasExited
check 'it left in the regular way' ($first.ExitCode -eq 0)

# A newer one is kept
Set-ItemProperty $entry DisplayVersion '99.0.0'
check 'an older version is refused' ((install '/S') -eq 2)
Set-ItemProperty $entry DisplayVersion $version

$second = Start-Process $exe -PassThru
Start-Sleep 3
check 'the calendar runs again' (-not $second.HasExited)
check 'it still starts with Windows' ((started) -eq "`"$exe`"")
$size = (Get-Item $db).Length
Start-Process "$dir\uninstall.exe" -ArgumentList '/S' -Wait
wait 'the program is removed' { -not (Test-Path $dir) -and -not (Test-Path $entry) -and -not (Test-Path $link) }
check 'the calendar has left before' $second.HasExited
check 'nothing starts with Windows' (-not (started))
check 'the entries stay' ((Test-Path $db) -and (Get-Item $db).Length -ge $size)
