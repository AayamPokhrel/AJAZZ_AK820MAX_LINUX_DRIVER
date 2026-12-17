param(
    [ValidateSet('x86_64-pc-windows-msvc', 'aarch64-pc-windows-msvc')]
    [string]$Target = 'x86_64-pc-windows-msvc'
)

$ErrorActionPreference = 'Stop'
$Root = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..\..'))

Push-Location $Root
try {
    $Metadata = (& cargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json)
    if ($LASTEXITCODE -ne 0) { throw 'Cargo metadata failed' }
    $Version = ($Metadata.packages | Where-Object name -eq 'ajazz-cli').version
    $Dist = Join-Path $Metadata.target_directory "windows\$Target"
    $Bin = Join-Path $Dist 'bin'
    New-Item -ItemType Directory -Path $Bin -Force | Out-Null

    $Arch = if ($Target -like 'aarch64-*') { 'arm64' } else { 'x64' }

    & cargo build --workspace --locked --release --target $Target --config "target.$Target.rustflags=['-C', 'target-feature=+crt-static']"
    if ($LASTEXITCODE -ne 0) { throw 'Release build failed' }

    $Programs = foreach ($Name in 'ak820-gui', 'ak820ctl', 'ak820d') {
        Copy-Item -LiteralPath (Join-Path $Metadata.target_directory "$Target\release\$Name.exe") -Destination $Bin -Force -PassThru
    }

    $Docs = @(
        Copy-Item LICENSE-MIT (Join-Path $Dist 'LICENSE-MIT') -Force -PassThru
        Copy-Item LICENSE-APACHE (Join-Path $Dist 'LICENSE-APACHE') -Force -PassThru
        Copy-Item README.md (Join-Path $Dist 'README.md') -Force -PassThru
    )

    $PortableStage = Join-Path $Dist 'portable-stage'
    if (Test-Path $PortableStage) { Remove-Item $PortableStage -Recurse -Force }
    New-Item -ItemType Directory -Path $PortableStage | Out-Null
    Copy-Item ($Programs + $Docs).FullName -Destination $PortableStage -Force

    $Portable = Join-Path $Dist "AjazzAK820Max-$Version-$Arch-portable.zip"
    if (Test-Path $Portable) { Remove-Item $Portable -Force }
    Compress-Archive -Path "$PortableStage\*" -DestinationPath $Portable -Force
    Remove-Item $PortableStage -Recurse -Force
    Write-Output $Portable

    $Compiler = Get-Command ISCC.exe -ErrorAction SilentlyContinue
    if (-not $Compiler) {
        $Candidates = @(
            (Join-Path $env:LOCALAPPDATA 'Programs\Inno Setup 6\ISCC.exe'),
            (Join-Path ${env:ProgramFiles(x86)} 'Inno Setup 6\ISCC.exe')
        )
        $Compiler = $Candidates | Where-Object { Test-Path $_ } | Select-Object -First 1
    }
    if (-not $Compiler) { throw 'Inno Setup 6 is required to build the installer' }

    & $Compiler "/DProductVersion=$Version" "/DBuildDir=$Bin" "/DDistDir=$Dist" "/DTargetArch=$Arch" packaging\windows\ajazz-ak820-max.iss
    if ($LASTEXITCODE -ne 0) { throw 'Installer compilation failed' }
    Write-Output (Join-Path $Dist "AjazzAK820Max-$Version-$Arch-setup.exe")
} finally {
    Pop-Location
}
