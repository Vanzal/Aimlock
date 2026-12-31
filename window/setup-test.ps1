# Installs, updates and removes Aimlock with dist\Aimlock-Setup.exe. GitHub runs this on a machine it throws away.
$ErrorActionPreference = 'Stop'
if (-not $env:GITHUB_ACTIONS) { throw 'This installs and removes Aimlock for real, so it only runs on GitHub.' }

$setup = "$PWD\dist\Aimlock-Setup.exe"
$app = "$env:LOCALAPPDATA\Programs\Aimlock"
$menu = "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Aimlock.lnk"
$desktop = "$([Environment]::GetFolderPath('Desktop'))\Aimlock.lnk"
$listed = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\io.github.vanzal.aimlock_is1'
$settings = "$env:APPDATA\Aimlock\settings.json"

function Check($what, $ok) { if (-not $ok) { throw "Failed: $what" }; "ok  $what" }
function Run($exe, $more) { (Start-Process $exe (@('/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART') + $more) -Wait -PassThru).ExitCode }
function Same($file) { (Get-FileHash "dist\$file").Hash -eq (Get-FileHash "$app\$file").Hash }

Check 'installs' ((Run $setup '/TASKS=desktop') -eq 0)
foreach ($f in 'aimlock.exe', 'README.txt', 'LICENSE', 'THIRD-PARTY.txt', 'Rust.html') { Check "has $f" (Same $f) }
Check 'does not install the setup itself' (-not (Test-Path "$app\Aimlock-Setup.exe"))
Check 'is in the Start menu and on the desktop' ((Test-Path $menu) -and (Test-Path $desktop))
Check 'Windows lists the right version' ((Get-ItemProperty $listed).DisplayVersion -eq (Get-Item dist\aimlock.exe).VersionInfo.ProductVersion)

# Any settings will do. They only have to be there at the end.
New-Item -ItemType Directory -Force (Split-Path $settings) | Out-Null
'{"colour":[1,2,3]}' | Set-Content $settings

$open = Start-Process "$app\aimlock.exe" -PassThru
$name = $null
for ($i = 0; $i -lt 60 -and -not $name; $i++) { Start-Sleep -Milliseconds 500; try { $name = [Threading.Mutex]::OpenExisting('io.github.vanzal.aimlock') } catch { } }
Check 'the open app can be noticed' $name
$name.Dispose()
Check 'setup refuses while Aimlock is open' ((Run $setup) -ne 0)
Check 'uninstall refuses while Aimlock is open' (((Run "$app\unins000.exe") -ne 0) -and (Test-Path "$app\aimlock.exe"))
Stop-Process $open -Force
$open.WaitForExit()

'old' | Set-Content "$app\aimlock.exe"
Check 'updates' (((Run $setup) -eq 0) -and (Same 'aimlock.exe'))

Check 'uninstalls' ((Run "$app\unins000.exe") -eq 0)
Check 'leaves no program, shortcuts or entry behind' (-not ((Test-Path $app) -or (Test-Path $menu) -or (Test-Path $desktop) -or (Test-Path $listed)))
Check 'keeps the settings' ((Get-Content -Raw $settings) -match '1,2,3')
