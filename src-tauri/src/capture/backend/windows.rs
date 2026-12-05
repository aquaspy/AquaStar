use super::Frames;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use windows_capture::{
    capture::{Context, GraphicsCaptureApiHandler},
    frame::Frame,
    graphics_capture_api::{GraphicsCaptureApi, InternalCaptureControl},
    settings::{
        ColorFormat, CursorCaptureSettings, DirtyRegionSettings, DrawBorderSettings,
        MinimumUpdateIntervalSettings, SecondaryWindowSettings, Settings,
    },
    window::Window,
};
type Flags = (
    Arc<Mutex<Option<super::SharedFrame>>>,
    Arc<Mutex<Option<String>>>,
    Arc<AtomicBool>,
    bool,
);
fn software_gate(api_limits_interval: bool) -> bool {
    !api_limits_interval
}
struct Handler {
    flags: Flags,
    last_frame: std::time::Instant,
}
impl GraphicsCaptureApiHandler for Handler {
    type Flags = Flags;
    type Error = Box<dyn std::error::Error + Send + Sync>;
    fn new(context: Context<Flags>) -> Result<Self, Self::Error> {
        Ok(Self {
            flags: context.flags,
            last_frame: std::time::Instant::now() - std::time::Duration::from_secs(1),
        })
    }
    fn on_frame_arrived(
        &mut self,
        frame: &mut Frame,
        control: InternalCaptureControl,
    ) -> Result<(), Self::Error> {
        if self.flags.2.load(Ordering::SeqCst) {
            control.stop();
            return Ok(());
        }
        if self.flags.3 && self.last_frame.elapsed() < std::time::Duration::from_millis(33) {
            return Ok(());
        }
        self.last_frame = std::time::Instant::now();
        let mut buffer = frame.buffer_without_title_bar()?;
        let width = buffer.width();
        let height = buffer.height();
        if width as u64 * height as u64 > 16_777_216 {
            return Err("The game window is too large to capture.".into());
        }
        let tight = width as usize * 4;
        let pitch = buffer.row_pitch() as usize;
        let raw = buffer.as_raw_buffer();
        let rows = height as usize;
        if pitch < tight || raw.len() < pitch.saturating_mul(rows) {
            return Err("The game frame is not a packed image.".into());
        }
        let mut bytes = {
            let mut slot = self.flags.0.lock().unwrap();
            match slot.take() {
                Some(frame) => std::sync::Arc::try_unwrap(frame)
                    .ok()
                    .map(|image| image.into_raw())
                    .unwrap_or_default(),
                None => Vec::new(),
            }
        };
        bytes.clear();
        bytes.reserve(tight * rows);
        if pitch == tight {
            bytes.extend_from_slice(&raw[..tight * rows]);
        } else {
            for y in 0..rows {
                let start = y * pitch;
                bytes.extend_from_slice(&raw[start..start + tight]);
            }
        }
        let image = xcap::image::RgbaImage::from_raw(width, height, bytes)
            .ok_or("The game frame is not a packed image.")?;
        *self.flags.0.lock().unwrap() = Some(std::sync::Arc::new(image));
        Ok(())
    }
    fn on_closed(&mut self) -> Result<(), Self::Error> {
        *self.flags.1.lock().unwrap() = Some("The game window has closed.".into());
        Ok(())
    }
}
pub fn start(id: u32) -> Result<Frames, String> {
    let frames = Frames::new();
    let api_limits_interval =
        GraphicsCaptureApi::is_minimum_update_interval_supported().unwrap_or(false);
    let flags = (
        frames.latest.clone(),
        frames.error.clone(),
        frames.stop.clone(),
        software_gate(api_limits_interval),
    );
    let cursor = if GraphicsCaptureApi::is_cursor_settings_supported().unwrap_or(false) {
        CursorCaptureSettings::WithoutCursor
    } else {
        CursorCaptureSettings::Default
    };
    let interval = if api_limits_interval {
        MinimumUpdateIntervalSettings::Custom(std::time::Duration::from_millis(33))
    } else {
        MinimumUpdateIntervalSettings::Default
    };
    let settings = Settings::new(
        Window::from_raw_hwnd(id as usize as *mut _),
        cursor,
        DrawBorderSettings::Default,
        SecondaryWindowSettings::Default,
        interval,
        DirtyRegionSettings::Default,
        ColorFormat::Rgba8,
        flags,
    );
    let control = Handler::start_free_threaded(settings).map_err(|e| e.to_string())?;
    let flag = frames.stop.clone();
    let error = frames.error.clone();
    std::thread::spawn(move || {
        while !flag.load(Ordering::SeqCst) {
            if control.is_finished() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        if let Err(e) = control.stop() {
            *error.lock().unwrap() = Some(e.to_string());
        }
    });
    Ok(frames)
}
#[cfg(test)]
mod tests {
    #[test]
    fn the_software_gate_is_off_when_the_api_limits_the_interval() {
        assert!(!super::software_gate(true));
        assert!(super::software_gate(false));
    }
}
