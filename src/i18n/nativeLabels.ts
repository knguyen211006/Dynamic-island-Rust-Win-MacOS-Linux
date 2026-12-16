import type { ClipboardItem, ContextActionSuggestion, LiveActivityCard, NoteEntry, WorkflowMacro } from '../types';
import { label, tr, type Lang } from './index';

// Rust emits these labels as text. Translate only the known system values.
const weather = new Map([
  ['Quang đãng', 'Clear'], ['Ít mây', 'Partly cloudy'], ['Sương mù', 'Fog'],
  ['Mưa phùn', 'Drizzle'], ['Có mưa', 'Rain'], ['Có tuyết', 'Snow'],
  ['Mưa rào', 'Showers'], ['Mưa dông', 'Thunderstorms'], ['Nhiều mây', 'Cloudy'],
]);

export function weatherLabel(lang: Lang, condition: string) {
  return lang === 'en' ? weather.get(condition) ?? condition : condition;
}

export function meetingTitle(lang: Lang, title: string) {
  if (lang === 'en' && title === 'Cuộc họp mới') return 'New meeting';
  if (lang === 'en' && title === 'Sự kiện lịch') return 'Calendar event';
  return title;
}

// The welcome note uses note-{timestamp}. User-created IDs have an extra sequence number.
const welcomeText = 'Mọi ghi chú được lưu tự động xuống ổ đĩa bằng Rust Core.\nBạn có thể ghim, sửa hoặc xuất ra file .md bất cứ lúc nào.';

export function noteForDisplay(lang: Lang, note: Pick<NoteEntry, 'id' | 'title' | 'content'>) {
  if (lang !== 'en' || !/^note-\d+$/.test(note.id)) return note;
  return {
    title: note.title === 'Ghi chú nhanh — Axiom Rust' ? 'Quick notes — Axiom Rust' : note.title,
    content: note.content === welcomeText
      ? 'Rust Core automatically saves your notes to disk.\nPin, edit or export them as Markdown at any time.'
      : note.content,
  };
}

const alertDefaults = new Map([
  ['Cần xác nhận từ bạn', 'Your approval is needed'],
  ['Cho phép áp dụng bản vá lọc thông báo AI trên 3 hệ điều hành?',
    'Apply the AI notification filter patch on all three operating systems?'],
  ['Hoàn tất đồng bộ Chặng 2', 'Phase 2 sync complete'],
  ['Notes, Shelf, Clipboard, Life Hub & PDF Offline đã lưu đĩa an toàn',
    'Notes, Shelf, Clipboard, Life Hub and Offline PDF were saved to disk.'],
  ['Cảnh báo cổng Webhook bận', 'Webhook port in use'],
  ['Đã tự chuyển dự phòng để chạy song song không xung đột', 'Switched to a backup port to avoid conflicts.'],
  ['Kiểm tra nhanh từ Axiom Island Rust', 'Quick test from Axiom Island Rust'],
]);

export function alertText(lang: Lang, text: string, agent?: string): string {
  if (lang === 'vi') return text;
  if (agent) {
    switch (text) {
      case agent + ' đang chờ bạn phản hồi': return agent + ' is waiting for your reply';
      case agent + ' gặp lỗi': return agent + ' encountered an error';
      case agent + ' đang xử lý': return agent + ' is working';
      case agent + ' đã hoàn thành tác vụ': return agent + ' finished the task';
      case agent + ' vừa cập nhật tiến trình': return agent + ' sent a progress update';
    }
  }
  return alertDefaults.get(text) ?? text;
}

export function clipboardPreview(lang: Lang, item: ClipboardItem) {
  if (item.kind === 'image') return item.preview.replace(/^(Ảnh|Image) /, tr(lang, 'Ảnh ', 'Image '));
  if (item.kind === 'file' && item.filePaths?.length) {
    return item.filePaths.map(path => path.split(/[\\/]/).pop() || path).join(', ');
  }
  return item.preview || item.text.slice(0, 60);
}

export function meetingSource(lang: Lang, source: string) {
  return source === 'ics' ? 'ICS' : tr(lang, 'Cục bộ', 'Local');
}

const clipLabels = new Map([
  ['Color', 'Màu'], ['Link', 'Liên kết'], ['File path', 'Đường dẫn tệp'],
  ['Timestamp', 'Mốc thời gian'], ['Error trace', 'Chi tiết lỗi'],
]);

export function liveTitle(lang: Lang, card: LiveActivityCard, agent?: string): string {
  if (card.kind === 'ai_alert') return alertText(lang, card.title, agent);
  if (card.kind === 'meeting') return meetingTitle(lang, card.title);
  if (card.kind === 'smart_clip' && lang === 'vi') return clipLabels.get(card.title) ?? card.title;
  if (card.kind === 'pomodoro' && card.title === 'Focus') return tr(lang, 'Tập trung', 'Focus');
  return card.title;
}

const macroNames = new Map([
  ['macro-deep-work', 'Tập trung cao độ'], ['macro-meeting-shield', 'Bảo mật cuộc họp'],
  ['macro-dev-mode', 'Chế độ lập trình'], ['macro-capture-ocr-note', 'Chụp + OCR + Ghi chú'],
]);

export function macroName(lang: Lang, macro: WorkflowMacro) {
  return lang === 'vi' && macro.builtin ? macroNames.get(macro.id) ?? macro.name : macro.name;
}

const suggestions = new Map([
  ['note', label('Ghi chú nhanh', 'Quick note')], ['notes', label('Mở ghi chú', 'Open notes')],
  ['terminal', label('Mở Dev Radar', 'Open Dev Radar')], ['shelf', label('Mở kệ tệp', 'Open Shelf')],
  ['pomodoro', label('Tập trung 25 phút', 'Focus for 25 min')],
  ['clipboard', label('Mở bảng nhớ tạm', 'Open clipboard')],
  ['bookmark', label('Lưu vào ghi chú', 'Save to notes')], ['media', label('Điều khiển nhạc', 'Media controls')],
]);

export function suggestionLabel(lang: Lang, item: ContextActionSuggestion) {
  return suggestions.get(item.actionType)?.[lang] ?? item.label;
}

const categories = new Map([
  ['coding', 'Lập trình'], ['terminal', 'Dòng lệnh'], ['meeting', 'Cuộc họp'], ['design', 'Thiết kế'],
  ['media', 'Đa phương tiện'], ['browser', 'Trình duyệt'], ['personal', 'Cá nhân'], ['other', 'Khác'], ['code', 'Mã'], ['work', 'Công việc'],
]);

export function categoryLabel(lang: Lang, category: string) {
  return lang === 'vi' ? categories.get(category) ?? category : category;
}

export function studioError(error: unknown): string {
  const message = String(error);
  if (message.includes('Cần cài tesseract')) return 'Install Tesseract OCR on macOS or Linux.';
  if (message.startsWith('Cần cài grim')) return 'Install grim (Wayland) or gnome-screenshot/scrot (X11).';
  if (message.startsWith('screencapture thất bại')) return 'Allow Screen Recording in System Settings.';
  if (message === 'Không lấy được kích thước màn hình') return 'Could not read the screen dimensions.';
  if (message === 'Dữ liệu ảnh ghim không hợp lệ') return 'Invalid image data.';
  return message.replace(/^Không thể tạo cửa sổ ghim: /, 'Could not open pinned window: ');
}

const lifeDefaults = new Map([
  ['hab-gym:Tập thể dục 20p', 'Exercise for 20 minutes'], ['hab-read:Đọc 10 trang sách', 'Read 10 pages'],
  ['hab-sleep:Ngủ trước 12h', 'Go to bed before midnight'], ['cd-tet:Tết Nguyên Đán 2027', 'Lunar New Year 2027'],
  ['food:Cơm tấm', 'Broken rice'], ['food:Bún bò Huế', 'Hue beef noodles'], ['food:Phở bò', 'Beef pho'],
  ['food:Bún đậu mắm tôm', 'Noodles with tofu and shrimp paste'], ['food:Mì cay', 'Spicy noodles'], ['food:Gà rán', 'Fried chicken'],
]);

export function lifeLabel(lang: Lang, value: string, id = 'food') {
  return lang === 'en' ? lifeDefaults.get(id + ':' + value) ?? value : value;
}
