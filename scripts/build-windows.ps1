# Standalone Venturi portable bundle (.zip) for Windows x86_64, with FFmpeg 9.x
# (GPL shared: libx264, librubberband, NVENC, Vulkan, LAME, Opus, Vorbis) and
# ONNX Runtime + DirectML DLLs bundled next to Venturi.exe.
#
# Usage: pwsh -File scripts/build-windows.ps1
$ErrorActionPreference = "Stop"

$Root = Resolve-Path (Join-Path $PSScriptRoot "..")
Set-Location $Root

$TargetDir = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $Root "target" }
New-Item -ItemType Directory -Force -Path $TargetDir | Out-Null
$TargetDir = (Resolve-Path $TargetDir).Path

$FfmpegRoot = Join-Path $TargetDir "ffmpeg-win64-8.1"
$FfmpegZip = Join-Path $TargetDir "ffmpeg-win64.zip"
$FfmpegUrl = "https://github.com/FFmpeg-Builds/FFmpeg-Builds/releases/download/latest/ffmpeg-n8.1-latest-win64-gpl-shared-8.1.zip"

if (-not (Test-Path (Join-Path $FfmpegRoot "include\libavcodec\avcodec.h"))) {
    Write-Host "Downloading FFmpeg 8.1 win64 GPL shared..."
    Invoke-WebRequest -Uri $FfmpegUrl -OutFile $FfmpegZip
    $ExtractTmp = Join-Path $TargetDir "ffmpeg-win64-tmp"
    if (Test-Path $ExtractTmp) { Remove-Item -Recurse -Force $ExtractTmp }
    Expand-Archive -Path $FfmpegZip -DestinationPath $ExtractTmp -Force
    $Inner = Get-ChildItem -Path $ExtractTmp -Directory | Select-Object -First 1
    if (Test-Path $FfmpegRoot) { Remove-Item -Recurse -Force $FfmpegRoot }
    Move-Item -Path $Inner.FullName -Destination $FfmpegRoot
    Remove-Item -Recurse -Force $ExtractTmp
    Remove-Item -Force $FfmpegZip
}

# Locate libclang for ffmpeg-sys-next bindgen (preinstalled on GitHub windows-latest).
if (-not $env:LIBCLANG_PATH) {
    $LlvmBin = "C:\Program Files\LLVM\bin"
    if (Test-Path (Join-Path $LlvmBin "libclang.dll")) {
        $env:LIBCLANG_PATH = $LlvmBin
    }
}

$env:FFMPEG_DIR = $FfmpegRoot
$env:PATH = "$(Join-Path $FfmpegRoot 'bin');$env:PATH"

cargo build -p vv-app --release
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

$ReleaseDir = Join-Path $TargetDir "release"
$OutDir = Join-Path $TargetDir "windows"
$Stage = Join-Path $OutDir "Venturi"
$ZipPath = Join-Path $OutDir "Venturi-windows-x86_64.zip"

if (Test-Path $Stage) { Remove-Item -Recurse -Force $Stage }
New-Item -ItemType Directory -Force -Path $Stage | Out-Null

Copy-Item (Join-Path $ReleaseDir "vv-app.exe") (Join-Path $Stage "Venturi.exe")
Copy-Item (Join-Path $FfmpegRoot "bin\*.dll") $Stage

# Copy ONNX Runtime / DirectML DLLs emitted by ort copy-dylibs (if any).
Get-ChildItem -Path $ReleaseDir -Filter "*.dll" -ErrorAction SilentlyContinue | ForEach-Object {
    Copy-Item $_.FullName $Stage -Force
}

if (Test-Path $ZipPath) { Remove-Item -Force $ZipPath }
Compress-Archive -Path $Stage -DestinationPath $ZipPath -CompressionLevel Optimal

Write-Host "Standalone dir: $Stage"
Write-Host "Standalone zip: $ZipPath"
