# Downloads the offline AI runtime (llama.cpp server, CUDA build) and the
# vision-language chat model. Files land in runtime/llama and models/, which git
# ignores. Safe to re-run: what is already installed and verified is skipped,
# and partial downloads resume.
#
#   powershell -ExecutionPolicy Bypass -File scripts/fetch-ai.ps1

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$downloads = Join-Path $root "runtime\downloads"
$llamaDir = Join-Path $root "runtime\llama"
$modelsDir = Join-Path $root "models"
New-Item -ItemType Directory -Force $llamaDir, $modelsDir | Out-Null

$build = "b13097"

# llama.cpp zips: only needed when this build is not installed yet. They are
# deleted after unpacking, since only the unpacked files are used.
$runtimeZips = @(
    @{
        Name = "llama-$build-bin-win-cuda-13.5-x64.zip"
        Url = "https://github.com/ggml-org/llama.cpp/releases/download/$build/llama-$build-bin-win-cuda-13.5-x64.zip"
        Sha = "85577e90510f33079fda5ea45efc50e10756636e2dbb8ad1f692c6355b20e735"
    },
    @{
        Name = "cudart-llama-bin-win-cuda-13.5-x64.zip"
        Url = "https://github.com/ggml-org/llama.cpp/releases/download/$build/cudart-llama-bin-win-cuda-13.5-x64.zip"
        Sha = "c2bf4cc202bfbaaa7a0b75f5082457c3811326947bb216059b72839d844e9cba"
    }
)

$models = @(
    @{
        # Vision-language chat model: chats and can also see images.
        Name = "Qwen3VL-4B-Instruct-Q4_K_M.gguf"
        Url = "https://huggingface.co/Qwen/Qwen3-VL-4B-Instruct-GGUF/resolve/main/Qwen3VL-4B-Instruct-Q4_K_M.gguf"
        Sha = "66358cb18bb6b3b1b6675aa412c7a88ef01d228f481184d13668e5201c730a0a"
    },
    @{
        # The model's image encoder ("multimodal projector").
        Name = "mmproj-Qwen3VL-4B-Instruct-Q8_0.gguf"
        Url = "https://huggingface.co/Qwen/Qwen3-VL-4B-Instruct-GGUF/resolve/main/mmproj-Qwen3VL-4B-Instruct-Q8_0.gguf"
        Sha = "30ba2c7dd3127a4561b6cba9d13d0f711c91bdb38742e2f56d73c8cb596bd06d"
    }
)

function Test-Hash($path, $sha) {
    (Test-Path $path) -and ((Get-FileHash -Algorithm SHA256 $path).Hash.ToLower() -eq $sha)
}

# Downloads a file unless a verified copy is already there.
function Get-Verified($f, $dir) {
    $path = Join-Path $dir $f.Name
    if (Test-Hash $path $f.Sha) {
        Write-Host "ok        $($f.Name)"
        return $path
    }
    Write-Host "download  $($f.Name)"
    & curl.exe -L --fail --retry 3 -C - -o $path $f.Url
    if ($LASTEXITCODE -ne 0) { throw "download failed: $($f.Name)" }
    if (-not (Test-Hash $path $f.Sha)) {
        Remove-Item $path
        throw "checksum mismatch: $($f.Name) (deleted; run again)"
    }
    return $path
}

# --- llama.cpp server ---------------------------------------------------------
$serverExe = Join-Path $llamaDir "llama-server.exe"
$haveRuntime = $false
if (Test-Path $serverExe) {
    # llama-server prints its version on stderr, which Windows PowerShell treats as an error.
    $ErrorActionPreference = "Continue"
    $version = & $serverExe --version 2>&1 | Out-String
    $ErrorActionPreference = "Stop"
    $haveRuntime = $version -match "build $($build.TrimStart('b'))"
}

if ($haveRuntime) {
    Write-Host "ok        llama.cpp $build already installed"
} else {
    New-Item -ItemType Directory -Force $downloads | Out-Null
    foreach ($zip in $runtimeZips) {
        $path = Get-Verified $zip $downloads
        Expand-Archive -Force -Path $path -DestinationPath $llamaDir
    }
    # Some release zips nest everything in a folder; flatten so llama-server.exe sits in runtime/llama.
    $server = Get-ChildItem -Recurse -Filter "llama-server.exe" $llamaDir | Select-Object -First 1
    if (-not $server) { throw "llama-server.exe not found after unzip" }
    if ($server.DirectoryName -ne (Resolve-Path $llamaDir).Path) {
        Get-ChildItem $server.DirectoryName | Move-Item -Force -Destination $llamaDir
    }
    Remove-Item -Recurse -Force $downloads
    Write-Host "installed llama.cpp $build (zip files removed)"
}

# --- Model --------------------------------------------------------------------
foreach ($model in $models) {
    Get-Verified $model $modelsDir | Out-Null
}

Write-Host "ready     $serverExe"
