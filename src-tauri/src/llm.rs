//! Runs llama.cpp's `llama-server` as a child process and talks to its
//! OpenAI-compatible HTTP API. The model loads on first use and unloads after
//! a stretch of idleness, so the pet does not hold VRAM all day.

use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex as StdMutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::Mutex;

pub const IDLE_UNLOAD: Duration = Duration::from_secs(15 * 60);
const STARTUP_TIMEOUT: Duration = Duration::from_secs(180);
const CONTEXT_TOKENS: &str = "16384";

#[derive(Clone, Serialize, Debug)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Status {
    Off,
    Starting,
    Ready,
    Error { message: String },
}

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Message {
    pub role: String,
    /// A plain string, or a list of text and image parts (OpenAI format).
    pub content: Value,
}

impl Message {
    pub fn new(role: &str, text: impl Into<String>) -> Self {
        Message { role: role.into(), content: Value::String(text.into()) }
    }

    /// A message carrying an image (a data URL) followed by text.
    pub fn with_image(role: &str, text: impl Into<String>, image_url: &str) -> Self {
        Message {
            role: role.into(),
            content: json!([
                { "type": "image_url", "image_url": { "url": image_url } },
                { "type": "text", "text": text.into() },
            ]),
        }
    }
}

/// Anything that answers a request with JSON matching a schema: Mochi's own
/// AI, or, when comparing models, any other llama-server.
pub(crate) trait JsonAi {
    async fn json(&self, messages: &[Message], schema: Value, temperature: f64, max_tokens: u32) -> Result<Value, String>;
}

/// Mochi's own AI, started on first use.
pub(crate) struct Local<'a>(pub &'a AppHandle);

impl JsonAi for Local<'_> {
    async fn json(&self, messages: &[Message], schema: Value, temperature: f64, max_tokens: u32) -> Result<Value, String> {
        let llm = &self.0.state::<crate::brain::Brain>().llm;
        llm.complete_json_with(self.0, messages, schema, temperature, max_tokens).await
    }
}

/// The body of a request whose reply is forced to match a JSON schema.
pub(crate) fn json_request(messages: &[Message], schema: Value, temperature: f64, max_tokens: u32) -> Value {
    json!({
        "messages": messages,
        "stream": false,
        "temperature": temperature,
        "max_tokens": max_tokens,
        "response_format": {
            "type": "json_schema",
            "json_schema": { "name": "result", "schema": schema },
        },
    })
}

struct Server {
    child: Child,
    port: u16,
    _job: Option<job::Job>,
}

pub struct Llm {
    server: Mutex<Option<Server>>,
    status: StdMutex<Status>,
    client: reqwest::Client,
    last_used: StdMutex<Instant>,
    busy: AtomicUsize,
}

struct BusyGuard<'a>(&'a AtomicUsize);
impl Drop for BusyGuard<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

impl Llm {
    pub fn new() -> Self {
        Llm {
            server: Mutex::new(None),
            status: StdMutex::new(Status::Off),
            // The server is on localhost: never route it through a system proxy.
            client: reqwest::Client::builder().no_proxy().build().expect("http client"),
            last_used: StdMutex::new(Instant::now()),
            busy: AtomicUsize::new(0),
        }
    }

    pub fn status(&self) -> Status {
        self.status.lock().map(|s| s.clone()).unwrap_or(Status::Off)
    }

    fn set_status(&self, app: &AppHandle, status: Status) {
        if let Ok(mut s) = self.status.lock() {
            *s = status.clone();
        }
        let _ = app.emit("brain-status", status);
    }

    fn touch(&self) {
        if let Ok(mut t) = self.last_used.lock() {
            *t = Instant::now();
        }
    }

    /// Starts the server if needed and returns its port once the model is loaded.
    pub async fn ensure_ready(&self, app: &AppHandle) -> Result<u16, String> {
        self.touch();
        let mut guard = self.server.lock().await;
        if let Some(server) = guard.as_mut() {
            if matches!(server.child.try_wait(), Ok(None)) {
                return Ok(server.port);
            }
            *guard = None;
        }
        self.set_status(app, Status::Starting);
        match self.start(app).await {
            Ok(server) => {
                let port = server.port;
                *guard = Some(server);
                self.set_status(app, Status::Ready);
                Ok(port)
            }
            Err(message) => {
                self.set_status(app, Status::Error { message: message.clone() });
                Err(message)
            }
        }
    }

    async fn start(&self, app: &AppHandle) -> Result<Server, String> {
        let exe = find_server(app).ok_or("llama-server.exe not found. Run scripts/fetch-ai.ps1 first.")?;
        let model = find_model(app).ok_or("No .gguf model found. Run scripts/fetch-ai.ps1 first.")?;
        let mmproj = find_mmproj(app);
        let port = free_port()?;
        let log_path = log_path(app);
        let log = File::create(&log_path).map_err(|e| format!("cannot create {}: {e}", log_path.display()))?;
        let log_err = log.try_clone().map_err(|e| e.to_string())?;

        let mut cmd = Command::new(&exe);
        cmd.arg("-m")
            .arg(&model)
            .args(["--host", "127.0.0.1", "--port", &port.to_string()])
            .args(["-ngl", "99", "-c", CONTEXT_TOKENS, "-np", "1", "--jinja"])
            // 8-bit KV cache: halves the memory a long context needs.
            .args(["-fa", "on", "-ctk", "q8_0", "-ctv", "q8_0"])
            .current_dir(exe.parent().unwrap_or(Path::new(".")))
            .stdin(Stdio::null())
            .stdout(log)
            .stderr(log_err);
        if let Some(mmproj) = &mmproj {
            cmd.arg("--mmproj").arg(mmproj);
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        let mut child = cmd.spawn().map_err(|e| format!("cannot start {}: {e}", exe.display()))?;
        let job = job::Job::kill_on_close(&child);

        let health = format!("http://127.0.0.1:{port}/health");
        let deadline = Instant::now() + STARTUP_TIMEOUT;
        loop {
            if let Ok(Some(status)) = child.try_wait() {
                return Err(format!("llama-server stopped ({status}).\n{}", tail(&log_path, 6)));
            }
            if let Ok(resp) = self.client.get(&health).send().await {
                if resp.status().is_success() {
                    break;
                }
            }
            if Instant::now() > deadline {
                let _ = child.kill();
                return Err("llama-server took too long to load the model.".into());
            }
            tokio::time::sleep(Duration::from_millis(300)).await;
        }
        Ok(Server { child, port, _job: job })
    }

    /// Streams a chat completion, calling `on_token` for each piece of text.
    /// Returns the whole reply.
    pub async fn stream_chat(
        &self,
        app: &AppHandle,
        messages: &[Message],
        mut on_token: impl FnMut(&str),
    ) -> Result<String, String> {
        self.busy.fetch_add(1, Ordering::SeqCst);
        let _busy = BusyGuard(&self.busy);
        let port = self.ensure_ready(app).await?;

        let body = json!({
            "messages": messages,
            "stream": true,
            "temperature": 0.8,
            "top_p": 0.9,
            "max_tokens": 1024,
            "cache_prompt": true,
        });
        let resp = self
            .client
            .post(format!("http://127.0.0.1:{port}/v1/chat/completions"))
            .json(&body)
            .send()
            .await
            .map_err(|e| format!("cannot reach llama-server: {e}"))?;
        if !resp.status().is_success() {
            let code = resp.status();
            return Err(format!("llama-server returned {code}: {}", resp.text().await.unwrap_or_default()));
        }

        // Server-sent events: `data: {json}` lines, ending with `data: [DONE]`.
        // Split on raw bytes so multi-byte characters cut across chunks stay intact.
        let mut stream = resp.bytes_stream();
        let mut pending: Vec<u8> = Vec::new();
        let mut full = String::new();
        'read: while let Some(chunk) = stream.next().await {
            pending.extend_from_slice(&chunk.map_err(|e| e.to_string())?);
            while let Some(pos) = pending.iter().position(|&b| b == b'\n') {
                let line: Vec<u8> = pending.drain(..=pos).collect();
                let line = String::from_utf8_lossy(&line);
                let Some(data) = line.trim().strip_prefix("data:") else { continue };
                let data = data.trim();
                if data == "[DONE]" {
                    break 'read;
                }
                if let Ok(v) = serde_json::from_str::<Value>(data) {
                    if let Some(text) = v["choices"][0]["delta"]["content"].as_str() {
                        if !text.is_empty() {
                            full.push_str(text);
                            on_token(text);
                        }
                    }
                }
            }
        }
        self.touch();
        Ok(full)
    }

    /// A non-streamed completion whose output is forced to match a JSON schema.
    pub async fn complete_json(&self, app: &AppHandle, messages: &[Message], schema: Value) -> Result<Value, String> {
        self.complete_json_with(app, messages, schema, 0.2, 300).await
    }

    /// `complete_json` with its own temperature (higher for made-up things)
    /// and length.
    pub async fn complete_json_with(
        &self,
        app: &AppHandle,
        messages: &[Message],
        schema: Value,
        temperature: f64,
        max_tokens: u32,
    ) -> Result<Value, String> {
        self.busy.fetch_add(1, Ordering::SeqCst);
        let _busy = BusyGuard(&self.busy);
        let port = self.ensure_ready(app).await?;
        let body = json_request(messages, schema, temperature, max_tokens);
        let resp = self
            .client
            .post(format!("http://127.0.0.1:{port}/v1/chat/completions"))
            .json(&body)
            .send()
            .await
            .map_err(|e| format!("cannot reach llama-server: {e}"))?;
        if !resp.status().is_success() {
            let code = resp.status();
            return Err(format!("llama-server returned {code}: {}", resp.text().await.unwrap_or_default()));
        }
        let v: Value = resp.json().await.map_err(|e| e.to_string())?;
        let text = v["choices"][0]["message"]["content"].as_str().unwrap_or("");
        self.touch();
        serde_json::from_str(text).map_err(|e| format!("model returned invalid JSON: {e}"))
    }

    /// Stops the server when nobody has talked to the pet for a while.
    pub async fn unload_if_idle(&self, app: &AppHandle) {
        let idle = self.last_used.lock().map(|t| t.elapsed() >= IDLE_UNLOAD).unwrap_or(false);
        if !idle || self.busy.load(Ordering::SeqCst) > 0 {
            return;
        }
        let mut guard = self.server.lock().await;
        if let Some(mut server) = guard.take() {
            let _ = server.child.kill();
            let _ = server.child.wait();
            self.set_status(app, Status::Off);
        }
    }

    /// Best-effort stop on app exit (the job object also covers crashes).
    pub fn shutdown(&self) {
        if let Ok(mut guard) = self.server.try_lock() {
            if let Some(mut server) = guard.take() {
                let _ = server.child.kill();
            }
        }
    }
}

/// Places to look, in order: user data folder, bundled resources, and (in
/// development) the project folder that scripts/fetch-ai.ps1 fills.
pub(crate) fn search_dirs(app: &AppHandle, installed: &str, dev: &str) -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = crate::files::roots(app).into_iter().map(|r| r.join(installed)).collect();
    if let Ok(d) = app.path().resource_dir() {
        dirs.push(d.join(installed));
    }
    if cfg!(debug_assertions) {
        dirs.push(Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(dev));
    }
    dirs
}

fn find_server(app: &AppHandle) -> Option<PathBuf> {
    if let Ok(p) = std::env::var("PET_LLAMA_SERVER") {
        return Some(PathBuf::from(p));
    }
    let name = if cfg!(windows) { "llama-server.exe" } else { "llama-server" };
    search_dirs(app, "llama", "runtime/llama").into_iter().map(|d| d.join(name)).find(|p| p.is_file())
}

/// GGUF files directly in a models folder, split into (models, image encoders).
fn gguf_files(dir: &Path) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return (vec![], vec![]) };
    let mut files: Vec<PathBuf> = entries
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("gguf")))
        .collect();
    files.sort();
    files.into_iter().partition(|p| {
        !p.file_name().and_then(|n| n.to_str()).unwrap_or("").to_lowercase().contains("mmproj")
    })
}

/// The folder llama-server runs from, as Mochi finds it.
pub(crate) fn server_dir(app: &AppHandle) -> Option<PathBuf> {
    find_server(app)?.parent().map(Path::to_path_buf)
}

/// The chat model and its image encoder, as Mochi finds them.
pub(crate) fn model_files(app: &AppHandle) -> Vec<PathBuf> {
    models_dir(app).map(|d| {
        let (models, encoders) = gguf_files(&d);
        models.into_iter().chain(encoders).collect()
    }).unwrap_or_default()
}

/// The first models folder that has a model in it.
fn models_dir(app: &AppHandle) -> Option<PathBuf> {
    search_dirs(app, "models", "models").into_iter().find(|d| !gguf_files(d).0.is_empty())
}

fn find_model(app: &AppHandle) -> Option<PathBuf> {
    if let Ok(p) = std::env::var("PET_MODEL") {
        return Some(PathBuf::from(p));
    }
    models_dir(app).and_then(|d| gguf_files(&d).0.into_iter().next())
}

/// The image encoder that lets the model see, if one sits next to the model.
fn find_mmproj(app: &AppHandle) -> Option<PathBuf> {
    if let Ok(p) = std::env::var("PET_MMPROJ") {
        return Some(PathBuf::from(p));
    }
    models_dir(app).and_then(|d| gguf_files(&d).1.into_iter().next())
}

/// The chat runtime and a model are both installed.
pub fn chat_ready(app: &AppHandle) -> bool {
    find_server(app).is_some() && find_model(app).is_some()
}

/// Whether the installed model can look at images (otherwise Look sends text only).
pub fn vision_available(app: &AppHandle) -> bool {
    find_mmproj(app).is_some()
}

fn free_port() -> Result<u16, String> {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
    listener.local_addr().map(|a| a.port()).map_err(|e| e.to_string())
}

fn log_path(app: &AppHandle) -> PathBuf {
    let dir = app.path().app_log_dir().unwrap_or_else(|_| std::env::temp_dir());
    let _ = fs::create_dir_all(&dir);
    dir.join("llama-server.log")
}

fn tail(path: &Path, lines: usize) -> String {
    let text = fs::read_to_string(path).unwrap_or_default();
    let all: Vec<&str> = text.lines().collect();
    all[all.len().saturating_sub(lines)..].join("\n")
}

#[cfg(windows)]
mod job {
    use std::os::windows::io::AsRawHandle;
    use std::process::Child;

    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation, SetInformationJobObject,
    };

    /// A job object that kills the child when its handle closes, which also
    /// happens if this app crashes, so the server never outlives the pet.
    pub struct Job(usize);

    impl Job {
        pub fn kill_on_close(child: &Child) -> Option<Job> {
            unsafe {
                let handle = CreateJobObjectW(std::ptr::null(), std::ptr::null());
                if handle.is_null() {
                    return None;
                }
                let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
                info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
                let ok = SetInformationJobObject(
                    handle,
                    JobObjectExtendedLimitInformation,
                    &info as *const _ as *const core::ffi::c_void,
                    size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
                ) != 0
                    && AssignProcessToJobObject(handle, child.as_raw_handle() as HANDLE) != 0;
                if !ok {
                    CloseHandle(handle);
                    return None;
                }
                Some(Job(handle as usize))
            }
        }
    }

    impl Drop for Job {
        fn drop(&mut self) {
            unsafe {
                CloseHandle(self.0 as HANDLE);
            }
        }
    }
}

#[cfg(not(windows))]
mod job {
    pub struct Job;
    impl Job {
        pub fn kill_on_close(_: &std::process::Child) -> Option<Job> {
            None
        }
    }
}
