# SPEC-0035 §3.6: installs, starts and removes the Windows package on a CI computer.
# Only for CI: it installs and removes Breathbar for real.
# Usage: pwsh -File scripts/preview/smoke-windows.ps1 -Version <X.Y.Z-preview.N>
param([Parameter(Mandatory)][string]$Version)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
if ($env:GITHUB_ACTIONS -ne 'true') { throw 'only for CI: it installs Breathbar on this computer' }

$setup = "src-tauri\target\release\bundle\nsis\Breathbar_${Version}_x64-setup.exe"
$folder = "$env:LOCALAPPDATA\Breathbar"
$program = "$folder\breathbar.exe"
$log = "$env:LOCALAPPDATA\io.github.guilhermeeng99.breathbar\logs\Breathbar.log"
$shortcut = "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Breathbar.lnk"
$uninstall = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Breathbar'
$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'

function Assert($Condition, [string]$What) {
  if (-not $Condition) { throw "FAIL: $What" }
  Write-Host "ok: $What"
}

# True as soon as $Test is, within $Seconds.
function Wait-For([int]$Seconds, [scriptblock]$Test) {
  for ($i = 0; $i -lt $Seconds; $i++) {
    if (& $Test) { return $true }
    Start-Sleep -Seconds 1
  }
  return [bool](& $Test)
}

function Test-Log([string]$Text) {
  (Test-Path $log) -and [bool](Select-String -Path $log -SimpleMatch -Pattern $Text -Quiet)
}

function Test-RunValue {
  $null -ne (Get-ItemProperty -Path $run -Name Breathbar -ErrorAction SilentlyContinue)
}

Assert (Test-Path $setup) "the installer has the name $setup"
Assert (-not (Test-Path $folder)) 'Breathbar is not installed yet'

$installer = Start-Process -FilePath (Resolve-Path $setup).Path -ArgumentList '/S' -PassThru
$null = $installer.Handle # without it, ExitCode stays empty
Assert ($installer.WaitForExit(300000)) 'the installer ends within 5 minutes'
Assert ($installer.ExitCode -eq 0) "the installer succeeds (exit code $($installer.ExitCode))"
Assert (Test-Path $program) 'the program is installed'

Assert (Test-Path $shortcut) 'the Start menu has a shortcut'
$target = (New-Object -ComObject WScript.Shell).CreateShortcut($shortcut).TargetPath
Assert ($target -eq $program) "the shortcut opens the program ($target)"
# Windows shows notifications only for a program whose shortcut has its identifier.
$item = (New-Object -ComObject Shell.Application).Namespace((Split-Path $shortcut)).ParseName('Breathbar.lnk')
$id = $item.ExtendedProperty('System.AppUserModel.ID')
Assert ($id -eq 'io.github.guilhermeeng99.breathbar') "the shortcut has our identifier ($id)"

$entry = Get-ItemProperty -Path $uninstall
Assert ($entry.Publisher -eq 'Guilherme Passos') "the publisher is $($entry.Publisher)"
Assert ($entry.DisplayVersion -eq $Version) "the version is $($entry.DisplayVersion)"

$app = Start-Process -FilePath $program -ArgumentList '--login' -PassThru
$null = $app.Handle
try {
  $started = Wait-For 30 {
    (Test-Log "Breathbar $Version started") -and (Test-Log 'login item: package Nsis, available')
  }
  Start-Sleep -Seconds 5
  $closed = $app.HasExited
} finally {
  if (-not $app.HasExited) {
    $app.Kill()
    $null = $app.WaitForExit(10000)
  }
  Write-Host '--- the log'
  if (Test-Path $log) { Get-Content $log } else { Write-Host '(none)' }
  Write-Host '---'
}
Assert $started 'the program writes its first log lines within 30 s'
Assert (-not $closed) 'the program stays open'
Assert (-not (Test-Log 'panicked at')) 'the program does not panic'

# What the switch "Start with Windows" writes: the uninstaller must take it away.
if (-not (Test-Path $run)) { $null = New-Item -Path $run }
$null = New-ItemProperty -Path $run -Name Breathbar -Value "`"$program`" --login" -PropertyType String -Force
Assert (Test-RunValue) 'the Run value is there'
# The uninstaller copies itself to the temporary folder and returns at once.
$null = Start-Process -FilePath "$folder\uninstall.exe" -ArgumentList '/S' -PassThru
$gone = Wait-For 90 { -not (Test-Path $program) -and -not (Test-RunValue) -and -not (Test-Path $uninstall) }
Assert (-not (Test-Path $program)) 'the program is gone'
Assert (-not (Test-RunValue)) 'the Run value is gone'
Assert $gone 'the entry in the list of apps is gone'
Assert (-not (Test-Path $shortcut)) 'the shortcut is gone'
