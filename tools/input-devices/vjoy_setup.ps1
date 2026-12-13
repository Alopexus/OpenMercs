# vJoy shaped as the setups the flight-device trial needs (PLAN_FLIGHT_DEVICES
# phase 0). Run in an ADMINISTRATOR PowerShell: vJoyConfig writes the
# driver's registry keys and restarts it. Written 2026-10-31 by a session
# without elevation, so not yet run: check each device with
# `python tools/input-devices/vjoy_feeder.py info` afterwards.
#
#   powershell -ExecutionPolicy Bypass -File tools\input-devices\vjoy_setup.ps1
#   powershell -ExecutionPolicy Bypass -File tools\input-devices\vjoy_setup.ps1 -Replug 3
#
# Every vJoy device has vendor 1234 and product BEAD, so any two of them are
# "identical devices" to a library that identifies by vendor and product:
# the HOSAS pair below is the twin-stick test, and every pair is too.
#
#   1  single stick, the Extreme 3D Pro's shape: X, Y, twist (Rz), throttle
#      slider (Sl0), 12 buttons, 1 hat. Also the HOTAS stick.
#   2  HOTAS throttle: lever (Z), two thumb axes (Rx, Ry), two wheels (Sl0,
#      Sl1), 32 buttons, 1 hat.
#   3  HOSAS left  } identical: X, Y, Z, Rx, Ry, Rz, 32 buttons, 2 hats
#   4  HOSAS right }
#   5  pedals: X (toe brake left), Y (toe brake right), Rz (rudder), and the
#      fewest buttons vJoy allows (1); a real pedal set often has none.
#   6  button panel: 128 buttons, 4 hats, one axis (vJoyConfig cannot make a
#      device with none; untick every axis in the vJoyConf window for a true
#      axis-less panel, which is what gilrs on Linux would refuse).
#
# -Replug <n>: disable and re-enable device <n>'s HID node instead (the
# replug trial). vJoy keeps all its devices under one root node, so this
# unplugs every vJoy device at once and plugs them back.
param([int]$Replug = 0)

$config = "C:\Program Files\vJoy\x64\vJoyConfig.exe"
$principal = New-Object Security.Principal.WindowsPrincipal([Security.Principal.WindowsIdentity]::GetCurrent())
if (-not $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    Write-Error "vjoy_setup: run this from an administrator PowerShell"
    exit 1
}

if ($Replug -gt 0) {
    $node = Get-PnpDevice -FriendlyName "vJoy Device" -ErrorAction Stop | Select-Object -First 1
    Write-Output "vjoy_setup: unplugging $($node.InstanceId) for 5 s"
    Disable-PnpDevice -InstanceId $node.InstanceId -Confirm:$false
    Start-Sleep -Seconds 5
    Enable-PnpDevice -InstanceId $node.InstanceId -Confirm:$false
    Write-Output "vjoy_setup: plugged back"
    exit 0
}

$devices = @(
    "1 -f -a x y rz sl0 -b 12 -p 1",
    "2 -f -a z rx ry sl0 sl1 -b 32 -p 1",
    "3 -f -a x y z rx ry rz -b 32 -p 2",
    "4 -f -a x y z rx ry rz -b 32 -p 2",
    "5 -f -a x y rz -b 1",
    "6 -f -a sl1 -b 128 -p 4"
)
foreach ($d in $devices) {
    Write-Output "vJoyConfig $d"
    & $config $d.Split(" ")
}
& $config -t
