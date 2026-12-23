//! Runs llama.cpp's `llama-server` as a child process and talks to its
//! OpenAI-compatible HTTP API. The model loads on first use and unloads after
//! a stretch of idleness, so the pet does not hold VRAM all day.

use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex as StdMutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::Mutex;

pub const IDLE_UNLOAD: Duration = Duration::from_secs(15 * 60);
const STARTUP_TIMEOUT: Duration = Duration::from_secs(180);
const CONTEXT_TOKENS: &str = "16384";

/// The chat models Mochi knows, newest first: the model file and its image
/// encoder (what lets it see the screen). Mochi runs the newest one it has
/// whole, and once that has started, deletes the older ones (see
/// `retire_old_models`). Setup downloads the first.
pub const MODELS: &[(&str, &str)] = &[
    ("Qwen3.5-4B-Q4_K_M.gguf", "mmproj-Qwen3.5-4B-F16.gguf"),
    ("Qwen3VL-4B-Instruct-Q4_K_M.gguf", "mmproj-Qwen3VL-4B-Instruct-Q8_0.gguf"),
];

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
    /// A newer model was installed: start it the next time the AI is free.
    stale: AtomicBool,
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
            stale: AtomicBool::new(false),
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
        // A newer model is waiting: let go of the old one, unless someone
        // else is still talking to it (then the next request switches).
        if self.stale.load(Ordering::SeqCst) && self.busy.load(Ordering::SeqCst) <= 1 {
            if let Some(mut server) = guard.take() {
                let _ = server.child.kill();
                let _ = server.child.wait();
            }
            self.stale.store(false, Ordering::SeqCst);
        }
        if let Some(server) = guard.as_mut() {
            if matches!(server.child.try_wait(), Ok(None)) {
                return Ok(server.port);
            }
            *guard = None;
        }
        self.set_status(app, Status::Starting);
        // The newest model first; if it won't start here, the one before it.
        let choices = choices(app);
        let mut first_error = None;
        for choice in &choices {
            match self.start(app, choice).await {
                Ok(server) => {
                    let port = server.port;
                    *guard = Some(server);
                    self.set_status(app, Status::Ready);
                    if choice.rank == Some(0) && choice.mmproj.is_some() {
                        retire_old_models(app);
                    }
                    return Ok(port);
                }
                Err(message) => {
                    first_error.get_or_insert(message);
                }
            }
        }
        let message = first_error.unwrap_or_else(|| "No chat model found. Open Settings, System to download it.".into());
        self.set_status(app, Status::Error { message: message.clone() });
        Err(message)
    }

    /// After a newer model is installed: starts it now if the AI is free
    /// (which then deletes the old one), or else at the next request.
    pub async fn switch_model(&self, app: &AppHandle) {
        self.stale.store(true, Ordering::SeqCst);
        if self.busy.load(Ordering::SeqCst) == 0 {
            let _ = self.ensure_ready(app).await;
        }
    }

    async fn start(&self, app: &AppHandle, choice: &Choice) -> Result<Server, String> {
        let exe = find_server(app).ok_or("Mochi's AI isn't downloaded yet. Open Settings, System to get it.")?;
        let model = &choice.model;
        let mmproj = &choice.mmproj;
        let port = free_port()?;
        let log_path = log_path(app);
        let log = File::create(&log_path).map_err(|e| format!("cannot create {}: {e}", log_path.display()))?;
        let log_err = log.try_clone().map_err(|e| e.to_string())?;

        let mut cmd = Command::new(&exe);
        cmd.arg("-m")
            .arg(model)
            .args(["--host", "127.0.0.1", "--port", &port.to_string()])
            .args(["-ngl", "99", "-c", CONTEXT_TOKENS, "-np", "1", "--jinja"])
            // Qwen3.5 can think out loud before it answers: slow, and not
            // what a pet's quick replies need. Older models ignore this.
            .args(["--reasoning", "off"])
            // 8-bit KV cache: halves the memory a long context needs.
            .args(["-fa", "on", "-ctk", "q8_0", "-ctv", "q8_0"])
            .current_dir(exe.parent().unwrap_or(Path::new(".")))
            .stdin(Stdio::null())
            .stdout(log)
            .stderr(log_err);
        if let Some(mmproj) = mmproj {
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
    search_dirs(app, "llama", "runtime/llama").into_iter().map(|d| d.join(crate::setup::LLAMA_SERVER)).find(|p| p.is_file())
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

/// A model Mochi could run, and the image encoder that goes with it.
#[derive(Debug, PartialEq)]
struct Choice {
    model: PathBuf,
    mmproj: Option<PathBuf>,
    /// Its place in MODELS (0 is the newest); None for a model Mochi
    /// doesn't know (a developer's, or set with PET_MODEL).
    rank: Option<usize>,
}

/// The models there are, best first: known ones with their image encoder
/// (newest first), then known ones without it (a download half done), then
/// any other model with the first encoder beside it.
fn choices(app: &AppHandle) -> Vec<Choice> {
    if let Ok(p) = std::env::var("PET_MODEL") {
        let mmproj = std::env::var("PET_MMPROJ").ok().map(PathBuf::from);
        return vec![Choice { model: PathBuf::from(p), mmproj, rank: None }];
    }
    choices_in(&search_dirs(app, "models", "models"))
}

fn choices_in(dirs: &[PathBuf]) -> Vec<Choice> {
    let mut out: Vec<Choice> = Vec::new();
    for (rank, (model, mmproj)) in MODELS.iter().enumerate() {
        for d in dirs {
            if d.join(model).is_file() && d.join(mmproj).is_file() {
                out.push(Choice { model: d.join(model), mmproj: Some(d.join(mmproj)), rank: Some(rank) });
            }
        }
    }
    for (rank, (model, _)) in MODELS.iter().enumerate() {
        for d in dirs {
            if d.join(model).is_file() && !out.iter().any(|c| c.model == d.join(model)) {
                out.push(Choice { model: d.join(model), mmproj: None, rank: Some(rank) });
            }
        }
    }
    let known = |p: &Path| MODELS.iter().any(|(m, e)| p.ends_with(m) || p.ends_with(e));
    for d in dirs {
        let (models, encoders) = gguf_files(d);
        let encoder = encoders.into_iter().find(|e| !known(e));
        for m in models.into_iter().filter(|m| !known(m)) {
            out.push(Choice { model: m, mmproj: encoder.clone(), rank: None });
        }
    }
    out
}

fn find_model(app: &AppHandle) -> Option<PathBuf> {
    choices(app).into_iter().next().map(|c| c.model)
}

/// The image encoder that lets the model see, if the model has one.
fn find_mmproj(app: &AppHandle) -> Option<PathBuf> {
    choices(app).into_iter().next().and_then(|c| c.mmproj)
}

/// Mochi runs an older model it knows, and a newer one can be downloaded.
pub fn upgrade_available(app: &AppHandle) -> bool {
    find_server(app).is_some() && choices(app).first().is_some_and(|c| c.rank.is_some_and(|r| r > 0))
}

/// Deletes the older models' files (and half-finished downloads of them) once
/// the newest has started. Only Mochi's own copies: never through a link (a
/// developer's models folder links to the project's), never outside its
/// AI folders.
fn retire_old_models(app: &AppHandle) {
    let old = old_model_files(&crate::files::roots(app));
    for p in &old {
        match fs::remove_file(p) {
            Ok(()) => eprintln!("removed the old model file {}", p.display()),
            Err(e) => eprintln!("couldn't remove {}: {e}", p.display()),
        }
    }
    if !old.is_empty() {
        let _ = app.emit("models-changed", ());
    }
}

/// The older models' files Mochi may delete: its own copies in its AI
/// folders (and half-finished downloads of them), none reached through a link.
fn old_model_files(roots: &[PathBuf]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for root in roots {
        for (model, mmproj) in &MODELS[1..] {
            for p in [root.join("models").join(model), root.join("models").join(mmproj), root.join("downloads").join(model), root.join("downloads").join(mmproj)] {
                if p.is_file() && crate::storage::keep_reason(roots, std::slice::from_ref(&p)).is_none() {
                    out.push(p);
                }
            }
        }
    }
    out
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
    use std::process::{Child, Command, Stdio};

    /// A tiny shell that waits for this app to be gone, however it went, and
    /// then stops the server, so it never outlives the pet.
    pub struct Job(Child);

    impl Job {
        pub fn kill_on_close(child: &Child) -> Option<Job> {
            const WATCH: &str = "while kill -0 $1 2>/dev/null; do kill -0 $2 2>/dev/null || exit; sleep 2; done; kill $2";
            Command::new("/bin/sh")
                .args(["-c", WATCH, "sh", &std::process::id().to_string(), &child.id().to_string()])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .ok()
                .map(Job)
        }
    }

    impl Drop for Job {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str, files: &[&str]) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("mochi-models-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        for f in files {
            fs::write(dir.join(f), b"gguf").unwrap();
        }
        dir
    }

    fn names(choices: &[Choice]) -> Vec<(String, Option<String>, Option<usize>)> {
        let name = |p: &Path| p.file_name().unwrap().to_string_lossy().into_owned();
        choices.iter().map(|c| (name(&c.model), c.mmproj.as_deref().map(name), c.rank)).collect()
    }

    #[cfg(windows)]
    #[test]
    fn only_mochis_own_old_files_are_deleted() {
        let (new, new_eye) = MODELS[0];
        let (old, old_eye) = MODELS[1];
        let root = std::env::temp_dir().join(format!("mochi-retire-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        // Mochi's own folder: the old pair, the new pair and a half-finished old download.
        let own = root.join("own");
        for (dir, f) in [("models", old), ("models", old_eye), ("models", new), ("models", new_eye), ("downloads", old)] {
            fs::create_dir_all(own.join(dir)).unwrap();
            fs::write(own.join(dir).join(f), b"gguf").unwrap();
        }
        // A developer's folder whose models are a junction to the project's.
        let project = root.join("project-models");
        fs::create_dir_all(&project).unwrap();
        fs::write(project.join(old), b"keep").unwrap();
        let dev = root.join("dev");
        fs::create_dir_all(&dev).unwrap();
        let ok = std::process::Command::new("cmd").args(["/C", "mklink", "/J"]).arg(dev.join("models")).arg(&project).output().unwrap();
        assert!(ok.status.success());

        let mut got = old_model_files(&[own.clone(), dev.clone()]);
        got.sort();
        let mut want = vec![own.join("models").join(old), own.join("models").join(old_eye), own.join("downloads").join(old)];
        want.sort();
        assert_eq!(got, want, "only the old files in Mochi's own folder, never the new ones or the project's");

        fs::remove_dir(dev.join("models")).unwrap(); // the link only
        assert!(project.join(old).is_file());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn the_newest_whole_model_comes_first() {
        let (new, new_eye) = MODELS[0];
        let (old, old_eye) = MODELS[1];
        // Only the old one: it runs, with its own encoder.
        let d = folder("old", &[old, old_eye]);
        assert_eq!(names(&choices_in(&[d.clone()])), vec![(old.into(), Some(old_eye.into()), Some(1))]);
        // The new model has arrived but not its encoder yet: the old pair
        // still comes first, and the new one never borrows the old encoder.
        let d = folder("half", &[old, old_eye, new]);
        assert_eq!(
            names(&choices_in(&[d.clone()])),
            vec![(old.into(), Some(old_eye.into()), Some(1)), (new.into(), None, Some(0))]
        );
        // Both whole: the new one first.
        let d = folder("both", &[old, old_eye, new, new_eye]);
        assert_eq!(names(&choices_in(&[d.clone()]))[0], (new.into(), Some(new_eye.into()), Some(0)));
        // A model Mochi doesn't know comes last, with an encoder that isn't a known model's.
        let d = folder("other", &[new, new_eye, "mine.gguf", "mmproj-mine.gguf"]);
        assert_eq!(
            names(&choices_in(&[d.clone()])),
            vec![(new.into(), Some(new_eye.into()), Some(0)), ("mine.gguf".into(), Some("mmproj-mine.gguf".into()), None)]
        );
        for name in ["old", "half", "both", "other"] {
            let _ = fs::remove_dir_all(std::env::temp_dir().join(format!("mochi-models-{name}-{}", std::process::id())));
        }
        let _ = d;
    }
}
