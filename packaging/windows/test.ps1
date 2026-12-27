# Installs the setup and the MSI over an installed 0.5.3 and over 0.6.0, as their updaters do it,
# starts the app from where it was installed, and removes it again. The portable ZIP is unpacked.
# The app is closed before each self-test, because only one Unmuze at a time uses a data folder.
param([Parameter(Mandatory)][string]$Dist)

$ErrorActionPreference = 'Stop'
$Dist = (Resolve-Path $Dist).Path
$work = Join-Path ([IO.Path]::GetTempPath()) "unmuze-test-$PID"
New-Item -ItemType Directory $work | Out-Null

function Fail($why) { throw $why }

function Get-Old($version, $name, $sha256) {
  $file = Join-Path $work $name
  Invoke-WebRequest "https://github.com/yappologistic/Unmuze/releases/download/v$version/$name" -OutFile $file -MaximumRetryCount 3
  if ((Get-FileHash $file).Hash -ne $sha256) { Fail "$name is not the released file" }
  $file
}

function Invoke-And-Wait($program, $arguments) {
  $process = Start-Process $program $arguments -PassThru
  if (-not $process.WaitForExit(180000)) { Fail "$program $arguments did not end" }
  if ($process.ExitCode -ne 0) { Fail "$program $arguments ended with $($process.ExitCode)" }
}

function Test-App($folder, $kind) {
  # A window program writes to no terminal, so its words go through files.
  $app = Join-Path $folder 'unmuze.exe'
  $process = Start-Process $app '--self-test' -PassThru -Wait -NoNewWindow `
    -RedirectStandardOutput "$work\out.txt" -RedirectStandardError "$work\err.txt"
  Get-Content "$work\out.txt", "$work\err.txt"
  if ($process.ExitCode -ne 0) { Fail "$app --self-test ended with $($process.ExitCode)" }
  $marker = Join-Path $folder 'install-kind'
  $found = if (Test-Path $marker) { (Get-Content $marker).Trim() } else { '' }
  if ($found -ne $kind) { Fail "$marker says '$found', not '$kind'" }
}

# An update has to end with the new app on the screen.
function Wait-App {
  $app = $null
  foreach ($try in 1..40) {
    $app = Get-Process unmuze -ErrorAction SilentlyContinue
    if ($app) { break }
    Start-Sleep -Milliseconds 500
  }
  if (-not $app) { Fail 'the app was not started after the update' }
  Start-Sleep 3
  if (-not (Get-Process unmuze -ErrorAction SilentlyContinue)) { Fail 'the app stopped by itself' }
}

function Stop-App {
  Get-Process unmuze | Stop-Process -Force -PassThru | Wait-Process
  # Windows frees the files of a stopped program a moment later.
  Start-Sleep 1
}

$user = Join-Path $env:LOCALAPPDATA 'Unmuze'
$setup = (Get-Item "$Dist\Unmuze_*_x64-setup.exe").FullName
$msi = (Get-Item "$Dist\Unmuze_*_x64_en-US.msi").FullName

Write-Output '== setup, over 0.5.3'
Invoke-And-Wait (Get-Old '0.5.3' 'Unmuze_0.5.3_x64-setup.exe' '5686081c9f12502fa7c669e37f4ddfec50cb6f81f7390dff2fddfeef43fad2b8') '/S /UPDATE'
if (-not (Test-Path "$user\unmuze.exe")) { Fail '0.5.3 was not installed' }
Invoke-And-Wait $setup '/P /R /UPDATE /ARGS'
Wait-App
Stop-App
Test-App $user 'nsis'

Write-Output '== setup, while the app runs'
Start-Process "$user\unmuze.exe"
Wait-App
Invoke-And-Wait $setup '/S'
Test-App $user 'nsis'
$entry = Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Unmuze'
if ("Unmuze_$($entry.DisplayVersion)_x64-setup.exe" -ne (Split-Path $setup -Leaf)) { Fail "Windows lists version $($entry.DisplayVersion)" }

Write-Output '== uninstall'
# The uninstaller copies itself elsewhere and returns at once, unless told where it is.
Invoke-And-Wait "$user\uninstall.exe" "/S _?=$user"
if (Test-Path "$user\unmuze.exe") { Fail 'the app is still there' }

Write-Output '== setup, over 0.6.0'
Invoke-And-Wait (Get-Old '0.6.0' 'Unmuze_0.6.0_x64-setup.exe' '826fd969cd3e99360be027f754eec6cad189304913e0d7482a730475cd1dbbcc') '/S'
Invoke-And-Wait $setup '/P /R /UPDATE'
Wait-App
Stop-App
Test-App $user 'nsis'
Invoke-And-Wait "$user\uninstall.exe" "/S _?=$user"

$machine = Join-Path $env:ProgramFiles 'Unmuze'
$launch = '/passive /promptrestart AUTOLAUNCHAPP=True'
foreach ($old in @(
    @('0.5.3', '3b4a8692fa27961f24eee77b9777306eec17258eb710e10307db6902cce5c307', "$launch LAUNCHAPPARGS=`"`""),
    @('0.6.0', 'fc59a104af5f4c1990ae44f7d29ba03f03e60e88c2ee931d5e99e5e2000ac89d', $launch))) {
  $version, $sha256, $options = $old
  Write-Output "== MSI, over $version"
  Invoke-And-Wait msiexec "/i `"$(Get-Old $version "Unmuze_${version}_x64_en-US.msi" $sha256)`" /qn"
  Invoke-And-Wait msiexec "/i `"$msi`" $options"
  Wait-App
  Stop-App
  Test-App $machine 'msi'
  Invoke-And-Wait msiexec "/x `"$msi`" /qn"
  if (Test-Path "$machine\unmuze.exe") { Fail 'the app is still there' }
}

Write-Output '== portable'
Expand-Archive (Get-Item "$Dist\Unmuze_*_x64-portable.zip").FullName "$work\portable"
Test-App "$work\portable" ''

Remove-Item -Recurse -Force $work
Write-Output 'all passed'
