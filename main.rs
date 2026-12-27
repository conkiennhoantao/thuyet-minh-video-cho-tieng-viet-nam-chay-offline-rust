#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![allow(dead_code)] // giao diện của 3 app cũ không dùng nữa

mod asr;
mod dich;
mod tts;

use anyhow::{bail, Context, Result};
use eframe::egui;
use std::{fs, path::{Path, PathBuf}, process::{Child, Command}, thread, time::Duration};
use std::sync::{atomic::{AtomicBool, Ordering}, mpsc, Arc};

const PORT: u16 = 9931;

enum Msg { Progress(f32, String), Done(Result<PathBuf, String>) }

/// llama-server do app tự bật, tự tắt khi xong hoặc lỗi
struct Server(Option<Child>);
impl Drop for Server {
    fn drop(&mut self) {
        if let Some(c) = &mut self.0 { let _ = c.kill(); let _ = c.wait(); }
    }
}

fn app_dir() -> PathBuf {
    let exe = std::env::current_exe().unwrap_or_default();
    exe.ancestors().skip(1).find(|p| p.join("models").is_dir())
        .map(Path::to_path_buf).unwrap_or_else(|| ".".into())
}

fn server_ready() -> bool {
    reqwest::blocking::get(format!("http://127.0.0.1:{PORT}/health"))
        .is_ok_and(|r| r.status().is_success())
}

fn start_server(cancel: &AtomicBool) -> Result<Server> {
    if server_ready() {
        // Cổng đang có server khác thì phải đúng model dịch
        let models = reqwest::blocking::get(format!("http://127.0.0.1:{PORT}/v1/models"))?.text()?;
        if !models.contains("Hy-MT") { bail!("Cổng {PORT} đang chạy model khác, hãy tắt server đó"); }
        return Ok(Server(None));
    }
    let mut cmd = Command::new("llama-server");
    cmd.args(["-hf", "tencent/Hy-MT3-1.8B-GGUF:Q4_K_M", "-c", "8192", "-np", "4",
              "--jinja", "--port"]).arg(PORT.to_string());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    // Ghi log để xem lỗi, không cần chạy lại bằng PowerShell
    let log = fs::File::create(app_dir().join("llama-server.log"))?;
    cmd.stdout(log.try_clone()?).stderr(log);
    let mut server = Server(Some(cmd.spawn().context("Không chạy được llama-server")?));
    // chờ tối đa 1 giờ vì lần đầu phải tải model
    for _ in 0..7200 {
        if cancel.load(Ordering::Relaxed) { bail!("Đã hủy"); }
        if server_ready() { return Ok(server); }
        if let Some(c) = &mut server.0 {
            if c.try_wait()?.is_some() { bail!("llama-server bị tắt, xem llama-server.log trong thư mục app"); }
        }
        thread::sleep(Duration::from_millis(500));
    }
    bail!("llama-server khởi động quá lâu")
}

fn pipeline(video: &Path, japanese: bool, speed: f32, duck: f32, preview: bool, force: bool, redo: bool, learn: bool, review: bool, cancel: &AtomicBool,
            progress: &dyn Fn(f32, String)) -> Result<PathBuf> {
    let dir = app_dir();
    let voice = dir.join("models").join("vits-piper-vi_VN-vais1000-medium");
    if !voice.is_dir() { bail!("Thiếu giọng đọc: {}", voice.display()); }
    let mut video = video.to_path_buf();
    if preview {
        let stem = video.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let clip = video.with_file_name(format!("{stem}_thu2phut.mkv"));
        if force || !clip.exists() {
            progress(0.0, "Đang cắt 2 phút đầu để thử...".into());
            let mut cut = Command::new("ffmpeg");
            #[cfg(windows)]
            std::os::windows::process::CommandExt::creation_flags(&mut cut, 0x0800_0000);
            let ok = cut.args(["-y", "-v", "error", "-i"]).arg(&video)
                .args(["-t", "120", "-map", "0:v:0", "-map", "0:a:0", "-c", "copy"]).arg(&clip)
                .status()?.success();
            if !ok { bail!("Không cắt được đoạn thử"); }
        }
        video = clip;
    }
    let video = video.as_path();
    let source = video.with_extension(if japanese { "ja.srt" } else { "en.srt" });
    let vi = video.with_extension(if japanese { "ja.vi.srt" } else { "en.vi.srt" });
    if force {
        for f in [&source, &vi, &vi.with_extension("dangdich.json")] {
            let _ = fs::remove_file(f);
        }
    }

    if redo {
        for f in [&vi, &vi.with_extension("dangdich.json")] { let _ = fs::remove_file(f); }
    }

    // File SRT đã có thì dùng lại, chạy lại sẽ nhanh hơn
    let fresh = !vi.exists();
    if fresh {
        if !source.exists() {
            asr::run(video, &source, japanese, cancel, &|p, t| progress(p * 0.4, format!("B1/3 · {t}")))?;
        }
        progress(0.4, "B2/3 · Đang nạp model dịch...".into());
        let _server = start_server(cancel)?;
        dich::run(&source, &vi, PORT, cancel, &|p, t| progress(0.4 + p * 0.3, format!("B2/3 · {t}")))?;
    }
    // Dừng cho người dùng sửa phụ đề, bấm Thuyết minh lần nữa để đọc
    if review && fresh { return Ok(vi); }
    let mut script = vi.clone();
    if japanese && learn {
        script = video.with_extension("hoc.vi.srt");
        dich::lesson(&source, &vi, &script)?;
    }
    tts::run(video, &script, &voice, speed, duck, cancel,
             &|p, t| progress(0.7 + p * 0.3, format!("B3/3 · {t}")))
}

struct App {
    video: Option<PathBuf>,
    japanese: bool,
    preview: bool,
    force: bool,
    redo: bool,
    learn: bool,
    review: bool,
    speed: f32,
    duck: f32,
    rx: Option<mpsc::Receiver<Msg>>,
    cancel: Arc<AtomicBool>,
    progress: f32,
    status: String,
}

impl App {
    fn start(&mut self, ctx: &egui::Context) {
        let Some(video) = self.video.clone() else { return };
        let (tx, rx) = mpsc::channel();
        let (japanese, speed, duck, ctx) = (self.japanese, self.speed, self.duck, ctx.clone());
        let (preview, force) = (self.preview, self.force);
        self.force = false;
        let redo = std::mem::take(&mut self.redo);
        let (learn, review) = (self.learn, self.review);
        self.cancel = Arc::default();
        let cancel = self.cancel.clone();
        thread::spawn(move || {
            let r = pipeline(&video, japanese, speed, duck, preview, force, redo, learn, review, &cancel, &|p, t| {
                let _ = tx.send(Msg::Progress(p, t));
                ctx.request_repaint();
            });
            let _ = tx.send(Msg::Done(r.map_err(|e| format!("{e:#}"))));
            ctx.request_repaint();
        });
        self.rx = Some(rx);
        self.progress = 0.0;
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        let msgs: Vec<Msg> = self.rx.as_ref().map(|r| r.try_iter().collect()).unwrap_or_default();
        for m in msgs {
            match m {
                Msg::Progress(p, t) => (self.progress, self.status) = (p, t),
                Msg::Done(r) => {
                    self.rx = None;
                    self.status = match r {
                        Ok(out) => {
                            self.progress = 1.0;
                            let _ = Command::new("explorer").arg(&out).spawn();
                            if out.extension().is_some_and(|x| x == "srt") {
                                format!("Đã dịch xong. Sửa và lưu {}, rồi bấm Thuyết minh lần nữa.", out.display())
                            } else {
                                format!("Xong: {}", out.display())
                            }
                        }
                        Err(e) => e,
                    };
                }
            }
        }
        let busy = self.rx.is_some();
        // Đóng cửa sổ khi đang chạy: hủy trước để llama-server được tắt
        if busy && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.cancel.store(true, Ordering::Relaxed);
            self.status = "Đang hủy, xong hãy đóng lại".into();
        }
        let dropped = ctx.input(|i| i.raw.dropped_files.first().and_then(|f| f.path.clone()));
        if let Some(p) = dropped.filter(|_| !busy) { self.video = Some(p); }

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("Phim tiếng Anh / Nhật → Thuyết minh tiếng Việt");
            ui.add_enabled_ui(!busy, |ui| {
                if ui.button("Chọn phim (hoặc kéo thả)").clicked() {
                    self.video = rfd::FileDialog::new()
                        .add_filter("Video", &["mp4", "mkv", "mov", "avi", "webm"])
                        .add_filter("Tất cả", &["*"]).pick_file().or(self.video.take());
                }
                if let Some(v) = &self.video { ui.label(v.display().to_string()); }
                ui.horizontal(|ui| {
                    ui.label("Tiếng trong phim:");
                    ui.radio_value(&mut self.japanese, false, "Tiếng Anh");
                    ui.radio_value(&mut self.japanese, true, "Tiếng Nhật");
                });
                ui.checkbox(&mut self.preview, "Chỉ chạy thử 2 phút đầu");
                ui.checkbox(&mut self.force, "Làm lại từ đầu (xóa bản tách lời và bản dịch cũ)");
                ui.checkbox(&mut self.redo, "Chỉ dịch lại (giữ bản tách lời, xóa bản dịch cũ)");
                ui.add_enabled(self.japanese, egui::Checkbox::new(&mut self.learn, "Video học tiếng Nhật: giữ nguyên tiếng ở các câu Nhật"));
                ui.checkbox(&mut self.review, "Dừng sau khi dịch để sửa phụ đề");
                ui.add(egui::Slider::new(&mut self.speed, 1.1..=1.8).text("Tốc độ đọc tối đa"));
                ui.add(egui::Slider::new(&mut self.duck, 2.0..=20.0).text("Độ giảm tiếng gốc"));
            });
            ui.horizontal(|ui| {
                if ui.add_enabled(!busy && self.video.is_some(), egui::Button::new("▶ Thuyết minh")).clicked() {
                    self.start(ctx);
                }
                if busy && ui.button("■ Hủy").clicked() {
                    self.cancel.store(true, Ordering::Relaxed);
                }
            });
            ui.add(egui::ProgressBar::new(self.progress).show_percentage());
            ui.label(&self.status);
        });
    }
}

fn main() -> eframe::Result {
    // Để luôn đọc đúng sualoi.txt, thuatngu.txt, doc.txt cạnh app
    let _ = std::env::set_current_dir(app_dir());
    eframe::run_native("Thuyết minh phim", Default::default(), Box::new(|cc| {
        if let Ok(bytes) = fs::read(r"C:\Windows\Fonts\segoeui.ttf") {
            let mut fonts = egui::FontDefinitions::default();
            fonts.font_data.insert("vi".into(), egui::FontData::from_owned(bytes).into());
            fonts.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "vi".into());
            cc.egui_ctx.set_fonts(fonts);
        }
        Ok(Box::new(App {
            video: None, japanese: false, preview: false, force: false, redo: false, learn: false, review: false, speed: 1.6, duck: 10.0, rx: None, cancel: Arc::default(),
            progress: 0.0, status: "Chọn phim để bắt đầu.".into(),
        }))
    }))
}
