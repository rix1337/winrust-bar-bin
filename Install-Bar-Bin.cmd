@echo off
rem Installs or updates Bar Bin and starts it. Double-click it. Run it again any time to get a newer version.
setlocal
set "SELF=%~f0"
powershell -NoProfile -ExecutionPolicy Bypass -Command "& ([scriptblock]::Create(([IO.File]::ReadAllText($env:SELF) -split '(?m)^#PS\s*$', 2)[1]))"
set "CODE=%ERRORLEVEL%"
if not defined CI pause
exit /b %CODE%
#PS
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
$raw = 'https://raw.githubusercontent.com'
$store = "$env:LOCALAPPDATA\WinRust\store" # where WinRust's Store keeps apps, so it lists this as installed
$temp = Join-Path $env:TEMP ('bar-bin-' + [guid]::NewGuid().ToString('N'))
$code = 0

function Text($url) { [Text.Encoding]::UTF8.GetString((New-Object Net.WebClient).DownloadData($url)) }
function Field($toml, $key) { if ($toml -match "(?m)^$key\s*=\s*`"([^`"]*)`"") { $Matches[1] } else { throw "no $key in the manifest" } }
# a download has to come from the project's own releases and match the checksum in its manifest
function Fetch($toml, $repo, $to) {
    $url = Field $toml 'download'
    if (-not $url.StartsWith("https://github.com/$repo/releases/download/")) { throw "unexpected address: $url" }
    (New-Object Net.WebClient).DownloadFile($url, $to)
    if ((Get-FileHash $to -Algorithm SHA256).Hash -ne (Field $toml 'sha256')) { throw 'the download is damaged (wrong checksum)' }
}
function Start-And-Wait($exe, $arguments, $seconds) {
    $p = Start-Process $exe $arguments -PassThru; [void]$p.Handle
    if (-not $p.WaitForExit($seconds * 1000)) { throw "$(Split-Path $exe -Leaf) does not finish" }
    $p.ExitCode
}
function Install-App($name, $repo, $program) {
    $toml = Text "$raw/$repo/main/winrust.toml"
    $zip = "$temp\$program.zip"; $new = "$temp\$program"
    Fetch $toml $repo $zip
    Expand-Archive $zip $new
    [void](Start-And-Wait "$new\$program.exe" '--quit --quiet' 20) # a running copy, wherever it was started from
    for ($i = 0; $i -lt 50 -and (Get-Process $program -ErrorAction SilentlyContinue); $i++) { Start-Sleep -Milliseconds 200 }
    $stuck = Get-Process $program -ErrorAction SilentlyContinue
    if ($stuck) {
        try { $stuck | Stop-Process -Force } catch { # version 1.0.0 may run as administrator
            Write-Host '  The old version runs as administrator. Windows asks for permission to close it.'
            Start-Process taskkill.exe "/f /im $program.exe" -Verb RunAs -WindowStyle Hidden -Wait
        }
        Start-Sleep 2 # Windows lets go of the file a moment later
    }
    $dir = "$store\$name"
    New-Item -ItemType Directory -Force $dir | Out-Null
    Copy-Item "$new\*" $dir -Recurse -Force # over the old files: settings next to the program stay
    [IO.File]::WriteAllText("$dir\winrust.toml", $toml, (New-Object Text.UTF8Encoding $false))
    Write-Host "  $name $(Field $toml 'version')" -ForegroundColor Green
    "$dir\$program.exe"
}

New-Item -ItemType Directory $temp | Out-Null
try {
    Write-Host 'Bar Bin...'
    $exe = Install-App 'Bar Bin' 'rix1337/winrust-bar-bin' 'bar-bin'
    # starts with Windows; unlike Set-ItemProperty this also makes the key, which a new account does not have yet
    [Microsoft.Win32.Registry]::SetValue('HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Run', 'Bar Bin', "`"$exe`"")
    Start-Process $exe '--quiet'
    Write-Host '  One click shows what is in the Recycle Bin, a double-click empties it.'
    if (Get-Process MiniBin -ErrorAction SilentlyContinue) { Write-Host '  MiniBin is still running: close and uninstall it.' }
} catch {
    $code = 1
    Write-Host "  Did not work: $($_.Exception.Message)" -ForegroundColor Red
    Write-Host '  Run this file again, or report it: https://github.com/rix1337/winrust-bar-bin/issues'
} finally { Remove-Item $temp -Recurse -Force -ErrorAction SilentlyContinue }
exit $code
