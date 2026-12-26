# Proves the promise players get: install once, pin it, and the pinned copy
# keeps working after the game replaces itself with a newer version.
$ErrorActionPreference = "Stop"
New-Item -ItemType Directory -Force update-test | Out-Null
$want = (Get-Content package.json | ConvertFrom-Json).version
$shell = New-Object -ComObject WScript.Shell

function Wait-Until($what, $seconds, [scriptblock]$test) {
  $end = (Get-Date).AddSeconds($seconds)
  while ((Get-Date) -lt $end) { if (& $test) { Write-Host "ok: $what"; return }; Start-Sleep 1 }
  throw "Timed out: $what"
}
function Save-Screen($name) {
  Add-Type -AssemblyName System.Windows.Forms, System.Drawing
  $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
  $i = New-Object System.Drawing.Bitmap $b.Width, $b.Height
  [System.Drawing.Graphics]::FromImage($i).CopyFromScreen(0, 0, 0, 0, $i.Size)
  $i.Save("$PWD/update-test/$name.png")
}
function Get-Window { Get-Process SANDBOX -ErrorAction SilentlyContinue | Where-Object MainWindowHandle -ne 0 | Select-Object -First 1 }

Start-Process -Wait release-old/SANDBOX-Setup.exe -ArgumentList "/S"
$menu = "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\SANDBOX.lnk"
Wait-Until "start menu shortcut" 60 { Test-Path $menu }
$exe = $shell.CreateShortcut($menu).TargetPath
$installed = { (Get-Item $exe).VersionInfo.ProductVersion }
Write-Host "Installed $(& $installed) at $exe"
if ((& $installed) -notlike "0.0.1*") { throw "Expected the old version" }

# Read updates from this machine instead of GitHub.
$feed = Join-Path (Split-Path $exe) "resources\app-update.yml"
$cache = (Get-Content $feed | Select-String "updaterCacheDirName").Line
Set-Content $feed "provider: generic`nurl: http://127.0.0.1:8099`n$cache"
$server = Start-Process python -ArgumentList "-m", "http.server", "8099", "--bind", "127.0.0.1", "--directory", "release" -PassThru -NoNewWindow -RedirectStandardOutput update-test/server.log -RedirectStandardError update-test/server-err.log
Wait-Until "update server answers" 60 { try { (Invoke-WebRequest http://127.0.0.1:8099/latest.yml).StatusCode -eq 200 } catch { $false } }

# A taskbar pin is a shortcut in this folder.
$pins = "$env:APPDATA\Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar"
New-Item -ItemType Directory -Force $pins | Out-Null
$pin = Join-Path $pins "SANDBOX.lnk"
Copy-Item $menu $pin
$before = (Get-FileHash $pin).Hash

try {
  Invoke-Item $pin
  Wait-Until "old version opens from the pin" 60 { Get-Window }
  $pending = Join-Path $env:LOCALAPPDATA "$(($cache -split ':')[1].Trim())\pending\update-info.json"
  Wait-Until "update downloads by itself" 180 { Test-Path $pending }
  Start-Sleep 5
  Save-Screen "old-version"
  (Get-Window).CloseMainWindow() | Out-Null
  Wait-Until "closing the game installs $want" 180 { (Test-Path $exe) -and ((& $installed) -like "$want*") }
  Wait-Until "installer finishes" 90 { -not (Get-Process | Where-Object { $_.ProcessName -like "SANDBOX*" }) }

  if (-not (Test-Path $pin)) { throw "The pin was removed by the update" }
  if ((Get-FileHash $pin).Hash -ne $before) { Write-Host "note: the pin file changed but is still there" }
  if ($shell.CreateShortcut($pin).TargetPath -ne $exe) { throw "The pin points somewhere else" }
  Invoke-Item $pin
  Wait-Until "new version opens from the same pin" 60 { Get-Window }
  Start-Sleep 8
  Save-Screen "new-version"
  (Get-Window).CloseMainWindow() | Out-Null
  Write-Host "Updated 0.0.1 to $(& $installed) with the pin intact"
} catch {
  Save-Screen "failed"
  throw
} finally {
  $log = Get-ChildItem "$env:APPDATA" -Recurse -Filter update.log -ErrorAction SilentlyContinue | Select-Object -First 1
  if ($log) { Write-Host "--- $($log.FullName)"; Get-Content $log.FullName | Write-Host }
  Write-Host "--- update server"; Get-Content update-test/server.log, update-test/server-err.log -ErrorAction SilentlyContinue | Write-Host
  Stop-Process -Id $server.Id -ErrorAction SilentlyContinue
}
