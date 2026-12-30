# Windows makes files of its own all the time, so only the ones with our name or the one of the setup count.
function Get-OurFiles([string[]]$Folders) {
  $tries = 5
  foreach ($try in 1..$tries) {
    try {
      $files = Get-ChildItem $Folders -Recurse -Force -ErrorAction Ignore
      return $files.FullName | Where-Object { $_ -match 'qaraoke|velopack|fourbite' }
    } catch [System.ComponentModel.Win32Exception] {
      # A folder went away before the list came to it. That ends the list whatever ErrorAction says, and half a list
      # would hide a file that is left behind.
      if ($try -eq $tries) { throw }
      Start-Sleep -Milliseconds 500
    }
  }
}
