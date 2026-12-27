include!("../goc/tts.rs"); // file app 3 (đọc SRT, ghép phim)

pub fn run(video: &Path, srt: &Path, voice: &Path, max_speed: f32, duck: f32, cancel: &AtomicBool,
           progress: &dyn Fn(f32, String)) -> Result<PathBuf> {
    make(video, srt, voice, Options { max_speed, duck, wav: false }, cancel, progress)
}
