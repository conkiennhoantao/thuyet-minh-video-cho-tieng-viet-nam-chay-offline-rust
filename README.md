# thuyet-minh-video-cho-tieng-viet-nam-chay-offline-rust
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

# Thuyết minh phim

Ứng dụng desktop (Windows) biến video tiếng Anh hoặc tiếng Nhật thành **video thuyết minh tiếng Việt**: tách lời → dịch → đọc giọng Việt → ghép vào phim, đồng thời tự động giảm tiếng gốc khi có lời đọc.

Toàn bộ xử lý chạy **cục bộ trên máy** (trừ lần tải model lần đầu của `llama-server`). Không gửi dữ liệu lên cloud.

---

## Tính năng chính

- **Tách lời (ASR)** — nhận dạng giọng nói tiếng Anh hoặc tiếng Nhật bằng model Whisper cục bộ + Silero VAD.
- **Nghe lại thông minh** — tự phát hiện các khoảng trống > 5 giây và các câu dài bất thường (> 8 giây mà ít chữ) rồi tách lời lại để "vớt" phần bị sót.
- **Dịch theo ngữ cảnh** — gửi kèm 2 câu trước + thuật ngữ liên quan cho LLM (`llama-server` chạy cục bộ với model `Hy-MT3-1.8B-GGUF`), giữ câu dịch ngắn gọn để đọc thành tiếng.
- **Kiểm tra sau dịch** — tự phát hiện và dịch lại các câu còn sót chữ Nhật, còn nguyên tiếng Anh, hoặc dài bất thường.
- **Đọc giọng Việt (TTS)** — dùng giọng Piper `vi_VN-vais1000-medium`, tăng tốc độ đọc (1.1×–1.8×) để khớp thời gian, tự động **ducking** (giảm âm lượng tiếng gốc 2–20 dB) khi có lời thuyết minh.
- **Chế độ học tiếng Nhật** — bỏ thuyết minh ở các câu vốn đã là tiếng Nhật, giữ nguyên tiếng phim cho người học.
- **Dừng để sửa phụ đề** — sau bước dịch có thể dừng lại, mở file `.vi.srt` sửa tay rồi bấm chạy tiếp.
- **Chạy thử 2 phút đầu** — cắt nhanh 2 phút đầu để kiểm tra chất lượng trước khi chạy cả phim.
- **Tiếp tục khi bị gián đoạn** — bản dịch được lưu dần vào `*.dangdich.json`, lần sau chạy tiếp không dịch lại.
- **Báo cáo để kiểm tra** — xuất `*.khoangtrong.txt` (các khoảng đã nghe lại) và `*.kiemtra.txt` (các câu nghi vấn: quá ngắn, quá dài, còn chữ Nhật, đọc quá nhanh).

---

## Yêu cầu hệ thống

- **Windows 10/11** (app dùng font `Segoe UI` và lệnh `explorer` để mở file).
- **`ffmpeg`** có trong `PATH`.
- **`llama-server`** (từ dự án [llama.cpp](https://github.com/ggerganov/llama.cpp)) có trong `PATH`.
- Thư mục **`models/`** đặt cạnh file `.exe`, chứa:
  - Model ASR cho tiếng Anh và tiếng Nhật (đặt tên theo `Language::model_filename()`).
  - `silero_vad.onnx.gz` — model phát hiện khoảng lặng.
  - `vits-piper-vi_VN-vais1000-medium/` — giọng đọc tiếng Việt.
- **Kết nối Internet lần đầu** để `llama-server` tải model `tencent/Hy-MT3-1.8B-GGUF:Q4_K_M` (khoảng ~1.2 GB).
- **Card đồ họa / CPU**: RAM tối thiểu ~4 GB trống; khuyến nghị 8+ GB và CPU 8 nhân trở lên để ASR chạy mượt.

---

## Cấu trúc thư mục

```
Thuyết minh phim/
├── Thuyết minh phim.exe
├── models/                          ← bắt buộc
│   ├── <whisper-en>.bin
│   ├── <whisper-ja>.bin
│   ├── silero_vad.onnx.gz
│   └── vits-piper-vi_VN-vais1000-medium/
│       ├── vi_VN-vais1000-medium.onnx
│       └── vi_VN-vais1000-medium.onnx.json
├── sualoi.txt                       ← tùy chọn (xem bên dưới)
├── thuatngu.txt                     ← tùy chọn
├── doc.txt                          ← tùy chọn
└── llama-server.log                 ← tự sinh
```

App tự dò thư mục làm việc bằng cách đi ngược từ vị trí `exe` lên trên, tìm thư mục nào có `models/`. Vì vậy nếu bạn đặt app trong thư mục con của một project lớn có `models/` ở gốc, app vẫn chạy đúng.

---

## Cách sử dụng

1. Mở app.
2. **Chọn phim** (hoặc kéo–thả file video vào cửa sổ).
3. Chọn **Tiếng Anh** hoặc **Tiếng Nhật** cho tiếng gốc trong phim.
4. Tùy chọn:
   - ☑ **Chỉ chạy thử 2 phút đầu** — tạo `<tên>_thu2phut.mkv`, chạy hết pipeline trên 2 phút đầu.
   - ☑ **Làm lại từ đầu** — xóa bản tách lời và bản dịch cũ trước khi chạy.
   - ☑ **Video học tiếng Nhật** (chỉ khi chọn tiếng Nhật) — giữ nguyên tiếng phim ở các câu vốn đã là tiếng Nhật.
   - ☑ **Dừng sau khi dịch để sửa phụ đề** — chỉ chạy bước 1–2, trả file `.vi.srt` để bạn chỉnh tay.
5. Kéo thanh **Tốc độ đọc tối đa** (1.1×–1.8×) và **Độ giảm tiếng gốc** (2–20 dB).
6. Bấm **▶ Thuyết minh**. Có thể bấm **■ Hủy** bất cứ lúc nào; app sẽ tắt `llama-server` trước khi đóng.
7. Khi xong, Explorer tự mở tới file thành phẩm.

### Quy trình khi dùng chế độ "Dừng sau khi dịch"

1. Chạy lần 1 → app dừng lại, xuất file `<tên>.vi.srt` (và `*.kiemtra.txt`).
2. Mở file `.vi.srt` bằng Notepad / Subtitle Edit để sửa.
3. Bấm **▶ Thuyết minh** lần nữa → app thấy `.vi.srt` đã tồn tại, bỏ qua bước 1–2 và chạy thẳng bước TTS.

Nếu muốn buộc dịch lại dù đã có `.vi.srt`, tick **Làm lại từ đầu**.

---

## Các tệp đầu ra

Với video `Phim.mp4`:

| Tệp | Ý nghĩa |
|---|---|
| `Phim.en.srt` / `Phim.ja.srt` | Bản tách lời gốc (tiếng Anh / Nhật). |
| `Phim.en.vi.srt` / `Phim.ja.vi.srt` | Bản dịch tiếng Việt dùng để đọc. |
| `Phim.hoc.vi.srt` | Kịch bản đã lọc cho chế độ học tiếng Nhật. |
| `Phim.khoangtrong.txt` | Báo cáo các khoảng đã nghe lại (và kết quả). |
| `Phim.kiemtra.txt` | Danh sách câu bị đánh dấu nghi vấn. |
| `Phim.en.vi.dangdich.json` | Cache bản dịch (tự xóa khi xong). |
| `Phim_thu2phut.mkv` | Bản cắt 2 phút đầu (nếu bật chế độ chạy thử). |
| Video thành phẩm | Tên và định dạng do module `tts::make` quyết định. |

---

## Tệp cấu hình (tùy chọn)

Mỗi file nằm cạnh `exe`, định dạng `khóa=giá trị`, mỗi dòng một cặp, dòng trống hoặc thiếu `=` sẽ bị bỏ qua.

### `sualoi.txt` — sửa lỗi ASR trước khi dịch

```
# Từ bị nghe nhầm = Từ đúng
Nguyễn Du = Nguyễn Du
Tokyo = Tô-ky-ô
```

Dùng để sửa các từ mà ASR hay phiên âm sai (tên riêng, thuật ngữ chuyên ngành…). Thay thế xảy ra **trước** khi gửi đi dịch.

### `thuatngu.txt` — bảng thuật ngữ

```
# Thuật ngữ gốc = Nghĩa tiếng Việt
server = máy chủ
machine learning = học máy
```

Khi một câu chứa thuật ngữ, chuỗi `"<gốc> translates to <Việt>"` được chèn vào prompt cho LLM. Nếu **cả câu** trùng thuật ngữ (so khớp sau khi bỏ dấu câu/hoa thường), app dùng luôn nghĩa đã định, không gọi LLM.

### `doc.txt` — cách đọc từ nước ngoài bằng tiếng Việt

```
# Từ còn sót trong bản dịch = Cách viết để giọng Việt đọc được
東京 = Tô-ky-ô
アニメ = a-ni-mê
```

Bước thay thế này xảy ra **sau khi dịch** và **trước khi TTS**. Giọng Piper tiếng Việt không đọc được chữ Nhật, nên cần chuyển sang phiên âm Latinh gần đúng.

---

## Quy trình xử lý (pipeline)

```
Video đầu vào
    │
    ├─▶ [B1] ASR (Whisper + Silero VAD) ──────────▶ *.srt  (0.4)
    │       │
    │       ├─ Nghe lại các khoảng trống > 5s (tối đa 3 vòng)
    │       └─ Nghe lại các câu > 8s nhưng ít chữ
    │
    ├─▶ [B2] Dịch qua llama-server cục bộ ────────▶ *.vi.srt  (0.7)
    │       │
    │       ├─ Sửa lỗi ASR bằng sualoi.txt
    │       ├─ Dịch theo ngữ cảnh 2 câu trước + thuatngu.txt
    │       ├─ Dịch lại nếu còn chữ Nhật / tiếng Anh / quá dài
    │       └─ Ghi cache dangdich.json sau mỗi câu
    │
    └─▶ [B3] TTS (Piper) + ghép phim ────────────▶ Thành phẩm  (1.0)
            │
            ├─ Áp dụng doc.txt cho chữ Nhật còn sót
            ├─ Tăng tốc độ đọc ≤ max_speed để vừa thời gian
            └─ Ducking tiếng gốc theo mức dB đã chọn
```

Số trong ngoặc là trọng số tiến trình hiển thị trên thanh ProgressBar.

---

## Cấu trúc mã nguồn

| Tệp | Vai trò |
|---|---|
| `main.rs` | GUI (`eframe`/`egui`), quản lý `llama-server`, điều phối pipeline. |
| `asr.rs` | Tách lời, nghe lại khoảng trống, cắt câu, gộp câu. Bao gồm `../goc/asr.rs`. |
| `dich.rs` | Dịch SRT qua HTTP tới `llama-server`, cache, kiểm tra, đánh dấu câu nghi vấn. Bao gồm `../goc/dich.rs`. |
| `tts.rs` | Đọc SRT bằng Piper, ghép vào video, ducking. Bao gồm `../goc/tts.rs`. |
| `../goc/*.rs` | Phần dùng chung giữa ba app (ASR / dịch / TTS). |

Các tham số "ma thuật" rải trong code (ngưỡng gap 5s, ngưỡng câu dài 8s, ngưỡng cảnh báo 25 ký tự/giây, số vòng nghe lại 3, hệ số tiến trình 0.6/0.4/0.3) nếu cần tinh chỉnh thì tìm theo các số này.

---

## Cổng mạng

`llama-server` lắng nghe tại `http://127.0.0.1:9931` (hằng số `PORT` trong `main.rs`).

Nếu cổng đang được một tiến trình khác sử dụng, app kiểm tra `/v1/models` — chỉ chấp nhận nếu model đang chạy có tên chứa `"Hy-MT"`. Nếu không, app báo lỗi và dừng, không tự ý tắt server lạ.

---

## Xử lý sự cố

### "Không chạy được llama-server"

- Kiểm tra `llama-server --version` chạy được trong Command Prompt.
- Xem `llama-server.log` cạnh `exe` để đọc log khởi động.
- Lần đầu tải model có thể mất 5–15 phút tùy mạng; log sẽ ghi tiến trình tải.

### "Thiếu giọng đọc: …/models/vits-piper-vi_VN-vais1000-medium"

- Tải model Piper tiếng Việt `vi_VN-vais1000-medium` và giải nén vào `models/`. Cần đủ cả file `.onnx` và `.onnx.json`.

### "Cổng 9931 đang chạy model khác"

- Có một `llama-server` khác đang chiếm cổng. Tắt nó đi (`taskkill /IM llama-server.exe`) rồi chạy lại.

### ASR bỏ sót nhiều lời / câu dịch bị dài bất thường

- Mở `*.khoangtrong.txt` để xem các khoảng đã nghe lại; nếu nhiều khoảng ghi "không nhận được lời", giọng trong phim có thể quá nhỏ hoặc quá nhiễu — nên xử lý tiếng trước bằng `ffmpeg` (ví dụ `loudnorm`, `highpass`).
- Mở `*.kiemtra.txt` để xem các câu bị đánh dấu; sửa tay trong `.vi.srt` rồi chạy lại để bỏ qua bước dịch.

### Video thành phẩm bị lệch tiếng

- Tăng `Tốc độ đọc tối đa` (ví dụ 1.8) để TTS đọc nhanh hơn, vừa khung thời gian.
- Hoặc giảm `Độ giảm tiếng gốc` xuống thấp hơn để che các chỗ lệch nhỏ.

### Chữ Nhật vẫn còn trong bản dịch

- Thêm cặp `gốc=cách đọc` vào `doc.txt`.
- Hoặc dịch lại riêng câu đó ở chế độ "Dừng sau khi dịch để sửa phụ đề".

---

## Giới hạn đã biết

- Chỉ hỗ trợ **Windows** (phụ thuộc `Segoe UI`, `explorer`, `creation_flags`).
- Chạy **một video mỗi lần**; chưa có xử lý hàng loạt.
- Chưa có **tự nhận diện ngôn ngữ** — phải chọn Anh/Nhật bằng tay.
- **Một giọng đọc duy nhất** (Piper tiếng Việt nữ) — không phân biệt người nói.
- **Không xuất phụ đề mềm** (soft-sub); chỉ lồng tiếng cứng.
- Chất lượng dịch phụ thuộc model `Hy-MT3-1.8B` cục bộ; các đoạn hội thoại nhiều thuật ngữ hiếm vẫn có thể dịch sai.
- ASR chạy bằng CPU (mặc định tối đa 8 luồng); không dùng GPU.

---

## Đóng góp / mở rộng

Ý tưởng mở rộng (xem thêm ghi chú trong mã nguồn):

- Chuyển `include!("../goc/*.rs")` thành crate lib thật để dễ test và tái sử dụng.
- Thêm nút "Mở thư mục output" / "Mở báo cáo" trong GUI.
- Thêm cơ chế ghi cache dạng JSONL append để giảm I/O.
- Thêm tùy chọn xuất phụ đề mềm (soft-sub).
- Hỗ trợ chọn nhiều model ASR / TTS / dịch trong GUI.

---

## Giấy phép

Chưa khai báo. Nếu định phát hành, nên bổ sung ít nhất một giấy phép (MIT / Apache-2.0) và ghi rõ giấy phép của các thành phần đi kèm: Whisper, Silero VAD, Piper, llama.cpp, model `Hy-MT3-1.8B`.

---

## Lời cảm ơn

App đứng trên vai của các dự án mã nguồn mở: Whisper (OpenAI), Silero VAD, Piper (Rhasspy), llama.cpp, `Hy-MT3-1.8B-GGUF` (Tencent), `egui` / `eframe`.
