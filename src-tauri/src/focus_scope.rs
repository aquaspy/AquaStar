//! Foreground gate for global shortcuts. macOS does not use this.

use std::sync::Mutex;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Platform {
    Macos,
    Windows,
    X11,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Foreground {
    Unknown,
    Pid(u32),
}

static FOREGROUND: Mutex<Foreground> = Mutex::new(Foreground::Unknown);

pub(crate) fn hotkeys_active(platform: Platform, wayland: bool, foreground_matches: bool) -> bool {
    match platform {
        Platform::Macos => true,
        Platform::Windows | Platform::X11 if wayland => false,
        Platform::Windows | Platform::X11 => foreground_matches,
    }
}

pub(crate) fn foreground_matches(own: u32, players: &[u32]) -> bool {
    match *FOREGROUND.lock().unwrap_or_else(|error| error.into_inner()) {
        Foreground::Unknown => true,
        Foreground::Pid(pid) => pid == own || players.contains(&pid),
    }
}

fn publish(pid: u32) {
    let mut slot = FOREGROUND.lock().unwrap_or_else(|error| error.into_inner());
    if *slot == Foreground::Pid(pid) {
        return;
    }
    *slot = Foreground::Pid(pid);
    drop(slot);
    if let Some(app) = APP.get() {
        crate::register_saved_shortcuts(app);
    }
}

static APP: std::sync::OnceLock<tauri::AppHandle> = std::sync::OnceLock::new();

#[cfg(target_os = "macos")]
pub(crate) fn start(_app: tauri::AppHandle) {}

#[cfg(windows)]
pub(crate) fn start(app: tauri::AppHandle) {
    let _ = APP.set(app);
    std::thread::spawn(|| {
        if let Some(pid) = foreground_pid() {
            publish(pid);
        }
        unsafe {
            let hook = SetWinEventHook(
                EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_FOREGROUND,
                0,
                Some(on_foreground),
                0,
                0,
                WINEVENT_OUTOFCONTEXT,
            );
            let mut message = Message::default();
            while GetMessageW(&mut message, 0, 0, 0) > 0 {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
            if hook != 0 {
                UnhookWinEvent(hook);
            }
        }
    });
}

#[cfg(windows)]
const EVENT_SYSTEM_FOREGROUND: u32 = 0x0003;
#[cfg(windows)]
const WINEVENT_OUTOFCONTEXT: u32 = 0;

#[cfg(windows)]
#[repr(C)]
struct Message {
    hwnd: isize,
    message: u32,
    _pad: u32,
    wparam: usize,
    lparam: isize,
    time: u32,
    _pad2: u32,
    x: i32,
    y: i32,
}

#[cfg(windows)]
impl Default for Message {
    fn default() -> Self {
        Self {
            hwnd: 0,
            message: 0,
            _pad: 0,
            wparam: 0,
            lparam: 0,
            time: 0,
            _pad2: 0,
            x: 0,
            y: 0,
        }
    }
}

#[cfg(windows)]
fn foreground_pid() -> Option<u32> {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd == 0 {
            return None;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, &mut pid);
        (pid != 0).then_some(pid)
    }
}

#[cfg(windows)]
extern "system" fn on_foreground(
    _hook: isize,
    _event: u32,
    hwnd: isize,
    _object: i32,
    _child: i32,
    _thread: u32,
    _time: u32,
) {
    if hwnd == 0 {
        return;
    }
    let mut pid = 0u32;
    unsafe {
        GetWindowThreadProcessId(hwnd, &mut pid);
    }
    if pid != 0 {
        publish(pid);
    }
}

#[cfg(windows)]
#[link(name = "user32")]
extern "system" {
    fn SetWinEventHook(
        min: u32,
        max: u32,
        module: isize,
        callback: Option<
            extern "system" fn(isize, u32, isize, i32, i32, u32, u32),
        >,
        process: u32,
        thread: u32,
        flags: u32,
    ) -> isize;
    fn UnhookWinEvent(hook: isize) -> i32;
    fn GetMessageW(message: *mut Message, hwnd: isize, min: u32, max: u32) -> i32;
    fn TranslateMessage(message: *const Message) -> i32;
    fn DispatchMessageW(message: *const Message) -> isize;
    fn GetForegroundWindow() -> isize;
    fn GetWindowThreadProcessId(hwnd: isize, pid: *mut u32) -> u32;
}

#[cfg(target_os = "linux")]
pub(crate) fn start(app: tauri::AppHandle) {
    if crate::capture::is_wayland() {
        return;
    }
    let _ = APP.set(app);
    std::thread::spawn(|| loop {
        match x11rb::connect(None) {
            Ok((connection, screen)) => {
                if watch_active_window(&connection, screen).is_err() {
                    poll_active_window(&connection, screen);
                }
            }
            Err(error) => {
                eprintln!("aquastar-neo: X11 focus watch unavailable ({error})");
                std::thread::sleep(std::time::Duration::from_millis(500));
            }
        }
    });
}

#[cfg(target_os = "linux")]
fn watch_active_window(
    connection: &x11rb::rust_connection::RustConnection,
    screen: usize,
) -> Result<(), String> {
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{ChangeWindowAttributesAux, ConnectionExt, EventMask};
    let root = connection.setup().roots.get(screen).ok_or("no screen")?.root;
    let active = atom(connection, b"_NET_ACTIVE_WINDOW")?;
    let pid_atom = atom(connection, b"_NET_WM_PID")?;
    connection
        .change_window_attributes(
            root,
            &ChangeWindowAttributesAux::new().event_mask(EventMask::PROPERTY_CHANGE),
        )
        .map_err(|error| error.to_string())?
        .check()
        .map_err(|error| error.to_string())?;
    connection.flush().map_err(|error| error.to_string())?;
    if let Some(pid) = active_pid(connection, root, active, pid_atom) {
        publish(pid);
    }
    loop {
        let event = connection.wait_for_event().map_err(|error| error.to_string())?;
        if let x11rb::protocol::Event::PropertyNotify(notify) = event {
            if notify.window == root && notify.atom == active {
                if let Some(pid) = active_pid(connection, root, active, pid_atom) {
                    publish(pid);
                }
            }
        }
    }
}

#[cfg(target_os = "linux")]
fn poll_active_window(connection: &x11rb::rust_connection::RustConnection, screen: usize) {
    use x11rb::connection::Connection;
    let Some(root) = connection.setup().roots.get(screen).map(|screen| screen.root) else {
        return;
    };
    let Ok(active) = atom(connection, b"_NET_ACTIVE_WINDOW") else {
        return;
    };
    let Ok(pid_atom) = atom(connection, b"_NET_WM_PID") else {
        return;
    };
    loop {
        if let Some(pid) = active_pid(connection, root, active, pid_atom) {
            publish(pid);
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
}

#[cfg(target_os = "linux")]
fn atom(connection: &x11rb::rust_connection::RustConnection, name: &[u8]) -> Result<u32, String> {
    use x11rb::protocol::xproto::ConnectionExt;
    connection
        .intern_atom(false, name)
        .map_err(|error| error.to_string())?
        .reply()
        .map(|reply| reply.atom)
        .map_err(|error| error.to_string())
}

#[cfg(target_os = "linux")]
fn active_pid(
    connection: &x11rb::rust_connection::RustConnection,
    root: u32,
    active: u32,
    pid_atom: u32,
) -> Option<u32> {
    use x11rb::protocol::xproto::AtomEnum;
    let window = cardinal(connection, root, active, AtomEnum::WINDOW)?;
    cardinal(connection, window, pid_atom, AtomEnum::CARDINAL)
}

#[cfg(target_os = "linux")]
fn cardinal(
    connection: &x11rb::rust_connection::RustConnection,
    window: u32,
    property: u32,
    kind: x11rb::protocol::xproto::AtomEnum,
) -> Option<u32> {
    use x11rb::protocol::xproto::ConnectionExt;
    let reply = connection
        .get_property(false, window, property, kind, 0, 1)
        .ok()?
        .reply()
        .ok()?;
    let value = reply.value32()?.next();
    value
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hotkeys_follow_focus_only_on_windows_and_x11() {
        assert!(hotkeys_active(Platform::Macos, false, false));
        assert!(hotkeys_active(Platform::Macos, true, false));
        assert!(!hotkeys_active(Platform::Windows, true, true));
        assert!(!hotkeys_active(Platform::X11, true, true));
        assert!(hotkeys_active(Platform::Windows, false, true));
        assert!(!hotkeys_active(Platform::Windows, false, false));
        assert!(hotkeys_active(Platform::X11, false, true));
        assert!(!hotkeys_active(Platform::X11, false, false));
    }

    #[test]
    fn an_unknown_foreground_keeps_hotkeys_registered() {
        assert!(foreground_matches(1, &[2]));
    }
}
