# Hướng dẫn cho trợ lý AI

Đọc `README.md` để biết cách cài đặt. Trả lời người dùng bằng tiếng Việt.

## Cấu trúc
- `src/main.rs`: giao diện egui, điều phối 3 bước, bật/tắt llama-server.
- `src/asr.rs`: tách lời, vớt đoạn sót, cắt và gộp câu.
- `src/dich.rs`: dịch SRT, thuật ngữ, báo cáo, chế độ học ngoại ngữ.
- `src/tts.rs`: gọi phần đọc và ghép phim.
- `goc/`: mã gốc, được nạp bằng `include!`.

## Quy tắc
- Kiểm tra bằng `cargo build --release` sau khi sửa.
- Đọc `goc/` trước khi thêm hàm trong `src/`, vì `include!` dùng chung không gian tên.
- Không đổi định dạng SRT và tên file sinh ra nếu không được yêu cầu.
- Không commit model, phim, phụ đề hoặc log.

## Cài đặt giúp người dùng
Làm theo từng bước trong `README.md`, kiểm tra từng lệnh, và hỏi trước khi cài phần mềm hoặc tải file lớn.

# Hướng dẫn cài đặt cho trợ lý AI (và người)

Trả lời người dùng bằng tiếng Việt. Dùng PowerShell trên Windows 10/11.
Làm lần lượt, kiểm tra từng bước. Hỏi trước khi cài phần mềm hoặc tải file lớn.

## 0. Kiểm tra mã nguồn (bắt buộc)
Cần đúng cấu trúc sau:
```
Cargo.toml  Cargo.lock
src/   main.rs asr.rs dich.rs tts.rs
goc/   asr.rs dich.rs tts.rs
models/
```
- Nếu 4 file `.rs` đang nằm ở thư mục gốc, hỏi người dùng rồi chuyển vào `src/`:
  ```powershell
  mkdir src; Move-Item main.rs,asr.rs,dich.rs,tts.rs src
  ```
- Nếu thiếu `goc/`, **dừng lại** và xin người dùng thư mục này. Không tự viết thay, không xóa các dòng `include!`.

## 1. Công cụ
```powershell
winget install Rustlang.Rustup
winget install Microsoft.VisualStudio.2022.BuildTools --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
winget install Gyan.FFmpeg
winget install llama.cpp
```
Mở PowerShell mới rồi kiểm tra: `cargo --version`, `ffmpeg -version`, `ffprobe -version`, `llama-server --version`.

## 2. Thư viện Rust
Đã khai báo trong `Cargo.toml`, không cần cài tay:
```powershell
cargo fetch
```

## 3. Model (chạy ở thư mục gốc dự án)
Giọng đọc tiếng Việt:
```powershell
mkdir models -Force
curl.exe -L -o voice.tar.bz2 https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/vits-piper-vi_VN-vais1000-medium.tar.bz2
tar -xf voice.tar.bz2 -C models
Remove-Item voice.tar.bz2
```
Phát hiện giọng nói:
```powershell
curl.exe -L -o models\silero_vad.onnx.gz https://raw.githubusercontent.com/dkaraush/tinyasr/main/models/silero_vad.onnx.gz
```
Tách lời: **đọc hàm `model_filename` và `model_default` trong `goc/asr.rs`** để biết đúng tên file, rồi tải từ
`https://raw.githubusercontent.com/dkaraush/tinyasr/main/models/<tên file>`.
Tiếng Nhật thường là `ja.tzf.gz`; tiếng Anh có nhiều bản (ví dụ `en-ru-uk.tzf.gz`), phải theo mã nguồn.
Giữ nguyên đuôi `.gz`, không giải nén.

Model dịch `tencent/Hy-MT3-1.8B-GGUF:Q4_K_M` do `llama-server` tự tải ở lần chạy đầu.

## 4. Biên dịch và chạy thử
```powershell
cargo build --release
cargo run --release
```
Trong app: chọn một video ngắn, tích **Chỉ chạy thử 2 phút đầu**, bấm **Thuyết minh**.

## Khi gặp lỗi
- `couldn't read ../goc/...`: thiếu `goc/` hoặc file `.rs` chưa nằm trong `src/`.
- `no targets specified`: chưa có `src/main.rs`.
- `linker link.exe not found`: chưa cài Build Tools.
- llama-server tắt: đọc `llama-server.log`.

## Quy tắc khi sửa mã
- Đọc `goc/` trước khi thêm hàm trong `src/`, vì `include!` dùng chung không gian tên.
- Chạy `cargo build --release` sau khi sửa.
- Không commit `target/`, `models/`, video, phụ đề hoặc log.
