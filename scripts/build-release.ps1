param(
    [string]$Version = "0.1.0",
    [string]$Target = "x86_64-pc-windows-msvc",
    [string]$OutputRoot = "dist"
)

$ErrorActionPreference = "Stop"
$root = (Resolve-Path (Join-Path $PSScriptRoot ".." )).Path
$dist = Join-Path $root $OutputRoot
$packageName = "AsrMtBench-$Version-windows-x64"
$package = Join-Path $dist $packageName

Push-Location $root
try {
    cargo build --workspace --release --locked --target $Target

    if (Test-Path $package) {
        Remove-Item -LiteralPath $package -Recurse -Force
    }
    New-Item -ItemType Directory -Path $package -Force | Out-Null
    New-Item -ItemType Directory -Path (Join-Path $package "runtimes") -Force | Out-Null
    New-Item -ItemType Directory -Path (Join-Path $package "licenses") -Force | Out-Null
    New-Item -ItemType Directory -Path (Join-Path $package "samples") -Force | Out-Null

    Copy-Item (Join-Path $root "target\$Target\release\asrmtbench.exe") $package
    Copy-Item (Join-Path $root "target\$Target\release\asrmtbench-gui.exe") $package
    Copy-Item (Join-Path $root "docs\USER_GUIDE.md") $package
    Copy-Item (Join-Path $root "docs\COMETKIWI_VALIDATION.md") $package
    Copy-Item (Join-Path $root "licenses\THIRD_PARTY.md") (Join-Path $package "licenses")
    Copy-Item (Join-Path $root "samples\asr.csv") (Join-Path $package "samples")
    Copy-Item (Join-Path $root "samples\asr-reference.txt") (Join-Path $package "samples")
    Copy-Item (Join-Path $root "samples\asr-hypothesis.txt") (Join-Path $package "samples")
    Copy-Item (Join-Path $root "samples\mt.jsonl") (Join-Path $package "samples")
    Copy-Item (Join-Path $root "config.example.toml") $package

    $manifest = @{
        package = $packageName
        target = $Target
        version = $Version
        generated_at = (Get-Date).ToUniversalTime().ToString("o")
        includes_models = $false
        includes_marian_runtime = $false
        binaries = @("asrmtbench.exe", "asrmtbench-gui.exe")
    }
    $manifest | ConvertTo-Json -Depth 4 | Set-Content (Join-Path $package "MANIFEST.json") -Encoding UTF8

    $zip = Join-Path $dist "$packageName.zip"
    if (Test-Path $zip) {
        Remove-Item -LiteralPath $zip -Force
    }
    tar -a -c -f $zip -C $dist $packageName
    Write-Host "发布包已生成：$zip"
}
finally {
    Pop-Location
}
