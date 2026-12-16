import { useIslandSelector } from '../store/islandStore';

export type Lang = 'vi' | 'en';
export type Label = Readonly<Record<Lang, string>>;

export function useLang(): Lang {
  return useIslandSelector((s) => s.settings.language);
}

export function tr(lang: Lang, vi: string, en: string): string {
  return lang === 'vi' ? vi : en;
}

export function label(vi: string, en: string): Label {
  return { vi, en };
}

export const UI = {
  tabs: {
    media: label('Nhạc', 'Music'),
    ai: label('AI', 'AI'),
    notes: label('Ghi chú', 'Notes'),
    life: label('Đời sống', 'Life'),
    shelf: label('Kệ tệp', 'Shelf'),
    tools: label('Công cụ', 'Tools'),
    system: label('Hệ thống', 'System'),
  },
  actions: {
    close: label('Đóng', 'Close'),
    dismiss: label('Bỏ qua', 'Dismiss'),
    copy: label('Sao chép', 'Copy'),
    save: label('Lưu', 'Save'),
    delete: label('Xóa', 'Delete'),
    previous: label('Trước', 'Previous'),
    next: label('Sau', 'Next'),
    pause: label('Tạm dừng', 'Pause'),
    switchTab: label('Chuyển tab', 'Switch tab'),
    openMonitor: label('Mở màn hình theo dõi Rust', 'Open Rust Monitor'),
    muteAgent: label('Tắt chuông cho AI này', 'Mute this agent'),
    unmuteAgent: label('Bật lại chuông cho AI này', 'Unmute this agent'),
    focusApp: label('Đưa cửa sổ ứng dụng lên trước', 'Focus app window'),
  },
  status: {
    waiting: label('Chờ phản hồi', 'Waiting'),
    thinking: label('Đang xử lý', 'Thinking'),
    done: label('Hoàn thành', 'Done'),
    error: label('Lỗi', 'Error'),
    bell: label('Chuông', 'Bell'),
    flash: label('Nháy viền', 'Flash'),
    failed: label('Thao tác thất bại', 'Action failed'),
    copyFailed: label('Không sao chép được', 'Copy failed'),
    on: label('BẬT', 'ON'),
    off: label('TẮT', 'OFF'),
  },
  playback: {
    playing: label('Đang phát', 'Playing'),
    paused: label('Tạm dừng', 'Paused'),
    stopped: label('Đã dừng', 'Stopped'),
    unavailable: label('Không khả dụng', 'Unavailable'),
  },
  empty: {
    media: label('Chưa có nhạc đang phát', 'Nothing playing'),
    lyrics: label('Chưa có lời đồng bộ cho bài hiện tại', 'No synced lyrics for this track'),
    notes: label('Nhấn “Tạo ghi chú” để bắt đầu', 'Select “New note” to get started'),
    untitled: label('Không tiêu đề', 'Untitled'),
    ports: label('Không có cổng TCP đang lắng nghe khớp bộ lọc', 'No listening TCP ports match the filter'),
    docker: label('Không tìm thấy container hoặc Docker chưa chạy', 'No containers found or Docker is offline'),
  },
  notes: {
    newTitle: label('Ghi chú mới', 'New note'),
    exported: label('Đã xuất Markdown', 'Markdown exported'),
    exportFailed: label('Không thể xuất Markdown', 'Markdown export failed'),
  },
} as const satisfies Record<string, Record<string, Label>>;

export function alertStatus(lang: Lang, status: string): string {
  switch (status) {
    case 'waiting': case 'thinking': case 'done': case 'error': return UI.status[status][lang];
    default: return status;
  }
}
