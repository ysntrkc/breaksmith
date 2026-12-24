$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @'
using System; using System.Collections.Generic; using System.Runtime.InteropServices; using System.Text;
public static class Win {
  delegate bool Proc(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(Proc p, IntPtr l);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string c, string t);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] static extern void mouse_event(uint f, int x, int y, uint d, UIntPtr e);
  public static void Move() { mouse_event(1, 2, 2, 0, UIntPtr.Zero); mouse_event(1, -2, -2, 0, UIntPtr.Zero); }
  public static void Click(int x, int y) { SetCursorPos(x, y); System.Threading.Thread.Sleep(300); mouse_event(2, 0, 0, 0, UIntPtr.Zero); mouse_event(4, 0, 0, 0, UIntPtr.Zero); }
  public struct RECT { public int L, T, R, B; }
  public class W { public IntPtr H; public int X, Y, Width, Height; }
  public static uint Owner(IntPtr h) { uint pid; GetWindowThreadProcessId(h, out pid); return pid; }
  public static List<W> Visible(uint id) {
    var list = new List<W>();
    EnumWindows((h, l) => { RECT r;
      if (Owner(h) == id && IsWindowVisible(h) && GetWindowRect(h, out r) && r.R - r.L > 200 && r.B - r.T > 100)
        list.Add(new W { H = h, X = r.L, Y = r.T, Width = r.R - r.L, Height = r.B - r.T });
      return true; }, IntPtr.Zero);
    return list;
  }
}
'@
[void][Win]::SetProcessDPIAware()
$script:failed = 0
function Check([string]$What, [bool]$Ok) {
  Write-Host "$(if ($Ok) { 'PASS' } else { $script:failed++; 'FAIL' }): $What"
}
function Show([string]$Name) {
  $area = [Windows.Forms.SystemInformation]::VirtualScreen
  $image = New-Object Drawing.Bitmap $area.Width, $area.Height
  [Drawing.Graphics]::FromImage($image).CopyFromScreen($area.Location, [Drawing.Point]::Empty, $area.Size)
  $stream = New-Object IO.MemoryStream
  $image.Save($stream, [Drawing.Imaging.ImageFormat]::Jpeg)
  Write-Host "IMAGE $Name $([Convert]::ToBase64String($stream.ToArray())) END"
}
function Windows { $process = Get-Process Breaksmith -ErrorAction SilentlyContinue | Select-Object -First 1; if ($process) { [Win]::Visible([uint32]$process.Id) } }
function Wait([scriptblock]$Until, [int]$Seconds = 20) {
  $watch = [Diagnostics.Stopwatch]::StartNew()
  while ($watch.Elapsed.TotalSeconds -lt $Seconds) { if (& $Until) { return $true }; Start-Sleep -Milliseconds 100 }
  return $false
}

$data = "$env:APPDATA/Breaksmith"; $config = "$data/config.json"; $log = "$data/logs/main.log"
New-Item -Force -ItemType Directory $data | Out-Null
'{"language":"tr","isFirstRun":false,"monitorDnd":false,"openAtLogin":true,"_migratedOpenAtLogin":true,"miniBreakDuration":8000,"longBreakInterval":4}' | Set-Content $config

"== Install over the Electron version while it runs"
Start-Process (Get-Item electron/*Setup*.exe).FullName '/S' -Wait
$oldExe = Get-ChildItem "$env:LOCALAPPDATA/Programs", "$env:ProgramFiles" -Recurse -Filter Breaksmith.exe -ErrorAction SilentlyContinue | Select-Object -First 1
$oldExe.FullName
Start-Process $oldExe.FullName; Start-Sleep 10
Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' | Out-String
$time = Measure-Command { Start-Process (Get-Item old/*-setup.exe).FullName '/S' -Wait }
"Installed in $($time.TotalSeconds) s"
$exe = "$env:LOCALAPPDATA\Breaksmith\Breaksmith.exe"
Check 'new version is installed' (Test-Path $exe)
Check 'old version is gone' (-not (Test-Path $oldExe.FullName))
Check 'old version is not listed any more' (-not (Get-ChildItem HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall, HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall | Where-Object PSChildName -match 'b4f21410'))
Check 'old version does not run' (-not (Get-Process Breaksmith -ErrorAction SilentlyContinue))
Check 'settings are kept' ((Get-Content -Raw $config) -match '"longBreakInterval":\s*4')
Check 'command is on the path' ([Environment]::GetEnvironmentVariable('Path', 'User') -match 'Breaksmith\\bin')
$version = cmd /c "$env:LOCALAPPDATA\Breaksmith\bin\breaksmith.cmd" version | Out-String
Check "command answers: $version" ($version -match '2\.0\.0')

Start-Process cmd "/k `"$env:LOCALAPPDATA\Breaksmith\bin\breaksmith.cmd`" help"; Start-Sleep 4; Show 'console'

"== Run"
Remove-Item $log -ErrorAction SilentlyContinue
$server = Start-Process node 'port-check/serve.mjs' -PassThru -RedirectStandardOutput server.txt
Start-Process notepad; Start-Sleep 2
Start-Process $exe
Check 'offers the update' (Wait { @(Windows).Count -eq 1 } 30)
Start-Sleep 2; Show 'update'
Check 'starts at login from the new place' ((Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run').'io.github.ysntrkc.breaksmith' -match 'Local\\Breaksmith\\')
$offer = Windows

$tray = [Win]::FindWindow('tray_icon_app', $null)
Check 'has a tray icon' ($tray -ne [IntPtr]::Zero)
[Windows.Forms.Cursor]::Position = New-Object Drawing.Point 700, 600
foreach ($id in 0..3) { [void][Win]::PostMessage($tray, 6002, [IntPtr]$id, [IntPtr]0x204); [void][Win]::PostMessage($tray, 6002, [IntPtr]$id, [IntPtr]0x205) }
Start-Sleep 2; Show 'menu'
[Windows.Forms.SendKeys]::SendWait('{ESC}'); Start-Sleep 1

$note = (Get-Process notepad | Select-Object -First 1).MainWindowHandle
[Win]::Click(120, 300); Start-Sleep 1
$before = [Win]::GetForegroundWindow()
$count = @(Windows).Count
Start-Process $exe 'mini'
Check 'shows a break' (Wait { @(Windows).Count -gt $count })
Start-Sleep 2; Show 'break'
Check "break leaves the focus alone ($before)" ($before -eq [Win]::GetForegroundWindow())
Check 'break ends by itself' (Wait { @(Windows).Count -eq $count })

$text = (Get-Content -Raw $config | ConvertFrom-Json); $text | Add-Member -Force miniBreakStrictMode $true; $text | ConvertTo-Json -Depth 9 | Set-Content $config
Start-Sleep 3
Start-Process $exe 'mini'
[void](Wait { @(Windows).Count -gt $count })
Windows | Where-Object Width -gt 600 | ForEach-Object { [void][Win]::PostMessage($_.H, 0x10, [IntPtr]::Zero, [IntPtr]::Zero) }
Start-Sleep 1
Check 'strict break cannot be closed' (@(Windows).Count -gt $count)
[void](Wait { @(Windows).Count -eq $count })

Start-Process $exe 'preferences'
Check 'shows preferences' (Wait { @(Windows).Count -gt $count })
Start-Sleep 3; Show 'preferences'
Check 'preferences take the focus' ([Win]::Owner([Win]::GetForegroundWindow()) -eq (Get-Process Breaksmith)[0].Id)
Windows | Where-Object Width -gt 600 | ForEach-Object { [void][Win]::PostMessage($_.H, 0x10, [IntPtr]::Zero, [IntPtr]::Zero) }
Check 'preferences close' (Wait { @(Windows).Count -eq $count })

"== Update"
$offer = @(Windows)[0]
# The first button is at the left bottom.
$scale = $offer.Width / 400
[Win]::Click($offer.X + 90 * $scale, $offer.Y + 145 * $scale)
Start-Sleep 1; Show 'updating'
Check 'installs the update' (Wait { (Get-Item $exe -ErrorAction SilentlyContinue).VersionInfo.FileVersion -match '2\.0\.1' } 60)
Check 'starts again' (Wait { Get-Process Breaksmith -ErrorAction SilentlyContinue } 30)
Start-Sleep 5
$server | Stop-Process
Check 'settings are still kept' ((Get-Content -Raw $config) -match '"longBreakInterval":\s*4')
Check 'nothing else is offered' (@(Windows).Count -eq 0)
Show 'after'
Get-Content server.txt

"== Memory in the tray"
$perf = @(Get-CimInstance Win32_PerfRawData_PerfProc_Process | Where-Object Name -match 'Breaksmith|msedgewebview2')
$perf | ForEach-Object { '{0}: {1:N1} MB' -f $_.Name, ($_.WorkingSetPrivate / 1MB) }
'Installed: {0:N1} MB' -f ((Get-ChildItem "$env:LOCALAPPDATA/Breaksmith" -Recurse -File | Measure-Object Length -Sum).Sum / 1MB)

"== Desk question"
$text = (Get-Content -Raw $config | ConvertFrom-Json)
foreach ($pair in @{ naturalBreaksInactivityResetTime = 12000; naturalBreaksAnswerTime = 6000 }.GetEnumerator()) { $text | Add-Member -Force $pair.Key $pair.Value }
$text | ConvertTo-Json -Depth 9 | Set-Content $config
[Win]::Move()
Check 'asks when there is no input' (Wait { @(Windows).Count -eq 1 } 25)
[Win]::Move()
Check 'input closes the question' (Wait { @(Windows).Count -eq 0 } 4)
Check 'asks again' (Wait { @(Windows).Count -eq 1 } 25)
Show 'asking'
Check 'counts no answer as a break' (Wait { @(Windows).Count -eq 0 } 10)
Start-Sleep 5; [Win]::Move()
Check 'tells it on return' (Wait { @(Windows).Count -eq 1 } 8)
Start-Sleep 1; Show 'returned'

"== Lock"
rundll32.exe user32.dll,LockWorkStation; Start-Sleep 6
Check 'notices the lock screen' ((Get-Content -Raw $log) -match 'suspend or lock')

"== Uninstall"
Stop-Process -Name Breaksmith; Start-Sleep 1
Start-Process "$env:LOCALAPPDATA\Breaksmith\uninstall.exe" '/S' -Wait; Start-Sleep 5
Check 'is gone' (-not (Test-Path $exe))
Check 'leaves the settings' (Test-Path $config)
Check 'is off the path' ([Environment]::GetEnvironmentVariable('Path', 'User') -notmatch 'Breaksmith\\bin')
Get-Content $log
if (Select-String '\[error\]' $log) { $failed++ }
exit $failed
