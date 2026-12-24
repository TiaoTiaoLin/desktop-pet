//! First-run setup: downloads the AI files Mochi needs (the same ones
//! scripts/fetch-ai.ps1 fetches for developers) into the app's data folder,
//! with progress, resuming, and a checksum on every file. Only runs when you
//! press Download in the setup window; nothing about you is sent.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Emitter, Manager};
use tokio::io::AsyncWriteExt;

/// The two parts you can choose to download.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Part {
    /// Chatting and seeing the screen: llama.cpp (CUDA on NVIDIA cards,
    /// Vulkan on AMD and Intel ones) and the Qwen3.5 model.
    Chat,
    /// Listening and speaking: SenseVoice, Silero VAD and Kokoro.
    Voice,
    /// The small "Hi Mochi" keyword model, fetched when you turn the wake word on.
    Wake,
    /// The English dictionary for learning words: ECDICT and Open English WordNet.
    Dict,
}

enum Unpack {
    /// Keep the file as it is, in this folder (relative to the data folder).
    Into(&'static str),
    /// A zip (or, off Windows, a .tar.gz) of llama.cpp: unpack into llama/ and flatten.
    LlamaZip,
    /// A .tar.bz2 of a voice model: unpack into models/voice.
    VoiceArchive,
}

/// Which llama.cpp build a PC gets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Build {
    /// NVIDIA cards: the fastest.
    Cuda,
    /// AMD and Intel graphics (and NVIDIA ones too, more slowly).
    Vulkan,
    /// Macs with Apple silicon.
    Metal,
    /// Intel Macs: on the processor.
    MacIntel,
    /// Linux, on any graphics card with a Vulkan driver.
    LinuxVulkan,
    LinuxArm,
}

/// The program that runs the chat model.
pub const LLAMA_SERVER: &str = if cfg!(windows) { "llama-server.exe" } else { "llama-server" };

/// On Windows, CUDA when NVIDIA's driver is installed (it puts nvcuda.dll in System32),
/// otherwise Vulkan, which AMD and Intel drivers support.
pub fn build() -> Build {
    if cfg!(target_os = "macos") {
        return if cfg!(target_arch = "aarch64") { Build::Metal } else { Build::MacIntel };
    }
    if cfg!(target_os = "linux") {
        return if cfg!(target_arch = "aarch64") { Build::LinuxArm } else { Build::LinuxVulkan };
    }
    static BUILD: std::sync::OnceLock<Build> = std::sync::OnceLock::new();
    *BUILD.get_or_init(|| {
        let system = std::env::var("SystemRoot").map(|r| PathBuf::from(r).join("System32")).unwrap_or_default();
        if system.join("nvcuda.dll").is_file() { Build::Cuda } else { Build::Vulkan }
    })
}

struct Download {
    part: Part,
    /// Only for this llama.cpp build (None: for every PC).
    build: Option<Build>,
    name: &'static str,
    url: &'static str,
    sha: &'static str,
    size: u64,
    unpack: Unpack,
}

const DOWNLOADS: &[Download] = &[
    // ECDICT, pinned to one commit (MIT, github.com/skywind3000/ECDICT).
    Download {
        build: None,
        part: Part::Dict,
        name: crate::words::dict::ECDICT,
        url: "https://raw.githubusercontent.com/skywind3000/ECDICT/39cfb9672c0906b63569e0453c2e6abfb9ab182a/ecdict.csv",
        sha: "d1ecbdf9ee2b920afb6f430ca6b6bb9f559588cf0dff86e04bd255f9390843cc",
        size: 66_009_548,
        unpack: Unpack::Into("dict"),
    },
    // Open English WordNet 2026 (CC BY 4.0, en-word.net).
    Download {
        build: None,
        part: Part::Dict,
        name: crate::words::dict::WORDNET,
        url: "https://github.com/globalwordnet/english-wordnet/releases/download/2026-edition/english-wordnet-2026.xml.gz",
        sha: "4be64823834af267cb311995bcd46fca7a64f1c7d5b5f21c3fd747f78b861c5c",
        size: 11_306_835,
        unpack: Unpack::Into("dict"),
    },
    Download {
        build: Some(Build::Cuda),
        part: Part::Chat,
        name: "llama-b13097-bin-win-cuda-13.5-x64.zip",
        url: "https://github.com/ggml-org/llama.cpp/releases/download/b13097/llama-b13097-bin-win-cuda-13.5-x64.zip",
        sha: "85577e90510f33079fda5ea45efc50e10756636e2dbb8ad1f692c6355b20e735",
        size: 235_391_475,
        unpack: Unpack::LlamaZip,
    },
    Download {
        build: Some(Build::Cuda),
        part: Part::Chat,
        name: "cudart-llama-bin-win-cuda-13.5-x64.zip",
        url: "https://github.com/ggml-org/llama.cpp/releases/download/b13097/cudart-llama-bin-win-cuda-13.5-x64.zip",
        sha: "c2bf4cc202bfbaaa7a0b75f5082457c3811326947bb216059b72839d844e9cba",
        size: 426_314_199,
        unpack: Unpack::LlamaZip,
    },
    Download {
        build: Some(Build::Vulkan),
        part: Part::Chat,
        name: "llama-b13097-bin-win-vulkan-x64.zip",
        url: "https://github.com/ggml-org/llama.cpp/releases/download/b13097/llama-b13097-bin-win-vulkan-x64.zip",
        sha: "eefb0e6c7ebb5af521d68ea5733dba62e89f30c503e2fd0a4d8706b015653de4",
        size: 38_725_523,
        unpack: Unpack::LlamaZip,
    },
    Download {
        build: Some(Build::Metal),
        part: Part::Chat,
        name: "llama-b13097-bin-macos-arm64.tar.gz",
        url: "https://github.com/ggml-org/llama.cpp/releases/download/b13097/llama-b13097-bin-macos-arm64.tar.gz",
        sha: "8223111b14345630d64b50887d773313b8f85b101914b73b644b90beedcd2696",
        size: 17_239_547,
        unpack: Unpack::LlamaZip,
    },
    Download {
        build: Some(Build::MacIntel),
        part: Part::Chat,
        name: "llama-b13097-bin-macos-x64.tar.gz",
        url: "https://github.com/ggml-org/llama.cpp/releases/download/b13097/llama-b13097-bin-macos-x64.tar.gz",
        sha: "46f933723a0e83a5a3fcf849952c117adcbb11575d40f0272a5cdc79c6189251",
        size: 12_819_708,
        unpack: Unpack::LlamaZip,
    },
    Download {
        build: Some(Build::LinuxVulkan),
        part: Part::Chat,
        name: "llama-b13097-bin-ubuntu-vulkan-x64.tar.gz",
        url: "https://github.com/ggml-org/llama.cpp/releases/download/b13097/llama-b13097-bin-ubuntu-vulkan-x64.tar.gz",
        sha: "ee74fdb7a94dff7bf3c89375bbbf87501298d3638ca7e13da785bb1bc83fa285",
        size: 36_648_782,
        unpack: Unpack::LlamaZip,
    },
    Download {
        build: Some(Build::LinuxArm),
        part: Part::Chat,
        name: "llama-b13097-bin-ubuntu-vulkan-arm64.tar.gz",
        url: "https://github.com/ggml-org/llama.cpp/releases/download/b13097/llama-b13097-bin-ubuntu-vulkan-arm64.tar.gz",
        sha: "01a71b751728c6b83fccb0c4b421ce336960d14f8c190d6c1b1abf7bec24b827",
        size: 29_400_215,
        unpack: Unpack::LlamaZip,
    },
    // Qwen3.5-4B (Apache 2.0, Qwen), as converted for llama.cpp by Unsloth
    // (Qwen publishes no GGUF of it), pinned to one commit. The names must
    // match llm::MODELS[0]; the image encoder gets the model's name.
    Download {
        build: None,
        part: Part::Chat,
        name: "Qwen3.5-4B-Q4_K_M.gguf",
        url: "https://huggingface.co/unsloth/Qwen3.5-4B-GGUF/resolve/e87f176479d0855a907a41277aca2f8ee7a09523/Qwen3.5-4B-Q4_K_M.gguf",
        sha: "00fe7986ff5f6b463e62455821146049db6f9313603938a70800d1fb69ef11a4",
        size: 2_740_937_888,
        unpack: Unpack::Into("models"),
    },
    Download {
        build: None,
        part: Part::Chat,
        name: "mmproj-Qwen3.5-4B-F16.gguf",
        url: "https://huggingface.co/unsloth/Qwen3.5-4B-GGUF/resolve/e87f176479d0855a907a41277aca2f8ee7a09523/mmproj-F16.gguf",
        sha: "cd88edcf8d031894960bb0c9c5b9b7e1fea6ebee02b9f7ce925a00d12891f864",
        size: 672_423_616,
        unpack: Unpack::Into("models"),
    },
    Download {
        build: None,
        part: Part::Voice,
        name: "silero_vad.onnx",
        url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/silero_vad.onnx",
        sha: "9e2449e1087496d8d4caba907f23e0bd3f78d91fa552479bb9c23ac09cbb1fd6",
        size: 643_854,
        unpack: Unpack::Into("models/voice"),
    },
    Download {
        build: None,
        part: Part::Voice,
        name: "sherpa-onnx-sense-voice-zh-en-ja-ko-yue-int8-2025-09-09.tar.bz2",
        url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/sherpa-onnx-sense-voice-zh-en-ja-ko-yue-int8-2025-09-09.tar.bz2",
        sha: "7305f7905bfcf77fa0b39388a313f3da35c68d971661a65475b56fb2162c8e63",
        size: 165_783_878,
        unpack: Unpack::VoiceArchive,
    },
    Download {
        build: None,
        part: Part::Voice,
        name: "kokoro-multi-lang-v1_1.tar.bz2",
        url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/kokoro-multi-lang-v1_1.tar.bz2",
        sha: "b78e1ac42b852e839cceaafbe88f66806bf5860992d1d7b9a3f2ad1198427aed",
        size: 364_855_331,
        unpack: Unpack::VoiceArchive,
    },
    Download {
        build: None,
        part: Part::Wake,
        name: "sherpa-onnx-kws-zipformer-zh-en-3M-2025-12-20.tar.bz2",
        url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/kws-models/sherpa-onnx-kws-zipformer-zh-en-3M-2025-12-20.tar.bz2",
        sha: "68447f4fbc67e70eee3a93961f36e81e98f47aef73ce7e7ca00885c6cd3616a6",
        size: 32_885_699,
        unpack: Unpack::VoiceArchive,
    },
];

/// Download size of a part on this PC, in bytes.
pub fn part_size(part: Part) -> u64 {
    part_size_for(part, build())
}

/// What upgrading the model downloads: just the model files (the program
/// that runs it is already there).
pub fn upgrade_size() -> u64 {
    DOWNLOADS.iter().filter(|d| d.part == Part::Chat && matches!(d.unpack, Unpack::Into(_))).map(|d| d.size).sum()
}

fn part_size_for(part: Part, build: Build) -> u64 {
    DOWNLOADS.iter().filter(|d| d.part == part && d.build.is_none_or(|b| b == build)).map(|d| d.size).sum()
}

/// The files a part can download, by name (every build's, so removing a
/// part also clears a half-finished download of any of them).
pub fn download_names(part: Part) -> Vec<&'static str> {
    DOWNLOADS.iter().filter(|d| d.part == part).map(|d| d.name).collect()
}

#[derive(Clone, Serialize)]
pub struct SetupStatus {
    pub chat_ready: bool,
    /// Chat works, on an older model; a newer one can be downloaded.
    pub chat_upgrade: bool,
    pub voice_ready: bool,
    pub chat_bytes: u64,
    pub voice_bytes: u64,
    pub dict_ready: bool,
    pub dict_bytes: u64,
    pub busy: bool,
    /// Where the files go.
    pub folder: String,
}

#[derive(Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Progress {
    /// Downloading `file`: `done` of `total` bytes across everything chosen.
    Downloading { file: String, done: u64, total: u64 },
    /// Checking or unpacking `file`.
    Preparing { file: String, done: u64, total: u64 },
    Finished,
    Cancelled,
    Failed { message: String },
}

#[derive(Default)]
pub struct Setup {
    busy: AtomicBool,
    cancel: AtomicBool,
    /// The latest progress, for a setup window that opens mid-download.
    last: Mutex<Option<Progress>>,
}

impl Setup {
    pub fn status(&self, app: &AppHandle) -> SetupStatus {
        let chat_upgrade = crate::llm::upgrade_available(app);
        SetupStatus {
            chat_ready: crate::llm::chat_ready(app),
            chat_upgrade,
            voice_ready: crate::voice::voice_ready(app),
            chat_bytes: if chat_upgrade { upgrade_size() } else { part_size(Part::Chat) },
            voice_bytes: part_size(Part::Voice),
            dict_ready: crate::words::dict_ready(app),
            dict_bytes: part_size(Part::Dict),
            busy: self.busy.load(Ordering::SeqCst),
            folder: data_dir(app).map(|d| d.display().to_string()).unwrap_or_default(),
        }
    }

    pub fn last_progress(&self) -> Option<Progress> {
        self.last.lock().ok().and_then(|p| p.clone())
    }

    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::SeqCst);
    }

    /// Downloads and installs the chosen parts (skipping any already
    /// installed), reporting progress as "setup-progress" events.
    pub async fn run(&self, app: &AppHandle, parts: Vec<Part>) {
        if self.busy.swap(true, Ordering::SeqCst) {
            return;
        }
        self.cancel.store(false, Ordering::SeqCst);
        let result = if crate::files::moving() {
            Err("Mochi is moving its files. Try again when that's done.".to_string())
        } else {
            self.install(app, &parts).await
        };
        let end = match result {
            Ok(()) => Progress::Finished,
            Err(_) if self.cancel.load(Ordering::SeqCst) => Progress::Cancelled,
            Err(message) => Progress::Failed { message },
        };
        self.report(app, end);
        self.busy.store(false, Ordering::SeqCst);
    }

    fn report(&self, app: &AppHandle, p: Progress) {
        if let Ok(mut last) = self.last.lock() {
            *last = Some(p.clone());
        }
        let _ = app.emit("setup-progress", p);
    }

    async fn install(&self, app: &AppHandle, parts: &[Part]) -> Result<(), String> {
        let root = data_dir(app).ok_or("No app data folder")?;
        let wanted: Vec<&Download> = DOWNLOADS
            .iter()
            .filter(|d| parts.contains(&d.part) && d.build.is_none_or(|b| b == build()))
            .filter(|d| match d.part {
                Part::Chat => !crate::llm::chat_ready(app) || crate::llm::upgrade_available(app),
                Part::Voice => !crate::voice::voice_ready(app),
                Part::Wake => crate::voice::wake_model_dir(app).is_none(),
                Part::Dict => !crate::words::dict_ready(app),
            })
            .collect();
        let build_dict = wanted.iter().any(|d| d.part == Part::Dict);
        let new_model = wanted.iter().any(|d| d.part == Part::Chat && !installed(&root, d));
        let total: u64 = wanted.iter().map(|d| d.size).sum();
        let downloads = root.join("downloads");
        tokio::fs::create_dir_all(&downloads).await.map_err(|e| e.to_string())?;
        // Room for what's left to fetch, plus a little to spare. (While a new
        // model comes, the old one stays, so Mochi keeps working.)
        let to_fetch: u64 = wanted
            .iter()
            .filter(|d| !installed(&root, d))
            .map(|d| d.size.saturating_sub(std::fs::metadata(downloads.join(d.name)).map(|m| m.len()).unwrap_or(0)))
            .sum();
        if let Some(free) = crate::files::free_space(&root) {
            let need = to_fetch + 300_000_000;
            if free < need {
                return Err(format!(
                    "This needs about {:.1} GB free in {}, and there's {:.1} GB. Free up some room, or pick another folder.",
                    need as f64 / 1e9,
                    root.display(),
                    free as f64 / 1e9
                ));
            }
        }
        let client = reqwest::Client::builder()
            .user_agent("desktop-pet")
            .connect_timeout(Duration::from_secs(20))
            .build()
            .map_err(|e| e.to_string())?;

        let mut before = 0;
        for d in wanted {
            if installed(&root, d) {
                before += d.size;
                continue;
            }
            let file = downloads.join(d.name);
            self.fetch(app, &client, d, &file, before, total).await?;
            self.report(app, Progress::Preparing { file: d.name.into(), done: before + d.size, total });
            verify(&file, d.sha).await?;
            unpack(&root, d, &file).await?;
            before += d.size;
        }
        let _ = tokio::fs::remove_dir_all(&downloads).await;
        if new_model {
            // Start the new model once it's free: when it runs, the old one goes.
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                app.state::<crate::brain::Brain>().llm.switch_model(&app).await;
            });
        }
        if build_dict {
            self.report(app, Progress::Preparing { file: "the dictionary (about a minute)".into(), done: total, total });
            let dir = crate::words::dict_dir(app).ok_or("No app data folder")?;
            app.state::<crate::words::Words>().close();
            tauri::async_runtime::spawn_blocking(move || crate::words::dict::build(&dir))
                .await
                .map_err(|e| e.to_string())?
                .map_err(|e| format!("Couldn't build the dictionary: {e}"))?;
        }
        Ok(())
    }

    /// Downloads one file, resuming a partial download.
    async fn fetch(&self, app: &AppHandle, client: &reqwest::Client, d: &Download, file: &Path, before: u64, total: u64) -> Result<(), String> {
        let mut have = tokio::fs::metadata(file).await.map(|m| m.len()).unwrap_or(0);
        if have >= d.size {
            return Ok(());
        }
        // Show the file straight away: connecting can take a while.
        self.report(app, Progress::Downloading { file: d.name.into(), done: before + have, total });
        let mut request = client.get(d.url);
        if have > 0 {
            request = request.header("Range", format!("bytes={have}-"));
        }
        let response = request.send().await.map_err(|e| format!("Couldn't download {} ({e})", d.name))?;
        if !response.status().is_success() {
            return Err(format!("Couldn't download {} (the server said {})", d.name, response.status()));
        }
        // A server that ignores the range sends the whole file again.
        if have > 0 && response.status() != reqwest::StatusCode::PARTIAL_CONTENT {
            have = 0;
        }
        let mut out = tokio::fs::OpenOptions::new()
            .create(true)
            .write(true)
            .append(have > 0)
            .truncate(have == 0)
            .open(file)
            .await
            .map_err(|e| e.to_string())?;
        let mut stream = response.bytes_stream();
        let mut last_report = Instant::now();
        while let Some(chunk) = stream.next().await {
            if self.cancel.load(Ordering::SeqCst) {
                return Err("cancelled".into());
            }
            let chunk = chunk.map_err(|e| format!("The download of {} was interrupted ({e}). Press Download to resume.", d.name))?;
            out.write_all(&chunk).await.map_err(|e| e.to_string())?;
            have += chunk.len() as u64;
            if last_report.elapsed() > Duration::from_millis(250) {
                last_report = Instant::now();
                self.report(app, Progress::Downloading { file: d.name.into(), done: before + have.min(d.size), total });
            }
        }
        out.flush().await.map_err(|e| e.to_string())?;
        Ok(())
    }
}

/// Where downloads go: the AI folder (see files.rs).
fn data_dir(app: &AppHandle) -> Option<PathBuf> {
    crate::files::ai_root(app)
}

/// Already in place from an earlier, interrupted setup.
fn installed(root: &Path, d: &Download) -> bool {
    match d.unpack {
        Unpack::Into(dir) => root.join(dir).join(d.name).is_file(),
        // The main archive leaves llama-server; the CUDA runtime zip leaves cudart DLLs.
        Unpack::LlamaZip => {
            let dir = root.join("llama");
            if d.name.starts_with("cudart") {
                std::fs::read_dir(&dir)
                    .map(|mut e| e.any(|f| f.is_ok_and(|f| f.file_name().to_string_lossy().starts_with("cudart"))))
                    .unwrap_or(false)
            } else {
                dir.join(LLAMA_SERVER).is_file()
            }
        }
        Unpack::VoiceArchive => {
            let folder = d.name.trim_end_matches(".tar.bz2");
            root.join("models/voice").join(folder).join("tokens.txt").is_file()
        }
    }
}

async fn verify(file: &Path, sha: &str) -> Result<(), String> {
    let path = file.to_path_buf();
    let digest = tauri::async_runtime::spawn_blocking(move || -> std::io::Result<String> {
        let mut hasher = Sha256::new();
        let mut f = std::fs::File::open(&path)?;
        std::io::copy(&mut f, &mut hasher)?;
        Ok(format!("{:x}", hasher.finalize()))
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())?;
    if digest != sha {
        let _ = tokio::fs::remove_file(file).await;
        return Err(format!(
            "{} didn't match its checksum, so it was deleted. Press Download to try again.",
            file.file_name().unwrap_or_default().to_string_lossy()
        ));
    }
    Ok(())
}

async fn unpack(root: &Path, d: &Download, file: &Path) -> Result<(), String> {
    match d.unpack {
        Unpack::Into(dir) => {
            let dest = root.join(dir);
            tokio::fs::create_dir_all(&dest).await.map_err(|e| e.to_string())?;
            tokio::fs::rename(file, dest.join(d.name)).await.map_err(|e| e.to_string())
        }
        Unpack::LlamaZip => {
            let dest = root.join("llama");
            extract(file, &dest).await?;
            flatten_llama(&dest).map_err(|e| e.to_string())?;
            let _ = tokio::fs::remove_file(file).await;
            if installed(root, d) {
                Ok(())
            } else {
                Err(format!("{} didn't unpack as expected", d.name))
            }
        }
        Unpack::VoiceArchive => {
            let dest = root.join("models/voice");
            extract(file, &dest).await?;
            let _ = tokio::fs::remove_file(file).await;
            let folder = d.name.trim_end_matches(".tar.bz2");
            if dest.join(folder).join("tokens.txt").is_file() {
                Ok(())
            } else {
                Err(format!("{} didn't unpack as expected", d.name))
            }
        }
    }
}

/// Unpacks a .zip, .tar.gz or .tar.bz2 with the system's own tar (Windows'
/// is bsdtar, which handles zips too; elsewhere there are no zips).
async fn extract(archive: &Path, dest: &Path) -> Result<(), String> {
    tokio::fs::create_dir_all(dest).await.map_err(|e| e.to_string())?;
    #[cfg(not(windows))]
    let tar = "tar";
    #[cfg(windows)]
    let tar = std::env::var("SystemRoot").map(|r| PathBuf::from(r).join("System32").join("tar.exe")).unwrap_or_else(|_| "tar.exe".into());
    let mut cmd = tokio::process::Command::new(tar);
    cmd.arg("-xf").arg(archive).arg("-C").arg(dest);
    #[cfg(windows)]
    {
        // No console window flashing up.
        cmd.creation_flags(0x0800_0000);
    }
    let status = cmd.status().await.map_err(|e| format!("Couldn't run tar ({e})"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("Couldn't unpack {}", archive.file_name().unwrap_or_default().to_string_lossy()))
    }
}

/// Some llama.cpp zips nest everything in a folder: move it up so
/// llama-server sits directly in llama/.
fn flatten_llama(dest: &Path) -> std::io::Result<()> {
    if dest.join(LLAMA_SERVER).is_file() {
        return Ok(());
    }
    for entry in std::fs::read_dir(dest)? {
        let dir = entry?.path();
        if dir.join(LLAMA_SERVER).is_file() {
            for f in std::fs::read_dir(&dir)? {
                let f = f?.path();
                let _ = std::fs::rename(&f, dest.join(f.file_name().unwrap_or_default()));
            }
            let _ = std::fs::remove_dir(&dir);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_add_up_to_what_the_window_promises() {
        assert_eq!(part_size_for(Part::Chat, Build::Cuda), 4_075_067_178);
        assert_eq!(part_size_for(Part::Chat, Build::Vulkan), 3_452_087_027);
        assert_eq!(part_size_for(Part::Chat, Build::Metal), upgrade_size() + 17_239_547);
        assert_eq!(part_size_for(Part::Chat, Build::LinuxVulkan), upgrade_size() + 36_648_782);
        // An upgrade fetches only the model and its image encoder.
        assert_eq!(upgrade_size(), 3_413_361_504);
        // The files setup fetches are the model Mochi runs first.
        assert!(DOWNLOADS.iter().any(|d| d.name == crate::llm::MODELS[0].0));
        assert!(DOWNLOADS.iter().any(|d| d.name == crate::llm::MODELS[0].1));
        assert_eq!(part_size_for(Part::Voice, Build::Vulkan), 531_283_063);
        assert_eq!(part_size_for(Part::Wake, Build::Cuda), 32_885_699);
        assert!(DOWNLOADS.iter().all(|d| d.sha.len() == 64 && d.url.starts_with("https://")));
    }

    #[test]
    fn flattens_a_nested_llama_folder() {
        let dir = std::env::temp_dir().join(format!("pet-flatten-{}", std::process::id()));
        let nested = dir.join("llama-b1-bin");
        std::fs::create_dir_all(&nested).unwrap();
        std::fs::write(nested.join(LLAMA_SERVER), b"x").unwrap();
        std::fs::write(nested.join("ggml.dll"), b"x").unwrap();
        flatten_llama(&dir).unwrap();
        assert!(dir.join(LLAMA_SERVER).is_file() && dir.join("ggml.dll").is_file());
        assert!(!nested.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
