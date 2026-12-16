$ErrorActionPreference = 'Stop'
Push-Location -LiteralPath $PSScriptRoot
try {
    $metadata = cargo.exe metadata --format-version 1 --no-deps --locked | ConvertFrom-Json
    if ($LASTEXITCODE -ne 0) { throw 'Error al obtener la carpeta de Cargo' }

    cargo.exe test --release --locked
    if ($LASTEXITCODE -ne 0) { throw 'Error en las pruebas' }
    cargo.exe build --release --locked
    if ($LASTEXITCODE -ne 0) { throw 'Error al compilar' }

    $output = Join-Path $metadata.target_directory 'distribucion'
    $exe = Join-Path $output 'IDPhoto.exe'
    $zip = Join-Path $output 'IDPhoto-Windows-x64.zip'
    $sums = Join-Path $output 'SHA256SUMS.txt'
    New-Item -ItemType Directory -Path $output -Force | Out-Null
    Copy-Item -LiteralPath (Join-Path $metadata.target_directory 'release\idphoto.exe') -Destination $exe -Force
    Compress-Archive -LiteralPath $exe,'GUIA.txt','LICENSE','LICENCIAS.txt' -DestinationPath $zip -Force
    $hash = (Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash.ToLowerInvariant()
    "$hash  IDPhoto-Windows-x64.zip" | Set-Content -LiteralPath $sums -Encoding ascii
    Get-Item -LiteralPath $zip,$sums
} finally {
    Pop-Location
}
