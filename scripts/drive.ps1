# Drives a running calendar with window messages only: the mouse and keyboard of the user stay untouched.
param([string]$Folder, [string]$Steps)
[Console]::OutputEncoding = [Text.Encoding]::UTF8
Add-Type -ReferencedAssemblies System.Drawing @'
using System; using System.Text; using System.Drawing; using System.Runtime.InteropServices; using System.Collections.Generic;
public static class D {
  public delegate bool P(IntPtr h, IntPtr l);
  [StructLayout(LayoutKind.Sequential)] public struct R { public int L, T, Rr, B; }
  [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr c);
  [DllImport("user32.dll")] static extern bool EnumWindows(P p, IntPtr l);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetWindowTextW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint p);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern IntPtr GetWindow(IntPtr h, uint c);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern IntPtr SendMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll", CharSet=CharSet.Unicode, EntryPoint="SendMessageW")] public static extern IntPtr SendText(IntPtr h, uint m, IntPtr w, string l);
  [DllImport("user32.dll", CharSet=CharSet.Unicode, EntryPoint="SendMessageW")] public static extern IntPtr GetText(IntPtr h, uint m, IntPtr w, StringBuilder l);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindowExW(IntPtr p, IntPtr a, string c, string t);
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr a, int x, int y, int w, int t, uint f);
  [DllImport("user32.dll")] public static extern int GetWindowLongW(IntPtr h, int i);
  [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
  [DllImport("user32.dll")] static extern bool PrintWindow(IntPtr h, IntPtr dc, uint f);
  public static string Class(IntPtr h) { var s = new StringBuilder(64); GetClassNameW(h, s, 64); return s.ToString(); }
  public static List<IntPtr> Of(uint pid) { var l = new List<IntPtr>(); EnumWindows((h, x) => { uint p; GetWindowThreadProcessId(h, out p); if (p == pid) l.Add(h); return true; }, IntPtr.Zero); return l; }
  public static List<IntPtr> All() { var l = new List<IntPtr>(); EnumWindows((h, x) => { l.Add(h); return true; }, IntPtr.Zero); return l; }
  public static void Shot(IntPtr h, string file) {
    R r; GetWindowRect(h, out r); int w = r.Rr - r.L, t = r.B - r.T;
    using (var b = new Bitmap(w, t, System.Drawing.Imaging.PixelFormat.Format32bppArgb)) { using (var g = Graphics.FromImage(b)) { var dc = g.GetHdc(); PrintWindow(h, dc, 2); g.ReleaseHdc(dc); } b.Save(file); }
  }
}
'@
[void][D]::SetProcessDpiAwarenessContext([IntPtr](-4))
$id = (Get-Content "$Folder\pid.txt") -as [uint32]
function win($c) { foreach ($h in [D]::Of($id)) { if ([D]::Class($h) -eq $c) { return $h } }; [IntPtr]::Zero }
function edit() { $e = win 'PlayvasCalendarEditor'; if ($e -eq [IntPtr]::Zero) { return $e }; [D]::FindWindowExW($e, [IntPtr]::Zero, 'EDIT', $null) }
function xy($x, $y) { [IntPtr](($y -shl 16) -bor ($x -band 0xffff)) }
$cal = win 'PlayvasCalendar'
function rect($h) { $r = New-Object D+R; [void][D]::GetWindowRect($h, [ref]$r); $r }
function order() { $n = 0; $desk = -1; $me = -1; $below = 0; foreach ($h in [D]::All()) { if (-not [D]::IsWindowVisible($h)) { continue }; $c = [D]::Class($h); if ($h -eq $cal) { $me = $n } elseif ($c -eq 'Progman' -and $desk -lt 0) { $desk = $n } elseif ($me -ge 0 -and $desk -lt 0) { $below++; "    under the calendar: $c" }; $n++ }; "z: calendar $me, desktop $desk, windows between $below, front $([D]::Class([D]::GetForegroundWindow()))" }
foreach ($s in $Steps -split ';') {
  $a = $s.Trim() -split ' ', 4
  switch ($a[0]) {
    'shot' { [D]::Shot($cal, "$Folder\$($a[1]).png") }
    'eshot' { $e = win 'PlayvasCalendarEditor'; if ($e -ne [IntPtr]::Zero) { [D]::Shot($e, "$Folder\$($a[1]).png") } else { 'no editor' } }
    'info' { $r = rect $cal; "calendar $($r.L),$($r.T) $($r.Rr-$r.L)x$($r.B-$r.T) dpi $([D]::GetDpiForWindow($cal)) visible $([D]::IsWindowVisible($cal)) ex 0x$('{0:x}' -f [D]::GetWindowLongW($cal,-20))"; order }
    'click' { [void][D]::PostMessageW($cal, 0x201, [IntPtr]1, (xy ([int]$a[1]) ([int]$a[2]))); [void][D]::PostMessageW($cal, 0x202, [IntPtr]0, (xy ([int]$a[1]) ([int]$a[2]))) }
    'down' { [void][D]::SendMessageW($cal, 0x201, [IntPtr]1, (xy ([int]$a[1]) ([int]$a[2]))) }
    'to' { [void][D]::SendMessageW($cal, 0x200, [IntPtr]1, (xy ([int]$a[1]) ([int]$a[2]))) }
    'up' { [void][D]::SendMessageW($cal, 0x202, [IntPtr]0, (xy ([int]$a[1]) ([int]$a[2]))) }
    'glide' { # drags to a point in small steps and measures each step including drawing
      $n, $x, $y = [int[]]$a[1..3]; $t = [Diagnostics.Stopwatch]::StartNew(); $worst = 0
      for ($i = 1; $i -le $n; $i++) { $k = $t.Elapsed.TotalMilliseconds; [void][D]::SendMessageW($cal, 0x200, [IntPtr]1, (xy ([int]($x * $i / $n)) ([int]($y * $i / $n)))); $worst = [math]::Max($worst, $t.Elapsed.TotalMilliseconds - $k) }
      "drag: $([math]::Round($t.Elapsed.TotalMilliseconds / $n, 1)) ms on average, $([math]::Round($worst, 1)) ms at most" }
    'double' { [void][D]::PostMessageW($cal, 0x203, [IntPtr]1, (xy ([int]$a[1]) ([int]$a[2]))) }
    'wheel' { [void][D]::PostMessageW($cal, 0x20a, [IntPtr]((([int]$a[1]) -shl 16) -bor [int]$a[2]), [IntPtr]0) }
    'size' { [void][D]::SetWindowPos($cal, [IntPtr]::Zero, 0, 0, [int]$a[1], [int]$a[2], 0x16) }
    'move' { [void][D]::SetWindowPos($cal, [IntPtr]::Zero, [int]$a[1], [int]$a[2], 0, 0, 0x15) }
    'text' { $e = edit; [void][D]::SendText($e, 0xC, [IntPtr]0, ($s.Trim().Substring(5) -replace '\\n', "`r`n")) }
    'type' { $e = edit; foreach ($c in $s.Trim().Substring(5).ToCharArray()) { [void][D]::SendMessageW($e, 0x102, [IntPtr][int]$c, [IntPtr]1) } }
    'read' { $e = edit; if ($e -ne [IntPtr]::Zero) { $b = New-Object Text.StringBuilder 4000; [void][D]::GetText($e, 0xD, [IntPtr]4000, $b); "text: $($b.ToString() -replace "`r`n", ' / ')" } else { 'no editor' } }
    'eclick' { $e = win 'PlayvasCalendarEditor'; [void][D]::PostMessageW($e, 0x201, [IntPtr]1, (xy ([int]$a[1]) ([int]$a[2]))) }
    'eclose' { [void][D]::PostMessageW((win 'PlayvasCalendarEditor'), 0x10, [IntPtr]0, [IntPtr]0) }
    'hub' { [void][D]::PostMessageW((win 'PlayvasCalendarHub'), [uint32]$a[1], [IntPtr]([int]$a[2]), [IntPtr]([int]$a[3])) }
    'post' { [void][D]::PostMessageW($cal, [uint32]$a[1], [IntPtr]([int]$a[2]), [IntPtr]([int]$a[3])) }
    'sweep' { # resizes one pixel at a time and measures each step including drawing
      $r = rect $cal; $t = [Diagnostics.Stopwatch]::StartNew(); $worst = 0; $n = [int]$a[1]
      for ($i = 1; $i -le $n; $i++) { $k = $t.Elapsed.TotalMilliseconds; [void][D]::SetWindowPos($cal, [IntPtr]::Zero, 0, 0, $r.Rr - $r.L + $i, $r.B - $r.T + $i, 0x16); $worst = [math]::Max($worst, $t.Elapsed.TotalMilliseconds - $k) }
      "resize: $([math]::Round($t.Elapsed.TotalMilliseconds / $n, 1)) ms on average, $([math]::Round($worst, 1)) ms at most"
      [void][D]::SetWindowPos($cal, [IntPtr]::Zero, 0, 0, $r.Rr - $r.L, $r.B - $r.T, 0x16) }
    'desktop' { (New-Object -ComObject Shell.Application).ToggleDesktop(); Start-Sleep -Milliseconds 900 }
    'wait' { Start-Sleep -Milliseconds ([int]$a[1]) }
    'mem' { $p = Get-Process -Id $id; "private $([math]::Round($p.PrivateMemorySize64/1MB,1)) MB, working set $([math]::Round($p.WorkingSet64/1MB,1)) MB, cpu $([math]::Round($p.TotalProcessorTime.TotalSeconds,3)) s, handles $($p.HandleCount), threads $($p.Threads.Count)" }
  }
  if ($a[0] -in 'click','double','wheel','size','eclick','eclose','post','hub') { Start-Sleep -Milliseconds 250 }
}
