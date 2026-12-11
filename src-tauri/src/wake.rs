//! "Hi Mochi": an opt-in wake word, so you can talk to Mochi without a click.
//!
//! Off unless you turn it on in Settings. While it's on, the microphone stays
//! open and a tiny keyword model (sherpa-onnx, about 3M parameters) listens
//! for "Hi Mochi" and nothing else: audio is never saved, never sent
//! anywhere, and dropped as soon as it's been checked. Only after it hears
//! the phrase does the chat open and the usual 🎤 listening start, with the
//! full speech model.
//!
//! The microphone is let go while it isn't needed: when you pause it from
//! the hover bar, while Mochi is listening (🎤) or speaking (so it never
//! hears itself), while a fullscreen app, game or presentation is up, and
//! while another app is using the microphone (a call, a recording, voice
//! typing), so it never hears your meetings.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Mutex, mpsc};
use std::time::{Duration, Instant};

use serde::Serialize;
use sherpa_onnx::{KeywordSpotter, KeywordSpotterConfig, LinearResampler};
use tauri::{AppHandle, Emitter, Manager};

use crate::voice::{self, Voice};

const RATE: i32 = 16_000;
/// How often the listener checks whether it should still be listening.
const CHECK_EVERY: Duration = Duration::from_millis(300);
/// After Mochi stops talking, wait this long before listening again.
const AFTER_SPEAKING: Duration = Duration::from_millis(1200);
/// One "Hi Mochi" opens the chat once, not twice.
const COOLDOWN: Duration = Duration::from_secs(3);
/// How often to ask Windows which other apps are using the microphone.
const OTHERS_EVERY: Duration = Duration::from_millis(1500);
/// Wait this long before trying a microphone that failed again.
const RETRY: Duration = Duration::from_secs(15);
pub const DEFAULT_SENSITIVITY: u8 = 3;

/// The quietest sound that opens the gate, whatever the room (RMS, full scale 1.0).
const GATE_MIN_LEVEL: f32 = 0.002;
/// Sound must be this many times the room's background level to open it.
const GATE_ABOVE_FLOOR: f32 = 3.0;
/// Audio kept from just before the gate opens, so the start of "Hi" isn't
/// lost. The model hears the phrase best with a little quiet before it:
/// with 0.6 s it hears just what it hears ungated (see the ignored test).
const GATE_PREROLL: usize = RATE as usize * 6 / 10;
/// How long the gate stays open after the last loud bit.
const GATE_HANG: usize = RATE as usize * 3 / 2;

/// Lets audio through to the spotter only around sound. The model is the
/// costly part, and most of the time the room is quiet: then it doesn't run.
struct Gate {
    /// The room's background level, learned while it's quiet.
    floor: f32,
    /// The last bit of quiet audio, fed in first when the gate opens.
    preroll: std::collections::VecDeque<f32>,
    /// Samples left before the gate closes again.
    open_for: usize,
}

impl Gate {
    fn new() -> Gate {
        Gate { floor: GATE_MIN_LEVEL, preroll: std::collections::VecDeque::with_capacity(GATE_PREROLL), open_for: 0 }
    }

    /// What to give the spotter for this bit of 16 kHz audio, if anything,
    /// and whether the gate just opened (so the spotter starts afresh).
    fn push(&mut self, pcm: &[f32]) -> Option<(Vec<f32>, bool)> {
        if pcm.is_empty() {
            return None;
        }
        let rms = (pcm.iter().map(|x| x * x).sum::<f32>() / pcm.len() as f32).sqrt();
        let loud = rms > (self.floor * GATE_ABOVE_FLOOR).max(GATE_MIN_LEVEL);
        if loud {
            // A sound that never stops (a fan, an air conditioner) slowly
            // becomes the room's background; a few words barely move it.
            self.floor = self.floor * 0.997 + rms * 0.003;
            let opening = self.open_for == 0;
            self.open_for = GATE_HANG;
            if opening {
                let mut out: Vec<f32> = self.preroll.drain(..).collect();
                out.extend_from_slice(pcm);
                return Some((out, true));
            }
            return Some((pcm.to_vec(), false));
        }
        if self.open_for > 0 {
            self.open_for = self.open_for.saturating_sub(pcm.len());
            return Some((pcm.to_vec(), false));
        }
        // Quiet: learn the room (down quickly, up slowly), and keep a little.
        self.floor = if rms < self.floor { self.floor * 0.8 + rms * 0.2 } else { self.floor * 0.995 + rms * 0.005 };
        self.preroll.extend(pcm);
        let excess = self.preroll.len().saturating_sub(GATE_PREROLL);
        self.preroll.drain(..excess);
        None
    }
}

/// The phrases, as the model's tokens: English in phones (CMU dictionary),
/// Chinese in pinyin initials and finals. "你好" is said "ní hǎo" too.
const KEYWORDS: &[&str] = &[
    // "Mochi" is said MOH-chee or MAH-chee, and the "ch" is often soft.
    "HH AY1 M OW1 CH IY0 @hi_mochi",
    "HH AY1 M AA1 CH IY0 @hi_mochi",
    "HH AY1 M AA1 T IY0 @hi_mochi",
    "HH AY1 M OW1 T IY0 @hi_mochi",
    "HH EY1 M OW1 CH IY0 @hey_mochi",
    "HH EY1 M AA1 CH IY0 @hey_mochi",
    "HH EY1 M AA1 T IY0 @hey_mochi",
    "HH AH0 L OW1 M OW1 CH IY0 @hello_mochi",
    "HH AH0 L OW1 M AA1 CH IY0 @hello_mochi",
    "HH AH0 L OW1 M AA1 T IY0 @hello_mochi",
    "n ǐ h ǎo M OW1 CH IY0 @nihao_mochi",
    "n í h ǎo M OW1 CH IY0 @nihao_mochi",
    "n ǐ h ǎo M AA1 CH IY0 @nihao_mochi",
    "n í h ǎo M AA1 CH IY0 @nihao_mochi",
    "n í h ǎo M AA1 T IY0 @nihao_mochi",
];

/// What the windows show: whether it's on, and whether the microphone is open.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct WakeState {
    /// Turned on in Settings.
    pub on: bool,
    /// The keyword model is installed.
    pub ready: bool,
    /// Paused from the hover bar (until you resume it, or restart).
    pub paused: bool,
    /// The microphone is open, listening for the phrase right now.
    pub listening: bool,
    /// Why it can't listen, if something went wrong.
    pub error: Option<String>,
    /// Other apps using the microphone (a call, say): it waits until they're done.
    pub waiting_for: Vec<String>,
    /// The default microphone, if it's a Bluetooth headset (sound gets worse while it's open).
    pub bluetooth: Option<String>,
}

#[derive(Default)]
pub struct Wake {
    on: AtomicBool,
    paused: AtomicBool,
    sensitivity: AtomicU8,
    /// Mochi is speaking; or until when to stay quiet after it stopped.
    speaking: AtomicBool,
    quiet_until: Mutex<Option<Instant>>,
    state: Mutex<WakeState>,
    /// Other apps using the mic, as last checked.
    others: Mutex<Option<(Instant, Vec<String>)>>,
}

impl Wake {
    pub fn configure(&self, app: &AppHandle, on: bool, sensitivity: u8) {
        self.on.store(on, Ordering::SeqCst);
        self.sensitivity.store(sensitivity.clamp(1, 5), Ordering::SeqCst);
        self.update(app, |s| s.on = on);
    }

    pub fn pause(&self, app: &AppHandle, paused: bool) {
        self.paused.store(paused, Ordering::SeqCst);
        self.update(app, |s| s.paused = paused);
    }

    /// The page tells us while Mochi's voice is playing.
    pub fn speaking(&self, speaking: bool) {
        self.speaking.store(speaking, Ordering::SeqCst);
        if !speaking {
            if let Ok(mut q) = self.quiet_until.lock() {
                *q = Some(Instant::now() + AFTER_SPEAKING);
            }
        }
    }

    pub fn state(&self, app: &AppHandle) -> WakeState {
        let mut s = self.state.lock().map(|s| s.clone()).unwrap_or_default();
        s.ready = model_dir(app).is_some();
        s.bluetooth = crate::mic::bluetooth_mic();
        s
    }

    fn update(&self, app: &AppHandle, change: impl FnOnce(&mut WakeState)) {
        let changed = {
            let Ok(mut s) = self.state.lock() else { return };
            let before = s.clone();
            change(&mut s);
            s.ready = model_dir(app).is_some();
            (*s != before).then(|| s.clone())
        };
        if let Some(s) = changed {
            let _ = app.emit("wake-state", s);
        }
    }

    /// Whether the microphone should be open for the phrase right now.
    fn wanted(&self, app: &AppHandle) -> bool {
        let quiet = self.speaking.load(Ordering::SeqCst)
            || self.quiet_until.lock().ok().and_then(|q| *q).is_some_and(|t| Instant::now() < t);
        let basics = self.on.load(Ordering::SeqCst)
            && !self.paused.load(Ordering::SeqCst)
            && !quiet
            && !app.state::<Voice>().is_listening()
            && !fullscreen_app();
        if !basics {
            self.update(app, |s| s.waiting_for.clear());
            return false;
        }
        let others = self.others();
        let free = others.is_empty();
        self.update(app, |s| s.waiting_for = others);
        free
    }

    /// Other apps using the microphone, checked at most every so often.
    fn others(&self) -> Vec<String> {
        let Ok(mut cache) = self.others.lock() else { return Vec::new() };
        if let Some((at, others)) = cache.as_ref() {
            if at.elapsed() < OTHERS_EVERY {
                return others.clone();
            }
        }
        let others = crate::mic::others_using_mic();
        if !others.is_empty() && cache.as_ref().is_none_or(|(_, o)| *o != others) {
            eprintln!("[wake] waiting: {} is using the microphone", others.join(", "));
        }
        *cache = Some((Instant::now(), others.clone()));
        others
    }
}

/// The keyword model's folder, if it's installed (next to the voice models).
pub fn model_dir(app: &AppHandle) -> Option<PathBuf> {
    voice::wake_model_dir(app)
}

/// Starts the listener thread. It sleeps until the wake word is turned on.
pub fn spawn(app: AppHandle) {
    std::thread::Builder::new()
        .name("wake-word".into())
        .spawn(move || listen_loop(&app))
        .ok();
}

fn listen_loop(app: &AppHandle) {
    let wake = app.state::<Wake>();
    // The model, and the sensitivity it was loaded with.
    let mut loaded: Option<(u8, KeywordSpotter)> = None;
    let mut failed_at: Option<Instant> = None;
    loop {
        if !wake.on.load(Ordering::SeqCst) {
            loaded = None; // turned off: let the model go too
        }
        let retry_ok = failed_at.is_none_or(|t| t.elapsed() >= RETRY);
        let dir = model_dir(app);
        if !wake.wanted(app) || !retry_ok || dir.is_none() || !voice::voice_ready(app) {
            wake.update(app, |s| s.listening = false);
            std::thread::sleep(CHECK_EVERY);
            continue;
        }
        let sensitivity = wake.sensitivity.load(Ordering::SeqCst);
        if loaded.as_ref().is_none_or(|(s, _)| *s != sensitivity) {
            loaded = spotter(dir.as_deref().unwrap_or(Path::new("")), sensitivity).map(|k| (sensitivity, k));
        }
        let Some((_, kws)) = &loaded else {
            failed_at = Some(Instant::now());
            wake.update(app, |s| s.error = Some("Couldn't load the \"Hi Mochi\" model.".into()));
            continue;
        };
        match listen(app, &wake, kws, sensitivity) {
            Ok(()) => {
                failed_at = None;
                wake.update(app, |s| s.error = None);
            }
            Err(e) => {
                eprintln!("[wake] {e}");
                failed_at = Some(Instant::now());
                wake.update(app, |s| {
                    s.listening = false;
                    s.error = Some(e);
                });
            }
        }
    }
}

/// Keeps the microphone open until it's no longer wanted (or the sensitivity
/// changes), telling the pet each time it hears the phrase.
fn listen(app: &AppHandle, wake: &Wake, kws: &KeywordSpotter, sensitivity: u8) -> Result<(), String> {
    let (mic, input_rate, chunks) = voice::open_microphone()?;
    let resampler = LinearResampler::create(input_rate as i32, RATE).ok_or("couldn't set up the resampler")?;
    let stream = kws.create_stream();
    wake.update(app, |s| {
        s.listening = true;
        s.error = None;
    });
    let mut last_check = Instant::now();
    let mut last_heard: Option<Instant> = None;
    let mut gate = Gate::new();
    loop {
        match chunks.recv_timeout(Duration::from_millis(100)) {
            Ok(chunk) => {
                let Some((pcm, opened)) = gate.push(&resampler.resample(&chunk, false)) else { continue };
                if opened {
                    kws.reset(&stream);
                }
                stream.accept_waveform(RATE, &pcm);
                while kws.is_ready(&stream) {
                    kws.decode(&stream);
                    let heard = kws.get_result(&stream).is_some_and(|r| !r.keyword.is_empty());
                    if heard {
                        kws.reset(&stream);
                        if last_heard.is_none_or(|t| t.elapsed() >= COOLDOWN) {
                            last_heard = Some(Instant::now());
                            eprintln!("[wake] heard the wake word");
                            let _ = app.emit("wake-word", ());
                        }
                    }
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => return Err("The microphone stopped.".into()),
        }
        if last_check.elapsed() >= CHECK_EVERY {
            last_check = Instant::now();
            if !wake.wanted(app) || wake.sensitivity.load(Ordering::SeqCst) != sensitivity {
                break;
            }
        }
    }
    drop(mic);
    wake.update(app, |s| s.listening = false);
    Ok(())
}

/// Loads the keyword model. Higher sensitivity hears the phrase more easily,
/// and is fooled more often.
fn spotter(dir: &Path, sensitivity: u8) -> Option<KeywordSpotter> {
    let file = |prefix: &str, suffix: &str| -> Option<String> {
        let mut names: Vec<PathBuf> = std::fs::read_dir(dir)
            .ok()?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| {
                p.file_name().map(|n| n.to_string_lossy().into_owned()).is_some_and(|n| {
                    n.starts_with(prefix) && n.contains("chunk-16") && n.ends_with(suffix)
                })
            })
            .collect();
        names.sort();
        names.first().map(|p| p.to_string_lossy().into_owned())
    };
    let (threshold, score) = tuning(sensitivity);
    let mut config = KeywordSpotterConfig::default();
    // int8 where there is one: smaller and faster, and plenty for a phrase.
    config.model_config.transducer.encoder = file("encoder", ".int8.onnx").or_else(|| file("encoder", ".onnx"));
    config.model_config.transducer.decoder = file("decoder", ".onnx");
    config.model_config.transducer.joiner = file("joiner", ".int8.onnx").or_else(|| file("joiner", ".onnx"));
    config.model_config.tokens = Some(dir.join("tokens.txt").to_string_lossy().into_owned());
    config.model_config.num_threads = 1;
    config.model_config.provider = Some("cpu".into());
    config.keywords_threshold = threshold;
    config.keywords_score = score;
    config.keywords_buf = Some(KEYWORDS.join("\n"));
    let started = Instant::now();
    let kws = KeywordSpotter::create(&config)?;
    eprintln!("[wake] keyword model loaded in {:.2}s", started.elapsed().as_secs_f32());
    Some(kws)
}

/// (threshold, boosting score) for sensitivity 1 (strict) to 5 (eager).
fn tuning(sensitivity: u8) -> (f32, f32) {
    match sensitivity.clamp(1, 5) {
        1 => (0.40, 1.0),
        2 => (0.32, 1.5),
        3 => (0.25, 2.0),
        4 => (0.18, 2.5),
        _ => (0.12, 3.0),
    }
}

/// A fullscreen app, game or presentation is up: don't listen then.
#[cfg(windows)]
fn fullscreen_app() -> bool {
    use windows_sys::Win32::UI::Shell::{
        QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState,
    };
    let mut state = 0;
    // SAFETY: writes one integer.
    let ok = unsafe { SHQueryUserNotificationState(&mut state) } == 0;
    ok && matches!(state, QUNS_BUSY | QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_PRESENTATION_MODE)
}

#[cfg(not(windows))]
fn fullscreen_app() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sensitivity_is_ordered_and_clamped() {
        for s in 1..5 {
            assert!(tuning(s).0 > tuning(s + 1).0);
        }
        assert_eq!(tuning(0), tuning(1));
        assert_eq!(tuning(9), tuning(5));
    }

    /// The real keyword model hears "Hi Mochi" in Mochi's own voice, and not
    /// in an ordinary sentence.
    /// cargo test --release wake_word_hears_hi_mochi -- --ignored --nocapture
    #[test]
    fn the_gate_wakes_the_spotter_only_around_sound() {
        let mut gate = Gate::new();
        let quiet = vec![0.0005f32; 320];
        for _ in 0..100 {
            assert!(gate.push(&quiet).is_none(), "a quiet room runs nothing");
        }
        // A voice: let through with the half second before it, starting afresh.
        let voice: Vec<f32> = (0..320).map(|i| 0.05 * (i as f32 * 0.3).sin()).collect();
        let (fed, opened) = gate.push(&voice).unwrap();
        assert!(opened);
        assert_eq!(fed.len(), GATE_PREROLL + 320);
        // A pause between words keeps it open; then it closes.
        assert!(gate.push(&quiet).is_some_and(|(_, o)| !o));
        let mut open = 1;
        while gate.push(&quiet).is_some() {
            open += 1;
        }
        assert_eq!(open * 320, GATE_HANG.div_ceil(320) * 320, "open for the hang time");
        // A steady hum (a fan) becomes the background within a minute, and
        // the gate closes again.
        let hum: Vec<f32> = (0..320).map(|i| 0.004 * (i as f32 * 0.2).sin()).collect();
        let fed: Vec<bool> = (0..3000).map(|_| gate.push(&hum).is_some()).collect();
        assert!(fed[0], "a new sound opens it");
        let settled = fed.iter().rposition(|f| *f).unwrap_or(0);
        assert!(settled < 50 * 60, "closed after {} s of hum", settled / 50);
        assert!(!fed[2999]);
        // And a voice over the hum still opens it.
        let louder: Vec<f32> = voice.iter().map(|x| x * 2.0).collect();
        assert!(gate.push(&louder).is_some_and(|(_, o)| o));
    }

    #[test]
    #[ignore]
    fn wake_word_hears_hi_mochi() {
        use sherpa_onnx::{GenerationConfig, OfflineTts, OfflineTtsConfig, OfflineTtsKokoroModelConfig};
        let voice_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../models/voice");
        let kws_dir = std::fs::read_dir(&voice_dir)
            .unwrap()
            .filter_map(|e| e.ok().map(|e| e.path()))
            .find(|p| p.file_name().unwrap().to_string_lossy().starts_with("sherpa-onnx-kws"))
            .expect("keyword model in models/voice");
        let tts_dir = voice_dir.join("kokoro-multi-lang-v1_1");
        let f = |n: &str| tts_dir.join(n).to_string_lossy().into_owned();
        let mut config = OfflineTtsConfig::default();
        config.model.kokoro = OfflineTtsKokoroModelConfig {
            model: Some(f("model.onnx")),
            voices: Some(f("voices.bin")),
            tokens: Some(f("tokens.txt")),
            lexicon: Some(format!("{},{}", f("lexicon-us-en.txt"), f("lexicon-zh.txt"))),
            dict_dir: Some(f("dict")),
            ..Default::default()
        };
        config.model.num_threads = 4;
        let tts = OfflineTts::create(&config).unwrap();
        let say = |text: &str, sid: i32| {
            let audio = tts.generate_with_config(text, &GenerationConfig { sid, ..Default::default() }, None::<fn(&[f32], f32) -> bool>).unwrap();
            let pcm = LinearResampler::create(audio.sample_rate(), RATE).unwrap().resample(audio.samples(), true);
            // A little silence either side, like real speech.
            let pad = vec![0.0; RATE as usize / 2];
            [pad.clone(), pcm, pad].concat()
        };
        // The model's own samples, with its own keywords.
        {
            let mut config = KeywordSpotterConfig::default();
            let k = |n: &str| kws_dir.join(n).to_string_lossy().into_owned();
            config.model_config.transducer.encoder = Some(k("encoder-epoch-13-avg-2-chunk-16-left-64.int8.onnx"));
            config.model_config.transducer.decoder = Some(k("decoder-epoch-13-avg-2-chunk-16-left-64.onnx"));
            config.model_config.transducer.joiner = Some(k("joiner-epoch-13-avg-2-chunk-16-left-64.int8.onnx"));
            config.model_config.tokens = Some(k("tokens.txt"));
            config.keywords_file = Some(k("test_wavs/keywords.txt"));
            let kws = KeywordSpotter::create(&config).unwrap();
            for wav in ["en_0.wav", "en_1.wav", "zh_0.wav"] {
                let w = sherpa_onnx::Wave::read(&k(&format!("test_wavs/{wav}"))).unwrap();
                let stream = kws.create_stream();
                stream.accept_waveform(w.sample_rate(), w.samples());
                stream.input_finished();
                let mut found = Vec::new();
                while kws.is_ready(&stream) {
                    kws.decode(&stream);
                    if let Some(r) = kws.get_result(&stream).filter(|r| !r.keyword.is_empty()) {
                        found.push(r.keyword);
                        kws.reset(&stream);
                    }
                }
                println!("[sample] {wav} ({} Hz) -> {found:?}", w.sample_rate());
            }
        }
        for sensitivity in 1..=5 {
            let kws = spotter(&kws_dir, sensitivity).unwrap();
            // Fed the way the microphone feeds it: 20 ms at a time, through the gate.
            let spot = |pcm: &[f32]| {
                let stream = kws.create_stream();
                let mut gate = Gate::new();
                for chunk in pcm.chunks(RATE as usize / 50) {
                    if let Some((fed, opened)) = gate.push(chunk) {
                        if opened {
                            kws.reset(&stream);
                        }
                        stream.accept_waveform(RATE, &fed);
                    }
                }
                stream.input_finished();
                let mut found = Vec::new();
                while kws.is_ready(&stream) {
                    kws.decode(&stream);
                    if let Some(r) = kws.get_result(&stream).filter(|r| !r.keyword.is_empty()) {
                        found.push(r.keyword);
                        kws.reset(&stream);
                    }
                }
                found
            };
            let lines = [
                ("Hi Mochi!", 0, true),
                ("Hey Mochi, are you there?", 1, true),
                ("Hello Mochi.", 2, true),
                ("你好 Mochi！", 3, true),
                ("I made some mochi for lunch today.", 0, false),
                ("Hi there, how was your day?", 1, false),
                ("Hi Mom, can you help me?", 0, false),
                ("Hey, my cheese is gone!", 2, false),
                ("Hello, Mike. How are you?", 1, false),
                ("Mochi!", 1, false),
                ("今天天气很好，我们去散步吧。", 3, false),
            ];
            let mut right = 0;
            for (text, sid, should) in lines {
                let found = spot(&say(text, sid));
                let ok = found.is_empty() != should;
                right += ok as usize;
                // The phrase itself is heard at the usual sensitivity, and
                // nothing else ever sets it off.
                if !should || (text == "Hi Mochi!" && sensitivity >= DEFAULT_SENSITIVITY) {
                    assert!(ok, "{text:?} at sensitivity {sensitivity}: {found:?}");
                }
                println!("[sensitivity {sensitivity}] {} {text:?} -> {found:?}", if ok { "ok  " } else { "MISS" });
            }
            println!("[sensitivity {sensitivity}] {right}/{}", lines.len());
        }
    }
}
