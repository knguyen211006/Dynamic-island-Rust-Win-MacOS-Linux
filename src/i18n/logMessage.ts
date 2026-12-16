import type { Lang } from './index';
import { alertText, weatherLabel } from './nativeLabels';

// Match only the templates emitted by Rust. File paths, replies and other payloads stay intact.
const prefixes = new Map([
  ['Khởi động Axiom Island Rust Chặng 2 (Dữ liệu lưu tại ', 'Axiom Island Rust started (data folder: '],
  ['Native Rust HTTP Webhook lắng nghe tại ', 'Native Rust HTTP webhook listening at '],
  ['Bluetooth âm thanh kết nối: ', 'Bluetooth audio connected: '],
  ['Đã lưu cài đặt (', 'Settings saved ('], ['Xuất PDF Offline -> ', 'Exported offline PDF -> '],
  ['Chụp màn hình gốc (', 'Captured screen ('], ['Phản hồi alert ', 'Reply to alert '],
  ['Đổi trạng thái tắt chuông cho AI ', 'Toggled mute for agent '],
  ['Chuyển Island sang màn hình #', 'Moved Island to display #'],
  ['Mở cửa sổ ghim ảnh nổi (', 'Opened pinned image ('],
  ['Chụp màn hình vào Studio (', 'Captured screen in Studio ('],
  ['Lưu ảnh chỉnh sửa -> ', 'Saved edited image -> '], ['LAN Drop đang chia sẻ: ', 'LAN Drop sharing: '],
  ['Cập nhật v3.1.0: mở ', 'Update v3.1.0: opened '], ['Tạo ghi chú mới (', 'Created note ('],
  ['Xuất Markdown -> ', 'Exported Markdown -> '],
]);

const commands = new Map([
  ['Khởi động cùng hệ thống', 'Launch at startup'], ['Caffeine (Giữ màn hình sáng)', 'Caffeine (keep awake)'],
  ['Ẩn khi quay/chia sẻ màn hình', 'Hide from capture'], ['Chế độ Zen (ẩn thông báo nổi)', 'Zen Mode (hide popups)'],
  ['Chuyển đầu ra âm thanh', 'Change audio output'], ['Mở thư mục Extension đi kèm', 'Open bundled extension folder'],
]);
const results = new Map([
  ['BẬT', 'ON'], ['TẮT', 'OFF'], ['thất bại', 'failed'], ['không hỗ trợ chuyển trực tiếp', 'direct switching unavailable'],
]);

export function logMessage(lang: Lang, text: string): string {
  if (lang === 'vi') return text;
  switch (text) {
    case 'Đã chép mục Clipboard vào bộ nhớ tạm OS': return 'Copied item to system clipboard';
    case 'Đã dừng LAN Drop': return 'LAN Drop stopped';
    case 'Thông báo thử bị bộ lọc chặn (đúng quy tắc filter hiện tại)': return 'Current filters blocked the test alert';
  }
  for (const [prefix, translation] of prefixes) {
    if (text.startsWith(prefix)) return translation + text.slice(prefix.length);
  }
  const result = text.match(/^(.+) -> (OK|BẬT|TẮT|thất bại|không hỗ trợ chuyển trực tiếp)$/);
  if (result) {
    const [, command, value] = result;
    const title = commands.get(command) ?? command.replace(/^Mở cài đặt hệ thống /, 'Open system settings ');
    return title + ' -> ' + (results.get(value) ?? value);
  }
  const test = text.match(/^Bắn thử Ting-Ting (.+?): (.+)$/);
  if (test) return 'Test Ting-Ting ' + test[1] + ': ' + alertText(lang, test[2]);
  const alert = text.match(/^(\[.+?\]) (.+?) — (.+)$/);
  if (alert) return alert[1] + ' ' + alert[2] + ' — ' + alertText(lang, alert[3], alert[2]);
  const weather = text.match(/^Thời tiết (.+) \((.+)\)$/);
  if (weather) return 'Weather ' + weather[1] + ' (' + weatherLabel(lang, weather[2]) + ')';
  return text
    .replace(/^Bộ lọc AI \(đã lưu đĩa\): Chờ=(\w+) [|] Xong=(\w+) [|] Lỗi=(\w+) [|] Chuông=(\w+)$/,
      'Saved AI filters: Waiting=$1 | Done=$2 | Error=$3 | Bell=$4')
    .replace(/^Kiểm tra cập nhật: hiện tại (.+) [|] mới nhất (.+) \(có bản mới\)$/, 'Current $1 | Latest $2 (update available)')
    .replace(/^Kiểm tra cập nhật: hiện tại (.+) [|] mới nhất (.+) \(mới nhất\)$/, 'Current $1 | Latest $2 (up to date)')
    .replace(/^Đồng bộ lịch họp: (\d+) sự kiện$/, 'Calendar events synced: $1')
    .replace(/^OCR Offline trích xuất (\d+) ký tự$/, 'Characters extracted with offline OCR: $1')
    .replace(/^Lưu ghi âm mới \(tổng (\d+) bản\)$/, 'Saved recording ($1 total)')
    .replace(/^Thêm (\d+) tệp vào Kệ tệp$/, 'Files added to Shelf: $1')
    .replace(/^Kéo thả OS vào Kệ tệp: thêm (\d+) mục \(tổng (\d+) đường dẫn\)$/, 'Shelf drop: $1 added ($2 paths)');
}
