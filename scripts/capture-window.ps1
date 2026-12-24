# Saves a picture of an app window, title bar included.
param([int]$ProcessId, [string]$File)
Add-Type -AssemblyName System.Drawing
Add-Type -ReferencedAssemblies System.Drawing @'
using System; using System.Drawing; using System.Runtime.InteropServices; using System.Text;
public static class Shot {
  delegate bool Each(IntPtr h, IntPtr p);
  [DllImport("user32.dll")] static extern bool EnumWindows(Each e, IntPtr p);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out int pid);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] static extern bool PrintWindow(IntPtr h, IntPtr dc, uint flags);
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32.dll")] static extern IntPtr SetThreadDpiAwarenessContext(IntPtr c);
  [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr h, int a, out R r, int n);
  struct R { public int L, T, Rt, B; }
  public static string Save(int pid, string file) {
    SetThreadDpiAwarenessContext((IntPtr)(-4));
    IntPtr found = IntPtr.Zero; int most = 0; R w = new R();
    EnumWindows((h, p) => { int id; GetWindowThreadProcessId(h, out id); R r;
      if (id == pid && IsWindowVisible(h) && GetWindowRect(h, out r)) { int a = (r.Rt - r.L) * (r.B - r.T); if (a > most) { most = a; found = h; w = r; } }
      return true; }, IntPtr.Zero);
    if (found == IntPtr.Zero) return "no visible window";
    using (var b = new Bitmap(w.Rt - w.L, w.B - w.T)) {
      using (var g = Graphics.FromImage(b)) { var dc = g.GetHdc(); PrintWindow(found, dc, 2); g.ReleaseHdc(dc); }
      R v; DwmGetWindowAttribute(found, 9, out v, 16);
      using (var c = b.Clone(new Rectangle(v.L - w.L, v.T - w.T, v.Rt - v.L, v.B - v.T), b.PixelFormat)) c.Save(file);
      return (v.Rt - v.L) + "x" + (v.B - v.T);
    }
  }
}
'@
[Shot]::Save($ProcessId, $File)
