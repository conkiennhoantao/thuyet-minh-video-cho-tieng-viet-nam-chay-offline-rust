# thuy-t-minh-ti-ng-vi-t-nam-cho-video
# Thuyết minh phim

Ứng dụng Windows viết bằng Rust, tạo thuyết minh tiếng Việt cho phim tiếng Anh hoặc tiếng Nhật.

**Quy trình:** tách lời (ra SRT) → dịch bằng `llama-server` → đọc bằng giọng Việt và ghép vào phim.

## Tính năng
- Nghe lại đoạn trống và câu dài bất thường để vớt lời bị sót.
- Dịch dở có thể chạy tiếp.
- Dừng sau khi dịch để sửa phụ đề, hoặc chỉ dịch lại.
- Chế độ học tiếng Nhật: không thuyết minh các câu chủ yếu là tiếng Nhật.
- Chạy thử 2 phút đầu.

## Cài đặt

### 1. Công cụ cần có
Mở PowerShell:
```powershell
winget install Rustlang.Rustup
winget install Gyan.FFmpeg
winget install llama.cpp
```
Rust trên Windows cần thêm Visual Studio Build Tools (C++). Cài xong, mở lại PowerShell và kiểm tra:
```powershell
cargo --version
ffmpeg -version
llama-server --version
```

### 2. Tải mã nguồn
```powershell
git clone https://github.com/TEN_CUA_BAN/TEN_REPO.git
cd TEN_REPO
```

### 3. Chuẩn bị thư mục `models`
```
models/
├── vits-piper-vi_VN-vais1000-medium/   # giọng đọc
├── silero_vad.onnx.gz                  # phát hiện giọng nói
└── (model tách lời tiếng Anh và tiếng Nhật)
```
- Giọng đọc: tải từ [sherpa-onnx tts-models](https://github.com/k2-fsa/sherpa-onnx/releases/tag/tts-models) rồi giải nén.
- Model tách lời: tên file được quy định trong `goc/asr.rs`.
- Model dịch `tencent/Hy-MT3-1.8B-GGUF:Q4_K_M`: tự tải ở lần chạy đầu (cần mạng, có thể lâu).

### 4. Biên dịch và chạy
```powershell
cargo build --release
cargo run --release
```
Khi chạy, app tìm thư mục `models` từ vị trí file `.exe` ngược lên các thư mục cha.

## Cách dùng
1. Chọn hoặc kéo thả phim.
2. Chọn tiếng trong phim.
3. Nên tích **Chỉ chạy thử 2 phút đầu** ở lần đầu.
4. Bấm **▶ Thuyết minh**.

## File cấu hình (tùy chọn)
Đặt ở thư mục chứa `models`, lưu dạng UTF-8, mỗi dòng một cặp `a=b`.

| File | Tác dụng | Ví dụ |
|---|---|---|
| `sualoi.txt` | Sửa từ nghe nhầm trước khi dịch | `Bew Gack=留学` |
| `thuatngu.txt` | Nghĩa cố định khi dịch | `これからお世話になります=Từ nay mong được giúp đỡ` |
| `doc.txt` | Cách đọc cho giọng Việt | `UFO=u ép ô` |

## File sinh ra (cạnh phim)
| Đuôi file | Nội dung |
|---|---|
| `.ja.srt`, `.en.srt` | Lời gốc |
| `.ja.vi.srt`, `.en.vi.srt` | Bản dịch |
| `.khoangtrong.txt` | Các đoạn đã nghe lại |
| `.kiemtra.txt` | Câu nên xem lại |

## Xử lý lỗi
| Hiện tượng | Cách xử lý |
|---|---|
| Không chạy được llama-server | Kiểm tra lệnh `llama-server --version` |
| llama-server bị tắt | Xem `llama-server.log` |
| Cổng 9931 đang chạy model khác | Tắt server đó |
| Thiếu giọng đọc hoặc không thấy `models` | Kiểm tra cấu trúc ở bước 3 |

## Lưu ý
Chỉ dùng với phim bạn có quyền sử dụng. Các model và giọng đọc có giấy phép riêng, hãy đọc trước khi phân phối.
