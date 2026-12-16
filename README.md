# Axiom Island Rust v3.1.0 Final

Axiom Island đưa Dynamic Island lên **Windows, macOS và Linux** với Rust, Tauri v2 và React 19.

## Tải về và dùng ngay (Không cần biết code)

Truy cập trang phát hành chính thức: **[GitHub Releases — Bản mới nhất (`v3.1.0`)](https://github.com/knguyen211006/Dynamic-island-Rust-Win-MacOS-Linux/releases/latest)**

- **Windows (x64)**: Tải `Axiom-Island-Rust-3.1.0-Setup.exe` (bộ cài) hoặc `Axiom-Island-Rust-3.1.0-Portable.exe` (chạy ngay không cần cài).
- **macOS (Apple Silicon M1/M2/M3/M4 & Intel)**: Tải file `.dmg` tương ứng (`aarch64` cho chip M, `x64` cho Intel).
- **Linux (x64)**: Tải `.AppImage` hoặc `.deb`.

## Điểm mới trong v3.1.0

### Gói 1 — Kiến trúc và ngôn ngữ

- Mã Rust, thành phần React và CSS được tách thành các mô-đun theo chức năng. Thư viện PDF chỉ tải khi cần.
- Bộ cài đi kèm **YouTube Sync Companion Extension** trong `extensions/axiom-youtube-sync`. Bản macOS dùng biểu tượng `icon.icns`.
- Giao diện hỗ trợ **100% tiếng Việt và tiếng Anh (VI/EN)**. Cửa sổ ảnh ghim đổi ngôn ngữ ngay cả khi đang hiển thị kết quả lưu ảnh.

### Gói 2 — Trải nghiệm sử dụng

- **Tab Customizer** cho phép chọn từng tab hoặc dùng cấu hình **Minimal**, **Standard**, **Pro**.
- **Dual-Monitor Smart Fullscreen** giữ Island trên màn hình của bạn khi ứng dụng chạy toàn màn hình ở màn hình khác.
- **Clipboard đa phương tiện** lưu văn bản, liên kết, ảnh và tệp. **Secret Shield** lọc nội dung nhạy cảm trước khi lưu vào lịch sử.
- **Nhắc việc nhanh** nhận câu tự nhiên bằng tiếng Việt hoặc tiếng Anh. Xem lịch tháng thu gọn và hoãn nhắc việc thêm 10 phút bằng **Snooze**.
- **Kệ tệp** hỗ trợ kéo tệp ra ngoài trên Windows và sao chép tệp trên cả ba hệ điều hành. **Quick Image Converter** xuất ảnh sang PNG, JPG, WebP hoặc PDF.

## Các tính năng nền tảng
1. **Context-Aware Active App Engine (3-OS)**: Tự nhận diện ứng dụng đang focus (`coding`, `meeting`, `design`, `terminal`, `browser`, `media`) và gợi ý hành động nhanh 1 chạm ngay trên viên thuốc & `Ctrl+K`.
2. **Smart Clipboard Action Detector (Zero-Secret Safe)**: Tự phân tích nội dung vừa sao chép (`hex_color`, `url`, `json`, `file_path`, `error_trace`, `timestamp`) và hiển thị thẻ hành động nhanh (ô màu thật, mở URL, pretty-print JSON, lưu vào Ghi chú) — luôn chạy **sau** bộ lọc bảo mật bỏ qua tuyệt đối API key (`sk-`, `ghp_`, `github_pat_`, `AKIA`, `Bearer `, `BEGIN PRIVATE KEY`).
3. **Live Activity Priority Stack**: Hàng đợi thẻ hoạt động ưu tiên (`P0` AI Alert → `P1` Smart Clipboard [tự ẩn khi bật Zen Mode] → `P2` Lịch họp / Pomodoro chạy & tạm dừng / LAN Drop → `P3` Nhạc / Ngữ cảnh), hỗ trợ lăn chuột hoặc nút `1/N` ngay trên viên thuốc, không bao giờ mất thông báo.
4. **Workflow Macros Engine (1-Click Routines)**: Kịch bản đa bước tùy biến lưu bền vững (`macros.json`), đi kèm 4 kịch bản mẫu (`Deep Work`, `Meeting Shield`, `Dev Mode`, `Capture + OCR -> Note`), kích hoạt từ tab **Công cụ → Macros**, `Ctrl+K` hoặc Webhook `POST /macro/run`.
5. **Adaptive Zero-Idle Performance Engine**: Kiến trúc Rust module hóa (`state.rs`, `commands/*`, `runtime/*`, `services/*`, `platform/*`), hit-test tự thích ứng theo khoảng cách chuột (`35ms`–`350ms`), giảm tải telemetry khi ẩn, và lazy-load `pdf-lib` (438 kB không nạp lúc khởi động).

## Tính năng Cốt lõi & Điều khiển Nhanh
- **Media + LRCLIB Lyrics + WASAPI FFT Visualizer**: Điều khiển nhạc gốc (WinRT SMTC / AppleScript / MPRIS), sóng nhạc thật 16 cột, đồng bộ YouTube Extension (`POST /media/sync`), kéo âm lượng & độ sáng mượt, popup pin Bluetooth.
- **AI Monitor & Session Watcher**: Quét tiến trình AI thực tế, probe Ollama / LM Studio, theo dõi phiên Codex/Claude/Cursor, bật/tắt thông báo theo từng loại & từng AI, chuông ting-ting + nhấp nháy + Quick Reply.
- **Tiện ích & Đời sống**: Pomodoro bền vững trong Rust, Ghi chú + File Tray (kéo thả & ghim ảnh), Chụp màn hình + Chú thích + OCR, LAN Drop, Dev Ports & Docker Manager, Voice Memos, Thời tiết & Lịch họp ICS, Quản lý đa màn hình, Command Palette (`Ctrl+K`), Zen Mode an toàn (không tự chạy Timer, không tắt loa tổng).
- **Local Webhook (`127.0.0.1:47821`, fallback `:47822`)**:
  - `GET /health`
  - `GET /macros`
  - `POST /macro/run` (`{"id":"macro-meeting-shield"}` hoặc `{"name":"..."}`)
  - `POST /ai`
  - `POST /media/sync`

## Phím tắt nhanh
- `Ctrl + Shift + I` / `Ctrl + I`: Ẩn/hiện hoặc mở rộng Dynamic Island
- `Ctrl + K`: Mở Command Palette (tìm lệnh, Macro, Gợi ý ngữ cảnh, máy tính nhanh)

## Chạy & Đóng gói
```powershell
pnpm install
pnpm tauri:dev      # Chạy chế độ phát triển
pnpm tauri:build    # Tạo ứng dụng và bộ cài trong src-tauri/target/release/
```

Trên Windows, mở `CHAY_AXIOM_RUST.bat` để chạy bản Portable trong `release/`. Nếu thiếu bản Portable, trình khởi chạy tìm bản Rust đã build, sau đó mới thử chế độ phát triển.

| Bản Windows | Tệp phát hành |
| --- | --- |
| Portable | `release/Axiom-Island-Rust-3.1.0-Portable.exe` |
| Setup | `release/Axiom-Island-Rust-3.1.0-Setup.exe` |
| MSI | `release/Axiom-Island-Rust-3.1.0.msi` |
