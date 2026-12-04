[CmdletBinding()]
param([Parameter(Mandatory)][string]$Archive)
$ErrorActionPreference = 'Stop'
# None of these tests is allowed to find a DLL or data file by the build prefix.
$unpack = Join-Path ([System.IO.Path]::GetTempPath()) ([guid]::NewGuid())
$child = $null
try {
    Expand-Archive -LiteralPath $Archive -DestinationPath $unpack
    $exe = Join-Path $unpack 'OpenPulse5\bin\OpenPulse5.exe'
    $env:PATH = "$env:SystemRoot\System32;$env:SystemRoot;$env:SystemRoot\System32\OpenSSH"
    foreach ($name in 'XDG_DATA_DIRS','GSETTINGS_SCHEMA_DIR','GDK_PIXBUF_MODULE_FILE','GTK_PATH','GI_TYPELIB_PATH','MSYSTEM','MINGW_PREFIX') {
        Remove-Item "Env:$name" -ErrorAction SilentlyContinue
    }
    $env:APPDATA = Join-Path $unpack 'qa-profile'
    New-Item -ItemType Directory -Path $env:APPDATA | Out-Null
    $env:GSETTINGS_BACKEND = 'memory'
    $version = Start-Process -FilePath $exe -ArgumentList '--version' -WorkingDirectory $unpack -PassThru
    if (-not $version.WaitForExit(15000)) { $version.Kill(); throw "EXE did not start or exit" }
    if ($version.ExitCode -ne 0) { throw "EXE loader failed: $($version.ExitCode)" }
    $child = Start-Process -FilePath $exe -ArgumentList '--preview' -WorkingDirectory $unpack -PassThru
    for ($i = 0; $i -lt 80; $i++) {
        $child.Refresh()
        if ($child.HasExited) { throw "GTK preview exited: $($child.ExitCode)" }
        if ($child.MainWindowHandle -ne 0) { break }
        Start-Sleep -Milliseconds 250
    }
    if ($child.MainWindowHandle -eq 0) { throw "No native GTK preview window appeared" }
    Write-Output "Portable GTK window: $($child.MainWindowTitle)"
} finally {
    if ($child -and -not $child.HasExited) { $child.Kill(); $child.WaitForExit() }
    if (Test-Path $unpack) { Remove-Item -Recurse -Force -LiteralPath $unpack }
}
