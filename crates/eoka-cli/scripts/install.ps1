# Install the eoka CLI and the eoka-mcp server on Windows from a GitHub release.
#
#   $env:EOKA_VERSION      release to install (default: the latest release)
#   $env:EOKA_INSTALL_DIR  destination directory (default: %LOCALAPPDATA%\Programs\eoka)
#   $env:GITHUB_TOKEN      optional, raises the GitHub API rate limit
#
#   irm https://raw.githubusercontent.com/shrimp-software/eoka-tools/main/crates/eoka-cli/scripts/install.ps1 | iex
#
# An installed CLI updates both binaries with `eoka update`. Installed copies
# of the agent skill are rewritten to match the binary this script installs.
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$repo = 'shrimp-software/eoka-tools'
$headers = @{ 'User-Agent' = 'eoka-install' }
if ($env:GITHUB_TOKEN) { $headers['Authorization'] = "Bearer $env:GITHUB_TOKEN" }

$version = $env:EOKA_VERSION
if (-not $version) {
    $latest = Invoke-RestMethod -Headers $headers "https://api.github.com/repos/$repo/releases/latest"
    $version = $latest.tag_name -replace '^v', ''
}
if ($version -notmatch '^[0-9][0-9.]*$') { throw "Invalid EOKA_VERSION '$version'" }

$arch = [System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture
if ($arch -ne 'X64') {
    throw "No eoka release for Windows on $arch; install from source: cargo install --locked eoka-cli eoka-mcp"
}
$target = 'x86_64-pc-windows-msvc'
$asset = "eoka-$target.tar.gz"
$installDir = if ($env:EOKA_INSTALL_DIR) { $env:EOKA_INSTALL_DIR } else { Join-Path $env:LOCALAPPDATA 'Programs\eoka' }
$base = "https://github.com/$repo/releases/download/v$version"
$scratch = Join-Path ([System.IO.Path]::GetTempPath()) ("eoka-install-" + [System.Guid]::NewGuid())
New-Item -ItemType Directory -Path $scratch | Out-Null
try {
    Invoke-WebRequest -Headers $headers -Uri "$base/$asset" -OutFile (Join-Path $scratch $asset)
    Invoke-WebRequest -Headers $headers -Uri "$base/SHA256SUMS" -OutFile (Join-Path $scratch 'SHA256SUMS')
    $expected = (Get-Content (Join-Path $scratch 'SHA256SUMS') |
        ForEach-Object { $fields = $_ -split '\s+'; if ($fields[1] -eq $asset) { $fields[0] } } |
        Select-Object -First 1)
    if (-not $expected -or $expected.Length -ne 64) { throw "SHA256SUMS has no entry for $asset" }
    $actual = (Get-FileHash -Algorithm SHA256 (Join-Path $scratch $asset)).Hash.ToLowerInvariant()
    if ($actual -ne $expected.ToLowerInvariant()) { throw "Checksum mismatch for $asset" }
    tar -xzf (Join-Path $scratch $asset) -C $scratch eoka.exe eoka-mcp.exe
    if ($LASTEXITCODE -ne 0) { throw "Could not unpack $asset" }
    foreach ($binary in 'eoka', 'eoka-mcp') {
        $reported = & (Join-Path $scratch "$binary.exe") --version
        if ($reported -ne "$binary $version") { throw "Downloaded $binary reports '$reported', expected '$binary $version'" }
    }
    New-Item -ItemType Directory -Force -Path $installDir | Out-Null
    foreach ($binary in 'eoka-mcp', 'eoka') {
        $destination = Join-Path $installDir "$binary.exe"
        if (Test-Path $destination) {
            $retired = Join-Path $installDir "$binary.old-$PID.exe"
            Move-Item -Force $destination $retired
            Remove-Item -Force -ErrorAction SilentlyContinue $retired
        }
        Move-Item -Force (Join-Path $scratch "$binary.exe") $destination
    }
} finally {
    Remove-Item -Recurse -Force -ErrorAction SilentlyContinue $scratch
}
Write-Host "Installed eoka and eoka-mcp $version to $installDir"
& (Join-Path $installDir 'eoka.exe') skill refresh 2>$null | Out-Null
$userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
if (-not (($userPath -split ';') -contains $installDir)) {
    [Environment]::SetEnvironmentVariable('Path', ($userPath.TrimEnd(';') + ";$installDir").TrimStart(';'), 'User')
    Write-Host "Added $installDir to your user PATH; open a new terminal to run eoka"
}
