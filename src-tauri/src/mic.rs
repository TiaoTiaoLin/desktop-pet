//! What Windows knows about the microphones, so "Hi Mochi" can stay out of
//! the way: which other apps are recording right now (calls, recordings,
//! voice typing), and whether the default one is a Bluetooth headset.

/// Other apps recording from any microphone right now, by a readable name.
///
/// Asks the Windows audio engine itself: every app capturing sound has an
/// audio session on a microphone, and it's "active" while it's recording.
/// (Windows' privacy list in the registry isn't kept up to date on newer
/// builds, so it can't be trusted for this.) Mochi's own sessions are left out.
#[cfg(windows)]
pub fn others_using_mic() -> Vec<String> {
    use windows::Win32::Media::Audio::{
        AudioSessionStateActive, DEVICE_STATE_ACTIVE, IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator,
        MMDeviceEnumerator, eCapture,
    };
    use windows::Win32::System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx};
    use windows::core::Interface;

    let own = std::process::id();
    let mut using = Vec::new();
    // SAFETY: plain COM calls on objects we created.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let Ok(devices) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) else { return using };
        let Ok(mics) = devices.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE) else { return using };
        for i in 0..mics.GetCount().unwrap_or(0) {
            let Ok(mic) = mics.Item(i) else { continue };
            let Ok(manager) = mic.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else { continue };
            let Ok(sessions) = manager.GetSessionEnumerator() else { continue };
            for j in 0..sessions.GetCount().unwrap_or(0) {
                let Ok(session) = sessions.GetSession(j) else { continue };
                if session.GetState().ok() != Some(AudioSessionStateActive) {
                    continue;
                }
                let Ok(session) = session.cast::<IAudioSessionControl2>() else { continue };
                let pid = session.GetProcessId().unwrap_or(0);
                if pid != 0 && pid != own {
                    using.push(process_name(pid).unwrap_or_else(|| "Another app".into()));
                }
            }
        }
    }
    using.sort();
    using.dedup();
    using
}

#[cfg(not(windows))]
pub fn others_using_mic() -> Vec<String> {
    Vec::new()
}

/// "C:\Program Files\Google\Chrome\Application\chrome.exe" → "Chrome".
#[cfg(windows)]
fn process_name(pid: u32) -> Option<String> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW};
    // SAFETY: the handle is closed below; the buffer and its length match.
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return None;
        }
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut len) != 0;
        CloseHandle(handle);
        ok.then(|| readable(&String::from_utf16_lossy(&buf[..len as usize])))
    }
}

/// An app's path → a short name: its file name without ".exe", capitalised.
#[cfg_attr(not(windows), allow(dead_code))]
fn readable(path: &str) -> String {
    let file = path.rsplit(['\\', '/']).next().unwrap_or(path);
    let stem = file.strip_suffix(".exe").or_else(|| file.strip_suffix(".EXE")).unwrap_or(file);
    let mut chars = stem.chars();
    chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

/// The default microphone's name, if it's a Bluetooth headset. Keeping a
/// Bluetooth mic open switches the headset to its hands-free mode, where all
/// sound drops to phone-call quality.
pub fn bluetooth_mic() -> Option<String> {
    default_mic().filter(|(name, source)| is_bluetooth(source, name)).map(|(name, _)| name)
}

/// The default microphone's name, and where Windows says it comes from.
#[cfg(windows)]
fn default_mic() -> Option<(String, String)> {
    use windows::Win32::Devices::FunctionDiscovery::{PKEY_Device_EnumeratorName, PKEY_Device_FriendlyName};
    use windows::Win32::Foundation::PROPERTYKEY;
    use windows::Win32::Media::Audio::{IMMDeviceEnumerator, MMDeviceEnumerator, eCapture, eConsole};
    use windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc;
    use windows::Win32::System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, STGM_READ};
    use windows::core::GUID;

    // The endpoint's device instance path, e.g. "{1}.BTHHFENUM\…" for a Bluetooth headset.
    const PKEY_ENDPOINT_DEVICE_PATH: PROPERTYKEY =
        PROPERTYKEY { fmtid: GUID::from_u128(0xb3f8fa53_0004_438e_9003_51a46e139bfc), pid: 2 };

    // SAFETY: plain COM calls; each string is freed after it's copied.
    unsafe {
        // Already set up on this thread (or in another mode) is fine too.
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        let device = devices.GetDefaultAudioEndpoint(eCapture, eConsole).ok()?;
        let props = device.OpenPropertyStore(STGM_READ).ok()?;
        let text = |key: &PROPERTYKEY| -> String {
            let Ok(value) = props.GetValue(key) else { return String::new() };
            let Ok(s) = PropVariantToStringAlloc(&value) else { return String::new() };
            let out = s.to_string().unwrap_or_default();
            CoTaskMemFree(Some(s.0 as *const _));
            out
        };
        let name = text(&PKEY_Device_FriendlyName);
        let source = format!("{} {}", text(&PKEY_Device_EnumeratorName), text(&PKEY_ENDPOINT_DEVICE_PATH)).to_uppercase();
        Some((name, source))
    }
}

#[cfg(not(windows))]
fn default_mic() -> Option<(String, String)> {
    None
}

/// Bluetooth audio shows up under the BTHENUM / BTHHFENUM device enumerators;
/// failing that, Windows names hands-free endpoints "… Hands-Free …".
fn is_bluetooth(source: &str, name: &str) -> bool {
    source.contains("BTHENUM") || source.contains("BTHHFENUM") || source.contains("BTHLEDEVICE") || name.contains("Hands-Free")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_names_are_readable() {
        assert_eq!(readable(r"C:\Program Files\Google\Chrome\Application\chrome.exe"), "Chrome");
        assert_eq!(readable(r"C:\Users\me\AppData\Roaming\Zoom\bin\Zoom.EXE"), "Zoom");
        assert_eq!(readable("Discord.exe"), "Discord");
    }

    #[test]
    fn bluetooth_is_told_apart() {
        assert!(is_bluetooth("BTHHFENUM {1}.BTHHFENUM\\{0000111E}", "Headset (WH-1000XM4)"));
        assert!(is_bluetooth("", "Headset Microphone (Buds Hands-Free AG Audio)"));
        assert!(!is_bluetooth("USB {1}.USB\\VID_046D", "Microphone (USB Audio)"));
    }

    /// Prints what this computer reports. cargo test mic_report -- --ignored --nocapture
    #[test]
    #[ignore]
    fn mic_report() {
        println!("others using the mic: {:?}", others_using_mic());
        println!("default mic: {:?}", default_mic());
        println!("bluetooth default mic: {:?}", bluetooth_mic());
    }
}
