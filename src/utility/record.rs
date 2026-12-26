use super::{audio, media};
use std::{
    io::{Seek, SeekFrom, Write},
    os::windows::process::CommandExt,
    path::Path,
    process::{Child, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};
use tempfile::NamedTempFile;
use windows::Win32::{Media::Audio::*, System::Com::*};
type Result<T> = std::result::Result<T, &'static str>;
const AUDIO: &str =
    "Cannot capture the selected audio. Check Windows audio devices and microphone permissions.";
const FAILED: &str = "Recording failed. Check screen access, free space and FFmpeg.";
const MAX: u64 = 8 * 1024 * 1024 * 1024;
const LIMIT: Duration = Duration::from_secs(1800);
struct Track {
    client: IAudioClient,
    capture: IAudioCaptureClient,
    pcm: NamedTempFile,
    frames: u64,
}
impl Track {
    fn open(loopback: bool) -> Result<Self> {
        unsafe {
            let e: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_INPROC_SERVER)
                    .map_err(|_| AUDIO)?;
            let device = e
                .GetDefaultAudioEndpoint(if loopback { eRender } else { eCapture }, eConsole)
                .map_err(|_| AUDIO)?;
            let client: IAudioClient = device
                .Activate(CLSCTX_INPROC_SERVER, None)
                .map_err(|_| AUDIO)?;
            let format = WAVEFORMATEX {
                wFormatTag: 1,
                nChannels: 2,
                nSamplesPerSec: 48000,
                nAvgBytesPerSec: 192000,
                nBlockAlign: 4,
                wBitsPerSample: 16,
                cbSize: 0,
            };
            let flags = AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM
                | if loopback {
                    AUDCLNT_STREAMFLAGS_LOOPBACK
                } else {
                    0
                };
            client
                .Initialize(AUDCLNT_SHAREMODE_SHARED, flags, 2_000_000, 0, &format, None)
                .map_err(|_| AUDIO)?;
            let capture = client.GetService().map_err(|_| AUDIO)?;
            Ok(Self {
                client,
                capture,
                pcm: NamedTempFile::new().map_err(|_| FAILED)?,
                frames: 0,
            })
        }
    }
    fn drain(&mut self, elapsed: Duration) -> Result<()> {
        let now = frames(elapsed);
        for _ in 0..32 {
            unsafe {
                if self.capture.GetNextPacketSize().map_err(|_| AUDIO)? == 0 {
                    break;
                }
                let (mut ptr, mut n, mut flags) = (std::ptr::null_mut(), 0, 0);
                self.capture
                    .GetBuffer(&mut ptr, &mut n, &mut flags, None, None)
                    .map_err(|_| AUDIO)?;
                if n == 0 {
                    let _ = self.capture.ReleaseBuffer(0);
                    break;
                }
                let result = (|| {
                    // Loopback can suspend between sounds. Preserve silence on the video timeline.
                    if self.frames + 9600 < now {
                        self.frames = now.saturating_sub(n as u64);
                        self.pcm
                            .seek(SeekFrom::Start(self.frames * 4))
                            .map_err(|_| FAILED)?;
                    }
                    if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 {
                        self.pcm
                            .seek(SeekFrom::Current(n as i64 * 4))
                            .map_err(|_| FAILED)?;
                    } else if !ptr.is_null() && n <= 48000 {
                        self.pcm
                            .write_all(std::slice::from_raw_parts(ptr, n as usize * 4))
                            .map_err(|_| FAILED)?;
                    } else {
                        return Err(AUDIO);
                    }
                    self.frames += n as u64;
                    Ok(())
                })();
                self.capture.ReleaseBuffer(n).map_err(|_| AUDIO)?;
                result?;
            }
        }
        Ok(())
    }
}
fn frames(time: Duration) -> u64 {
    (time.as_micros() * 48 / 1000) as u64
}
impl Drop for Track {
    fn drop(&mut self) {
        unsafe {
            let _ = self.client.Stop();
        }
    }
}
struct Recorder(Child);
impl Drop for Recorder {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
fn mux(exe: &Path, video: &Path, tracks: &[&Path], out: &Path, stop: &AtomicBool) -> Result<()> {
    let mut cmd = media::command(exe);
    media::input(&mut cmd, video);
    for track in tracks {
        cmd.args(["-f", "s16le", "-ar", "48000", "-ac", "2", "-i"])
            .arg(track);
    }
    if tracks.len() == 2 {
        cmd.args([
            "-filter_complex",
            "[1:a][2:a]amix=inputs=2[m]",
            "-map",
            "0:v",
            "-map",
            "[m]",
        ]);
    }
    cmd.args(["-c:v", "copy", "-c:a", "aac", "-threads", "2"])
        .arg(out);
    crate::exports::run_process_bounded(
        &mut cmd,
        out,
        MAX,
        stop,
        Instant::now() + Duration::from_secs(600),
    )
    .map_err(|_| FAILED)
}
pub(super) fn record(
    out: &Path,
    mode: &str,
    fps: &str,
    finish: &AtomicBool,
    stop: &AtomicBool,
) -> Result<()> {
    let exe = media::binary()?;
    let _apt = audio::Apartment::open();
    let mut tracks = vec![];
    if matches!(mode, "System audio" | "System + mic") {
        tracks.push(Track::open(true)?)
    }
    if matches!(mode, "Microphone" | "System + mic") {
        tracks.push(Track::open(false)?)
    }
    let temp = if tracks.is_empty() {
        None
    } else {
        Some(
            tempfile::Builder::new()
                .suffix(".mp4")
                .tempfile_in(out.parent().ok_or(FAILED)?)
                .map_err(|_| FAILED)?,
        )
    };
    let video = temp.as_ref().map_or(out, |f| f.path());
    let mut cmd = media::command(&exe);
    cmd.creation_flags(0x08000000)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .args([
            "-f",
            "gdigrab",
            "-framerate",
            if fps == "30" { "30" } else { "15" },
            "-i",
            "desktop",
            "-t",
            "1800",
            "-vf",
            "pad=ceil(iw/2)*2:ceil(ih/2)*2",
            "-c:v",
            "libx264",
            "-preset",
            "ultrafast",
            "-pix_fmt",
            "yuv420p",
            "-crf",
            "24",
            "-threads",
            "2",
        ])
        .arg(video);
    if stop.load(Ordering::Acquire) {
        return Err(FAILED);
    }
    let mut capture = Recorder(cmd.spawn().map_err(|_| FAILED)?);
    let start = Instant::now();
    for track in &tracks {
        unsafe {
            track.client.Start().map_err(|_| AUDIO)?;
        }
    }
    let mut last = start;
    loop {
        if stop.load(Ordering::Acquire) {
            return Err(FAILED);
        }
        if finish.load(Ordering::Acquire) || start.elapsed() >= LIMIT {
            break;
        }
        if last.elapsed() >= Duration::from_secs(1) {
            if video.metadata().map_err(|_| FAILED)?.len() >= MAX {
                break;
            }
            last = Instant::now();
        }
        if capture.0.try_wait().map_err(|_| FAILED)?.is_some() {
            return Err(FAILED);
        }
        for t in &mut tracks {
            t.drain(start.elapsed())?;
        }
        std::thread::sleep(Duration::from_millis(if tracks.is_empty() {
            80
        } else {
            30
        }));
    }
    let elapsed = start.elapsed();
    let _ = capture.0.stdin.take().ok_or(FAILED)?.write_all(b"q\n");
    for t in &tracks {
        unsafe {
            let _ = t.client.Stop();
        }
        t.pcm
            .as_file()
            .set_len(frames(elapsed) * 4)
            .map_err(|_| FAILED)?;
    }
    let pending = Instant::now();
    loop {
        if stop.load(Ordering::Acquire) || pending.elapsed() > Duration::from_secs(12) {
            return Err(FAILED);
        }
        if let Some(status) = capture.0.try_wait().map_err(|_| FAILED)? {
            if !status.success() {
                return Err(FAILED);
            }
            break;
        }
        std::thread::sleep(Duration::from_millis(40));
    }
    if !tracks.is_empty() {
        mux(
            &exe,
            video,
            &tracks.iter().map(|t| t.pcm.path()).collect::<Vec<_>>(),
            out,
            stop,
        )?
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pcm_sample_clock() {
        assert_eq!(frames(Duration::from_millis(250)), 12000);
        assert_eq!(frames(LIMIT), 86400000);
    }
    #[test]
    #[ignore = "uses synthetic video and silence with bundled FFmpeg"]
    fn mixes_two_recorded_tracks() {
        let d = tempfile::tempdir().unwrap();
        let video = d.path().join("test.mp4");
        let out = d.path().join("mixed.mp4");
        let pcm = d.path().join("silence.raw");
        let exe = media::binary().unwrap();
        assert!(
            media::command(&exe)
                .creation_flags(0x08000000)
                .args([
                    "-f",
                    "lavfi",
                    "-i",
                    "testsrc2=size=160x90:rate=15",
                    "-t",
                    "1",
                    "-threads",
                    "2"
                ])
                .arg(&video)
                .status()
                .unwrap()
                .success()
        );
        std::fs::write(&pcm, vec![0u8; 192000]).unwrap();
        mux(&exe, &video, &[&pcm, &pcm], &out, &AtomicBool::new(false)).unwrap();
        let result = crate::exports::probe_command(&exe, &out, None, "stream=codec_type")
            .creation_flags(0x08000000)
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&result.stdout);
        assert!(text.contains("audio") && text.contains("video"));
    }
}
