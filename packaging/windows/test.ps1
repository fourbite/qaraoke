# Tests of what try-setup.ps1 finds after the app is removed. They run on every system, without a setup.
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot/our-files.ps1"

# Stands in for the one of PowerShell. That one stops like this, whatever -ErrorAction says, when a folder goes away
# between finding it and looking into it.
function Get-ChildItem {
  [CmdletBinding()]
  param([string[]]$Path, [switch]$Recurse, [switch]$Force)
  $script:lists++
  $found = @(Microsoft.PowerShell.Management\Get-ChildItem @PSBoundParameters)
  $found | Select-Object -First 1
  if ($lists -le $goesAway) {
    $gone = [System.ComponentModel.Win32Exception]::new(2)
    $PSCmdlet.ThrowTerminatingError([Management.Automation.ErrorRecord]::new($gone, 'gone', 'ReadError', $null))
  }
  $found | Select-Object -Skip 1
}

function Confirm-Same($Found, $Expected) {
  if ("$Found" -cne "$Expected") { throw "found '$Found' and not '$Expected'" }
}

$work = Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid())
try {
  $ours = "$work/a/qaraoke.log", "$work/b/deep/velopack.log" | ForEach-Object {
    (New-Item $_ -ItemType File -Force).FullName
  }
  New-Item "$work/b/other.txt" -ItemType File | Out-Null
  $folders = "$work/a", "$work/b"

  'only files with our names count'
  $lists = $goesAway = 0
  Confirm-Same (Get-OurFiles $folders) $ours

  'when a file goes away in the middle of the list, it looks again and finds each of ours once'
  $lists = 0
  $goesAway = 2
  Confirm-Same (Get-OurFiles $folders) $ours

  'when that never ends, it fails and does not say that nothing is left'
  $lists = 0
  $goesAway = [int]::MaxValue
  $failed = $false
  try { Get-OurFiles $folders | Out-Null } catch [System.ComponentModel.Win32Exception] { $failed = $true }
  if (-not $failed) { throw 'it did not fail' }
} finally {
  Remove-Item $work -Recurse -Force -ErrorAction Ignore
}
'all tests of the files passed'
