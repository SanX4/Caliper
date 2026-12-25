# Finds the task widget of a process, and saves a picture of it or clicks on it.
# Clicks are messages to that window: the real pointer stays where it is.
#   scripts\widget.ps1 -ProcessId 123 -Shot widget.png
#   scripts\widget.ps1 -ProcessId 123 -Click 0.9      (0: left edge, 1: right edge)
#   scripts\widget.ps1 -ProcessId 123 -Minimize       (the main window)
#   scripts\widget.ps1 -ProcessId 123 -Width 1000 -Height 700 -Close   (as well)
param([Parameter(Mandatory)][int]$ProcessId, [string]$Shot, [double]$Click = -1, [switch]$Minimize, [int]$Width, [int]$Height, [switch]$Close)
$ErrorActionPreference = 'Stop'
$appId = & "$PSScriptRoot\app-id.ps1"
Add-Type -ReferencedAssemblies System.Drawing @'
using System; using System.Drawing; using System.Runtime.InteropServices; using System.Text;
public static class Widget {
  delegate bool Each(IntPtr w, IntPtr l);
  [StructLayout(LayoutKind.Sequential)] public struct Rect { public int L, T, R, B; }
  [DllImport("user32.dll")] static extern bool EnumWindows(Each f, IntPtr l);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr w, out int pid);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr w, StringBuilder s, int n);
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr w, out Rect r);
  [DllImport("user32.dll")] static extern bool PrintWindow(IntPtr w, IntPtr dc, uint how);
  [DllImport("user32.dll")] static extern bool PostMessage(IntPtr w, uint m, IntPtr a, IntPtr b);
  [DllImport("user32.dll")] static extern bool SetProcessDpiAwarenessContext(IntPtr c);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr w, int how);
  [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr w, IntPtr after, int x, int y, int width, int height, uint how);
  public static void Resize(IntPtr w, int width, int height) { SetWindowPos(w, IntPtr.Zero, 0, 0, width, height, 0x16); }
  public static void Close(IntPtr w) { PostMessage(w, 0x10, IntPtr.Zero, IntPtr.Zero); }
  static Widget() { SetProcessDpiAwarenessContext(new IntPtr(-4)); }
  public static IntPtr Find(int pid, string name) {
    IntPtr found = IntPtr.Zero;
    EnumWindows((w, l) => {
      int p; GetWindowThreadProcessId(w, out p);
      var s = new StringBuilder(100); GetClassName(w, s, 100);
      if (p == pid && s.ToString() == name) found = w;
      return true;
    }, IntPtr.Zero);
    return found;
  }
  public static Rect Place(IntPtr w) { Rect r; GetWindowRect(w, out r); return r; }
  public static void Save(IntPtr w, string file) {
    var r = Place(w);
    using (var b = new Bitmap(r.R - r.L, r.B - r.T)) {
      using (var g = Graphics.FromImage(b)) { var dc = g.GetHdc(); PrintWindow(w, dc, 2); g.ReleaseHdc(dc); }
      b.Save(file);
    }
  }
  public static void Click(IntPtr w, int x, int y) {
    var at = new IntPtr(y << 16 | x);
    PostMessage(w, 0x201, new IntPtr(1), at); PostMessage(w, 0x202, IntPtr.Zero, at);
  }
}
'@
if ($Minimize) {
  # Without giving another window the focus.
  [void][Widget]::ShowWindow((Get-Process -Id $ProcessId).MainWindowHandle, 7)
  Start-Sleep -Milliseconds 500
}
if ($Width) { [Widget]::Resize((Get-Process -Id $ProcessId).MainWindowHandle, $Width, $Height); Start-Sleep -Milliseconds 300 }
if ($Close) { [Widget]::Close((Get-Process -Id $ProcessId).MainWindowHandle); Start-Sleep -Milliseconds 700; return '{}' }
$window = [Widget]::Find($ProcessId, "$appId-widget")
if ($window -eq [IntPtr]::Zero) { '{"shown":false}'; return }
$r = [Widget]::Place($window)
if ($Click -ge 0) { [Widget]::Click($window, [int](($r.R - $r.L - 1) * $Click), [int](($r.B - $r.T) / 2)) }
if ($Shot) { [Widget]::Save($window, $Shot) }
@{ shown = $true; x = $r.L; y = $r.T; width = $r.R - $r.L; height = $r.B - $r.T } | ConvertTo-Json -Compress
