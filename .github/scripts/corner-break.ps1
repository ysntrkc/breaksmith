# Shows a break in a corner above a full screen app on real Windows. The app must keep the keyboard,
# get the clicks next to the buttons, and see the break although Do Not Disturb is on for it.
param([Parameter(Mandatory)][string]$App)
$ErrorActionPreference = 'Stop'

Add-Type -ReferencedAssemblies System.Runtime, System.Threading, System.Runtime.InteropServices, System.Console, System.Windows.Forms, System.Drawing, System.Drawing.Primitives, System.Windows.Forms.Primitives, System.ComponentModel.Primitives, System.Threading.Thread, System.Collections, netstandard -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Drawing;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;
using System.Windows.Forms;

public static class Desk {
  [StructLayout(LayoutKind.Sequential)] public struct Rect { public int Left, Top, Right, Bottom; }
  delegate bool Found(IntPtr window, IntPtr value);
  [DllImport("user32")] static extern bool EnumWindows(Found found, IntPtr value);
  [DllImport("user32")] static extern bool IsWindowVisible(IntPtr window);
  [DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr window, out uint process);
  [DllImport("user32")] static extern bool GetWindowRect(IntPtr window, out Rect rect);
  [DllImport("user32")] static extern bool SetCursorPos(int x, int y);
  [DllImport("user32")] static extern void mouse_event(uint flags, int x, int y, uint data, UIntPtr extra);
  [DllImport("user32")] static extern void keybd_event(byte key, byte scan, uint flags, UIntPtr extra);
  [DllImport("user32")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32")] static extern bool SetForegroundWindow(IntPtr window);
  [DllImport("user32")] static extern bool SetProcessDPIAware();
  [DllImport("shell32")] static extern int SHQueryUserNotificationState(out int state);

  public static Form Game;
  public static IntPtr GameWindow;
  public static int Clicks, Keys, LostFocus;

  public static void StartGame() {
    SetProcessDPIAware();
    var ready = new ManualResetEvent(false);
    var thread = new Thread(() => {
      Game = new Form { FormBorderStyle = FormBorderStyle.None, BackColor = Color.DarkGreen, Text = "Game", KeyPreview = true };
      Game.StartPosition = FormStartPosition.Manual;
      Game.Bounds = Screen.PrimaryScreen.Bounds;
      Game.MouseDown += (sender, e) => Clicks++;
      Game.KeyDown += (sender, e) => { if ((int)e.KeyCode == 0x57) Keys++; };
      Game.Deactivate += (sender, e) => LostFocus++;
      Game.Shown += (sender, e) => { GameWindow = Game.Handle; Game.Activate(); ready.Set(); };
      Application.Run(Game);
    });
    thread.SetApartmentState(ApartmentState.STA);
    thread.IsBackground = true;
    thread.Start();
    ready.WaitOne();
    // Windows lets a program come to the front only after some input.
    keybd_event(0x12, 0, 0, UIntPtr.Zero); keybd_event(0x12, 0, 2, UIntPtr.Zero);
    SetForegroundWindow(GameWindow);
    Thread.Sleep(500);
    LostFocus = 0; Clicks = 0; Keys = 0;
  }
  public static int NotificationState() { int state; SHQueryUserNotificationState(out state); return state; }
  public static void Click(int x, int y) {
    SetCursorPos(x, y); Thread.Sleep(300);
    mouse_event(2, 0, 0, 0, UIntPtr.Zero); mouse_event(4, 0, 0, 0, UIntPtr.Zero); Thread.Sleep(500);
  }
  public static void PressKey() {
    keybd_event(0x57, 0, 0, UIntPtr.Zero); keybd_event(0x57, 0, 2, UIntPtr.Zero); Thread.Sleep(300);
  }
  public static Rect[] WindowsOf(int process) {
    var all = new List<Rect>();
    EnumWindows((window, value) => {
      uint owner; GetWindowThreadProcessId(window, out owner);
      Rect rect;
      if (owner == process && IsWindowVisible(window) && GetWindowRect(window, out rect) && rect.Right - rect.Left > 50) all.Add(rect);
      return true;
    }, IntPtr.Zero);
    return all.ToArray();
  }
}
'@

$data = "$env:APPDATA/Breaksmith"
$log = "$data/logs/main.log"
$config = Get-Content "$data/config.json" -Raw | ConvertFrom-Json -AsHashtable
@{
  isFirstRun = $false; breakInCorner = $true; breakCorner = 'top-right'; roundedBreakWindow = $true
  miniBreakDuration = 60000; miniBreakPostponableDurationPercent = 100; naturalBreaks = $false; monitorDnd = $true
}.GetEnumerator() | ForEach-Object { $config[$_.Key] = $_.Value }
$config | ConvertTo-Json -Depth 10 | Set-Content "$data/config.json"

function Confirm-That([bool]$Condition, [string]$What) {
  if (-not $Condition) { Get-Content $log -Tail 30; throw "Failed: $What" }
  "OK: $What"
}

# A busy machine can take a while to deliver a click or a key.
function Wait-Until([scriptblock]$Condition) {
  $end = (Get-Date).AddSeconds(5)
  while (-not (& $Condition) -and (Get-Date) -lt $end) { Start-Sleep -Milliseconds 100 }
}

# Only what happens from here on counts.
Remove-Item $log
[Desk]::StartGame()
"Notification state with a full screen app: $([Desk]::NotificationState())"
$process = Start-Process $App -PassThru
Start-Sleep -Seconds 15
Confirm-That (-not (Select-String -Path $log -Pattern 'pausing breaks for Do Not Disturb' -Quiet)) 'Do Not Disturb of the full screen app does not stop breaks'

& $App mini | Out-Null
Start-Sleep -Seconds 6
$windows = [Desk]::WindowsOf($process.Id)
$windows | ForEach-Object { "Window: $($_.Left) $($_.Top) $($_.Right) $($_.Bottom)" }
Confirm-That ($windows.Count -eq 1) 'one window'
$card = $windows[0]
$screen = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
"Screen: $screen"
Confirm-That (($card.Right - $card.Left) -lt $screen.Width / 2 -and $card.Top -lt 50 -and $screen.Right - $card.Right -lt 50) 'it is in the top right corner'

if ($env:PICTURE) {
  $picture = [System.Drawing.Bitmap]::new($screen.Width, $screen.Height)
  [System.Drawing.Graphics]::FromImage($picture).CopyFromScreen(0, 0, 0, 0, $picture.Size)
  $picture.Save($env:PICTURE)
}
Confirm-That ([Desk]::LostFocus -eq 0 -and [Desk]::GetForegroundWindow() -eq [Desk]::GameWindow) 'the app keeps the focus'
[Desk]::PressKey()
Wait-Until { [Desk]::Keys -gt 0 }
"Keys: $([Desk]::Keys)"
Confirm-That ([Desk]::Keys -eq 1) 'the app gets the keys'
[Desk]::Click($card.Left + 60, $card.Top + 90)
Wait-Until { [Desk]::Clicks -gt 0 }
"Clicks: $([Desk]::Clicks)"
Confirm-That ([Desk]::Clicks -eq 1) 'the app gets a click on the card'

$scale = ($card.Right - $card.Left) / 420
[Desk]::Click($card.Right - 50 * $scale, $card.Bottom - 34 * $scale)
Wait-Until { Select-String -Path $log -Pattern 'postponement requested' -Quiet }
Confirm-That ([Desk]::Clicks -eq 1) 'the app does not get a click on the button'
Confirm-That (Select-String -Path $log -Pattern 'postponement requested' -Quiet) 'the button works'
Start-Sleep -Seconds 1
"Focus lost $([Desk]::LostFocus) times"
Confirm-That ([Desk]::GetForegroundWindow() -eq [Desk]::GameWindow) 'the app has the focus after the break'
Stop-Process $process
