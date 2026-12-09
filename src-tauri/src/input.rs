//! Global mouse state that the webview cannot see once the cursor leaves the window.

#[cfg(windows)]
pub fn left_button_down() -> bool {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
    // The high bit is set while the button is held.
    unsafe { (GetAsyncKeyState(VK_LBUTTON as i32) as u16 & 0x8000) != 0 }
}

/// Elsewhere the drag ends on the webview's pointer-up event instead.
#[cfg(not(windows))]
pub fn left_button_down() -> bool {
    true
}
