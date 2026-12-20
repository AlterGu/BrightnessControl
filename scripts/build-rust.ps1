$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot

# Use KTC_RUST_ROOT for a portable toolchain, or the local installation used
# while developing this project. Otherwise fall back to tools already on PATH.
$rustRoot = $env:KTC_RUST_ROOT
if (-not $rustRoot -and (Test-Path -LiteralPath 'D:\InstallDir\Application\Rust')) {
    $rustRoot = 'D:\InstallDir\Application\Rust'
}

$pathParts = @()
$mingwBin = $null
if ($rustRoot) {
    $cargoHome = Join-Path $rustRoot 'cargo'
    $rustupHome = Join-Path $rustRoot 'rustup'
    if (Test-Path -LiteralPath (Join-Path $cargoHome 'bin\cargo.exe')) {
        $env:CARGO_HOME = $cargoHome
        $pathParts += (Join-Path $cargoHome 'bin')
    }
    if (Test-Path -LiteralPath $rustupHome) {
        $env:RUSTUP_HOME = $rustupHome
    }
    foreach ($candidate in @(
        (Join-Path $rustRoot 'mingw64\mingw64\bin'),
        (Join-Path $rustRoot 'mingw64\bin')
    )) {
        if (Test-Path -LiteralPath (Join-Path $candidate 'windres.exe')) {
            $mingwBin = $candidate
            break
        }
    }
}
if (-not $mingwBin) {
    $windresCommand = Get-Command windres.exe -ErrorAction SilentlyContinue
    if ($windresCommand) {
        $mingwBin = Split-Path -Parent $windresCommand.Source
    }
}
if (-not $mingwBin) {
    throw 'windres.exe not found. Install MinGW-w64 or set KTC_RUST_ROOT to a portable Rust/MinGW directory.'
}
foreach ($tool in @('x86_64-w64-mingw32-gcc.exe', 'dlltool.exe', 'windres.exe')) {
    if (!(Test-Path -LiteralPath (Join-Path $mingwBin $tool))) {
        throw "Required MinGW tool is missing: $(Join-Path $mingwBin $tool)"
    }
}
$pathParts += $mingwBin
$env:PATH = ($pathParts + $env:PATH) -join ';'
$windres = Join-Path $mingwBin 'windres.exe'
$cargoCommand = Get-Command cargo.exe -ErrorAction SilentlyContinue
if (-not $cargoCommand) {
    throw 'cargo.exe not found. Install Rust or set KTC_RUST_ROOT.'
}
$env:CARGO_TARGET_DIR = Join-Path $root 'artifacts\rust-target'
$resourceObj = Join-Path $env:CARGO_TARGET_DIR 'app-resource.o'
New-Item -ItemType Directory -Force -Path $env:CARGO_TARGET_DIR | Out-Null
$assetsDir = Join-Path $root 'rust\assets'
Push-Location -LiteralPath $assetsDir
try {
    & $windres --input app.rc --output $resourceObj --output-format=coff --target=pe-x86-64
    if ($LASTEXITCODE -ne 0) { throw 'Rust resource compilation failed' }
} finally {
    Pop-Location
}
$env:CARGO_ENCODED_RUSTFLAGS = @(
    '-C', 'target-feature=+crt-static',
    '-C', 'link-self-contained=yes',
    '-C', 'link-arg=-Wl,--subsystem,windows',
    '-C', "link-arg=$resourceObj"
) -join [char]31
Push-Location -LiteralPath (Join-Path $root 'rust')
try {
    & $cargoCommand.Source build --release --locked --target x86_64-pc-windows-gnu
    if ($LASTEXITCODE -ne 0) { throw 'Rust build failed' }
} finally {
    Pop-Location
}
$source = Join-Path $env:CARGO_TARGET_DIR 'x86_64-pc-windows-gnu\release\brightness_control.exe'
$destination = Join-Path $root 'artifacts\rust-gdi\BrightnessControl-GDI.exe'
New-Item -ItemType Directory -Force -Path (Split-Path $destination) | Out-Null
try {
    Copy-Item -LiteralPath $source -Destination $destination -Force
} catch {
    throw "Cannot replace $destination. Exit the running BrightnessControl-GDI.exe process and retry. $($_.Exception.Message)"
}
Get-Item -LiteralPath $destination | Select-Object Name,Length
