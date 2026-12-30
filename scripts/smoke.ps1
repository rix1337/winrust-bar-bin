# Runs the built program against the real Recycle Bin of a throwaway Windows machine and takes pictures. For CI:
# it EMPTIES the Recycle Bin, and with -WinRust it installs WinRust's bar.
param([Parameter(Mandatory)][string]$Exe, [string]$Out = 'shots', [switch]$WinRust)
$ErrorActionPreference = 'Stop'
if (-not $env:CI) { throw 'This empties the Recycle Bin and is meant for CI.' }
New-Item -ItemType Directory -Force $Out | Out-Null
$Exe = (Resolve-Path $Exe).Path
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @'
using System; using System.Text; using System.Runtime.InteropServices;
public static class W {
  [DllImport("user32", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string t);
  [DllImport("user32")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32")] public static extern bool SetProcessDPIAware();
}
'@
[void][W]::SetProcessDPIAware()
$ini = "$env:APPDATA\Bar Bin\bar-bin.ini"
$bin = (New-Object -ComObject Shell.Application).Namespace(10)

function Check($what, $ok) { if ($ok) { Write-Host "ok   $what" } else { throw "FAILED: $what" } }
function Until($what, [scriptblock]$test, $seconds = 20) {
    for ($i = 0; $i -lt $seconds * 4; $i++) { if (& $test) { Write-Host "ok   $what"; return }; Start-Sleep -Milliseconds 250 }
    throw "FAILED: $what"
}
function Window { [W]::FindWindowW('BarBinTray', $null) }
function Shot($name) {
    $b = [System.Windows.Forms.SystemInformation]::VirtualScreen
    $i = New-Object System.Drawing.Bitmap $b.Width, $b.Height
    $g = [System.Drawing.Graphics]::FromImage($i)
    $g.CopyFromScreen($b.Location, [System.Drawing.Point]::Empty, $b.Size)
    $i.Save("$((Resolve-Path $Out).Path)\$name.png"); $g.Dispose(); $i.Dispose()
}
function Bin-File($name, $kb) {
    $f = "$env:USERPROFILE\$name"
    [IO.File]::WriteAllBytes($f, (New-Object byte[] ($kb * 1KB)))
    Add-Type -AssemblyName Microsoft.VisualBasic
    [Microsoft.VisualBasic.FileIO.FileSystem]::DeleteFile($f, 'OnlyErrorDialogs', 'SendToRecycleBin')
}
# what the tray sends for a right click (0x7B) or double click (0x203), at a point of the screen
function Tray($event, $x = 700, $y = 700) {
    [void][W]::PostMessageW((Window), 0x8001, [IntPtr]($x -bor ($y -shl 16)), [IntPtr]($event -bor (1 -shl 16)))
}
function Menu-Shot($name, $keys = '') {
    Tray 0x7B; Start-Sleep -Milliseconds 900
    if ($keys) { [System.Windows.Forms.SendKeys]::SendWait($keys); Start-Sleep -Milliseconds 700 }
    Shot $name
    [System.Windows.Forms.SendKeys]::SendWait('{ESC}{ESC}{ESC}'); Start-Sleep -Milliseconds 400
}

Clear-RecycleBin -Force -ErrorAction SilentlyContinue
Remove-Item (Split-Path $ini) -Recurse -Force -ErrorAction SilentlyContinue

& $Exe --quiet
Until 'starts and makes its hidden window' { (Window) -ne [IntPtr]::Zero }
Until 'writes its settings file' { Test-Path $ini }
$p = Get-Process bar-bin
& $Exe; Start-Sleep 1
Check 'a second start does not make a second copy' (@(Get-Process bar-bin).Count -eq 1)

Bin-File 'bar-bin-a.txt' 600
Until 'the file is in the bin' { $bin.Items().Count -eq 1 }
(Get-Content $ini) -replace '^Confirm=.*', 'Confirm=0' -replace '^UpdateSeconds=.*', 'UpdateSeconds=1' | Set-Content $ini -Encoding utf8
Start-Sleep 7 # the changed file is read at the next look, 5 s apart by default
Menu-Shot 'menu'
Menu-Shot 'menu-configure' '{DOWN}{DOWN}{DOWN}{RIGHT}'
Menu-Shot 'menu-icons' '{UP}{UP}{UP}{RIGHT}'

& $Exe --empty
Until 'empties the bin' { $bin.Items().Count -eq 0 }

(Get-Content $ini) -replace '^DoubleClick=.*', 'DoubleClick=empty' | Set-Content $ini -Encoding utf8
Bin-File 'bar-bin-b.txt' 10
Until 'the second file is in the bin' { $bin.Items().Count -eq 1 }
Start-Sleep 3
Tray 0x203
Until 'a double click empties the bin when set to' { $bin.Items().Count -eq 0 }
Check 'still the same process' ((Get-Process bar-bin).Id -eq $p.Id)

$before = (Get-Process bar-bin).HandleCount
1..8 | ForEach-Object { Tray 0x7B; Start-Sleep -Milliseconds 300; [System.Windows.Forms.SendKeys]::SendWait('{ESC}'); Start-Sleep -Milliseconds 200 }
$q = Get-Process bar-bin
Write-Host "memory $([math]::Round($q.PrivateMemorySize64 / 1MB, 1)) MB, handles $before -> $($q.HandleCount), exe $([math]::Round((Get-Item $Exe).Length / 1KB)) KB"

if ($WinRust) {
    $setup = "$env:RUNNER_TEMP\WinRust.exe"
    Invoke-WebRequest https://github.com/HuhDept/WinRust/releases/latest/download/WinRust.exe -OutFile $setup
    $r = Start-Process $setup 'install topbar --yes' -Wait -PassThru
    Write-Host "WinRust installer: exit code $($r.ExitCode)"
    Until 'the WinRust bar runs' { Get-Process topbar -ErrorAction SilentlyContinue } 60
    # every tray icon on the bar, so that the picture shows ours
    foreach ($d in "$env:APPDATA\WinRust", $env:APPDATA) { if (Test-Path $d) { Get-ChildItem $d -Filter 'topbar*' | ForEach-Object { Write-Host $_.FullName } } }
    foreach ($step in @(@('empty', 0), @('quarter', 200), @('half', 300), @('full', 600))) {
        if ($step[1]) { Bin-File "bar-bin-$($step[0]).txt" $step[1] }
        (Get-Content $ini) -replace '^FullSizeMB=.*', 'FullSizeMB=1' -replace '^Look=.*', 'Look=color' | Set-Content $ini -Encoding utf8
        Start-Sleep 5
        Shot "winrust-$($step[0])"
    }
    Menu-Shot 'winrust-menu'
    Check 'still running after the bar changed' ((Get-Process bar-bin).Id -eq $p.Id)
}

& $Exe --quit
Until 'quits when told to' { -not (Get-Process bar-bin -ErrorAction SilentlyContinue) }
& $Exe --uninstall
Check 'no autostart entry is left' (-not (Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run').'Bar Bin')
Write-Host 'all good'
