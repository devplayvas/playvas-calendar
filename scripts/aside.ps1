# Starts a program on a desktop of its own, which is never shown: nothing comes in front of what the user does.
param([string]$Line, [string]$Out, [switch]$Leave)
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class A {
  [StructLayout(LayoutKind.Sequential, CharSet=CharSet.Unicode)] struct S { public int cb; public string r, desk, title; public int x, y, w, h, cx, cy, fill, flags; public short show, n; public IntPtr r2, i, o, e; }
  [StructLayout(LayoutKind.Sequential)] struct P { public IntPtr p, t; public int id, tid; }
  [DllImport("user32.dll", CharSet=CharSet.Unicode, SetLastError=true)] static extern IntPtr CreateDesktopW(string n, IntPtr d, IntPtr m, int f, uint a, IntPtr s);
  [DllImport("kernel32.dll", CharSet=CharSet.Unicode, SetLastError=true)] static extern bool CreateProcessW(string a, string c, IntPtr p, IntPtr t, bool i, uint f, IntPtr e, string d, ref S s, out P o);
  [DllImport("kernel32.dll")] static extern uint WaitForSingleObject(IntPtr h, uint ms);
  static IntPtr desk;
  public static int Start(string line, bool wait) {
    desk = CreateDesktopW("PlayvasTest", IntPtr.Zero, IntPtr.Zero, 0, 0x10000000, IntPtr.Zero);
    if (desk == IntPtr.Zero) throw new System.ComponentModel.Win32Exception();
    var s = new S(); s.cb = Marshal.SizeOf(typeof(S)); s.desk = "WinSta0\\PlayvasTest"; P p;
    if (!CreateProcessW(null, line, IntPtr.Zero, IntPtr.Zero, false, 0x08000000, IntPtr.Zero, null, ref s, out p)) throw new System.ComponentModel.Win32Exception();
    WaitForSingleObject(p.p, wait ? 300000u : 900u); return p.id;
  }
}
'@
$id = [A]::Start($Line, -not $Leave)
if ($Leave) { $id } elseif ($Out) { Get-Content $Out -Encoding UTF8 }
