$ErrorActionPreference = 'Stop'

# Microsoft Windows App Runtime redistributable for the WinUI 3 frontend.
$uri = 'https://aka.ms/windowsappsdk/2.7/2.7.2/windowsappruntimeinstall-x64.exe'
$sha256 = '868F590FB7C3D714F00DE4131B2C2B7108147FE3F52E4C6CB00A343918305F4F'
$target = Join-Path $PSScriptRoot '../../target'
$runtime = Join-Path $target 'WindowsAppRuntimeInstall-x64.exe'

if ((Test-Path -LiteralPath $runtime) -and (Get-FileHash -LiteralPath $runtime).Hash -eq $sha256) {
    return
}

New-Item -ItemType Directory -Path $target -Force | Out-Null
$download = "$runtime.download"
try {
    Invoke-WebRequest -Uri $uri -OutFile $download -UseBasicParsing
    if ((Get-FileHash -LiteralPath $download).Hash -ne $sha256) {
        throw 'Microsoft Windows App Runtime download did not match the pinned SHA-256.'
    }
    Move-Item -LiteralPath $download -Destination $runtime -Force
} finally {
    if (Test-Path -LiteralPath $download) { Remove-Item -LiteralPath $download }
}
