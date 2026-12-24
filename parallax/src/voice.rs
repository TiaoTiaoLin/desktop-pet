//! Hearing you and talking back: `voice.ts`.
use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use base64::Engine as _;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use parallax::gpui::{App, AsyncApp, Task};
use serde_json::{Value, json};
use tauri::ui::{invoke, invoke_with};

/// A new id for a listen or a spoken reply: they only grow, across windows too.
pub fn new_id() -> u64 {
    static LAST: AtomicU64 = AtomicU64::new(0);
    let clock = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_micros() as u64);
    LAST.fetch_max(clock, Ordering::Relaxed);
    LAST.fetch_add(1, Ordering::Relaxed) + 1
}

/// Listens until you pause: what you said, "" if nothing. `event` hears how
/// it's going (from any thread). `language`: "en" for speaking practice.
pub fn listen_once<E: Fn(Value) + Send + Sync + 'static>(id: u64, language: Option<&str>, event: E) -> impl Future<Output = Result<String, String>> + use<E> {
    let answer = invoke_with("voice_listen", json!({ "id": id, "language": language }), Some(Arc::new(event)));
    async move { answer.await.map(|v| v.as_str().unwrap_or("").to_owned()).map_err(|e| words(&e)) }
}

/// Ends a listen early: `cancel` throws the recording away.
pub fn stop_listening(id: u64, cancel: bool) {
    drop(invoke("voice_stop", json!({ "id": id, "cancel": cancel })));
}

/// An error's words.
pub fn words(e: &Value) -> String {
    e.as_str().map_or_else(|| e.to_string(), String::from)
}

/// What's still to be played, at the output's own rate.
type Queue = Arc<Mutex<VecDeque<f32>>>;

/// Mochi's voice. Rust sends one WAV a sentence, and they play back to back.
#[derive(Default)]
pub struct Speaker {
    playing: Option<(u64, Task<()>)>,
}

impl Speaker {
    pub fn speaking(&self) -> bool {
        self.playing.as_ref().is_some_and(|(_, t)| !t.is_ready())
    }

    /// Speaks `text`; `settings` tries a voice that isn't saved yet. `done`
    /// runs when it's over, with what went wrong.
    pub fn say(&mut self, text: &str, settings: Option<Value>, cx: &mut App, done: impl FnOnce(Option<String>, &mut AsyncApp) + 'static) {
        self.stop();
        let id = new_id();
        let (tx, rx) = std::sync::mpsc::channel::<Value>();
        let tx = Mutex::new(tx);
        let send = move |v| {
            let _ = tx.lock().unwrap_or_else(|e| e.into_inner()).send(v);
        };
        // "Hi Mochi" stops listening while Mochi talks, so it never wakes itself.
        drop(invoke("wake_speaking", json!({ "speaking": true })));
        let made = invoke_with("voice_speak", json!({ "id": id, "text": text, "settings": settings }), Some(Arc::new(send)));
        let task = cx.spawn(async move |cx| {
            let queue = Queue::default();
            let mut out: Option<(cpal::Stream, u32)> = None;
            let mut made = std::pin::pin!(made);
            let mut result = None;
            loop {
                if result.is_none() {
                    result = ready(made.as_mut()).await;
                }
                while let Ok(v) = rx.try_recv() {
                    let Some((rate, samples)) = v.as_str().and_then(read_wav) else { continue };
                    if out.is_none() {
                        match open_output(queue.clone()) {
                            Ok(o) => out = Some(o),
                            Err(e) => {
                                drop(invoke("voice_hush", json!({ "id": id })));
                                drop(invoke("wake_speaking", json!({ "speaking": false })));
                                return done(Some(e), cx);
                            }
                        }
                    }
                    let to = out.as_ref().map_or(rate, |o| o.1);
                    queue.lock().unwrap_or_else(|e| e.into_inner()).extend(resample(&samples, rate, to));
                }
                let quiet = queue.lock().unwrap_or_else(|e| e.into_inner()).is_empty();
                if quiet && result.is_some() {
                    break;
                }
                cx.background_executor().timer(Duration::from_millis(40)).await;
            }
            // The last samples are still on their way out.
            cx.background_executor().timer(Duration::from_millis(120)).await;
            drop(out);
            drop(invoke("wake_speaking", json!({ "speaking": false })));
            done(result.and_then(Result::err).map(|e| words(&e)), cx);
        });
        self.playing = Some((id, task));
    }

    pub fn stop(&mut self) {
        if let Some((id, task)) = self.playing.take() {
            if !task.is_ready() {
                drop(invoke("voice_hush", json!({ "id": id })));
                drop(invoke("wake_speaking", json!({ "speaking": false })));
            }
        }
    }
}

impl Drop for Speaker {
    fn drop(&mut self) {
        self.stop();
    }
}

/// The future's answer, if it has one already.
pub async fn ready<T>(mut f: std::pin::Pin<&mut impl Future<Output = T>>) -> Option<T> {
    std::future::poll_fn(|cx| {
        std::task::Poll::Ready(match f.as_mut().poll(cx) {
            std::task::Poll::Ready(v) => Some(v),
            std::task::Poll::Pending => None,
        })
    })
    .await
}

/// A 16-bit mono WAV in a data URL: its rate and its samples.
fn read_wav(url: &str) -> Option<(u32, Vec<f32>)> {
    let b = base64::engine::general_purpose::STANDARD.decode(url.split_once(',')?.1).ok()?;
    let rate = u32::from_le_bytes(b.get(24..28)?.try_into().ok()?);
    let data = b.windows(4).position(|w| w == b"data")? + 8;
    Some((rate, b.get(data..)?.as_chunks::<2>().0.iter().map(|c| f32::from(i16::from_le_bytes(*c)) / 32768.).collect()))
}

fn resample(from: &[f32], rate: u32, to: u32) -> Vec<f32> {
    let step = f64::from(rate) / f64::from(to);
    let n = (from.len() as f64 / step) as usize;
    (0..n)
        .map(|i| {
            let at = i as f64 * step;
            let (j, k) = (at as usize, at.fract() as f32);
            let next = from.get(j + 1).copied().unwrap_or(from[j]);
            from[j] + (next - from[j]) * k
        })
        .collect()
}

fn open_output(queue: Queue) -> Result<(cpal::Stream, u32), String> {
    let device = cpal::default_host().default_output_device().ok_or("There's nothing to play sound on")?;
    let config = device.default_output_config().map_err(|e| format!("Couldn't play sound: {e}"))?.config();
    let (rate, channels) = (config.sample_rate, usize::from(config.channels));
    let stream = device
        .build_output_stream::<f32, _, _>(
            config,
            move |out, _| {
                let mut q = queue.lock().unwrap_or_else(|e| e.into_inner());
                for frame in out.chunks_mut(channels) {
                    frame.fill(q.pop_front().unwrap_or(0.));
                }
            },
            |e| eprintln!("[voice] {e}"),
            None,
        )
        .map_err(|e| format!("Couldn't play sound: {e}"))?;
    stream.play().map_err(|e| format!("Couldn't play sound: {e}"))?;
    Ok((stream, rate))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_and_resamples_a_wav() {
        let mut wav = b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0".to_vec();
        wav.extend(16000u32.to_le_bytes());
        wav.extend(32000u32.to_le_bytes());
        wav.extend([2, 0, 16, 0]);
        wav.extend(b"data\x04\0\0\0");
        wav.extend(0i16.to_le_bytes());
        wav.extend(16384i16.to_le_bytes());
        let url = format!("data:audio/wav;base64,{}", base64::engine::general_purpose::STANDARD.encode(wav));
        let (rate, s) = read_wav(&url).unwrap();
        assert_eq!((rate, s.as_slice()), (16000, [0., 0.5].as_slice()));
        assert_eq!(resample(&s, 16000, 32000), [0., 0.25, 0.5, 0.5]);
    }

    #[test]
    fn ids_only_grow() {
        let a = new_id();
        assert!(new_id() > a);
    }
}
