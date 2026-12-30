# Runs the built program against the real Recycle Bin of a throwaway Windows machine and takes pictures. For CI:
# it EMPTIES the Recycle Bin, and with -Bar winrust it installs WinRust's bar.
param([Parameter(Mandatory)][string]$Exe, [string]$Out = 'shots', [ValidateSet('windows', 'winrust')][string]$Bar = 'windows')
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
$clock = [Diagnostics.Stopwatch]::StartNew()
Write-Host "UAC: $((Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System').EnableLUA)"; whoami /groups | Select-String 'Mandatory Label'
$ini = "$env:APPDATA\Bar Bin\bar-bin.ini"
$bin = (New-Object -ComObject Shell.Application).Namespace(10)

function Check($what, $ok) { if ($ok) { Write-Host "ok   $what" } else { throw "FAILED: $what" } }
function Until($what, [scriptblock]$test, $seconds = 20) {
    for ($i = 0; $i -lt $seconds * 4; $i++) { if (& $test) { Write-Host "ok   $what"; return }; Start-Sleep -Milliseconds 250 }
    throw "FAILED: $what"
}
function Window { [W]::FindWindowW('BarBinTray', [NullString]::Value) } # $null would become an empty title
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
# what the tray sends, for example 0x7B for a right click, at a point of the screen
function Tray($event, $x = 700, $y = 700) {
    [void][W]::PostMessageW((Window), 0x8001, [IntPtr]($x -bor ($y -shl 16)), [IntPtr]($event -bor (1 -shl 16)))
}
# a double click as Windows sends it, and as the WinRust bar does
$doubles = @{ Windows = 0x201, 0x202, 0x400, 0x203, 0x202, 0x400; WinRust = 0x201, 0x202, 0x400, 0x201, 0x202, 0x400, 0x203 }
function Open-Bins { @((New-Object -ComObject Shell.Application).Windows() | Where-Object { $_.LocationName -eq 'Recycle Bin' }).Count }
function Menu-Shot($name, $keys = '') {
    Tray 0x7B; Start-Sleep -Milliseconds 900
    if ($keys) { [System.Windows.Forms.SendKeys]::SendWait($keys); Start-Sleep -Milliseconds 700 }
    Shot $name
    [System.Windows.Forms.SendKeys]::SendWait('{ESC}{ESC}{ESC}'); Start-Sleep -Milliseconds 400
}

function Set-Ini($key, $value) {
    (Get-Content $ini -Encoding utf8) -replace "^$key=.*", "$key=$value" | Set-Content $ini -Encoding utf8
}

(New-Object -ComObject Shell.Application).MinimizeAll() # a clean desktop for the pictures
Clear-RecycleBin -Force -ErrorAction SilentlyContinue
if ($Bar -eq 'winrust') {
    New-Item -ItemType Directory -Force "$env:ProgramData\WinRust" | Out-Null
    Set-Content "$env:ProgramData\WinRust\tray-all.txt" 1 # every icon on the bar, none behind the arrow
    $setup = "$env:RUNNER_TEMP\WinRust.exe"
    (New-Object Net.WebClient).DownloadFile('https://github.com/HuhDept/WinRust/releases/latest/download/WinRust.exe', $setup)
    # not -Wait: that also waits for the bar, which the installer starts and which never ends
    $r = Start-Process $setup 'install topbar --yes' -PassThru; [void]$r.Handle
    if ($r.WaitForExit(120000)) { Write-Host "WinRust installer: exit code $($r.ExitCode)" } else { Shot 'installer'; throw 'FAILED: the WinRust installer takes over 2 minutes' }
    Until 'the WinRust bar runs' { Get-Process topbar -ErrorAction SilentlyContinue } 40
}

& $Exe --quiet
Until 'starts and makes its hidden window' { (Window) -ne [IntPtr]::Zero }
Until 'writes its settings file' { Test-Path $ini }
$p = Get-Process bar-bin
Set-Ini Confirm 0; Set-Ini UpdateSeconds 1 # read at the next look, 5 s apart by default
Start-Sleep 6

if ($Bar -eq 'windows') {
    & $Exe; Start-Sleep 1
    Check 'a second start does not make a second copy' (@(Get-Process bar-bin).Count -eq 1)
    Bin-File 'bar-bin-a.txt' 600
    Until 'the file is in the bin' { $bin.Items().Count -eq 1 }
    Start-Sleep 2
    Menu-Shot 'menu'
    & $Exe --empty
    Until 'empties the bin' { $bin.Items().Count -eq 0 }

    foreach ($from in 'Windows', 'WinRust') {
        Bin-File "bar-bin-$from.txt" 10
        Until 'a file is in the bin' { $bin.Items().Count -eq 1 }
        Start-Sleep 2
        $doubles[$from] | ForEach-Object { Tray $_ }
        Until "a double click empties the bin ($from)" { $bin.Items().Count -eq 0 }
        Start-Sleep 2
        Check 'and does not open it' ((Open-Bins) -eq 0)
    }
    0x201, 0x202, 0x400 | ForEach-Object { Tray $_ }
    Until 'one click opens the bin' { (Open-Bins) -eq 1 }
    Start-Sleep 2; Shot 'opened'
    Check 'once' ((Open-Bins) -eq 1)

    $before = (Get-Process bar-bin).HandleCount
    1..8 | ForEach-Object { Tray 0x7B; Start-Sleep -Milliseconds 300; [System.Windows.Forms.SendKeys]::SendWait('{ESC}'); Start-Sleep -Milliseconds 200 }
    $q = Get-Process bar-bin
    Write-Host "memory $([math]::Round($q.PrivateMemorySize64 / 1MB, 1)) MB, handles $before -> $($q.HandleCount), exe $([math]::Round((Get-Item $Exe).Length / 1KB)) KB"
} else {
    Set-Ini FullSizeMB 1; Set-Ini Look color
    foreach ($step in @(@('empty', 0), @('quarter', 200), @('half', 300), @('full', 600))) {
        if ($step[1]) { Bin-File "bar-bin-$($step[0]).txt" $step[1] }
        Start-Sleep 3
        Shot "bar-$($step[0])"
    }
    Menu-Shot 'bar-menu'
    Set-Ini Look auto; Start-Sleep 3; Shot 'bar-one-colour'
    & $Exe --empty
    Until 'empties the bin' { $bin.Items().Count -eq 0 }
}
Check 'still the same process' ((Get-Process bar-bin).Id -eq $p.Id)

& $Exe --quit
Until 'quits when told to' { -not (Get-Process bar-bin -ErrorAction SilentlyContinue) }
& $Exe --uninstall
Check 'no autostart entry is left' (-not (Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -ErrorAction SilentlyContinue).'Bar Bin')
Write-Host "all good after $([int]$clock.Elapsed.TotalSeconds) s"
