# Lists the notifications on the screen and presses a button of one, through the accessibility interface instead of the mouse.
param([string]$Button, [string]$Shot, [int]$Wait = 0, [string]$Title)
[Console]::OutputEncoding = [Text.Encoding]::UTF8
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Drawing
$ui = [Windows.Automation.AutomationElement]; $all = [Windows.Automation.Condition]::TrueCondition
Add-Type 'using System; using System.Runtime.InteropServices; public static class F { [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern IntPtr FindWindowExW(IntPtr p, IntPtr a, string c, string t); [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h); public static IntPtr Next(IntPtr h) { return FindWindowExW(IntPtr.Zero, h, "Windows.UI.Core.CoreWindow", null); } }'
# The window of notifications is not listed below the root element
function find() { $h = [IntPtr]::Zero; while (($h = [F]::Next($h)) -ne [IntPtr]::Zero) { if (-not [F]::IsWindowVisible($h)) { continue }
  foreach ($t in $ui::FromHandle($h).FindAll('Descendants', (New-Object Windows.Automation.PropertyCondition($ui::ClassNameProperty, 'FlexibleToastView')))) {
    $names = @($t.FindAll('Descendants', $all) | Where-Object { $_.Current.ClassName -eq 'TextBlock' } | ForEach-Object { $_.Current.Name }); if ($names -contains 'Playvas Calendar' -and (-not $Title -or $names -match $Title)) { ,@($t, $names) } } } }
$until = (Get-Date).AddSeconds($Wait)
do { $found = @(find); if ($found.Count) { break }; Start-Sleep -Milliseconds 400 } while ((Get-Date) -lt $until)
"$(Get-Date -Format HH:mm:ss) notifications: $($found.Count)"
foreach ($f in $found) { "  $($f[1] -join ' | ')" }
if (-not $found.Count) { exit }
$t = $found[0][0]
if ($Shot) { Start-Sleep -Milliseconds 700; $r = $t.Current.BoundingRectangle; $b = New-Object Drawing.Bitmap([int]$r.Width, [int]$r.Height); $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen([int]$r.X, [int]$r.Y, 0, 0, $b.Size); $b.Save($Shot) }
if ($Button -eq 'open') { $t.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke(); 'opened' }
elseif ($Button) { $e = $t.FindFirst('Descendants', (New-Object Windows.Automation.AndCondition((New-Object Windows.Automation.PropertyCondition($ui::NameProperty, $Button)), (New-Object Windows.Automation.PropertyCondition($ui::ControlTypeProperty, [Windows.Automation.ControlType]::Button))))); if ($e) { $e.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke(); "pressed $Button" } else { "no button $Button" } }
