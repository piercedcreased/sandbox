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

function Install-Old {
  Start-Process -Wait release-old/SANDBOX-Setup.exe -ArgumentList "/S"
  Wait-Until "old version installed" 60 { (Test-Path $menu) -and (Test-Path $script:exe) -and ((Get-Version) -like "0.0.1*") }
  Use-TestFeed
}
function Get-Version { (Get-Item $exe).VersionInfo.ProductVersion }
# Read updates from this machine instead of GitHub.
function Use-TestFeed {
  $file = Join-Path (Split-Path $exe) "resources\app-update.yml"
  $cache = (Get-Content $file | Select-String "updaterCacheDirName").Line
  Set-Content $file "provider: generic`nurl: http://127.0.0.1:8099`n$cache"
}
function Invoke-Game($code) { node scripts/drive.mjs 9222 $code 2>$null }
function Get-Status { Invoke-Game "document.getElementById('version').textContent" }
function Close-Game {
  (Get-Window).CloseMainWindow() | Out-Null
  Wait-Until "game closed" 90 { -not (Get-Process | Where-Object { $_.ProcessName -like "SANDBOX*" }) }
}
$twice = "const b = document.querySelector('#update button'); b.click(); b.click(); 1"

$menu = "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\SANDBOX.lnk"
$exe = "$env:LOCALAPPDATA\Programs\sandbox\SANDBOX.exe"
$feed = "$PWD/update-test/feed"
New-Item -ItemType Directory -Force $feed | Out-Null
Copy-Item release/SANDBOX-Setup.exe, release/SANDBOX-Setup.exe.blockmap, release/latest.yml, release/game.html, release/game.json $feed
$server = Start-Process python -ArgumentList "-m", "http.server", "8099", "--bind", "127.0.0.1", "--directory", $feed -PassThru -NoNewWindow -RedirectStandardOutput update-test/server.log -RedirectStandardError update-test/server-err.log

try {
  Wait-Until "update server answers" 60 { try { (Invoke-WebRequest http://127.0.0.1:8099/game.json).StatusCode -eq 200 } catch { $false } }

  Write-Host "== Full update by closing the game, opened from a taskbar pin"
  Install-Old
  $pins = "$env:APPDATA\Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar"
  New-Item -ItemType Directory -Force $pins | Out-Null
  $pin = Join-Path $pins "SANDBOX.lnk"
  Copy-Item $menu $pin
  Invoke-Item $pin
  Wait-Until "old version opens from the pin" 60 { Get-Window }
  $pending = Join-Path $env:LOCALAPPDATA "sandbox-updater\pending\update-info.json"
  Wait-Until "update downloads by itself" 180 { Test-Path $pending }
  Start-Sleep 5
  (Get-Window).CloseMainWindow() | Out-Null
  Wait-Until "closing the game installs $want" 180 { (Test-Path $exe) -and ((Get-Version) -like "$want*") }
  Wait-Until "installer finishes" 90 { -not (Get-Process | Where-Object { $_.ProcessName -like "SANDBOX*" }) }
  if (-not (Test-Path $pin)) { throw "The pin was removed by the update" }
  if ($shell.CreateShortcut($pin).TargetPath -ne $exe) { throw "The pin points somewhere else" }
  Invoke-Item $pin
  Wait-Until "new version opens from the same pin" 60 { Get-Window }
  Start-Sleep 5
  Close-Game

  Write-Host "== Full update with a double-click on Restart now"
  Install-Old
  Start-Process $exe -ArgumentList "--remote-debugging-port=9222"
  Wait-Until "Restart now appears" 180 { (Get-Status) -like "*$want is ready*" }
  $clock = [Diagnostics.Stopwatch]::StartNew()
  Invoke-Game $twice | Out-Null
  Wait-Until "game reopens as $want" 180 { (Test-Path $exe) -and ((Get-Version) -like "$want*") -and (Get-Window) -and ((Get-Window).Path -eq $exe) }
  Write-Host "Full restart took $([int]$clock.Elapsed.TotalSeconds) s"
  Start-Sleep 5
  Save-Screen "after-full"
  Close-Game

  Write-Host "== Quick update, also double-clicked"
  Use-TestFeed
  node -e "const fs=require('fs'),d=process.argv[1],i=JSON.parse(fs.readFileSync(d+'/game.json'));const h=fs.readFileSync(d+'/game.html','utf8').replaceAll(i.version,'99.0.0');fs.writeFileSync(d+'/game.html',h);fs.writeFileSync(d+'/game.json',JSON.stringify({version:'99.0.0',shell:i.shell,sha512:require('crypto').createHash('sha512').update(h).digest('base64')}))" $feed
  Start-Process $exe -ArgumentList "--remote-debugging-port=9222"
  Wait-Until "Restart now appears" 60 { (Get-Status) -like "*99.0.0 is ready*" }
  $clock.Restart()
  Invoke-Game $twice | Out-Null
  Wait-Until "new game is running" 30 { (Get-Status) -like "SANDBOX 99.0.0*" }
  Write-Host "Quick restart took $([math]::Round($clock.Elapsed.TotalSeconds, 1)) s"
  Close-Game
  Start-Process $exe -ArgumentList "--remote-debugging-port=9222"
  Wait-Until "still the new game after reopening" 60 { (Get-Status) -like "SANDBOX 99.0.0*" }
  Close-Game
  Write-Host "Every kind of update works"
} catch {
  Save-Screen "failed"
  throw
} finally {
  $log = Get-ChildItem "$env:APPDATA" -Recurse -Filter update.log -ErrorAction SilentlyContinue | Select-Object -First 1
  if ($log) { Write-Host "--- $($log.FullName)"; Get-Content $log.FullName | Write-Host }
  Write-Host "--- update server"; Get-Content update-test/server.log, update-test/server-err.log -ErrorAction SilentlyContinue | Write-Host
  Stop-Process -Id $server.Id -ErrorAction SilentlyContinue
}
