# Optional shortcuts for the current Windows user. Run after a local release build.
$ErrorActionPreference = 'Stop'
$dist = $PSScriptRoot
$target = if ($env:CARGO_TARGET_DIR) {
    if ([IO.Path]::IsPathRooted($env:CARGO_TARGET_DIR)) { $env:CARGO_TARGET_DIR }
    else { Join-Path $dist $env:CARGO_TARGET_DIR }
} else { Join-Path $dist 'target' }
$built = Join-Path $target 'release\fileflux-native.exe'
$exe = Join-Path $dist 'FileFlux Native.exe'
$paths = @(
    (Join-Path ([Environment]::GetFolderPath('DesktopDirectory')) 'FileFlux Native.lnk'),
    (Join-Path ([Environment]::GetFolderPath('Programs')) 'FileFlux Native.lnk')
)
if ((Get-Item -LiteralPath $built).VersionInfo.ProductName -ne 'FileFlux Native') {throw 'Build the release version first.'}
if ((Test-Path -LiteralPath $exe) -and (Get-Item -LiteralPath $exe).VersionInfo.ProductName -ne 'FileFlux Native') {throw 'The file belongs to another app.'}
if (Get-Process -Name 'FileFlux Native' -ErrorAction SilentlyContinue | Where-Object {$_.Path -eq $exe}) {throw 'Close FileFlux Native before installing the update.'}
$ws = New-Object -ComObject WScript.Shell
foreach ($path in $paths) {
    if ((Test-Path -LiteralPath $path) -and $ws.CreateShortcut($path).TargetPath -ne $exe) {throw 'Unexpected shortcut target.'}
}
Copy-Item -LiteralPath $built -Destination $exe -Force
if ((Get-FileHash -LiteralPath $exe).Hash -ne (Get-FileHash -LiteralPath $built).Hash) {throw 'Executable verification failed.'}
foreach ($path in $paths) {
    $link=$ws.CreateShortcut($path)
    $link.TargetPath=$exe
    $link.WorkingDirectory=$dist
    $link.Arguments=''
    $link.IconLocation="$exe,0"
    $link.Description='Compress video, convert files, extract audio and transcribe locally'
    $link.WindowStyle=1
    $link.Save()
    $read=$ws.CreateShortcut($path)
    if ($read.TargetPath -ne $exe -or $read.WorkingDirectory -ne $dist -or $read.Arguments -ne '') {throw 'Shortcut verification failed.'}
    Write-Output "Verified $path"
}
