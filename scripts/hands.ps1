# Uses the real mouse and keyboard, so it waits until the user is away and stops as soon as the mouse is moved by someone else.
param([string]$Folder, [int]$Away = 45, [int]$Wait = 540, [switch]$DragOnly, [switch]$KeysOnly)
. "$Folder\drive.ps1" -Folder $Folder -Steps 'info'
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class H {
  [StructLayout(LayoutKind.Sequential)] struct L { public uint n, t; } [StructLayout(LayoutKind.Sequential)] public struct P { public int x, y; }
  [DllImport("user32.dll")] static extern bool GetLastInputInfo(ref L l);
  [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y); [DllImport("user32.dll")] public static extern bool GetCursorPos(out P p);
  [DllImport("user32.dll")] static extern void mouse_event(uint f, int x, int y, int d, IntPtr e); [DllImport("user32.dll")] static extern void keybd_event(byte v, byte s, uint f, IntPtr e);
  [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(P p);
  [DllImport("imm32.dll")] static extern IntPtr ImmGetDefaultIMEWnd(IntPtr h); [DllImport("user32.dll")] static extern IntPtr SendMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  public static bool Korean(IntPtr edit) { return ((long)SendMessageW(ImmGetDefaultIMEWnd(edit), 0x283, (IntPtr)1, IntPtr.Zero) & 1) == 1; }
  public static uint Idle() { var l = new L(); l.n = 8; GetLastInputInfo(ref l); return ((uint)Environment.TickCount - l.t) / 1000; }
  static P last; static bool placed;
  public static void Free() { placed = false; }
  static void Same() { P p; GetCursorPos(out p); if (placed && (Math.Abs(p.x - last.x) > 2 || Math.Abs(p.y - last.y) > 2)) throw new Exception("the user is back"); }
  public static void To(int x, int y) { Same(); SetCursorPos(x, y); last = new P { x = x, y = y }; placed = true; System.Threading.Thread.Sleep(15); }
  public static void Down() { Same(); mouse_event(2, 0, 0, 0, IntPtr.Zero); System.Threading.Thread.Sleep(40); } public static void Up() { mouse_event(4, 0, 0, 0, IntPtr.Zero); System.Threading.Thread.Sleep(60); }
  public static void Right() { Same(); mouse_event(8, 0, 0, 0, IntPtr.Zero); System.Threading.Thread.Sleep(40); mouse_event(16, 0, 0, 0, IntPtr.Zero); }
  public static void Key(byte v) { Same(); keybd_event(v, 0, 0, IntPtr.Zero); keybd_event(v, 0, 2, IntPtr.Zero); System.Threading.Thread.Sleep(40); }
  public static void Global(byte v) { Same(); foreach (byte k in new byte[] { 0x11, 0x12, v }) keybd_event(k, 0, 0, IntPtr.Zero); foreach (byte k in new byte[] { v, 0x12, 0x11 }) keybd_event(k, 0, 2, IntPtr.Zero); System.Threading.Thread.Sleep(500); }
  public static void Undo() { Same(); keybd_event(0x11,0,0,IntPtr.Zero); keybd_event(0x5A,0,0,IntPtr.Zero); keybd_event(0x5A,0,2,IntPtr.Zero); keybd_event(0x11,0,2,IntPtr.Zero); System.Threading.Thread.Sleep(60); }
  public static void WinD() { keybd_event(0x5B,0,1,IntPtr.Zero); keybd_event(0x44,0,0,IntPtr.Zero); keybd_event(0x44,0,2,IntPtr.Zero); keybd_event(0x5B,0,3,IntPtr.Zero); System.Threading.Thread.Sleep(1300); }
  [StructLayout(LayoutKind.Sequential)] struct R { public int L, T, Rr, B; }
  [DllImport("user32.dll")] static extern int GetMenuItemCount(IntPtr m); [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetMenuStringW(IntPtr m, uint i, System.Text.StringBuilder s, int n, uint f);
  [DllImport("user32.dll")] static extern bool GetMenuItemRect(IntPtr h, IntPtr m, uint i, out R r); [DllImport("user32.dll")] static extern uint GetMenuState(IntPtr m, uint i, uint f);
  // Clicks an item of an open menu and returns whether it was checked before
  public static bool Pick(IntPtr window, string name) {
    var m = SendMessageW(window, 0x1E1, IntPtr.Zero, IntPtr.Zero);
    for (uint i = 0; i < GetMenuItemCount(m); i++) { var s = new System.Text.StringBuilder(80); GetMenuStringW(m, i, s, 80, 0x400); if (s.ToString() != name) continue;
      R r; GetMenuItemRect(IntPtr.Zero, m, i, out r); bool on = (GetMenuState(m, i, 0x400) & 8) != 0; To((r.L + r.Rr) / 2, (r.T + r.B) / 2); Down(); Up(); return on; }
    throw new Exception("no menu item " + name);
  }
  public static IntPtr At(int x, int y) { return WindowFromPoint(new P { x = x, y = y }); }
  public static void Drag(int x, int y, int dx, int dy) { To(x, y); Down(); for (int i = 1; i <= 20; i++) To(x + dx * i / 20, y + dy * i / 20); Up(); }
}
'@
$t = 0; while ([H]::Idle() -lt $Away) { Start-Sleep 5; $t += 5; if ($t -ge $Wait) { 'the user stayed, not tested'; exit } }
$home0 = New-Object H+P; [void][H]::GetCursorPos([ref]$home0)
function size($n) { $r = rect $cal; "$n $($r.L),$($r.T) $($r.Rr-$r.L)x$($r.B-$r.T)" }
$start = rect $cal
if ($KeysOnly) { # The shortcut for quick entry over whatever is in front, and Enter in the middle of a syllable: "gksrmf"
  $before = [D]::GetForegroundWindow()
  try {
    [H]::Global(0x4E); $q = win 'PlayvasCalendarQuick'
    if ($q -eq [IntPtr]::Zero -or [D]::GetForegroundWindow() -ne $q) { throw 'quick entry is not in front' }
    $t = [D]::FindWindowExW($q, [IntPtr]::Zero, 'Edit', $null); $was = [H]::Korean($t); if (-not $was) { [H]::Key(0x15) }
    foreach ($c in 'GKSRMF'.ToCharArray()) { [H]::Key([byte][int]$c) }
    [D]::Shot($q, "$Folder\keys0.png"); [H]::Key(0x0D); Start-Sleep -Milliseconds 300; "closed by Enter: $((win 'PlayvasCalendarQuick') -eq [IntPtr]::Zero)"
    [H]::Global(0x4E); if (-not $was) { [H]::Key(0x15) }; [H]::Key(0x1B); Start-Sleep -Milliseconds 300; "closed by Escape: $((win 'PlayvasCalendarQuick') -eq [IntPtr]::Zero), back in front: $([D]::GetForegroundWindow() -eq $before)"
    [H]::Global(0x56); order; [H]::Global(0x56); order; [D]::Shot($cal, "$Folder\keys1.png")
  } catch { "stopped: $_" }
  return
}
[H]::WinD(); $shown = $true
try {
  "on top after Win+D: $([D]::Class([H]::At($start.L + 200, $start.T + 200)))"; order
  if ([H]::At($start.L + 200, $start.T + 200) -ne $cal) { throw 'the calendar is covered' }
  # Dragging the first entry of a day two days on and a week down, back with Ctrl+Z, and Escape in the middle
  $cell = ($start.Rr - $start.L) / 7; $x = $start.L + [int]($cell * 2 + 24); $y = $start.T + 174; $far = [int]($cell * 2); $down = 100
  [D]::Shot($cal, "$Folder\drag0.png"); [H]::Drag($x, $y, $far, $down); Start-Sleep -Milliseconds 300; [D]::Shot($cal, "$Folder\drag1.png")
  [H]::Undo(); Start-Sleep -Milliseconds 300; [D]::Shot($cal, "$Folder\drag2.png")
  [H]::To($x, $y); [H]::Down(); for ($i = 1; $i -le 10; $i++) { [H]::To($x + $far * $i / 10, $y + $down * $i / 10) }; [D]::Shot($cal, "$Folder\drag3.png")
  [H]::Key(0x1B); Start-Sleep -Milliseconds 200; [H]::Up(); Start-Sleep -Milliseconds 200; [D]::Shot($cal, "$Folder\drag4.png")
  foreach ($k in 0, 1) { [H]::To($start.L + 200, $start.T + 300); [H]::Right(); Start-Sleep -Milliseconds 400; "lunar dates were on: $([H]::Pick((win '#32768'), '음력'))"; Start-Sleep -Milliseconds 300; [D]::Shot($cal, "$Folder\lunar$k.png") }
  if ($DragOnly) { return }
  size 'before      '
  [H]::Drag($start.Rr - 2, $start.B - 2, -150, 120); size 'corner      '
  $r = rect $cal; [H]::Drag($r.L + 1, $r.T + 200, -100, 0); size 'left edge   '
  $r = rect $cal; [H]::Drag($r.L + 300, $r.T + 14, -200, 90); size 'header      '
  $r = rect $cal; [H]::Drag($r.L + 1, $r.T + 200, 700, 0); size 'smallest    '
  [void][D]::SetWindowPos($cal, [IntPtr]::Zero, $start.L, $start.T, $start.Rr - $start.L, $start.B - $start.T, 0x14)
  # A menu must not send the calendar behind the desktop
  [H]::To($start.L + 200, $start.T + 200); [H]::Right(); Start-Sleep -Milliseconds 400
  "with the menu open: $([D]::Class([H]::At($start.L + 100, $start.T + 150)))"
  $m = win '#32768'; if ($m -ne [IntPtr]::Zero) { [D]::Shot($m, "$Folder\menu.png") } else { 'no menu' }
  [H]::Key(0x1B); Start-Sleep -Milliseconds 300; "after the menu: $([D]::Class([H]::At($start.L + 100, $start.T + 150)))"
  # Korean text that is still being composed when the editor closes: "gksrmf" gives two syllables
  [H]::To($start.L + 390, $start.T + 470); [H]::Down(); [H]::Up(); [H]::Down(); [H]::Up(); Start-Sleep -Milliseconds 500
  $e = win 'PlayvasCalendarEditor'
  if ([D]::GetForegroundWindow() -ne $e) { throw 'the editor is not in front' }
  $t = edit; $was = [H]::Korean($t); if (-not $was) { [H]::Key(0x15) }; Start-Sleep -Milliseconds 200; "Korean input: $([H]::Korean($t))"
  foreach ($c in 'GKSRMF'.ToCharArray()) { [H]::Key([byte][int]$c) }
  $r = rect $cal; [H]::To($r.L + 390, $r.T + 100); [H]::Down(); [H]::Up(); Start-Sleep -Milliseconds 500
  "editor closed by the click outside: $((win 'PlayvasCalendarEditor') -eq [IntPtr]::Zero)"
  [D]::Shot($cal, "$Folder\hands.png")
  # Ctrl+Z goes to the calendar that was just clicked. Escape closes the editor.
  [void][D]::PostMessageW($cal, 0x203, [IntPtr]1, (xy 390 470)); Start-Sleep -Milliseconds 500
  $t = edit; $b = New-Object Text.StringBuilder 400; [void][D]::GetText($t, 0xD, [IntPtr]400, $b); "saved text: $($b.ToString().Trim())"
  # The to-do button in the middle of a syllable
  $e = win 'PlayvasCalendarEditor'
  if ([D]::GetForegroundWindow() -ne $e) { throw 'the editor is not in front' }
  foreach ($c in 'GKSRMF'.ToCharArray()) { [H]::Key([byte][int]$c) }
  $r = rect $e; [H]::To($r.L + 20, $r.B - 17); [H]::Down(); [H]::Up(); Start-Sleep -Milliseconds 300
  [void]$b.Clear(); [void][D]::GetText((edit), 0xD, [IntPtr]400, $b); "after the to-do button: $($b.ToString().Trim() -replace "`r`n", ' / ')"
  if (-not $was) { [H]::Key(0x15) }
  [H]::Key(0x1B); Start-Sleep -Milliseconds 400; "editor closed by Escape: $((win 'PlayvasCalendarEditor') -eq [IntPtr]::Zero)"
} catch { "stopped: $_" } finally {
  [H]::Up()
  [void][D]::SetWindowPos($cal, [IntPtr]::Zero, $start.L, $start.T, $start.Rr - $start.L, $start.B - $start.T, 0x14)
  [H]::WinD(); [H]::Free(); [H]::To($home0.x, $home0.y)
}
"after leaving the desktop:"; order
