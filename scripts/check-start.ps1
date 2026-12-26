# The desktop of a CI computer with Windows, for scripts/check-start.sh. It changes
# the colours of the desktop, so it is not for a computer that somebody uses.
param(
    [ValidateSet('', 'light', 'dark')][string]$Theme = '',
    [string]$Picture = '',
    [string]$CloseWindow = '',
    [string]$Visible = '',
    [string]$ShowIcon = ''
)
$ErrorActionPreference = 'Stop'

Add-Type -Namespace Breathbar -Name Desktop -MemberDefinition @'
[DllImport("user32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
public static extern IntPtr FindWindow(string kind, string title);
[DllImport("user32.dll")]
public static extern bool IsWindowVisible(IntPtr window);
[DllImport("user32.dll")]
public static extern bool PostMessage(IntPtr window, uint message, IntPtr w, IntPtr l);
[DllImport("user32.dll", CharSet = CharSet.Unicode)]
public static extern IntPtr SendMessageTimeout(IntPtr window, uint message, IntPtr w, string l, uint flags, uint wait, out IntPtr result);
'@

if ($Theme) {
    # What "Settings > Personalization > Colors" writes, then tells every window.
    $light = [int]($Theme -eq 'light')
    $key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'
    if (-not (Test-Path $key)) { New-Item -Path $key | Out-Null }
    foreach ($name in 'AppsUseLightTheme', 'SystemUsesLightTheme') {
        Set-ItemProperty -Path $key -Name $name -Value $light -Type DWord
    }
    $all = [IntPtr]0xffff
    $settingChange = 0x001A
    $result = [IntPtr]::Zero
    [Breathbar.Desktop]::SendMessageTimeout($all, $settingChange, [IntPtr]::Zero, 'ImmersiveColorSet', 2, 2000, [ref]$result) | Out-Null
    Start-Sleep -Seconds 1
}

if ($Visible) {
    # FindWindow finds hidden windows too.
    $window = [Breathbar.Desktop]::FindWindow([NullString]::Value, $Visible)
    if ($window -eq [IntPtr]::Zero -or -not [Breathbar.Desktop]::IsWindowVisible($window)) { exit 1 }
}

if ($CloseWindow) {
    # What Alt+F4 sends.
    $window = [Breathbar.Desktop]::FindWindow([NullString]::Value, $CloseWindow)
    if ($window -eq [IntPtr]::Zero) { Write-Output "no window named $CloseWindow"; exit 1 }
    $close = 0x0010
    [Breathbar.Desktop]::PostMessage($window, $close, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null
}

if ($ShowIcon) {
    # What the switch in "Settings > Taskbar > Other system tray icons" writes.
    $icons = Get-ChildItem 'HKCU:\Control Panel\NotifyIconSettings' -ErrorAction SilentlyContinue |
        Where-Object { $_.GetValue('ExecutablePath') -like "*$ShowIcon*" }
    if (-not $icons) { Write-Output 'Windows has not stored the icon'; exit 1 }
    $icons | ForEach-Object { Set-ItemProperty -Path $_.PSPath -Name IsPromoted -Value 1 -Type DWord }
}

if ($Picture) {
    Add-Type -AssemblyName System.Windows.Forms, System.Drawing
    $area = [System.Windows.Forms.SystemInformation]::VirtualScreen
    $image = New-Object System.Drawing.Bitmap $area.Width, $area.Height
    $canvas = [System.Drawing.Graphics]::FromImage($image)
    $canvas.CopyFromScreen($area.Location, [System.Drawing.Point]::Empty, $area.Size)
    $image.Save($Picture)
    $canvas.Dispose()
    $image.Dispose()
}
