# Downloads the offline AI runtime (llama.cpp server, CUDA build: for developing
# on an NVIDIA card; the app picks Vulkan on AMD and Intel ones), the
# vision-language chat model, and the voice models (speech-to-text, voice
# activity detection, text-to-speech). Files land in runtime/llama and models/,
# which git ignores. Safe to re-run: what is already installed and verified is skipped,
# and partial downloads resume.
#
#   powershell -ExecutionPolicy Bypass -File scripts/fetch-ai.ps1

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$downloads = Join-Path $root "runtime\downloads"
$llamaDir = Join-Path $root "runtime\llama"
$modelsDir = Join-Path $root "models"
$voiceDir = Join-Path $modelsDir "voice"
New-Item -ItemType Directory -Force $llamaDir, $modelsDir, $voiceDir | Out-Null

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
        # Qwen3.5-4B: chats and can also see images. Unsloth's GGUF of it
        # (Qwen publishes none), pinned to one commit. Same names as the app's
        # setup.rs and llm::MODELS.
        Name = "Qwen3.5-4B-Q4_K_M.gguf"
        Url = "https://huggingface.co/unsloth/Qwen3.5-4B-GGUF/resolve/e87f176479d0855a907a41277aca2f8ee7a09523/Qwen3.5-4B-Q4_K_M.gguf"
        Sha = "00fe7986ff5f6b463e62455821146049db6f9313603938a70800d1fb69ef11a4"
    },
    @{
        # The model's image encoder ("multimodal projector"), saved under the model's name.
        Name = "mmproj-Qwen3.5-4B-F16.gguf"
        Url = "https://huggingface.co/unsloth/Qwen3.5-4B-GGUF/resolve/e87f176479d0855a907a41277aca2f8ee7a09523/mmproj-F16.gguf"
        Sha = "cd88edcf8d031894960bb0c9c5b9b7e1fea6ebee02b9f7ce925a00d12891f864"
    }
)

# Voice models (sherpa-onnx, run on the CPU inside the app). The archives are
# unpacked into models/voice/<Folder> and then deleted.
$voiceArchives = @(
    @{
        # Speech-to-text: Chinese, English, Japanese, Korean, Cantonese.
        Name = "sherpa-onnx-sense-voice-zh-en-ja-ko-yue-int8-2025-09-09.tar.bz2"
        Url = "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/sherpa-onnx-sense-voice-zh-en-ja-ko-yue-int8-2025-09-09.tar.bz2"
        Sha = "7305f7905bfcf77fa0b39388a313f3da35c68d971661a65475b56fb2162c8e63"
        Folder = "sherpa-onnx-sense-voice-zh-en-ja-ko-yue-int8-2025-09-09"
    },
    @{
        # Text-to-speech: Mochi's voice, Chinese and English. Full precision on
        # purpose: on desktop CPUs the int8 version is ~2.5x slower, too slow to
        # speak in real time.
        Name = "kokoro-multi-lang-v1_1.tar.bz2"
        Url = "https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/kokoro-multi-lang-v1_1.tar.bz2"
        Sha = "b78e1ac42b852e839cceaafbe88f66806bf5860992d1d7b9a3f2ad1198427aed"
        Folder = "kokoro-multi-lang-v1_1"
    },
    @{
        # Keyword spotting for the opt-in "Hi Mochi" wake word (Chinese and English).
        Name = "sherpa-onnx-kws-zipformer-zh-en-3M-2025-12-20.tar.bz2"
        Url = "https://github.com/k2-fsa/sherpa-onnx/releases/download/kws-models/sherpa-onnx-kws-zipformer-zh-en-3M-2025-12-20.tar.bz2"
        Sha = "68447f4fbc67e70eee3a93961f36e81e98f47aef73ce7e7ca00885c6cd3616a6"
        Folder = "sherpa-onnx-kws-zipformer-zh-en-3M-2025-12-20"
    }
)
$voiceFiles = @(
    @{
        # Voice activity detection: notices when you stop talking.
        Name = "silero_vad.onnx"
        Url = "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/silero_vad.onnx"
        Sha = "9e2449e1087496d8d4caba907f23e0bd3f78d91fa552479bb9c23ac09cbb1fd6"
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

# --- Voice --------------------------------------------------------------------
foreach ($f in $voiceFiles) {
    Get-Verified $f $voiceDir | Out-Null
}
foreach ($a in $voiceArchives) {
    $folder = Join-Path $voiceDir $a.Folder
    if (Test-Path (Join-Path $folder "tokens.txt")) {
        Write-Host "ok        $($a.Folder)"
        continue
    }
    New-Item -ItemType Directory -Force $downloads | Out-Null
    $path = Get-Verified $a $downloads
    # Windows' own bsdtar (unpacks .bz2 by itself), not a tar from another toolset on PATH.
    & (Join-Path $env:SystemRoot "System32\tar.exe") -xjf $path -C $voiceDir
    if ($LASTEXITCODE -ne 0) { throw "unpack failed: $($a.Name)" }
    if (-not (Test-Path (Join-Path $folder "tokens.txt"))) { throw "unexpected archive layout: $($a.Name)" }
    Remove-Item $path
    Write-Host "installed $($a.Folder) (archive removed)"
}
if (Test-Path $downloads) { Remove-Item -Recurse -Force $downloads }

Write-Host "ready     $serverExe"
