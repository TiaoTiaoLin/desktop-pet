//! Mochi's voice. Listening: microphone → voice activity detection (Silero) →
//! speech-to-text (SenseVoice). Speaking: text-to-speech (Kokoro). Everything
//! runs offline on the CPU inside the app, so it never competes with the chat
//! model for the GPU.
//!
//! The microphone is only open while you are talking to Mochi: from the 🎤
//! click until you pause (or click again). The opt-in "Hi Mochi" wake word
//! (wake.rs) is the one exception.

use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU8, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use base64::Engine;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use serde::Serialize;
use sherpa_onnx::{
    GenerationConfig, LinearResampler, OfflineRecognizer, OfflineRecognizerConfig, OfflineSenseVoiceModelConfig,
    OfflineTts, OfflineTtsConfig, OfflineTtsKokoroModelConfig, SileroVadModelConfig, VadModelConfig,
    VoiceActivityDetector,
};
use tauri::AppHandle;
use tauri::ipc::Channel;

use crate::settings::{Language, Settings};

const RATE: i32 = 16_000;
/// Silero VAD works on windows of this many samples at 16 kHz.
const VAD_WINDOW: usize = 512;
/// A pause this long ends what you are saying.
const END_SILENCE_SECS: f32 = 0.8;
/// Give up if you say nothing for this long after clicking 🎤.
const NO_SPEECH_TIMEOUT: Duration = Duration::from_secs(8);
const MAX_LISTEN: Duration = Duration::from_secs(30);
const IDLE_UNLOAD: Duration = Duration::from_secs(15 * 60);


// Listening control, set from another command while a listen is running.
const RUN: u8 = 0;
const FINISH: u8 = 1;
const CANCEL: u8 = 2;

#[derive(Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ListenEvent {
    /// Microphone loudness, 0–1, a few times a second (for the 🎤 animation).
    Level { level: f32 },
    /// Speech was detected.
    Speaking,
    /// Recording ended; turning the speech into text.
    Transcribing,
}

#[derive(Clone, Serialize)]
pub struct VoiceStatus {
    pub listen: bool,
    pub speak: bool,
}

struct Files {
    vad: PathBuf,
    stt: Option<PathBuf>,
    tts: Option<PathBuf>,
    kws: Option<PathBuf>,
}

#[derive(Default)]
struct Listening {
    current: Option<(u64, Arc<AtomicU8>)>,
    /// A stop that arrived before its listen had started.
    early_stop: Option<(u64, u8)>,
}

#[derive(Default)]
pub struct Voice {
    /// The recognizer and the language it was loaded for.
    stt: Mutex<Option<(Language, Arc<OfflineRecognizer>)>>,
    tts: Mutex<Option<Arc<OfflineTts>>>,
    /// Serialises use of each engine: the native library isn't meant for
    /// concurrent calls on one object.
    stt_busy: Mutex<()>,
    tts_busy: Mutex<()>,
    /// The listen in progress: its id (chosen by the page) and control flag.
    listening: Mutex<Listening>,
    /// Replies with an id up to this one have been told to stop talking.
    hushed_upto: AtomicU64,
    last_used: Mutex<Option<Instant>>,
}

impl Voice {
    /// Lets go of the loaded models, so their files can be removed.
    pub fn unload(&self) {
        if let Ok(mut stt) = self.stt.lock() {
            *stt = None;
        }
        if let Ok(mut tts) = self.tts.lock() {
            *tts = None;
        }
    }

    /// A 🎤 listen is under way (the wake word lets go of the microphone then).
    pub fn is_listening(&self) -> bool {
        self.listening.lock().map(|l| l.current.is_some()).unwrap_or(false)
    }

    pub fn status(&self, app: &AppHandle) -> VoiceStatus {
        let files = find_files(app);
        VoiceStatus {
            listen: files.as_ref().is_some_and(|f| f.stt.is_some()),
            speak: files.as_ref().is_some_and(|f| f.tts.is_some()),
        }
    }

    /// Records until you pause, then returns what you said ("" if nothing).
    /// Blocking: run it off the async runtime.
    ///
    /// `id` is chosen by the page, so a late stop meant for an earlier listen
    /// can never end this one.
    pub fn listen(&self, app: &AppHandle, id: u64, language: Language, events: &Channel<ListenEvent>) -> Result<String, String> {
        let files = find_files(app).ok_or("Voice models are missing: run scripts/fetch-ai.ps1")?;
        let stt_dir = files.stt.clone().ok_or("The speech-to-text model is missing: run scripts/fetch-ai.ps1")?;
        let control = Arc::new(AtomicU8::new(RUN));
        if let Ok(mut l) = self.listening.lock() {
            // Only one microphone session at a time: a newer listen replaces an older one.
            if let Some((_, old)) = l.current.replace((id, control.clone())) {
                old.store(CANCEL, Ordering::SeqCst);
            }
            if let Some((stop_id, how)) = l.early_stop.take() {
                if stop_id == id {
                    control.store(how, Ordering::SeqCst);
                }
            }
        }
        let result = self.record(&files.vad, &control, events).and_then(|speech| {
            if speech.is_empty() || control.load(Ordering::SeqCst) == CANCEL {
                return Ok(String::new());
            }
            let _ = events.send(ListenEvent::Transcribing);
            let stt = self.stt(&stt_dir, language)?;
            let _busy = self.stt_busy.lock().unwrap_or_else(|e| e.into_inner());
            let stream = stt.create_stream();
            stream.accept_waveform(RATE, &speech);
            stt.decode(&stream);
            Ok(stream.get_result().map(|r| tidy_transcript(&r.text)).unwrap_or_default())
        });
        if let Ok(mut l) = self.listening.lock() {
            if l.current.as_ref().is_some_and(|(_, c)| Arc::ptr_eq(c, &control)) {
                l.current = None;
            }
        }
        self.touch();
        result
    }

    /// Ends the current listen early: `cancel` throws the recording away,
    /// otherwise what was said so far is used.
    pub fn stop_listening(&self, id: u64, cancel: bool) {
        let how = if cancel { CANCEL } else { FINISH };
        if let Ok(mut l) = self.listening.lock() {
            match &l.current {
                Some((current, c)) if *current == id => c.store(how, Ordering::SeqCst),
                // Its listen hasn't started yet (or already ended): remember the stop.
                _ => l.early_stop = Some((id, how)),
            }
        }
    }

    fn record(&self, vad_model: &Path, control: &AtomicU8, events: &Channel<ListenEvent>) -> Result<Vec<f32>, String> {
        let vad = VoiceActivityDetector::create(&vad_config(vad_model), 40.0).ok_or("couldn't load the voice detector")?;
        let (mic, input_rate, chunks) = open_microphone()?;
        let resampler = LinearResampler::create(input_rate as i32, RATE).ok_or("couldn't set up the resampler")?;

        let started = Instant::now();
        let mut pending: Vec<f32> = Vec::new();
        let mut speech: Vec<f32> = Vec::new();
        let mut heard = false;
        let mut done = false;
        let mut level = 0.0f32;
        let mut last_level = Instant::now();
        while !done {
            match control.load(Ordering::SeqCst) {
                CANCEL => return Ok(Vec::new()),
                FINISH => {
                    vad.flush();
                    done = true;
                }
                _ => {}
            }
            if !done {
                match chunks.recv_timeout(Duration::from_millis(50)) {
                    Ok(chunk) => {
                        let peak = chunk.iter().fold(0.0f32, |m, s| m.max(s.abs()));
                        level = level.max(peak);
                        pending.extend(resampler.resample(&chunk, false));
                        let whole = pending.len() / VAD_WINDOW * VAD_WINDOW;
                        for window in pending[..whole].chunks(VAD_WINDOW) {
                            vad.accept_waveform(window);
                        }
                        pending.drain(..whole);
                    }
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                    Err(mpsc::RecvTimeoutError::Disconnected) => return Err("the microphone stopped".into()),
                }
                if !heard && vad.detected() {
                    heard = true;
                    let _ = events.send(ListenEvent::Speaking);
                }
                if last_level.elapsed() >= Duration::from_millis(80) {
                    let _ = events.send(ListenEvent::Level { level: (level * 2.5).min(1.0) });
                    level = 0.0;
                    last_level = Instant::now();
                }
                let elapsed = started.elapsed();
                if (!heard && elapsed >= NO_SPEECH_TIMEOUT) || elapsed >= MAX_LISTEN {
                    vad.flush();
                    done = true;
                }
            }
            // A finished segment means you spoke and then paused: that's the utterance.
            while let Some(segment) = vad.front() {
                speech.extend_from_slice(segment.samples());
                vad.pop();
                done = true;
            }
        }
        drop(mic);
        Ok(speech)
    }

    /// Speaks `text` one sentence at a time, sending each as a WAV data URL as
    /// soon as it is ready, so playback can start before the whole reply is done.
    ///
    /// The voice is raised by `settings.pitch` without changing the pace: the
    /// speech is made slower by that factor, then played back faster by it.
    ///
    /// `id` is chosen by the page; `hush(id)` stops this reply and older ones.
    pub fn speak(&self, app: &AppHandle, id: u64, text: &str, settings: &Settings, audio: &Channel<String>) -> Result<(), String> {
        let dir = find_files(app)
            .and_then(|f| f.tts)
            .ok_or("The voice model is missing: run scripts/fetch-ai.ps1")?;
        let tts = self.tts(&dir)?;
        let hushed = || self.hushed_upto.load(Ordering::SeqCst) >= id;
        let text = speakable(text);
        let chinese = match settings.language {
            Language::Zh => true,
            Language::En => false,
            Language::Auto => text.chars().any(is_cjk),
        };
        let sid = if chinese { settings.voice_zh } else { settings.voice_en };
        // English numbers become words first, so the Chinese number rules
        // (which make Chinese dates and times sound right) leave them alone.
        let text = if chinese { text } else { crate::numbers::english_numbers(&text) };
        let config = GenerationConfig { sid, speed: settings.speed / settings.pitch, ..Default::default() };
        for sentence in sentences(&text) {
            if hushed() {
                break;
            }
            let generated = {
                let _busy = self.tts_busy.lock().unwrap_or_else(|e| e.into_inner());
                tts.generate_with_config(&sentence, &config, None::<fn(&[f32], f32) -> bool>)
            };
            let Some(generated) = generated else { continue };
            if hushed() {
                break;
            }
            let rate = (generated.sample_rate() as f32 * settings.pitch).round() as u32;
            let wav = wav_bytes(generated.samples(), rate);
            let url = format!("data:audio/wav;base64,{}", base64::engine::general_purpose::STANDARD.encode(wav));
            if audio.send(url).is_err() {
                break;
            }
        }
        self.touch();
        Ok(())
    }

    /// Stops a reply that is still being turned into speech.
    pub fn hush(&self, id: u64) {
        self.hushed_upto.fetch_max(id, Ordering::SeqCst);
    }

    /// Frees the models' memory when voice hasn't been used for a while.
    pub fn unload_if_idle(&self) {
        let idle = self.last_used.lock().ok().and_then(|t| *t).is_some_and(|t| t.elapsed() >= IDLE_UNLOAD);
        let listening = self.listening.lock().map(|l| l.current.is_some()).unwrap_or(true);
        if !idle || listening {
            return;
        }
        if let (Ok(_s), Ok(_t)) = (self.stt_busy.try_lock(), self.tts_busy.try_lock()) {
            let freed = self.stt.lock().ok().and_then(|mut s| s.take()).is_some()
                | self.tts.lock().ok().and_then(|mut t| t.take()).is_some();
            if freed {
                eprintln!("[voice] unloaded after being idle");
            }
        }
    }

    fn touch(&self) {
        if let Ok(mut t) = self.last_used.lock() {
            *t = Some(Instant::now());
        }
    }

    /// Loads the recognizer for `language` (reloading it if the language
    /// changed): a fixed language copes much better with accents than "auto".
    fn stt(&self, dir: &Path, language: Language) -> Result<Arc<OfflineRecognizer>, String> {
        let mut slot = self.stt.lock().map_err(|e| e.to_string())?;
        if let Some((lang, stt)) = slot.as_ref() {
            if *lang == language {
                return Ok(stt.clone());
            }
        }
        *slot = None;
        let started = Instant::now();
        let mut config = OfflineRecognizerConfig::default();
        config.model_config.sense_voice = OfflineSenseVoiceModelConfig {
            model: Some(path_str(&dir.join("model.int8.onnx"))),
            language: Some(
                match language {
                    Language::Auto => "auto",
                    Language::Zh => "zh",
                    Language::En => "en",
                }
                .into(),
            ),
            use_itn: true,
        };
        config.model_config.tokens = Some(path_str(&dir.join("tokens.txt")));
        config.model_config.num_threads = threads();
        config.model_config.provider = Some("cpu".into());
        let stt = Arc::new(OfflineRecognizer::create(&config).ok_or("couldn't load the speech-to-text model")?);
        eprintln!("[voice] speech-to-text ({language:?}) loaded in {:.1}s", started.elapsed().as_secs_f32());
        *slot = Some((language, stt.clone()));
        Ok(stt)
    }

    fn tts(&self, dir: &Path) -> Result<Arc<OfflineTts>, String> {
        let mut slot = self.tts.lock().map_err(|e| e.to_string())?;
        if let Some(tts) = slot.as_ref() {
            return Ok(tts.clone());
        }
        let started = Instant::now();
        let file = |name: &str| path_str(&dir.join(name));
        let mut config = OfflineTtsConfig::default();
        config.model.kokoro = OfflineTtsKokoroModelConfig {
            model: Some(file("model.onnx")),
            voices: Some(file("voices.bin")),
            tokens: Some(file("tokens.txt")),
            lexicon: Some(format!("{},{}", file("lexicon-us-en.txt"), file("lexicon-zh.txt"))),
            dict_dir: Some(file("dict")),
            ..Default::default()
        };
        config.model.num_threads = threads();
        config.model.provider = Some("cpu".into());
        // Reads dates, numbers and phone numbers in Chinese text properly.
        config.rule_fsts = Some(format!("{},{},{}", file("phone-zh.fst"), file("date-zh.fst"), file("number-zh.fst")));
        config.max_num_sentences = 1;
        config.silence_scale = 0.2;
        let tts = Arc::new(OfflineTts::create(&config).ok_or("couldn't load the voice model")?);
        eprintln!("[voice] text-to-speech loaded in {:.1}s", started.elapsed().as_secs_f32());
        *slot = Some(tts.clone());
        Ok(tts)
    }
}

/// The folder the voice models are in, as Mochi finds it.
pub fn voice_dir(app: &AppHandle) -> Option<std::path::PathBuf> {
    find_files(app).and_then(|f| f.vad.parent().map(Path::to_path_buf))
}

/// The "Hi Mochi" keyword model's folder, if it's installed.
pub fn wake_model_dir(app: &AppHandle) -> Option<PathBuf> {
    find_files(app).and_then(|f| f.kws)
}

/// Both listening and speaking models are installed.
pub fn voice_ready(app: &AppHandle) -> bool {
    find_files(app).is_some_and(|f| f.stt.is_some() && f.tts.is_some())
}

fn find_files(app: &AppHandle) -> Option<Files> {
    let dir = crate::llm::search_dirs(app, "models", "models")
        .into_iter()
        .map(|d| d.join("voice"))
        .find(|d| d.join("silero_vad.onnx").is_file())?;
    let sub = |prefix: &str, model: &str| {
        std::fs::read_dir(&dir).ok()?.filter_map(|e| e.ok().map(|e| e.path())).find(|p| {
            p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(prefix)) && p.join(model).is_file()
        })
    };
    Some(Files {
        vad: dir.join("silero_vad.onnx"),
        stt: sub("sherpa-onnx-sense-voice", "model.int8.onnx"),
        tts: sub("kokoro", "model.onnx"),
        kws: sub("sherpa-onnx-kws", "tokens.txt"),
    })
}

fn vad_config(model: &Path) -> VadModelConfig {
    VadModelConfig {
        silero_vad: SileroVadModelConfig {
            model: Some(path_str(model)),
            threshold: 0.5,
            min_silence_duration: END_SILENCE_SECS,
            min_speech_duration: 0.25,
            window_size: VAD_WINDOW as i32,
            max_speech_duration: MAX_LISTEN.as_secs_f32(),
        },
        sample_rate: RATE,
        num_threads: 1,
        provider: Some("cpu".into()),
        ..Default::default()
    }
}

/// Opens the default microphone. Returns the stream (recording stops when it
/// is dropped), its sample rate, and a channel of mono f32 chunks.
pub(crate) fn open_microphone() -> Result<(cpal::Stream, u32, mpsc::Receiver<Vec<f32>>), String> {
    let device = cpal::default_host()
        .default_input_device()
        .ok_or("No microphone found. Check that one is plugged in and turned on in your sound settings.")?;
    let supported = device.default_input_config().map_err(|e| format!("Couldn't use the microphone: {e}"))?;
    let format = supported.sample_format();
    let config = supported.config();
    let channels = config.channels.max(1) as usize;
    let (tx, rx) = mpsc::channel::<Vec<f32>>();
    let on_error = |e: cpal::Error| eprintln!("[voice] microphone error: {e}");

    fn mono<T: Copy>(data: &[T], channels: usize, to_f32: impl Fn(T) -> f32) -> Vec<f32> {
        data.chunks(channels).map(|frame| frame.iter().map(|&s| to_f32(s)).sum::<f32>() / channels as f32).collect()
    }
    let stream = match format {
        cpal::SampleFormat::F32 => device.build_input_stream::<f32, _, _>(
            config.clone(),
            move |data, _| {
                let _ = tx.send(mono(data, channels, |s| s));
            },
            on_error,
            None,
        ),
        cpal::SampleFormat::I16 => device.build_input_stream::<i16, _, _>(
            config.clone(),
            move |data, _| {
                let _ = tx.send(mono(data, channels, |s| s as f32 / 32768.0));
            },
            on_error,
            None,
        ),
        cpal::SampleFormat::I32 => device.build_input_stream::<i32, _, _>(
            config.clone(),
            move |data, _| {
                let _ = tx.send(mono(data, channels, |s| s as f32 / 2147483648.0));
            },
            on_error,
            None,
        ),
        other => return Err(format!("Unsupported microphone format: {other:?}")),
    }
    .map_err(|e| format!("Couldn't open the microphone (is Mochi allowed to use it in your privacy settings?): {e}"))?;
    stream.play().map_err(|e| format!("Couldn't start the microphone: {e}"))?;
    Ok((stream, config.sample_rate, rx))
}

/// SenseVoice writes English in capitals ("DON'T FORGET"): make it read like
/// normal text, keeping "I" upper case.
fn tidy_transcript(text: &str) -> String {
    let text = text.trim();
    if text.chars().any(|c| c.is_lowercase()) {
        return text.to_string();
    }
    let lower = text.to_lowercase();
    let mut out = String::with_capacity(lower.len());
    let mut start = true;
    for word in lower.split(' ') {
        if !out.is_empty() {
            out.push(' ');
        }
        let mut chars = word.chars();
        match chars.next() {
            Some(first) if start || word == "i" || word.starts_with("i'") => {
                out.extend(first.to_uppercase());
                out.push_str(chars.as_str());
            }
            _ => out.push_str(word),
        }
        start = word.ends_with(['.', '!', '?']);
    }
    out
}

/// What can be read aloud: no emoji, markdown symbols or action leftovers.
fn speakable(text: &str) -> String {
    const KEEP: &str = ",.!?;:'\"-()%/$，。！？；：、“”‘’（）…—~";
    let chars: Vec<char> = text.chars().collect();
    let kept: String = chars
        .iter()
        .enumerate()
        .map(|(i, &c)| {
            // The model writes "can’t" with a curly apostrophe, but the voice's
            // dictionary only knows "can't": straighten it inside English words.
            let inside_word = |j: Option<usize>| j.and_then(|j| chars.get(j)).is_some_and(|c| c.is_ascii_alphabetic());
            if matches!(c, '’' | '‘') && inside_word(i.checked_sub(1)) && inside_word(Some(i + 1)) {
                '\''
            } else if c.is_alphanumeric() || c.is_whitespace() || KEEP.contains(c) {
                c
            } else {
                ' '
            }
        })
        .collect();
    kept.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Splits text into sentences, joining very short ones so the voice doesn't
/// pause after every "Mm!".
fn sentences(text: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        current.push(c);
        let ends = matches!(c, '。' | '！' | '？' | '…' | '\n')
            || (matches!(c, '.' | '!' | '?') && chars.peek().is_none_or(|n| n.is_whitespace()));
        if ends && current.trim().chars().count() >= 12 {
            parts.push(current.trim().to_string());
            current.clear();
        }
    }
    if !current.trim().is_empty() {
        parts.push(current.trim().to_string());
    }
    parts
}

fn is_cjk(c: char) -> bool {
    matches!(c as u32, 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF)
}

fn threads() -> i32 {
    std::thread::available_parallelism().map(|n| (n.get() / 2).clamp(1, 6) as i32).unwrap_or(2)
}

fn path_str(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

/// 16-bit PCM mono WAV.
fn wav_bytes(samples: &[f32], rate: u32) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let mut out = Cursor::new(Vec::with_capacity(44 + data_len as usize));
    let mut put = |b: &[u8]| std::io::Write::write_all(&mut out, b).expect("writing to memory");
    put(b"RIFF");
    put(&(36 + data_len).to_le_bytes());
    put(b"WAVEfmt ");
    put(&16u32.to_le_bytes());
    put(&1u16.to_le_bytes()); // PCM
    put(&1u16.to_le_bytes()); // mono
    put(&rate.to_le_bytes());
    put(&(rate * 2).to_le_bytes());
    put(&2u16.to_le_bytes());
    put(&16u16.to_le_bytes());
    put(b"data");
    put(&data_len.to_le_bytes());
    for s in samples {
        put(&((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    out.into_inner()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speakable_drops_emoji_and_markdown() {
        assert_eq!(speakable("**Hi!** 🌙 ⏰ 15:30 · tea"), "Hi! 15:30 tea");
        assert_eq!(speakable("好的～ 我记住了 😊"), "好的 我记住了");
    }

    #[test]
    fn curly_apostrophes_in_english_words_are_straightened() {
        assert_eq!(speakable("I can’t see it, but I’ll try."), "I can't see it, but I'll try.");
        // Curly quotes around Chinese text stay as they are.
        assert_eq!(speakable("他说‘好’。"), "他说‘好’。");
    }

    #[test]
    fn transcripts_lose_their_shouting() {
        assert_eq!(tidy_transcript("OKAY I'LL REMIND YOU AT THREE"), "Okay I'll remind you at three");
        assert_eq!(tidy_transcript("明天下午三点提醒我"), "明天下午三点提醒我");
        assert_eq!(tidy_transcript("Already fine"), "Already fine");
        assert_eq!(tidy_transcript("帮我看看 GITHUB 上的 PR"), "帮我看看 github 上的 pr");
    }

    #[test]
    fn sentences_join_short_ones() {
        assert_eq!(sentences("Mm! Okay. That sounds like a lovely plan for today."), vec![
            "Mm! Okay. That sounds like a lovely plan for today."
        ]);
        assert_eq!(sentences("我们先休息一下吧，好不好呀？然后再继续写代码，加油！"), vec![
            "我们先休息一下吧，好不好呀？",
            "然后再继续写代码，加油！"
        ]);
        // A dot inside a word (a version number) doesn't end a sentence.
        assert_eq!(sentences("Version 1.5 is out. It has many fixes."), vec![
            "Version 1.5 is out.",
            "It has many fixes."
        ]);
    }

    /// Speaks with the real models in the default (raised) voice and
    /// transcribes it back with a fixed language.
    /// cargo test --release voice_round_trip -- --ignored --nocapture
    #[test]
    #[ignore]
    fn voice_round_trip() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../models/voice");
        let voice = Voice::default();
        let tts = voice.tts(&dir.join("kokoro-multi-lang-v1_1")).unwrap();
        let stt_dir = dir.join("sherpa-onnx-sense-voice-zh-en-ja-ko-yue-int8-2025-09-09");
        let settings = Settings::default();
        let out = std::env::var("PET_VOICE_SAMPLES").map(PathBuf::from).unwrap_or_else(|_| std::env::temp_dir());
        let lines = [
            (Language::Zh, settings.voice_zh, "好呀，我帮你记住了。明天下午三点提醒你去开会，别忘了带上笔记本哦。"),
            (Language::En, settings.voice_en, "Okay! I'll remind you at 15:30 tomorrow. That's 2 hours and 25 minutes, about 50% of your break."),
        ];
        for (language, sid, text) in lines {
            let started = Instant::now();
            let config = GenerationConfig { sid, speed: settings.speed / settings.pitch, ..Default::default() };
            let spoken = if language == Language::En { crate::numbers::english_numbers(text) } else { text.to_string() };
            let audio = tts.generate_with_config(&spoken, &config, None::<fn(&[f32], f32) -> bool>).unwrap();
            let rate = (audio.sample_rate() as f32 * settings.pitch).round() as i32;
            let secs = audio.samples().len() as f32 / rate as f32;
            let made = started.elapsed().as_secs_f32();
            std::fs::write(out.join(format!("mochi-{language:?}.wav")), wav_bytes(audio.samples(), rate as u32)).unwrap();

            let pcm = LinearResampler::create(rate, RATE).unwrap().resample(audio.samples(), true);
            let stt = voice.stt(&stt_dir, language).unwrap();
            let stream = stt.create_stream();
            stream.accept_waveform(RATE, &pcm);
            stt.decode(&stream);
            let heard = tidy_transcript(&stream.get_result().unwrap().text);
            println!("[{language:?}] {secs:.1}s of speech made in {made:.2}s\n  said:  {text}\n  heard: {heard}");
        }
    }

    #[test]
    fn wav_header_is_well_formed() {
        let wav = wav_bytes(&[0.0, 0.5, -0.5], 24_000);
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(wav.len(), 44 + 6);
        assert_eq!(u32::from_le_bytes(wav[24..28].try_into().unwrap()), 24_000);
    }
}
