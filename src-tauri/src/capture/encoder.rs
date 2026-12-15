use std::{
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};
use tauri::Manager;

pub fn binary(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    #[cfg(debug_assertions)]
    if let Some(path) = std::env::var_os("AQUASTAR_CAPTURE_FFMPEG") {
        return verify(PathBuf::from(path));
    }
    let name = format!(
        "ffmpeg-{}-{}{}",
        std::env::consts::OS,
        std::env::consts::ARCH,
        std::env::consts::EXE_SUFFIX
    );
    let mut candidates = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            candidates.push(parent.join("media").join(&name));
        }
    }
    if let Ok(resources) = app.path().resource_dir() {
        candidates.push(resources.join("media").join(&name));
    }
    #[cfg(debug_assertions)]
    candidates.push(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("media")
            .join(&name),
    );
    let path = candidates.into_iter().find(|p| p.is_file()).ok_or("The bundled recording component is missing. Reinstall AquaStar NEO or prepare the local media build.".to_string())?;
    verify(path)
}
fn verify(path: PathBuf) -> Result<PathBuf, String> {
    use std::{collections::HashMap, sync::OnceLock};
    static VERIFIED: OnceLock<Mutex<HashMap<PathBuf, (u64, std::time::SystemTime)>>> =
        OnceLock::new();
    let metadata = std::fs::metadata(&path).map_err(|e| e.to_string())?;
    let fingerprint = (
        metadata.len(),
        metadata.modified().map_err(|e| e.to_string())?,
    );
    let cache = VERIFIED.get_or_init(|| Mutex::new(HashMap::new()));
    if cache.lock().unwrap().get(&path) == Some(&fingerprint) {
        return Ok(path);
    }

    let output = command(&path)
        .args(["-hide_banner", "-encoders"])
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() || !String::from_utf8_lossy(&output.stdout).contains("libopenh264")
    {
        return Err(
            "The recording component does not contain the required OpenH264 encoder.".into(),
        );
    }
    cache.lock().unwrap().insert(path.clone(), fingerprint);
    Ok(path)
}
fn command(path: &Path) -> Command {
    let mut command = Command::new(path);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    command
}
pub struct FrameSize {
    pub raw: (u32, u32),
    pub encoded: (u32, u32),
}
pub fn frame_size(width: u32, height: u32) -> Result<FrameSize, String> {
    if width < 2 || height < 2 || width > 16384 || height > 16384 {
        return Err("Unsupported game window dimensions.".into());
    }
    let raw = (width & !1, height & !1);
    let scale = (1920.0 / raw.0 as f64)
        .min(1080.0 / raw.1 as f64)
        .min(1.0);
    let encoded = if scale >= 1.0 {
        raw
    } else {
        (
            ((raw.0 as f64 * scale) as u32 & !1).max(2),
            ((raw.1 as f64 * scale) as u32 & !1).max(2),
        )
    };
    Ok(FrameSize { raw, encoded })
}
pub fn dimensions(width: u32, height: u32) -> Result<(u32, u32), String> {
    Ok(frame_size(width, height)?.encoded)
}
fn fit(image: &xcap::image::RgbaImage, target: (u32, u32)) -> Result<Vec<u8>, String> {
    let (width, height) = image.dimensions();
    if width < 2 || height < 2 || target.0 < 2 || target.1 < 2 {
        return Err("Unsupported game window dimensions.".into());
    }
    let even_w = (width & !1) as usize;
    let even_h = (height & !1) as usize;
    let dst_w = target.0 as usize;
    let dst_h = target.1 as usize;
    let src = image.as_raw();
    let stride = width as usize * 4;
    if even_w == dst_w && even_h == dst_h {
        let mut out = Vec::with_capacity(dst_w * dst_h * 4);
        for y in 0..dst_h {
            let from = y * stride;
            out.extend_from_slice(&src[from..from + dst_w * 4]);
        }
        return Ok(out);
    }
    let mut out = vec![0u8; dst_w * dst_h * 4];
    let copy_w = even_w.min(dst_w);
    let copy_h = even_h.min(dst_h);
    let src_x = even_w.saturating_sub(dst_w) / 2;
    let src_y = even_h.saturating_sub(dst_h) / 2;
    let dst_x = dst_w.saturating_sub(even_w) / 2;
    let dst_y = dst_h.saturating_sub(even_h) / 2;
    for row in 0..copy_h {
        let from = (src_y + row) * stride + src_x * 4;
        let to = ((dst_y + row) * dst_w + dst_x) * 4;
        out[to..to + copy_w * 4].copy_from_slice(&src[from..from + copy_w * 4]);
    }
    Ok(out)
}
struct Process {
    child: Arc<Mutex<Child>>,
    input: Option<ChildStdin>,
    tail: Arc<Mutex<String>>,
    done: Arc<AtomicBool>,
    writing: Arc<AtomicBool>,
    progress: Arc<Mutex<Instant>>,
}
impl Process {
    fn spawn(mut command: Command) -> Result<Self, String> {
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| e.to_string())?;
        let input = child.stdin.take();
        let mut stderr = child.stderr.take().unwrap();
        let tail = Arc::new(Mutex::new(String::new()));
        let errors = tail.clone();
        std::thread::spawn(move || {
            let mut buffer = [0; 2048];
            while let Ok(count) = stderr.read(&mut buffer) {
                if count == 0 {
                    break;
                }
                let mut text = errors.lock().unwrap();
                text.push_str(&String::from_utf8_lossy(&buffer[..count]));
                if text.len() > 16384 {
                    let cut = text
                        .char_indices()
                        .find(|(i, _)| *i >= text.len() - 8192)
                        .map(|(i, _)| i)
                        .unwrap_or(0);
                    text.drain(..cut);
                }
            }
        });
        let child = Arc::new(Mutex::new(child));
        let done = Arc::new(AtomicBool::new(false));
        let writing = Arc::new(AtomicBool::new(false));
        let progress = Arc::new(Mutex::new(Instant::now()));
        let watcher = (
            child.clone(),
            done.clone(),
            writing.clone(),
            progress.clone(),
        );
        std::thread::spawn(move || {
            while !watcher.1.load(Ordering::SeqCst) {
                if watcher.2.load(Ordering::SeqCst)
                    && watcher.3.lock().unwrap().elapsed() > Duration::from_secs(10)
                {
                    let mut child = watcher.0.lock().unwrap();
                    let _ = child.kill();
                    let _ = child.wait();
                    watcher.1.store(true, Ordering::SeqCst);
                    break;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
        });
        Ok(Self {
            child,
            input,
            tail,
            done,
            writing,
            progress,
        })
    }
    fn write(&mut self, data: &[u8]) -> Result<(), String> {
        *self.progress.lock().unwrap() = Instant::now();
        self.writing.store(true, Ordering::SeqCst);
        let result = self
            .input
            .as_mut()
            .ok_or("Encoder already stopped")?
            .write_all(data)
            .map_err(|e| format!("Cannot write capture data: {e}"));
        self.writing.store(false, Ordering::SeqCst);
        result
    }

    fn finish(&mut self) -> Result<(), String> {
        self.finish_within(Duration::from_secs(10))
    }
    fn finish_within(&mut self, limit: Duration) -> Result<(), String> {
        self.input.take();
        let deadline = Instant::now() + limit;
        loop {
            let status = self
                .child
                .lock()
                .unwrap()
                .try_wait()
                .map_err(|e| e.to_string())?;
            if let Some(status) = status {
                self.done.store(true, Ordering::SeqCst);
                return if status.success() {
                    Ok(())
                } else {
                    Err(format!(
                        "Recording encoder failed: {}",
                        self.tail.lock().unwrap()
                    ))
                };
            }
            if Instant::now() > deadline {
                self.kill();
                return Err(
                    "Recording finalization timed out. The temporary recording was kept.".into(),
                );
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    fn kill(&self) {
        let mut child = self.child.lock().unwrap();
        let _ = child.kill();
        let _ = child.wait();
        self.done.store(true, Ordering::SeqCst);
    }
}
impl Drop for Process {
    fn drop(&mut self) {
        if !self.done.load(Ordering::SeqCst) {
            self.kill();
        }
    }
}
pub struct Video {
    process: Process,
    raw: (u32, u32),
}
impl Video {
    pub fn new(binary: &Path, path: &Path, captured: (u32, u32), fps: u32) -> Result<Self, String> {
        let sized = frame_size(captured.0, captured.1)?;
        let mut cmd = command(binary);
        let gop = (fps * 2).to_string();
        let rate = fps.to_string();
        let dimensions = format!("{}x{}", sized.raw.0, sized.raw.1);
        let bitrate = ((sized.encoded.0 as u64 * sized.encoded.1 as u64 * 4)
            .clamp(1_000_000, 8_000_000))
            .to_string();
        let scale = format!("scale={}:{}", sized.encoded.0, sized.encoded.1);
        let mut args = vec![
            "-hide_banner",
            "-loglevel",
            "error",
            "-nostats",
            "-n",
            "-f",
            "rawvideo",
            "-pixel_format",
            "rgba",
            "-video_size",
            &dimensions,
            "-framerate",
            &rate,
            "-i",
            "pipe:0",
        ];
        if sized.raw != sized.encoded {
            args.extend(["-vf", &scale]);
        }
        args.extend([
            "-an",
            "-c:v",
            "libopenh264",
            "-threads",
            "2",
            "-g",
            &gop,
            "-b:v",
            &bitrate,
            "-pix_fmt",
            "yuv420p",
            "-movflags",
            "+frag_keyframe+empty_moov",
        ]);
        cmd.args(&args).arg(path);
        Ok(Self {
            process: Process::spawn(cmd)?,
            raw: sized.raw,
        })
    }
    pub fn write(&mut self, image: &xcap::image::RgbaImage) -> Result<(), String> {
        self.write_repeated(image, 1)
    }
    pub fn write_repeated(
        &mut self,
        image: &xcap::image::RgbaImage,
        count: u64,
    ) -> Result<(), String> {
        if image.dimensions() == self.raw {
            for _ in 0..count {
                self.process.write(image.as_raw())?;
            }
            return Ok(());
        }
        let frame = fit(image, self.raw)?;
        for _ in 0..count {
            self.process.write(&frame)?;
        }
        Ok(())
    }
    pub fn finish(&mut self) -> Result<(), String> {
        self.process.finish()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn output_is_even_bounded_and_never_upscaled() {
        assert_eq!(dimensions(715, 455).unwrap(), (714, 454));
        assert_eq!(dimensions(3840, 2160).unwrap(), (1920, 1080));
        assert_eq!(dimensions(1280, 720).unwrap(), (1280, 720));
        assert!(dimensions(0, 1).is_err());
    }

    #[test]
    fn odd_and_oversized_frames_keep_source_pixels() {
        use xcap::image::{Rgba, RgbaImage};
        let cases = [(961u32, 551u32), (1920, 1009), (2560, 1600)];
        for (width, height) in cases {
            let sized = frame_size(width, height).unwrap();
            assert_eq!(sized.raw, (width & !1, height & !1));
            let image = RgbaImage::from_fn(width, height, |x, y| {
                Rgba([
                    (x % 251) as u8,
                    (y % 251) as u8,
                    if x + 1 == width || y + 1 == height {
                        200
                    } else {
                        10
                    },
                    255,
                ])
            });
            let fitted = fit(&image, sized.raw).unwrap();
            let (out_w, out_h) = sized.raw;
            assert_eq!(fitted.len(), out_w as usize * out_h as usize * 4);
            for (x, y) in [(0, 0), (out_w / 2, out_h / 2), (out_w - 1, out_h - 1)] {
                let start = ((y * out_w + x) * 4) as usize;
                assert_eq!(&fitted[start..start + 4], &image.get_pixel(x, y).0);
            }
        }
        assert_eq!(frame_size(961, 551).unwrap().encoded, (960, 550));
        assert_eq!(frame_size(1920, 1009).unwrap().encoded, (1920, 1008));
        assert_eq!(frame_size(2560, 1600).unwrap().encoded, (1728, 1080));
        assert_ne!(
            frame_size(2560, 1600).unwrap().raw,
            frame_size(2560, 1600).unwrap().encoded
        );
    }

    #[test]
    fn a_resized_window_is_cropped_or_padded_without_blending() {
        use xcap::image::{Rgba, RgbaImage};
        let wide = RgbaImage::from_fn(6, 4, |x, y| Rgba([x as u8, y as u8, 7, 255]));
        let cropped = fit(&wide, (4, 2)).unwrap();
        assert_eq!(cropped.len(), 4 * 2 * 4);
        assert_eq!(&cropped[0..4], &wide.get_pixel(1, 1).0);
        let small = RgbaImage::from_fn(2, 2, |x, y| Rgba([x as u8 + 1, y as u8 + 1, 9, 255]));
        let padded = fit(&small, (4, 4)).unwrap();
        assert_eq!(&padded[0..4], &[0, 0, 0, 0]);
        let start = ((1 * 4 + 1) * 4) as usize;
        assert_eq!(&padded[start..start + 4], &small.get_pixel(0, 0).0);
    }

    #[test]
    fn ffmpeg_accepts_a_scaled_even_frame() {
        use std::process::Command;
        use xcap::image::{Rgba, RgbaImage};
        let binary = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!(
            "media/ffmpeg-{}-{}{}",
            std::env::consts::OS,
            std::env::consts::ARCH,
            std::env::consts::EXE_SUFFIX
        ));
        if !binary.is_file() {
            return;
        }
        let dir = std::env::temp_dir().join(format!("aquastar-fit-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let temporary = dir.join("clip.recording.mp4");
        let captured = (2000, 1100);
        let mut video = Video::new(&binary, &temporary, captured, 30).unwrap();
        let image = RgbaImage::from_pixel(captured.0, captured.1, Rgba([10, 20, 30, 255]));
        video.write(&image).unwrap();
        video.finish().unwrap();
        let probe = Command::new(&binary)
            .args(["-hide_banner", "-i"])
            .arg(&temporary)
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&probe.stderr);
        let encoded = frame_size(captured.0, captured.1).unwrap().encoded;
        assert!(
            text.contains(&format!("{}x{}", encoded.0, encoded.1)),
            "{text}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn seal_produces_a_playable_mp4_and_recompresses_when_x264_exists() {
        use std::process::Command;
        use xcap::image::{Rgba, RgbaImage};
        let binary = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!(
            "media/ffmpeg-{}-{}{}",
            std::env::consts::OS,
            std::env::consts::ARCH,
            std::env::consts::EXE_SUFFIX
        ));
        if !binary.is_file() {
            return;
        }
        let dir = std::env::temp_dir().join(format!("aquastar-seal-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let temporary = dir.join("clip.recording.mp4");
        let dest = dir.join("clip.mp4");
        let mut video = Video::new(&binary, &temporary, (320, 240), 30).unwrap();
        for index in 0..60u32 {
            let frame = RgbaImage::from_fn(320, 240, |x, y| {
                // Detailed, shifting content: the realtime OpenH264 capture
                // spends close to its bitrate ceiling on this, while x264 at
                // CRF 30 still codes it far smaller. Flat synthetic frames
                // made the size comparison below depend on rate-control noise.
                let checker = ((x / 3) + (y / 3) + index as u32) % 2 == 0;
                let band = ((y + index as u32 * 2) / 24) % 3;
                if checker {
                    Rgba([200, 90 + band as u8 * 50, 40, 255])
                } else {
                    Rgba([20, 40, 90 + band as u8 * 40, 255])
                }
            });
            video.write(&frame).unwrap();
        }
        video.finish().unwrap();
        let captured_size = std::fs::metadata(&temporary).unwrap().len();
        super::seal(&binary, &temporary, &dest).unwrap();
        let probe = Command::new(&binary)
            .args(["-hide_banner", "-i"])
            .arg(&dest)
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&probe.stderr);
        assert!(text.contains("h264"), "{text}");
        if super::encoder_available(&binary, "libx264") {
            let sealed_size = std::fs::metadata(&dest).unwrap().len();
            assert!(
                sealed_size < captured_size,
                "recompressed {sealed_size} bytes is not smaller than captured {captured_size} bytes"
            );
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}

fn encoder_available(binary: &Path, name: &str) -> bool {
    command(binary)
        .args(["-hide_banner", "-encoders"])
        .output()
        .map(|output| {
            output.status.success()
                && String::from_utf8_lossy(&output.stdout)
                    .split_whitespace()
                    .any(|token| token == name)
        })
        .unwrap_or(false)
}
fn recompress(binary: &Path, video: &Path, output: &Path) -> Result<(), String> {
    let bytes = std::fs::metadata(video).map(|meta| meta.len()).unwrap_or(0);
    let seconds = (bytes / 1_000_000 + 60).clamp(60, 1800);
    let mut cmd = command(binary);
    cmd.args(["-hide_banner", "-loglevel", "error", "-n", "-i"])
        .arg(video)
        .args([
            "-map",
            "0:v:0",
            "-c:v",
            "libx264",
            "-preset",
            "medium",
            "-crf",
            "30",
            "-pix_fmt",
            "yuv420p",
            "-movflags",
            "+faststart",
        ])
        .arg(output);
    Process::spawn(cmd)?.finish_within(Duration::from_secs(seconds))
}
pub fn seal(binary: &Path, video: &Path, dest: &Path) -> Result<(), String> {
    let staging = dest.with_extension("finalizing.mp4");
    if encoder_available(binary, "libx264") {
        match recompress(binary, video, &staging) {
            Ok(()) => return std::fs::rename(&staging, dest).map_err(|e| e.to_string()),
            Err(_) => {
                let _ = std::fs::remove_file(&staging);
            }
        }
    }
    let mut cmd = command(binary);
    cmd.args(["-hide_banner", "-loglevel", "error", "-n", "-i"])
        .arg(video)
        .args(["-map", "0:v:0", "-c", "copy", "-movflags", "+faststart"])
        .arg(&staging);
    Process::spawn(cmd)?.finish()?;
    std::fs::rename(&staging, dest).map_err(|e| e.to_string())
}
