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
