//! "Look": captures the window you were using (or the whole screen), reads its
//! text with Windows' built-in OCR, and prepares a downscaled image for the
//! vision model. Nothing is written to disk.

use std::io::Cursor;
use std::sync::atomic::{AtomicIsize, Ordering};

use base64::Engine;
use image::{ImageBuffer, Rgba, imageops::FilterType};
use serde::{Deserialize, Serialize};

/// Longest side of the image sent to the model. Qwen's vision models spend roughly one
/// token per 32×32 pixels, so 1280×800 costs about 1,000 tokens.
const MODEL_IMAGE_MAX: u32 = 1280;
const THUMB_MAX: u32 = 240;
/// Cap on screen text sent to the model, so a long page cannot fill the context.
pub const TEXT_LIMIT: usize = 6000;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    /// The window that was active before you clicked on Mochi.
    Window,
    /// The whole monitor that window is on.
    Screen,
}

/// What Mochi saw: kept in memory until the next message is sent.
pub struct Look {
    pub title: String,
    pub text: String,
    pub truncated: bool,
    /// JPEG data URL for the vision model.
    pub image: String,
    /// Small JPEG data URL shown in the chat so you can see what Mochi sees.
    pub thumbnail: String,
}

#[derive(Clone, Serialize)]
pub struct LookInfo {
    pub title: String,
    pub thumbnail: String,
    pub text_chars: usize,
}

impl Look {
    pub fn info(&self) -> LookInfo {
        LookInfo { title: self.title.clone(), thumbnail: self.thumbnail.clone(), text_chars: self.text.chars().count() }
    }
}

/// The last foreground window that was not Mochi itself.
static LAST_TARGET: AtomicIsize = AtomicIsize::new(0);

/// Called from the pet loop so we remember what you were looking at before
/// you clicked on Mochi (which makes Mochi the foreground window).
pub fn note_foreground(own: isize) {
    if let Some(fg) = platform::foreground() {
        if fg != own && fg != 0 {
            LAST_TARGET.store(fg, Ordering::Relaxed);
        }
    }
}

/// Captures, reads and encodes. Blocking: run it off the async runtime.
pub fn look(own: isize, scope: Scope) -> Result<Look, String> {
    let shot = platform::capture(own, LAST_TARGET.load(Ordering::Relaxed), scope)?;
    let rgba = bgra_to_rgba(shot.width, shot.height, shot.bgra.clone())?;

    let mut text = platform::ocr(&shot.bgra, shot.width, shot.height).unwrap_or_default();
    let truncated = text.chars().count() > TEXT_LIMIT;
    if truncated {
        text = text.chars().take(TEXT_LIMIT).collect();
    }

    Ok(Look {
        title: shot.title,
        text,
        truncated,
        image: jpeg_data_url(&rgba, MODEL_IMAGE_MAX, 85)?,
        thumbnail: jpeg_data_url(&rgba, THUMB_MAX, 70)?,
    })
}

fn bgra_to_rgba(w: u32, h: u32, mut px: Vec<u8>) -> Result<ImageBuffer<Rgba<u8>, Vec<u8>>, String> {
    for p in px.chunks_exact_mut(4) {
        p.swap(0, 2);
        p[3] = 255;
    }
    ImageBuffer::from_raw(w, h, px).ok_or_else(|| "bad capture buffer".into())
}

fn jpeg_data_url(img: &ImageBuffer<Rgba<u8>, Vec<u8>>, max_side: u32, quality: u8) -> Result<String, String> {
    let (w, h) = img.dimensions();
    let scale = (max_side as f64 / w.max(h) as f64).min(1.0);
    let (nw, nh) = (((w as f64 * scale).round() as u32).max(1), ((h as f64 * scale).round() as u32).max(1));
    let resized = image::imageops::resize(img, nw, nh, FilterType::Triangle);
    let rgb = image::DynamicImage::ImageRgba8(resized).to_rgb8();
    let mut bytes = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(Cursor::new(&mut bytes), quality)
        .encode_image(&rgb)
        .map_err(|e| e.to_string())?;
    Ok(format!("data:image/jpeg;base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes)))
}

/// Windows OCR puts spaces between Chinese/Japanese characters; remove those.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn tidy_cjk_spaces(line: &str) -> String {
    let chars: Vec<char> = line.chars().collect();
    let mut out = String::with_capacity(line.len());
    for (i, &c) in chars.iter().enumerate() {
        if c == ' ' && i > 0 && i + 1 < chars.len() && is_cjk(chars[i - 1]) && is_cjk(chars[i + 1]) {
            continue;
        }
        out.push(c);
    }
    out
}

pub fn is_cjk(c: char) -> bool {
    matches!(c as u32,
        0x3000..=0x303F | 0x3040..=0x30FF | 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF | 0xFF00..=0xFFEF)
}

struct Shot {
    title: String,
    width: u32,
    height: u32,
    bgra: Vec<u8>,
}

/// One word Windows OCR found, with its box in screen pixels.
#[derive(Clone, Debug)]
pub struct WordBox {
    pub text: String,
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

/// The word under a point on the screen (Mochi's feet), read from a small
/// strip around it with Mochi hidden from the capture. `scale` is the DPI
/// factor. Blocking (about a tenth of a second): run it off the pet loop.
pub fn word_at(own: isize, x: f64, y: f64, scale: f64) -> Option<String> {
    let (half, above, below) = (160.0 * scale, 22.0 * scale, 34.0 * scale);
    let (left, top) = ((x - half).round() as i32, (y - above).round() as i32);
    let words = platform::words_in(own, left, top, (2.0 * half).round() as i32, (above + below).round() as i32).ok()?;
    nearest_word(&words, x, y, scale)
}

/// Picks the word box closest to the point, if one is close enough, and
/// trims the punctuation OCR keeps on it ("deadline," → "deadline").
pub fn nearest_word(words: &[WordBox], x: f64, y: f64, scale: f64) -> Option<String> {
    // Mochi stands on the word, so aim a little below the feet.
    let (px, py) = (x, y + 4.0 * scale);
    let dist = |b: &WordBox| {
        let dx = (b.left - px).max(px - b.right).max(0.0);
        let dy = (b.top - py).max(py - b.bottom).max(0.0);
        // Being beside a word is worse than being a little above it.
        dx * 1.5 + dy
    };
    words
        .iter()
        .filter_map(|b| {
            let t = b.text.trim_matches(|c: char| !c.is_ascii_alphabetic());
            let plain = t.len() >= 2 && t.len() <= 40 && t.chars().all(|c| c.is_ascii_alphabetic() || c == '-' || c == '\'');
            plain.then(|| (dist(b), t))
        })
        .filter(|(d, _)| *d <= 18.0 * scale)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, t)| t.to_string())
}

#[cfg(windows)]
mod platform {
    use std::ffi::c_void;
    use std::mem::{size_of, zeroed};
    use std::ptr::null_mut;
    use std::time::Duration;

    use windows_sys::Win32::Foundation::{HWND, RECT};
    use windows_sys::Win32::Graphics::Dwm::{DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
    use windows_sys::Win32::Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CAPTUREBLT, CreateCompatibleBitmap, CreateCompatibleDC,
        DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, GetDIBits, GetMonitorInfoW, MONITOR_DEFAULTTOPRIMARY,
        MONITORINFO, MonitorFromWindow, ReleaseDC, SRCCOPY, SelectObject,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, GetWindowTextW, IsIconic, IsWindow, IsWindowVisible, SetWindowDisplayAffinity,
        WDA_EXCLUDEFROMCAPTURE, WDA_NONE,
    };

    use super::{Scope, Shot, tidy_cjk_spaces};

    pub fn foreground() -> Option<isize> {
        let h = unsafe { GetForegroundWindow() };
        (!h.is_null()).then_some(h as isize)
    }

    fn usable(hwnd: HWND) -> bool {
        unsafe { !hwnd.is_null() && IsWindow(hwnd) != 0 && IsWindowVisible(hwnd) != 0 && IsIconic(hwnd) == 0 }
    }

    fn title(hwnd: HWND) -> String {
        let mut buf = [0u16; 256];
        let n = unsafe { GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
        String::from_utf16_lossy(&buf[..n.max(0) as usize])
    }

    fn window_rect(hwnd: HWND) -> Option<RECT> {
        let mut r: RECT = unsafe { zeroed() };
        // The visible frame, without the invisible resize borders GetWindowRect includes.
        let hr = unsafe {
            DwmGetWindowAttribute(hwnd, DWMWA_EXTENDED_FRAME_BOUNDS as u32, &mut r as *mut _ as *mut c_void, size_of::<RECT>() as u32)
        };
        (hr == 0).then_some(r)
    }

    fn monitor_rect(hwnd: HWND) -> RECT {
        unsafe {
            let mon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTOPRIMARY);
            let mut info: MONITORINFO = zeroed();
            info.cbSize = size_of::<MONITORINFO>() as u32;
            GetMonitorInfoW(mon, &mut info);
            info.rcMonitor
        }
    }

    pub fn capture(own: isize, target: isize, scope: Scope) -> Result<Shot, String> {
        let own = own as HWND;
        let target = target as HWND;
        let has_target = usable(target);

        let (rect, label) = match (scope, has_target) {
            (Scope::Window, true) => {
                let r = window_rect(target).ok_or("cannot read the window's position")?;
                let t = title(target);
                (r, if t.is_empty() { "a window".to_string() } else { t })
            }
            _ => (monitor_rect(if has_target { target } else { own }), "the whole screen".to_string()),
        };
        let (x, y) = (rect.left, rect.top);
        let (w, h) = (rect.right - rect.left, rect.bottom - rect.top);
        if w <= 0 || h <= 0 {
            return Err("nothing to capture".into());
        }

        // Hide Mochi from this one capture only; normal screenshots still include it.
        unsafe { SetWindowDisplayAffinity(own, WDA_EXCLUDEFROMCAPTURE) };
        std::thread::sleep(Duration::from_millis(80));
        let pixels = grab(x, y, w, h);
        unsafe { SetWindowDisplayAffinity(own, WDA_NONE) };

        Ok(Shot { title: label, width: w as u32, height: h as u32, bgra: pixels? })
    }

    /// Every word OCR finds in a small screen rectangle, Mochi hidden.
    pub fn words_in(own: isize, x: i32, y: i32, w: i32, h: i32) -> Result<Vec<super::WordBox>, String> {
        use windows::Graphics::Imaging::{BitmapAlphaMode, BitmapPixelFormat, SoftwareBitmap};
        use windows::Media::Ocr::OcrEngine;
        use windows::Storage::Streams::DataWriter;
        use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize};

        let own = own as HWND;
        unsafe { SetWindowDisplayAffinity(own, WDA_EXCLUDEFROMCAPTURE) };
        std::thread::sleep(Duration::from_millis(60));
        let pixels = grab(x, y, w, h);
        unsafe { SetWindowDisplayAffinity(own, WDA_NONE) };
        let pixels = pixels?;

        // OCR reads small screen text better a little bigger.
        let zoom: u32 = 2;
        let (zw, zh) = (w as u32 * zoom, h as u32 * zoom);
        let img = image::ImageBuffer::<image::Rgba<u8>, _>::from_raw(w as u32, h as u32, pixels).ok_or("bad capture")?;
        let data = image::imageops::resize(&img, zw, zh, image::imageops::FilterType::Triangle).into_raw();

        let run = || -> windows::core::Result<Vec<super::WordBox>> {
            unsafe {
                let _ = RoInitialize(RO_INIT_MULTITHREADED);
            }
            let writer = DataWriter::new()?;
            writer.WriteBytes(&data)?;
            let bitmap = SoftwareBitmap::CreateCopyWithAlphaFromBuffer(
                &writer.DetachBuffer()?,
                BitmapPixelFormat::Bgra8,
                zw as i32,
                zh as i32,
                BitmapAlphaMode::Ignore,
            )?;
            // English words: an English engine if there is one.
            let mut engine = None;
            for lang in OcrEngine::AvailableRecognizerLanguages()? {
                if lang.LanguageTag()?.to_string_lossy().starts_with("en") {
                    engine = Some(OcrEngine::TryCreateFromLanguage(&lang)?);
                    break;
                }
            }
            let engine = match engine {
                Some(e) => e,
                None => OcrEngine::TryCreateFromUserProfileLanguages()?,
            };
            let result = engine.RecognizeAsync(&bitmap)?.get()?;
            let z = zoom as f64;
            let mut out = Vec::new();
            for line in result.Lines()? {
                for word in line.Words()? {
                    let r = word.BoundingRect()?;
                    out.push(super::WordBox {
                        text: word.Text()?.to_string_lossy(),
                        left: x as f64 + r.X as f64 / z,
                        top: y as f64 + r.Y as f64 / z,
                        right: x as f64 + (r.X + r.Width) as f64 / z,
                        bottom: y as f64 + (r.Y + r.Height) as f64 / z,
                    });
                }
            }
            Ok(out)
        };
        run().map_err(|e| format!("OCR failed: {e}"))
    }

    /// Copies a screen rectangle into a top-down BGRA buffer.
    fn grab(x: i32, y: i32, w: i32, h: i32) -> Result<Vec<u8>, String> {
        unsafe {
            let screen = GetDC(null_mut());
            let mem = CreateCompatibleDC(screen);
            let bitmap = CreateCompatibleBitmap(screen, w, h);
            let old = SelectObject(mem, bitmap);
            let copied = BitBlt(mem, 0, 0, w, h, screen, x, y, SRCCOPY | CAPTUREBLT) != 0;

            let mut info: BITMAPINFO = zeroed();
            info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
            info.bmiHeader.biWidth = w;
            info.bmiHeader.biHeight = -h; // negative: rows top to bottom
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            info.bmiHeader.biCompression = BI_RGB;
            let mut buf = vec![0u8; (w * h * 4) as usize];
            let rows = GetDIBits(mem, bitmap, 0, h as u32, buf.as_mut_ptr() as *mut c_void, &mut info, DIB_RGB_COLORS);

            SelectObject(mem, old);
            DeleteObject(bitmap);
            DeleteDC(mem);
            ReleaseDC(null_mut(), screen);

            if !copied || rows == 0 {
                return Err("screen capture failed".into());
            }
            Ok(buf)
        }
    }

    /// Reads text with Windows' built-in OCR. Runs your display language's
    /// engine, plus a Chinese/Japanese/Korean engine when one is installed, and
    /// keeps the CJK result when the screen clearly contains CJK text.
    pub fn ocr(bgra: &[u8], w: u32, h: u32) -> Result<String, String> {
        use windows::Graphics::Imaging::{BitmapAlphaMode, BitmapPixelFormat, SoftwareBitmap};
        use windows::Media::Ocr::OcrEngine;
        use windows::Storage::Streams::DataWriter;
        use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize};

        let run = || -> windows::core::Result<String> {
            unsafe {
                let _ = RoInitialize(RO_INIT_MULTITHREADED);
            }
            let max = OcrEngine::MaxImageDimension()?;

            // OCR has a size limit; shrink very large captures to fit.
            let (mut data, mut w, mut h) = (bgra.to_vec(), w, h);
            if w.max(h) > max {
                let scale = max as f64 / w.max(h) as f64;
                let (nw, nh) = ((w as f64 * scale) as u32, (h as f64 * scale) as u32);
                let img = image::ImageBuffer::<image::Rgba<u8>, _>::from_raw(w, h, data).unwrap_or_default();
                data = image::imageops::resize(&img, nw, nh, image::imageops::FilterType::Triangle).into_raw();
                (w, h) = (nw, nh);
            }

            let writer = DataWriter::new()?;
            writer.WriteBytes(&data)?;
            let buffer = writer.DetachBuffer()?;
            let bitmap = SoftwareBitmap::CreateCopyWithAlphaFromBuffer(
                &buffer,
                BitmapPixelFormat::Bgra8,
                w as i32,
                h as i32,
                BitmapAlphaMode::Ignore,
            )?;

            let recognize = |engine: &OcrEngine| -> windows::core::Result<String> {
                let result = engine.RecognizeAsync(&bitmap)?.get()?;
                let mut lines = Vec::new();
                for line in result.Lines()? {
                    lines.push(tidy_cjk_spaces(&line.Text()?.to_string_lossy()));
                }
                Ok(lines.join("
"))
            };

            let default_text = recognize(&OcrEngine::TryCreateFromUserProfileLanguages()?)?;
            let mut cjk_engine = None;
            for lang in OcrEngine::AvailableRecognizerLanguages()? {
                let tag = lang.LanguageTag()?.to_string_lossy();
                if ["zh", "ja", "ko"].iter().any(|p| tag.starts_with(p)) {
                    cjk_engine = Some(OcrEngine::TryCreateFromLanguage(&lang)?);
                    break;
                }
            }
            if let Some(engine) = cjk_engine {
                let cjk_text = recognize(&engine)?;
                if cjk_text.chars().filter(|&c| super::is_cjk(c)).count() >= 20 {
                    return Ok(cjk_text);
                }
            }
            Ok(default_text)
        };
        run().map_err(|e| format!("OCR failed: {e}"))
    }
}

/// There's a way to take a picture of the screen here.
#[cfg(target_os = "linux")]
pub fn can_look() -> bool {
    platform::tool().is_some()
}

/// macOS and Linux: the system's own screenshot tool takes the picture. The
/// vision model reads it as it is; there's no separate text reading.
#[cfg(not(windows))]
mod platform {
    use super::{Scope, Shot};

    /// The other app's window is found when Mochi looks, not all the time.
    pub fn foreground() -> Option<isize> {
        None
    }

    fn shot(title: String, jpeg: &[u8]) -> Result<Shot, String> {
        let rgba = image::load_from_memory_with_format(jpeg, image::ImageFormat::Jpeg).map_err(|e| e.to_string())?.to_rgba8();
        let (width, height) = rgba.dimensions();
        let mut bgra = rgba.into_raw();
        for p in bgra.chunks_exact_mut(4) {
            p.swap(0, 2);
        }
        Ok(Shot { title, width, height, bgra })
    }

    #[cfg(target_os = "macos")]
    pub fn capture(_: isize, _: isize, scope: Scope) -> Result<Shot, String> {
        #[link(name = "CoreGraphics", kind = "framework")]
        unsafe extern "C" {
            fn CGPreflightScreenCaptureAccess() -> bool;
            fn CGRequestScreenCaptureAccess() -> bool;
        }
        // SAFETY: no arguments; the second shows macOS's own question, once.
        if unsafe { !CGPreflightScreenCaptureAccess() && !CGRequestScreenCaptureAccess() } {
            return Err("macOS needs your OK first: turn Mochi on in System Settings, Privacy & Security, Screen Recording, then restart Mochi.".into());
        }
        let front = crate::mac_windows::apps().into_iter().next();
        // screencapture only writes to a file: one only you can read, gone as soon as it's read.
        let dir = std::env::temp_dir().join(format!("mochi-look-{}", std::process::id()));
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let file = dir.join("look.jpg");
        let mut cmd = std::process::Command::new("/usr/sbin/screencapture");
        cmd.args(["-x", "-o", "-t", "jpg"]);
        let title = match (&front, scope) {
            (Some(w), Scope::Window) => {
                cmd.arg(format!("-l{}", w.id));
                w.app.clone()
            }
            _ => "The whole screen".into(),
        };
        let ran = cmd.arg(&file).status();
        let jpeg = std::fs::read(&file);
        let _ = std::fs::remove_dir_all(&dir);
        ran.map_err(|e| e.to_string())?;
        shot(title, &jpeg.map_err(|_| "Couldn't take a picture of the screen.")?)
    }

    /// The screenshot tool this desktop has: grim (Sway, Hyprland and others)
    /// or Spectacle (KDE). GNOME lets only its own tools take pictures.
    #[cfg(target_os = "linux")]
    pub fn tool() -> Option<&'static str> {
        static TOOL: std::sync::OnceLock<Option<&'static str>> = std::sync::OnceLock::new();
        *TOOL.get_or_init(|| {
            let path = std::env::var_os("PATH")?;
            let kde = std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|d| d.contains("KDE"));
            let gnome = std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|d| d.contains("GNOME"));
            let want: &[&str] = if kde { &["spectacle"] } else if gnome { &[] } else { &["grim"] };
            want.iter().copied().find(|t| std::env::split_paths(&path).any(|d| d.join(t).is_file()))
        })
    }

    #[cfg(target_os = "linux")]
    pub fn capture(_: isize, _: isize, scope: Scope) -> Result<Shot, String> {
        use std::process::Command;
        let failed = |_| "Couldn't take a picture of the screen.".to_string();
        match tool().ok_or("Mochi can't see the screen on this desktop.")? {
            // grim can only take whole screens, straight to us.
            "grim" => {
                let out = Command::new("grim").args(["-t", "jpeg", "-"]).output().map_err(|e| e.to_string())?;
                shot("The whole screen".into(), &out.stdout)
            }
            _ => {
                let dir = std::env::temp_dir().join(format!("mochi-look-{}", std::process::id()));
                std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
                let file = dir.join("look.jpg");
                let what = if scope == Scope::Window { "-a" } else { "-f" };
                let ran = Command::new("spectacle").args(["-b", "-n", what, "-o"]).arg(&file).status();
                let jpeg = std::fs::read(&file);
                let _ = std::fs::remove_dir_all(&dir);
                ran.map_err(|e| e.to_string())?;
                shot(if scope == Scope::Window { "The window in front" } else { "The whole screen" }.into(), &jpeg.map_err(failed)?)
            }
        }
    }

    pub fn ocr(_: &[u8], _: u32, _: u32) -> Result<String, String> {
        Ok(String::new())
    }
    pub fn words_in(_: isize, _: i32, _: i32, _: i32, _: i32) -> Result<Vec<super::WordBox>, String> {
        Err("only on Windows".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removes_spaces_between_cjk_only() {
        assert_eq!(tidy_cjk_spaces("你 好 世 界"), "你好世界");
        assert_eq!(tidy_cjk_spaces("hello world"), "hello world");
        assert_eq!(tidy_cjk_spaces("用 Rust 写"), "用 Rust 写");
    }

    fn b(text: &str, left: f64, top: f64, right: f64) -> WordBox {
        WordBox { text: text.into(), left, top, right, bottom: top + 14.0 }
    }

    #[test]
    fn picks_the_word_under_the_feet() {
        let words = [b("the", 60.0, 104.0, 82.0), b("deadline,", 88.0, 104.0, 150.0), b("is", 156.0, 104.0, 168.0), b("above", 90.0, 80.0, 130.0)];
        assert_eq!(nearest_word(&words, 120.0, 100.0, 1.0).as_deref(), Some("deadline"));
        // Nothing near: no word.
        assert_eq!(nearest_word(&words, 400.0, 100.0, 1.0), None);
        // Numbers and stray marks are not words.
        assert_eq!(nearest_word(&[b("2024", 100.0, 104.0, 140.0), b("—", 100.0, 104.0, 140.0)], 120.0, 100.0, 1.0), None);
        assert_eq!(nearest_word(&[b("(don't)", 100.0, 104.0, 140.0)], 120.0, 100.0, 1.0).as_deref(), Some("don't"));
    }

    /// Reads the word under a screen point and prints how long it took. Run with:
    /// cargo test -- --ignored live_word --nocapture  (MOCHI_AT="x,y" picks the point)
    #[test]
    #[ignore]
    fn live_word() {
        let at = std::env::var("MOCHI_AT").unwrap_or_else(|_| "400,300".into());
        let (x, y) = at.split_once(',').map(|(a, b)| (a.trim().parse().unwrap(), b.trim().parse().unwrap())).unwrap();
        for _ in 0..3 {
            let t = std::time::Instant::now();
            let w = word_at(0, x, y, 1.0);
            println!("{w:?} in {} ms", t.elapsed().as_millis());
        }
        let all = platform::words_in(0, x as i32 - 160, y as i32 - 22, 320, 56).unwrap_or_default();
        println!("all words in the strip: {:?}", all.iter().map(|b| b.text.as_str()).collect::<Vec<_>>());
    }

    /// Captures the real screen and runs OCR. Run with:
    /// cargo test -- --ignored live_capture --nocapture
    #[test]
    #[ignore]
    fn live_capture() {
        let look = look(0, Scope::Screen).expect("capture");
        println!("title: {}", look.title);
        println!("image: {} bytes, thumb: {} bytes", look.image.len(), look.thumbnail.len());
        println!("text ({} chars):\n{}", look.text.chars().count(), look.text.chars().take(600).collect::<String>());
        assert!(!look.text.is_empty(), "OCR found no text on screen");
    }
}
