# Tries the setup on a Windows 11 of CI the way a person does: installs it, opens the app from the start menu,
# presses keys, takes pictures, and removes it again. Usage: try-setup.ps1 PART SETUP PICTURES
#
# PART is one of screens, typing, sound and idle. Each installs and removes the app by itself, so that they can run at the
# same time. Never run this on a computer that somebody uses: it installs a sound driver, changes the size of the
# display, and takes away the Qaraoke that is there.
param(
  [Parameter(Mandatory)][ValidateSet('screens', 'typing', 'sound', 'idle')][string]$Part,
  [Parameter(Mandatory)][string]$Setup,
  [Parameter(Mandatory)][string]$Pictures
)
$ErrorActionPreference = 'Stop'
if (-not $env:CI) { throw 'this is only for a computer of CI' }

Add-Type -AssemblyName System.Drawing
$parts = @(Get-ChildItem "$PSHOME/ref/*.dll", "$PSHOME/System.Private.Windows.*.dll" | ForEach-Object FullName)
$parts += [System.Drawing.Bitmap].Assembly.Location
Add-Type -Path "$PSScriptRoot/Desktop.cs" -ReferencedAssemblies $parts
$data = "$env:LOCALAPPDATA/Qaraoke"
$log = "$data/logs/qaraoke.log"
$app = $null
$last = $null
New-Item -ItemType Directory -Force $Pictures | Out-Null

function Wait-Until($What, $Seconds, [scriptblock]$Check) {
  $end = (Get-Date).AddSeconds($Seconds)
  while (-not (& $Check)) {
    if ((Get-Date) -gt $end) { throw "after $Seconds seconds: no $What" }
    Start-Sleep -Milliseconds 200
  }
  "yes: $What"
}

# Windows makes files of its own all the time, so only the ones with our name or the one of the setup count.
function Get-OurFiles {
  $folders = $env:LOCALAPPDATA, $env:APPDATA, [Environment]::GetFolderPath('Desktop')
  Get-ChildItem $folders -Recurse -Force -ErrorAction Ignore | ForEach-Object FullName |
    Where-Object { $_ -match 'qaraoke|velopack|fourbite' }
}

function Get-UninstallEntry {
  Get-ChildItem HKCU:/Software/Microsoft/Windows/CurrentVersion/Uninstall -ErrorAction Ignore |
    Get-ItemProperty | Where-Object DisplayName -EQ Qaraoke
}

# A new user of Windows is asked about privacy, and on this computer about Linux, on top of everything and at any
# moment.
function Close-Questions {
  Get-Process WWAHost, wsl -ErrorAction Ignore | Stop-Process -Force -ErrorAction Ignore
}

function Install-Speaker {
  $folder = "$env:RUNNER_TEMP/speaker"
  Invoke-WebRequest https://download.vb-audio.com/Download_CABLE/VBCABLE_Driver_Pack45.zip -OutFile "$folder.zip" `
    -MaximumRetryCount 3 -RetryIntervalSec 5
  $right = 'B950E39F01AF1D04EA623C8F6D8EB9B6EA5C477C637295FABF20631C85116BFB'
  if ((Get-FileHash "$folder.zip").Hash -ne $right) { throw 'the sound driver is another one' }
  Expand-Archive "$folder.zip" $folder -Force
  $tools = 'C:/Program Files (x86)/Windows Kits/10/Tools/*/arm64/devcon.exe'
  & (Get-Item $tools | Select-Object -Last 1) install "$folder/vbMmeCable64_win10.inf" VBAudioVACWDM | Out-Host
  Wait-Until 'speaker' 20 { Get-PnpDevice -Class AudioEndpoint -Status OK -ErrorAction Ignore }
}

function Install-App {
  $process = Start-Process $Setup --silent -PassThru
  if (-not $process.WaitForExit(60000) -or $process.ExitCode) { throw 'the setup failed' }
  if (-not (Get-UninstallEntry)) { throw 'Windows does not list the app' }
}

function Start-App {
  Start-Process ([Environment]::GetFolderPath('Programs') + '/Qaraoke.lnk')
  Wait-Until 'window' 20 {
    $script:app = Get-Process qaraoke -ErrorAction Ignore | Where-Object MainWindowHandle -NE 0
    $script:app
  }
  Wait-Until 'window in front' 20 { [Desktop]::BringToFront($app.MainWindowHandle) }
  Start-Sleep 2
}

# Keys go to the window in front, so this is always ours. A person clicks on it again when something else came up.
function Confirm-Front {
  if ([Desktop]::IsInFront($app.MainWindowHandle)) { return }
  Close-Questions
  Start-Sleep -Milliseconds 500
  if (-not [Desktop]::BringToFront($app.MainWindowHandle)) { throw 'another window stays in front' }
}

# Names are the ones of System.ConsoleKey.
function Send-Key([string[]]$Keys, [switch]$Ctrl, [switch]$Shift) {
  foreach ($key in $Keys) {
    Confirm-Front
    [Desktop]::Press([ConsoleKey]$key, $Ctrl, $Shift)
    Start-Sleep -Milliseconds 60
  }
  Start-Sleep -Milliseconds 700
}

# A picture of an app that has ended would be one of the desktop.
function Confirm-Running {
  $app.Refresh()
  if ($app.HasExited) { throw "the app ended by itself with $($app.ExitCode)" }
}

# Whether it is the right screen is for a person to see.
function Save-Picture($Name) {
  Confirm-Running
  Confirm-Front
  $picture = [Desktop]::Picture($app.MainWindowHandle)
  $picture.Save("$Pictures/$Name.png")
  # Most of every screen of the app is dark, and each picture here is of something else than the one before.
  $colours = [Desktop]::Sample($picture)
  $picture.Dispose()
  $dark = @($colours | Where-Object { (($_ -shr 16) -band 255) -lt 40 -and ($_ -band 255) -lt 50 }).Count
  if ($dark -lt $colours.Count / 3) { throw "the picture $Name is not of the app" }
  if ($last -and -not (Compare-Object $last $colours -SyncWindow 0)) { throw "the picture $Name is the one before" }
  $script:last = $colours
  "picture: $Name"
}

function Get-LogCount($Text) { @(Select-String -Path $log -SimpleMatch $Text -ErrorAction Ignore).Count }

function Remove-App {
  $command = (Get-UninstallEntry).QuietUninstallString
  $program, $arguments = $command -split '(?<=\.exe")\s+', 2
  $process = Start-Process $program.Trim('"') $arguments -PassThru
  if (-not $process.WaitForExit(60000) -or $process.ExitCode) { throw 'the app was not removed' }
  Wait-Until 'app that is gone' 20 { -not (Test-Path "$env:LOCALAPPDATA/dev.fourbite.qaraoke") }
  if (Get-UninstallEntry) { throw 'Windows still lists the app' }
  $folder = [regex]::Escape((Resolve-Path $data).Path)
  $left = Get-OurFiles | Where-Object { $_ -notmatch "^$folder(\\library\.db.*|\\Songs(\\.*)?)?$" }
  if ($left) { throw "left behind:`n$($left -join "`n")" }
  if (-not (Test-Path "$data/library.db")) { throw 'the settings are gone' }
  if (-not (Test-Path "$data/Songs/*.kar")) { throw 'the songs are gone' }
  'yes: only songs and settings are left'
}

function Start-DemoSong {
  Send-Key Enter
  Wait-Until 'demo song' 10 { Test-Path "$data/Songs/*.kar" }
  Start-Sleep 2
}

function Test-Screens {
  Save-Picture first-run
  Start-DemoSong
  Save-Picture stage
  Send-Key UpArrow, UpArrow
  Save-Picture key
  Send-Key I -Ctrl
  Save-Picture song-page
  Send-Key I -Ctrl
  [Desktop]::Type('auld')
  Start-Sleep 1
  Save-Picture picker
  Send-Key Enter
  Send-Key E -Ctrl
  Save-Picture skipped
  Send-Key E -Ctrl
  Send-Key OemComma -Ctrl
  Save-Picture settings
  Send-Key OemComma -Ctrl
  Send-Key T -Ctrl
  Start-Sleep 4
  Save-Picture new-year-number
  Start-Sleep 8
  Save-Picture new-year
  Send-Key T -Ctrl
  Send-Key Escape, Escape
  # To the end of the song.
  Send-Key (@('RightArrow') * 40)
  Start-Sleep 1
  Save-Picture break
}

function Test-Idle {
  Start-DemoSong
  Save-Picture stage
  Send-Key RightArrow -Ctrl
  Start-Sleep 63
  Save-Picture idle
}

# Two pictures of one screen have the same points. In another language, about one in 20 is different.
function Test-SameScreen($One, $Other) {
  @(Compare-Object $One $Other -SyncWindow 0).Count / 2 -le $One.Count / 100
}

# Writes the language where the app keeps it, so that no key has to find its row. The app lets nobody else into its
# library, so it is closed for that.
function Use-Language($Code) {
  if (-not $app.CloseMainWindow() -or -not $app.WaitForExit(10000)) { throw 'the app does not close' }
  $write = @'
import sqlite3, sys
library = sqlite3.connect(sys.argv[1])
with library:
    library.execute("INSERT OR REPLACE INTO settings (name, value) VALUES ('language', ?)", sys.argv[2:])
library.close()
'@
  $write | python - "$data/library.db" $Code
  if ($LASTEXITCODE) { throw 'the language is not written' }
  Start-App
}

# Only the language is different between the two pictures, so they are the same when the app does not take it.
function Switch-ToThai {
  Use-Language en
  Send-Key OemComma -Ctrl
  Save-Picture settings-in-english
  $english = $last
  Use-Language th
  Save-Picture first-run-in-thai
  Send-Key OemComma -Ctrl
  Save-Picture settings-in-thai
  if (Test-SameScreen $english $last) { throw 'the app is not in Thai' }
  'yes: the app is in Thai'
  Send-Key OemComma -Ctrl
}

function Test-Typing {
  Switch-ToThai
  Start-DemoSong
  Save-Picture stage
  Send-Key OemComma -Ctrl
  Save-Picture settings
  $settings = $last
  Send-Key OemComma -Ctrl
  $text = 'น้ำใจ ที่รัก ก๋วยเตี๋ยว ผู้ปิ่น'
  [Desktop]::UseLayout($app.MainWindowHandle, '0000041E')
  Start-Sleep 1
  [Desktop]::Type($text)
  Start-Sleep 1
  Save-Picture typed-thai
  Set-Clipboard 'nothing'
  Send-Key A, C -Ctrl
  $typed = Get-Clipboard -Raw
  if ($typed -cne $text) { throw "typed $text and got $typed" }
  'yes: every Thai letter is in the search'
  Send-Key OemComma -Ctrl
  Save-Picture settings-with-thai-keys
  if (-not (Test-SameScreen $settings $last)) {
    throw 'Ctrl and the key of the comma do not open the settings in Thai'
  }
  'yes: the settings open with the Thai layout too'
  Send-Key OemComma -Ctrl
  # Away with the search, and back to the stage.
  Send-Key Escape, Escape
  $sizes = [Desktop]::Sizes()
  "the display can be $($sizes -join ', ')"
  $sizes = $sizes | Where-Object { [int]($_ -split 'x')[0] -ge 1024 }
  if (@($sizes).Count -lt 2) { throw 'the display has only one size' }
  foreach ($size in ($sizes | Select-Object -First 1), ($sizes | Select-Object -Last 1)) {
    [Desktop]::SetSize($size)
    Start-Sleep 2
    Send-Key F11
    Start-Sleep 1
    if (-not [Desktop]::FillsDisplay($app.MainWindowHandle)) { throw "no full screen at $size" }
    Save-Picture "full-screen-$size"
    Send-Key F11
    Start-Sleep 1
    if ([Desktop]::FillsDisplay($app.MainWindowHandle)) { throw "full screen stays at $size" }
  }
  "yes: full screen at two sizes"
}

function Test-Sound {
  Start-DemoSong
  Wait-Until 'sound' 10 { (Get-LogCount 'a speaker is open') -eq 1 }
  $asked = powercfg /requests | Out-String
  if ($asked -notmatch '(?s)DISPLAY:\s+\[PROCESS\][^\r\n]*qaraoke\.exe') { throw "the display may sleep in a song: $asked" }
  'yes: the display stays on'
  Save-Picture before-the-speaker-goes
  # The driver has two. The names of the ones that play have 0.0.0 in them.
  $speakers = (Get-PnpDevice -Class AudioEndpoint -Status OK).InstanceId -like '*{0.0.0.*' -replace '^SWD\\MMDEVAPI\\'
  # Windows can refuse a speaker that comes back, most of all the second time.
  foreach ($time in 1..3) {
    $speakers | ForEach-Object { [Desktop]::TurnSpeaker($_, $false) }
    Wait-Until 'word about the lost speaker' 10 { (Get-LogCount 'trouble: OutputLost') -eq $time }
    Start-Sleep 1
    Save-Picture "speaker-lost-$time"
    $speakers | ForEach-Object { [Desktop]::TurnSpeaker($_, $true) }
    Wait-Until 'sound again' 10 { (Get-LogCount 'a speaker is open') -eq $time + 1 }
    Start-Sleep 2
    Save-Picture "speaker-back-$time"
  }
  # This computer cannot sleep. For the app, sleep is time in which it does not run.
  [Desktop]::Suspend($app.Handle, $true)
  Start-Sleep 8
  [Desktop]::Suspend($app.Handle, $false)
  Start-Sleep 3
  # The app may have noticed that the sound stopped, and then it opens the speaker again.
  Wait-Until 'sound after a pause of the app' 10 {
    (Get-LogCount 'a speaker is open') -eq (Get-LogCount 'trouble: OutputLost') + 1
  }
  Start-Sleep 1
  Save-Picture after-a-pause-of-the-app
  Start-Sleep 2
  Save-Picture song-goes-on
}

Close-Questions
Install-Speaker
Install-App
try {
  Start-App
  & "Test-$Part"
  Confirm-Running
} catch {
  # What the screen looked like says more than the message.
  [Desktop]::Picture([IntPtr]::Zero).Save("$Pictures/failed.png")
  Get-Content $log -ErrorAction Ignore
  throw
}
# The app is still open, as it can be when somebody removes it.
Remove-App
