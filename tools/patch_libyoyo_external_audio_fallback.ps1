[CmdletBinding()]
param(
    [Parameter(Mandatory)]
    [ValidateNotNullOrEmpty()]
    [string]$LibraryPath,

    [Parameter(Mandatory)]
    [ValidateNotNullOrEmpty()]
    [string]$BackupDirectory
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$expectedHash = '768262EFDCD9583A65D50C0AB9C84D0BB5A6DAEC649F04FE82E81BB979256F00'
$patches = @(
    [pscustomobject]@{
        FileOffset = 0x7A5EC0
        Expected = [byte[]](0xC0, 0x01, 0x00, 0xB4)
        Replacement = [byte[]](0xE0, 0x02, 0x00, 0xB4)
        Name = 'Audio_GetFilesystemFunctions asset-open fallback'
    }
)

$resolvedLibrary = (Resolve-Path -LiteralPath $LibraryPath).Path
$actualHash = (Get-FileHash -LiteralPath $resolvedLibrary -Algorithm SHA256).Hash
if ($actualHash -ne $expectedHash) {
    throw "Unexpected libyoyo.so SHA256: $actualHash"
}

$bytes = [System.IO.File]::ReadAllBytes($resolvedLibrary)
foreach ($patch in $patches) {
    $actual = [byte[]]$bytes[$patch.FileOffset..($patch.FileOffset + $patch.Expected.Length - 1)]
    if (($actual -join ',') -ne ($patch.Expected -join ',')) {
        throw "Unexpected instruction bytes for $($patch.Name) at 0x$($patch.FileOffset.ToString('X'))"
    }
}

$null = New-Item -ItemType Directory -Path $BackupDirectory -Force
$timestamp = Get-Date -Format 'yyyyMMddHHmmss'
$backupPath = Join-Path $BackupDirectory "libyoyo-before-external-audio-fallback-$timestamp.so"
if (Test-Path -LiteralPath $backupPath) {
    throw "Backup path already exists: $backupPath"
}
Copy-Item -LiteralPath $resolvedLibrary -Destination $backupPath

$stream = $null
try {
    $stream = [System.IO.File]::Open($resolvedLibrary, [System.IO.FileMode]::Open, [System.IO.FileAccess]::ReadWrite, [System.IO.FileShare]::None)
    foreach ($patch in $patches) {
        $stream.Position = $patch.FileOffset
        $stream.Write($patch.Replacement, 0, $patch.Replacement.Length)
    }
    $stream.Flush($true)
}
finally {
    if ($null -ne $stream) {
        $stream.Dispose()
    }
}

$patchedBytes = [System.IO.File]::ReadAllBytes($resolvedLibrary)
foreach ($patch in $patches) {
    $actual = [byte[]]$patchedBytes[$patch.FileOffset..($patch.FileOffset + $patch.Replacement.Length - 1)]
    if (($actual -join ',') -ne ($patch.Replacement -join ',')) {
        Copy-Item -LiteralPath $backupPath -Destination $resolvedLibrary -Force
        throw "Post-write verification failed for $($patch.Name); restored $backupPath"
    }
}

[pscustomobject]@{
    Library = $resolvedLibrary
    Backup = $backupPath
    SHA256 = (Get-FileHash -LiteralPath $resolvedLibrary -Algorithm SHA256).Hash
    Patched = ($patches.Name -join '; ')
}
