# Windows makes files of its own all the time, so only the ones with our name or the one of the setup count.
function Get-OurFiles([string[]]$Folders) {
  Get-ChildItem $Folders -Recurse -Force -ErrorAction Ignore | ForEach-Object FullName |
    Where-Object { $_ -match 'qaraoke|velopack|fourbite' }
}
