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
  [DllImport("user32.dll")] public static extern bool EnumChildWindows(IntPtr h, P p, IntPtr l); [DllImport("user32.dll")] public static extern int GetDlgCtrlID(IntPtr h);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindowExW(IntPtr p, IntPtr a, string c, string t);
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr a, int x, int y, int w, int t, uint f);
  [DllImport("user32.dll")] public static extern int GetWindowLongW(IntPtr h, int i);
  [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
  [DllImport("user32.dll")] static extern bool AttachThreadInput(uint a, uint b, bool on); [DllImport("kernel32.dll")] static extern uint GetCurrentThreadId();
  [DllImport("user32.dll")] static extern bool SetKeyboardState(byte[] s); [DllImport("user32.dll")] static extern bool GetKeyboardState(byte[] s);
  // A key together with others that only the window believes to be held down
  public static void Chord(IntPtr h, int key, int[] held) { uint p; uint t = GetWindowThreadProcessId(h, out p), me = GetCurrentThreadId(); AttachThreadInput(me, t, true);
    var was = new byte[256]; GetKeyboardState(was); var now = (byte[])was.Clone(); foreach (int k in held) now[k] = 0x80; SetKeyboardState(now); SendMessageW(h, 0x100, (IntPtr)key, (IntPtr)1); SetKeyboardState(was); AttachThreadInput(me, t, false); }
  [DllImport("user32.dll")] static extern bool PrintWindow(IntPtr h, IntPtr dc, uint f);
  [DllImport("user32.dll")] static extern int GetMenuItemCount(IntPtr m); [DllImport("user32.dll")] static extern uint GetMenuState(IntPtr m, uint i, uint f);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetMenuStringW(IntPtr m, uint i, StringBuilder s, int n, uint f);
  [DllImport("user32.dll")] public static extern IntPtr GetSubMenu(IntPtr m, int i);
  public static List<string> Items(IntPtr m) { var l = new List<string>(); for (uint i = 0; i < GetMenuItemCount(m); i++) { var s = new StringBuilder(90); GetMenuStringW(m, i, s, 90, 0x400); uint f = GetMenuState(m, i, 0x400); if ((f & 0x800) == 0 || GetSubMenu(m, (int)i) != IntPtr.Zero) l.Add(((f & 8) != 0 ? "*" : "") + ((f & 3) != 0 ? "-" : "") + s.ToString().Split('\t')[0]); } return l; }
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
function edit() { $e = win 'PlayvasCalendarEditor'; if ($e -eq [IntPtr]::Zero) { return $e }; [D]::FindWindowExW($e, [IntPtr]::Zero, 'EDIT', [NullString]::Value) }
function xy($x, $y) { [IntPtr](($y -shl 16) -bor ($x -band 0xffff)) }
$cal = win 'PlayvasCalendar'
function rect($h) { $r = New-Object D+R; [void][D]::GetWindowRect($h, [ref]$r); $r }
function order() { $n = 0; $desk = -1; $me = -1; $below = 0; foreach ($h in [D]::All()) { if (-not [D]::IsWindowVisible($h)) { continue }; $c = [D]::Class($h); if ($h -eq $cal) { $me = $n } elseif ($c -eq 'Progman' -and $desk -lt 0) { $desk = $n } elseif ($me -ge 0 -and $desk -lt 0) { $below++; "    under the calendar: $c" }; $n++ }; "z: calendar $me, desktop $desk, windows between $below, front $([D]::Class([D]::GetForegroundWindow()))" }
foreach ($s in $Steps -split ';') {
  $a = $s.Trim() -split ' ', 4
  switch ($a[0]) {
    'shot' { [D]::Shot($cal, "$Folder\$($a[1]).png") }
    'eshot' { $e = win 'PlayvasCalendarEditor'; if ($e -ne [IntPtr]::Zero) { [D]::Shot($e, "$Folder\$($a[1]).png") } else { 'no editor' } }
    'on' { # on <s search, g settings, q quick entry, t small calendar of the taskbar, m months, d day, e details, l field of the to-dos> shot <name> | click <x> <y> | text <text> | key <code> | wheel <by> | slide <x> <y> <to x> | pull <x> <y> <to x>, and for windows with several fields: fill <field> <text> | press <field> <key> | reads
      $h = win ('PlayvasCalendar' + @{ s = 'Search'; g = 'Settings'; q = 'Quick'; t = 'Corner'; m = 'Months'; d = 'Day'; e = 'Detail'; l = 'Slip' }[$a[1]]); $b = $s.Trim() -split ' ', 5
      if ($h -eq [IntPtr]::Zero) { "no window $($a[1])"; break }
      $f = [D]::FindWindowExW($h, [IntPtr]::Zero, 'EDIT', [NullString]::Value)
      switch ($b[2]) {
        'shot' { [D]::Shot($h, "$Folder\$($b[3]).png") }
        'click' { [void][D]::PostMessageW($h, 0x201, [IntPtr]1, (xy ([int]$b[3]) ([int]$b[4]))) }
        'text' { [void][D]::SendMessageW($f, 0xB1, [IntPtr]0, [IntPtr](-1)); [void][D]::SendText($f, 0xC2, [IntPtr]1, ((($s.Trim() -split ' ', 4)[3]) -replace '\\n', "`r`n")) }
        'seen' { $r = rect $h; $m = New-Object Drawing.Bitmap ($r.Rr-$r.L), ($r.B-$r.T); $g = [Drawing.Graphics]::FromImage($m); $g.CopyFromScreen($r.L, $r.T, 0, 0, $m.Size); $m.Save("$Folder\$($b[3]).png"); $g.Dispose(); $m.Dispose() } # as shot, from the screen
        'read' { $t = New-Object Text.StringBuilder 600; [void][D]::GetText($f, 0xD, [IntPtr]600, $t); "field: $t" }
        { $_ -in 'fill','press','reads' } {
          $all = @(); $c = [IntPtr]::Zero; while (($c = [D]::FindWindowExW($h, $c, 'EDIT', [NullString]::Value)) -ne [IntPtr]::Zero) { $all += $c }
          if ($_ -eq 'reads') { $n = 0; foreach ($c in $all) { $t = New-Object Text.StringBuilder 3000; [void][D]::GetText($c, 0xD, [IntPtr]3000, $t); "  $n$(if ([D]::IsWindowVisible($c)) { '' } else { ' hidden' }): $($t.ToString() -replace "`r`n", ' / ')"; $n++ } }
          else { $c = $all[[int]$b[3]]; [void][D]::SendMessageW($c, 0x201, [IntPtr]1, [IntPtr]0); [void][D]::SendMessageW($c, 0x202, [IntPtr]0, [IntPtr]0) # the click also gives it the focus
            if ($_ -eq 'fill') { [void][D]::SendMessageW($c, 0xB1, [IntPtr]0, [IntPtr](-1)); [void][D]::SendText($c, 0xC2, [IntPtr]1, ($b[4] -replace '\\n', "`r`n")) } else { [void][D]::PostMessageW($c, 0x100, [IntPtr]([int]$b[4]), [IntPtr]1) } } }
        'own' { [void][D]::PostMessageW($h, 0x100, [IntPtr]([int]$b[3]), [IntPtr]1) } # a key for the window itself
        'chord' { $k = [int[]]($b[4] -split ' '); [D]::Chord($h, [int]$b[3], $k) } # chord <key> <held keys>
        'key' { [void][D]::PostMessageW($f, 0x100, [IntPtr]([int]$b[3]), [IntPtr]1) }
        'pull' { $x, $y, $to = [int[]]($b[3..4] -split ' '); [void][D]::SendMessageW($h, 0x201, [IntPtr]1, (xy $x $y)); [void][D]::SendMessageW($h, 0x200, [IntPtr]1, (xy $to $y)) } # as slide, without letting go
        'slide' { # slide <x> <y> <to x>: takes a slider and lets it go there, in ten steps
          $x, $y, $to = [int[]]($b[3..4] -split ' '); $k = [Diagnostics.Stopwatch]::StartNew(); [void][D]::SendMessageW($h, 0x201, [IntPtr]1, (xy $x $y))
          for ($i = 1; $i -le 10; $i++) { [void][D]::SendMessageW($h, 0x200, [IntPtr]1, (xy ([int]($x + ($to - $x) * $i / 10)) $y)) }; [void][D]::SendMessageW($h, 0x202, [IntPtr]0, (xy $to $y)); "slide: $([math]::Round($k.Elapsed.TotalMilliseconds / 12, 1)) ms each" }
        'wheel' { [void][D]::PostMessageW($h, 0x20a, [IntPtr]((([int]$b[3]) -shl 16)), [IntPtr]0) }
        'rect' { $r = rect $h; "window $($r.L),$($r.T) $($r.Rr-$r.L)x$($r.B-$r.T)" } }
      Start-Sleep -Milliseconds 200 }
    'info' { $r = rect $cal; "calendar $($r.L),$($r.T) $($r.Rr-$r.L)x$($r.B-$r.T) dpi $([D]::GetDpiForWindow($cal)) visible $([D]::IsWindowVisible($cal)) ex 0x$('{0:x}' -f [D]::GetWindowLongW($cal,-20))"; order }
    'click' { [void][D]::PostMessageW($cal, 0x201, [IntPtr]1, (xy ([int]$a[1]) ([int]$a[2]))); [void][D]::PostMessageW($cal, 0x202, [IntPtr]0, (xy ([int]$a[1]) ([int]$a[2]))) }
    'down' { [void][D]::SendMessageW($cal, 0x201, [IntPtr]1, (xy ([int]$a[1]) ([int]$a[2]))) }
    'to' { [void][D]::SendMessageW($cal, 0x200, [IntPtr]1, (xy ([int]$a[1]) ([int]$a[2]))) }
    'hover' { $k = [Diagnostics.Stopwatch]::StartNew(); [void][D]::SendMessageW($cal, 0x200, [IntPtr]0, (xy ([int]$a[1]) ([int]$a[2]))); "hover: $([math]::Round($k.Elapsed.TotalMilliseconds, 1)) ms" }
    'leave' { [void][D]::SendMessageW($cal, 0x2A3, [IntPtr]0, [IntPtr]0) }
    'over' { # moves over the days row by row: over <columns> <rows> <width> <height> <top>, and measures each move including drawing
      $c, $n, $w, $h, $y = [int[]](($s.Trim() -split ' ')[1..5]); $t = [Diagnostics.Stopwatch]::StartNew(); $worst = 0
      for ($i = 0; $i -lt $c * $n; $i++) { $k = $t.Elapsed.TotalMilliseconds; [void][D]::SendMessageW($cal, 0x200, [IntPtr]0, (xy ([int](($i % $c + 0.5) * $w / $c)) ([int]($y + ([math]::Floor($i / $c) + 0.5) * ($h - $y) / $n)))); $worst = [math]::Max($worst, $t.Elapsed.TotalMilliseconds - $k) }
      "over: $([math]::Round($t.Elapsed.TotalMilliseconds / ($c * $n), 1)) ms on average, $([math]::Round($worst, 1)) ms at most" }
    'cto' { [void][D]::SendMessageW($cal, 0x200, [IntPtr]9, (xy ([int]$a[1]) ([int]$a[2]))) } # to and up with Ctrl
    'cup' { [void][D]::SendMessageW($cal, 0x202, [IntPtr]8, (xy ([int]$a[1]) ([int]$a[2]))) }
    'up' { [void][D]::SendMessageW($cal, 0x202, [IntPtr]0, (xy ([int]$a[1]) ([int]$a[2]))) }
    'glide' { # drags to a point in small steps and measures each step including drawing
      $n, $x, $y = [int[]]$a[1..3]; $t = [Diagnostics.Stopwatch]::StartNew(); $worst = 0
      for ($i = 1; $i -le $n; $i++) { $k = $t.Elapsed.TotalMilliseconds; [void][D]::SendMessageW($cal, 0x200, [IntPtr]1, (xy ([int]($x * $i / $n)) ([int]($y * $i / $n)))); $worst = [math]::Max($worst, $t.Elapsed.TotalMilliseconds - $k) }
      "drag: $([math]::Round($t.Elapsed.TotalMilliseconds / $n, 1)) ms on average, $([math]::Round($worst, 1)) ms at most" }
    'double' { [void][D]::PostMessageW($cal, 0x203, [IntPtr]1, (xy ([int]$a[1]) ([int]$a[2]))) }
    'wheel' { [void][D]::PostMessageW($cal, 0x20a, [IntPtr]((([int]$a[1]) -shl 16) -bor [int]$a[2]), [IntPtr]0) }
    'roll' { $r = New-Object D+R; [void][D]::GetWindowRect($cal, [ref]$r); [void][D]::SendMessageW($cal, 0x20a, [IntPtr](([int]$a[1]) -shl 16), (xy ($r.L + [int]$a[2]) ($r.T + [int]$a[3]))) } # turns the wheel over a point: roll <n> <x> <y>
    'size' { [void][D]::SetWindowPos($cal, [IntPtr]::Zero, 0, 0, [int]$a[1], [int]$a[2], 0x16) }
    'move' { [void][D]::SetWindowPos($cal, [IntPtr]::Zero, [int]$a[1], [int]$a[2], 0, 0, 0x15) }
    'text' { $e = edit; [void][D]::SendMessageW($e, 0xB1, [IntPtr]0, [IntPtr](-1)); [void][D]::SendText($e, 0xC2, [IntPtr]1, ($s.Trim().Substring(5) -replace '\\n', "`r`n")) }
    'go' { [void][D]::PostMessageW((win 'PlayvasCalendarEditor'), 0x201, [IntPtr]1, (xy ([int]$a[1]) ([int]$a[2]))); Start-Sleep -Milliseconds 600 } # a button of the entry window that opens another one
    'type' { $e = edit; foreach ($c in $s.Trim().Substring(5).ToCharArray()) { [void][D]::SendMessageW($e, 0x102, [IntPtr][int]$c, [IntPtr]1) } }
    'read' { $e = edit; if ($e -ne [IntPtr]::Zero) { $b = New-Object Text.StringBuilder 4000; [void][D]::GetText($e, 0xD, [IntPtr]4000, $b); "text: $($b.ToString() -replace "`r`n", ' / ')" } else { 'no editor' } }
    'eclick' { $e = win 'PlayvasCalendarEditor'; [void][D]::PostMessageW($e, 0x201, [IntPtr]1, (xy ([int]$a[1]) ([int]$a[2]))) }
    'pick' { # chooses from the open menu with keys sent to it: pick <e, f for the details, or hub> <name>[/<name of the submenu>], without a name it only lists
      $o = if ($a[1] -eq 'e') { win 'PlayvasCalendarEditor' } elseif ($a[1] -eq 'f') { win 'PlayvasCalendarDetail' } else { win 'PlayvasCalendarHub' }; $m = [D]::SendMessageW((win '#32768'), 0x1E1, [IntPtr]0, [IntPtr]0)
      function key($k) { [void][D]::PostMessageW($o, 0x100, [IntPtr]$k, [IntPtr]1); Start-Sleep -Milliseconds 30 }
      $names = [D]::Items($m); "menu: $($names -join ' | ')"
      if ($a.Count -lt 3) { key 0x1B; break }
      $want = ($s.Trim().Substring(6 + $a[1].Length - 1)).Trim() -split '/~'; $n = 0; foreach ($i in $names) { if ($i.TrimStart('*','-') -eq $want[0]) { break }; $n++ }
      if ($n -ge $names.Count) { "no item $($want[0])"; key 0x1B; break }
      for ($i = 0; $i -le $n; $i++) { key 0x28 }
      if ($want.Count -gt 1) { key 0x27; for ($k = 0; $k -lt 24; $k++) { $sub = [D]::GetSubMenu($m, $k); if ($sub -ne [IntPtr]::Zero) { $l = [D]::Items($sub); if (($l | ForEach-Object { $_.TrimStart('*','-') }) -contains $want[1]) { break } } }
        "submenu: $($l -join ' | ')"; $n = 0; foreach ($i in $l) { if ($i.TrimStart('*','-') -eq $want[1]) { break }; $n++ }; for ($i = 0; $i -lt $n; $i++) { key 0x28 } }
      key 0x0D; Start-Sleep -Milliseconds 200 }
    'caret' { $e = edit; [void][D]::SendMessageW($e, 0xB1, [IntPtr]([int]$a[1]), [IntPtr]([int]$a[1])); [void][D]::SendMessageW($e, 0x101, [IntPtr]0x27, [IntPtr]1) }
    'right' { [void][D]::PostMessageW($cal, 0x204, [IntPtr]2, (xy ([int]$a[1]) ([int]$a[2]))); [void][D]::PostMessageW($cal, 0x205, [IntPtr]0, (xy ([int]$a[1]) ([int]$a[2]))); Start-Sleep -Milliseconds 350 }
    'file' { # answers the open dialog for a file: file <path>
      $f = $s.Trim().Substring(5); $o = [IntPtr]::Zero
      for ($i = 0; $i -lt 30 -and $o -eq [IntPtr]::Zero; $i++) { $o = win '#32770'; Start-Sleep -Milliseconds 200 }
      if ($o -eq [IntPtr]::Zero) { 'no dialog'; break }
      Start-Sleep -Milliseconds 800; $n = [IntPtr]::Zero; [D]::EnumChildWindows($o, { param($h, $l) if ([D]::Class($h) -eq 'Edit' -and [D]::IsWindowVisible($h) -and [D]::GetDlgCtrlID($h) -in 1148, 1001) { $script:name = $h; return $false }; $true }, [IntPtr]::Zero) | Out-Null
      $t = New-Object Text.StringBuilder 300; [void][D]::GetText($script:name, 0xD, [IntPtr]300, $t); "dialog: $t"
      [void][D]::SendText($script:name, 0xC, [IntPtr]0, $f); Start-Sleep -Milliseconds 200; [void][D]::PostMessageW($o, 0x111, [IntPtr]1, [IntPtr]0); Start-Sleep -Milliseconds 1500 }
    'box' { $o = win '#32770'; if ($o -eq [IntPtr]::Zero) { 'no message' } else { $t = [D]::FindWindowExW($o, [IntPtr]::Zero, 'Static', [NullString]::Value); $t = [D]::FindWindowExW($o, $t, 'Static', [NullString]::Value); $b = New-Object Text.StringBuilder 600; [void][D]::GetText($t, 0xD, [IntPtr]600, $b); "message: $b"; [void][D]::PostMessageW($o, 0x111, [IntPtr]2, [IntPtr]0); Start-Sleep -Milliseconds 300 } } # reads a message and closes it
    'eclose' { [void][D]::PostMessageW((win 'PlayvasCalendarEditor'), 0x10, [IntPtr]0, [IntPtr]0) }
    'hub' { [void][D]::PostMessageW((win 'PlayvasCalendarHub'), [uint32]$a[1], [IntPtr]([int]$a[2]), [IntPtr]([int]$a[3])) }
    'send' { $k = [Diagnostics.Stopwatch]::StartNew(); [void][D]::SendMessageW($cal, [uint32]$a[1], [IntPtr]([int]$a[2]), [IntPtr]([int]$a[3])); "message $($a[1]): $([math]::Round($k.Elapsed.TotalMilliseconds, 1)) ms" }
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
