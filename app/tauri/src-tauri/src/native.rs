//! OS integrations that the Electron app reached through koffi / child processes.

/// Send Ctrl+V (Cmd+V on macOS) to the focused window.
#[cfg(windows)]
pub fn paste() -> Result<(), String> {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP,
        VIRTUAL_KEY, VK_CONTROL, VK_V,
    };
    let key = |vk: VIRTUAL_KEY, up: bool| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) },
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };
    let inputs = [key(VK_CONTROL, false), key(VK_V, false), key(VK_V, true), key(VK_CONTROL, true)];
    let sent = unsafe { SendInput(&inputs, std::mem::size_of::<INPUT>() as i32) };
    if sent as usize == inputs.len() {
        Ok(())
    } else {
        Err(format!("SendInput sent {sent}/{} key events", inputs.len()))
    }
}

#[cfg(target_os = "macos")]
pub fn paste() -> Result<(), String> {
    run(
        "osascript",
        &["-e", r#"tell application "System Events" to keystroke "v" using command down"#],
    )
}

#[cfg(all(unix, not(target_os = "macos")))]
pub fn paste() -> Result<(), String> {
    run("xdotool", &["key", "ctrl+v"])
}

#[cfg(not(windows))]
fn run(cmd: &str, args: &[&str]) -> Result<(), String> {
    let status = std::process::Command::new(cmd)
        .args(args)
        .status()
        .map_err(|e| e.to_string())?;
    status
        .success()
        .then_some(())
        .ok_or_else(|| format!("{cmd} exited with {status}"))
}

pub fn fullscreen_detection_supported() -> bool {
    cfg!(windows)
}

/// True when a fullscreen app (game, presentation, fullscreen video) is in front,
/// using the same API Focus Assist relies on.
#[cfg(windows)]
pub fn is_fullscreen_app_running() -> bool {
    use windows::Win32::UI::Shell::{
        SHQueryUserNotificationState, QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN,
    };
    match unsafe { SHQueryUserNotificationState() } {
        Ok(state) => {
            state == QUNS_BUSY
                || state == QUNS_RUNNING_D3D_FULL_SCREEN
                || state == QUNS_PRESENTATION_MODE
        }
        Err(_) => false,
    }
}

#[cfg(not(windows))]
pub fn is_fullscreen_app_running() -> bool {
    false
}
