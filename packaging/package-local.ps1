# Build and package Zaslop locally on Windows (Portable .exe + Inno Setup .exe)
# without mutating tracked packaging templates (which keep the 0.0.0 sentinel).
$ErrorActionPreference = "Stop"

$RootDir = Split-Path -Parent $PSScriptRoot
Push-Location $RootDir
try {
    $MetaJson = cargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json
    $Pkg = $MetaJson.packages | Where-Object { $_.name -eq "zaslop" } | Select-Object -First 1
    $Ver = $Pkg.version
    if (-not $Ver) {
        throw "Could not resolve zaslop version from Cargo.toml"
    }

    Write-Host "=== Building Zaslop v$Ver ==="
    cargo build --release --locked --bin zaslop
    if ($LASTEXITCODE -ne 0) { throw "Cargo build failed: $LASTEXITCODE" }

    New-Item -ItemType Directory -Force -Path dist | Out-Null
    $PortableOut = "dist\zaslop-$Ver-portable-windows-x86_64.exe"
    Copy-Item "target\release\zaslop.exe" $PortableOut -Force
    Write-Host "=== Built $PortableOut ==="

    if (Get-Command iscc -ErrorAction SilentlyContinue) {
        & "$PSScriptRoot\windows\get-app-runtime.ps1"
        $NumericVer = $Ver -replace '[-+].*$', ''
        iscc "/DMyAppVersion=$Ver" "/DMyAppNumericVersion=$NumericVer" "packaging\windows\installer.iss"
        if ($LASTEXITCODE -ne 0) { throw "Inno Setup build failed: $LASTEXITCODE" }
        $SetupOut = "dist\zaslop-$Ver-setup-windows-x86_64.exe"
        Move-Item "dist\zaslop-setup-windows-x86_64.exe" $SetupOut -Force
        Write-Host "=== Built $SetupOut ==="
    } else {
        Write-Warning "Inno Setup (iscc) not found in PATH; skipped setup installer generation."
    }
} finally {
    Pop-Location
}
