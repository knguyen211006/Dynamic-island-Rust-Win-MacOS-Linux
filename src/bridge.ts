import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow';
import type {
  ContextSnapshot, SmartClipboardCard, PomodoroState, WorkflowMacro, LiveActivityCard,
  AiAlertItem,
  BluetoothDeviceInfo,
  CalendarMeeting,
  CompanionExtStatus,
  ControlCenterState,
  DisplayInfo,
  DockerContainerInfo,
  LanShareSession,
  ListeningPortInfo,
  ScreenshotCaptureResult,
  UpdateCheckResult,
  AiFilterSettings,
  AiMonitorSnapshot,
  AppSettings,
  ClipboardItem,
  InitialSnapshot,
  LifeDataState,
  LyricsSnapshot,
  MediaSnapshot,
  MonitorLogEntry,
  NoteEntry,
  SelfMetricsSnapshot,
  ShelfFileItem,
  TelemetrySnapshot,
  VoiceMemoEntry,
  WeatherInfo,
} from './types';

export function getWindowLabel(): string {
  try {
    return getCurrentWebviewWindow().label;
  } catch {
    return 'monitor';
  }
}

/**
 * Native OS file-drag state over the Island window (Tauri swallows HTML5 drag events
 * when native drag-drop is enabled, so we also listen to the webview drag-drop event).
 */
export async function onNativeDragState(cb: (over: boolean) => void): Promise<UnlistenFn> {
  try {
    return await getCurrentWebviewWindow().onDragDropEvent((event) => {
      const t = event.payload.type;
      if (t === 'enter' || t === 'over') cb(true);
      else cb(false);
    });
  } catch {
    return () => {};
  }
}

// Tauri can finish registering a listener after its React effect has unmounted.
export function createBridgeListeners() {
  const cleanups: UnlistenFn[] = [];
  let disposed = false;

  function on<Args extends unknown[]>(
    register: (handler: (...args: Args) => void) => Promise<UnlistenFn>,
    handler: (...args: Args) => void,
  ) {
    void register((...args) => {
      if (!disposed) handler(...args);
    }).then((off) => {
      if (disposed) off();
      else cleanups.push(off);
    }).catch((error) => console.warn('Bridge listener failed', error));
  }

  function dispose() {
    disposed = true;
    for (const off of cleanups) off();
  }

  return { on, dispose };
}

export const rustBridge = {
  smartClipDismiss: (id: string) => invoke<void>('smart_clip_dismiss', { id }),
  smartClipExecute: (id: string, action: string) => invoke<string>('smart_clip_execute', { id, action }),
  pomodoroControl: (action: 'start' | 'pause' | 'reset' | 'toggle', minutes?: number) =>
    invoke<PomodoroState>('pomodoro_control', { action, minutes: minutes ?? null }),
  macroList: () => invoke<WorkflowMacro[]>('macro_list'),
  macroSave: (macroItem: WorkflowMacro) => invoke<WorkflowMacro[]>('macro_save', { macroItem }),
  macroDelete: (id: string) => invoke<WorkflowMacro[]>('macro_delete', { id }),
  macroRun: (id: string) => invoke<string>('macro_run', { id }),
  liveStackDismiss: (id: string) => invoke<LiveActivityCard[]>('live_stack_dismiss', { id }),
  onContextUpdate: (cb: (data: ContextSnapshot) => void) =>
    listen<ContextSnapshot>('context-update', e => cb(e.payload)),
  onSmartClipboardUpdate: (cb: (data: SmartClipboardCard | null) => void) =>
    listen<SmartClipboardCard | null>('smart-clipboard-update', e => cb(e.payload)),
  onPomodoroUpdate: (cb: (data: PomodoroState) => void) =>
    listen<PomodoroState>('pomodoro-update', e => cb(e.payload)),
  onMacrosUpdate: (cb: (data: WorkflowMacro[]) => void) =>
    listen<WorkflowMacro[]>('macros-update', e => cb(e.payload)),
  onLiveStackUpdate: (cb: (data: LiveActivityCard[]) => void) =>
    listen<LiveActivityCard[]>('live-stack-update', e => cb(e.payload)),
  onSwitchTab: (cb: (data: string) => void) =>
    listen<string>('switch-tab', e => cb(e.payload)),
  getInitialSnapshot: () => invoke<InitialSnapshot>('get_initial_snapshot'),
  mediaCommand: (command: 'toggle' | 'previous' | 'next') =>
    invoke<boolean>('media_command', { command }),
  focusApp: (appHint: string, pidHint?: number | null) =>
    invoke<boolean>('focus_app', { appHint, pidHint: pidHint ?? null }),
  setPointerPassthrough: (ignore: boolean) =>
    invoke<void>('set_pointer_passthrough', { ignore }),
  reportIslandBounds: (x: number, y: number, width: number, height: number, expanded: boolean) =>
    invoke<void>('report_island_bounds', { x, y, width, height, expanded }),
  captureScreenshot: () => invoke<string>('capture_screenshot'),

  // AI Monitor
  aiUpdateFilters: (settings: AiFilterSettings) =>
    invoke<void>('ai_update_filters', { settings }),
  aiToggleMuteAgent: (agentName: string) =>
    invoke<void>('ai_toggle_mute_agent', { agentName }),
  aiTestAlert: (status: 'waiting' | 'done' | 'error', agent?: string) =>
    invoke<void>('ai_test_alert', { status, agent: agent ?? null }),
  aiRespondAlert: (alertId: string, decision: string, replyText?: string) =>
    invoke<void>('ai_respond_alert', { alertId, decision, replyText: replyText ?? null }),
  aiDismissAlert: () => invoke<void>('ai_dismiss_alert'),

  // Notes
  notesCreate: (title?: string, content?: string) =>
    invoke<string>('notes_create', { title: title ?? null, content: content ?? null }),
  notesUpdate: (id: string, title: string, content: string) =>
    invoke<boolean>('notes_update', { id, title, content }),
  notesTogglePin: (id: string) => invoke<boolean>('notes_toggle_pin', { id }),
  notesDelete: (id: string) => invoke<boolean>('notes_delete', { id }),
  notesExportMd: (id: string) => invoke<string>('notes_export_md', { id }),

  // Shelf
  shelfCopyFile: (path: string) => invoke<boolean>('shelf_copy_file', { path }),
  shelfStartDrag: (path: string) => invoke<'dragged' | 'copied'>('shelf_start_drag', { path }),
  shelfReadFileDataUrl: (path: string) => invoke<string>('shelf_read_file_data_url', { path }),
  shelfSaveConvertedFile: (sourcePath: string, targetExt: 'png' | 'jpg' | 'webp' | 'pdf', bytes: number[]) =>
    invoke<string>('shelf_save_converted_file', { sourcePath, targetExt, bytes }),
  shelfAddPaths: (paths: string[]) => invoke<number>('shelf_add_paths', { paths }),
  shelfOpen: (path: string) => invoke<boolean>('shelf_open', { path }),
  shelfReveal: (path: string) => invoke<boolean>('shelf_reveal', { path }),
  shelfRemove: (id: string) => invoke<void>('shelf_remove', { id }),
  shelfClear: () => invoke<void>('shelf_clear'),

  // Clipboard
  clipCopyItem: (id: string) => invoke<boolean>('clip_copy_item', { id }),
  writeClipboardText: (text: string) => invoke<boolean>('write_clipboard_text', { text }),
  clipTogglePin: (id: string) => invoke<void>('clip_toggle_pin', { id }),
  clipRemove: (id: string) => invoke<void>('clip_remove', { id }),
  clipClear: () => invoke<void>('clip_clear'),

  // Life, Settings, Exports
  lifeUpdate: (life: LifeDataState) => invoke<void>('life_update', { life }),
  settingsUpdate: (settings: AppSettings) => invoke<void>('settings_update', { settings }),
  saveBinaryExport: (filename: string, bytes: number[]) =>
    invoke<string>('save_binary_export', { filename, bytes }),
  openDataDir: () => invoke<boolean>('open_data_dir'),
  getAutoLaunch: () => invoke<boolean>('get_auto_launch'),
  setAutoLaunch: (enable: boolean) => invoke<boolean>('set_auto_launch', { enable }),

  // Control Center (v2.1)
  getControlCenterState: () => invoke<ControlCenterState>('get_control_center_state'),
  setVolume: (percent: number) => invoke<ControlCenterState>('set_volume', { percent }),
  toggleMute: () => invoke<ControlCenterState>('toggle_mute'),
  // Rust param is `device_id` (camelCase `deviceId`); `id` sent too so either signature binds.
  setAudioOutput: (deviceId: string) =>
    invoke<ControlCenterState>('set_audio_output', { deviceId, id: deviceId }),
  setBrightness: (percent: number) => invoke<ControlCenterState>('set_brightness', { percent }),
  setCaffeine: (enable: boolean) => invoke<ControlCenterState>('set_caffeine', { enable }),
  setHideFromCapture: (enable: boolean) =>
    invoke<ControlCenterState>('set_hide_from_capture', { enable }),
  setZenMode: (enable: boolean) => invoke<ControlCenterState>('set_zen_mode', { enable }),
  openOsSettings: (section: 'wifi' | 'bluetooth' | 'sound' | 'display') =>
    invoke<boolean>('open_os_settings', { section }),
  checkForUpdates: () => invoke<UpdateCheckResult>('check_for_updates'),
  openExternalUrl: (url: string) => invoke<boolean>('open_external_url', { url }),

  // v2.2 Weather & Calendar
  weatherRefresh: (city?: string) =>
    invoke<WeatherInfo>('weather_refresh', { city: city ?? null }),
  calendarRefresh: (icsUrl?: string) =>
    invoke<CalendarMeeting[]>('calendar_refresh', { icsUrl: icsUrl ?? null }),
  calendarAddMeeting: (title: string, startAt: number, endAt: number, joinUrl?: string) =>
    invoke<CalendarMeeting[]>('calendar_add_meeting', {
      title,
      startAt,
      endAt,
      joinUrl: joinUrl ?? null,
    }),
  calendarAddNaturalReminder: (text: string) =>
    invoke<CalendarMeeting[]>('calendar_add_natural_reminder', { text }),
  calendarSnoozeMeeting: (id: string, minutes: number) =>
    invoke<CalendarMeeting[]>('calendar_snooze_meeting', { id, minutes }),
  calendarRemoveMeeting: (id: string) =>
    invoke<CalendarMeeting[]>('calendar_remove_meeting', { id }),

  // v2.2 Multi-Monitor & Display
  listDisplays: () => invoke<DisplayInfo[]>('list_displays'),
  selectDisplay: (index: number) => invoke<DisplayInfo[]>('select_display', { index }),

  // v2.2 Region Snip, Annotate, Floating Pin, Offline OCR
  captureScreenForEditor: () => invoke<ScreenshotCaptureResult>('capture_screen_for_editor'),
  saveAnnotatedPng: (dataUrl: string) => invoke<string>('save_annotated_png', { dataUrl }),
  pinImageWindow: (dataUrl: string, width?: number, height?: number) =>
    invoke<string>('pin_image_window', {
      dataUrl,
      width: width ?? null,
      height: height ?? null,
    }),
  getPinnedImage: (pinId: string) => invoke<string | null>('get_pinned_image', { pinId }),
  runOcrDataUrl: (dataUrl: string) => invoke<string>('run_ocr_data_url', { dataUrl }),

  // v2.2 LAN Drop
  lanShareStart: (filePath: string) => invoke<LanShareSession>('lan_share_start', { filePath }),
  lanShareStop: () => invoke<LanShareSession>('lan_share_stop'),

  // v2.2 Dev Radar
  devListPorts: () => invoke<ListeningPortInfo[]>('dev_list_ports'),
  devKillPid: (pid: number) => invoke<boolean>('dev_kill_pid', { pid }),
  devListDocker: () => invoke<DockerContainerInfo[]>('dev_list_docker'),
  devDockerAction: (id: string, action: 'start' | 'stop' | 'restart') =>
    invoke<boolean>('dev_docker_action', { id, action }),

  // v2.2 AI Watchers & Companion Extension
  companionGetStatus: () => invoke<CompanionExtStatus>('companion_get_status'),
  companionOpenExtensionDir: () => invoke<boolean>('companion_open_extension_dir'),

  // v2.2 Auto-Update Download & Voice Memo
  downloadAndLaunchUpdate: (url?: string) =>
    invoke<string>('download_and_launch_update', { url: url ?? null }),
  voiceMemoSave: (title: string, bytes: number[], durationSec: number) =>
    invoke<VoiceMemoEntry[]>('voice_memo_save', { title, bytes, durationSec }),
  voiceMemoDelete: (id: string) => invoke<VoiceMemoEntry[]>('voice_memo_delete', { id }),
  voiceMemoReveal: (id: string) => invoke<boolean>('voice_memo_reveal', { id }),

  // Window control
  triggerIslandMode: (mode: 'idle' | 'compact' | 'expanded') =>
    invoke<void>('trigger_island_mode', { mode }),
  toggleIslandVisibility: () => invoke<boolean>('toggle_island_visibility'),
  quitApp: () => invoke<void>('quit_app'),
  openMonitorWindow: () => invoke<void>('open_monitor_window'),
  closeCurrentWindow: async () => {
    try {
      await getCurrentWebviewWindow().close();
    } catch {
      // Ignore if window already closed
    }
  },

  // Events
  onTelemetry: (cb: (data: TelemetrySnapshot) => void): Promise<UnlistenFn> =>
    listen<TelemetrySnapshot>('telemetry-update', (e) => cb(e.payload)),
  onSelfMetrics: (cb: (data: SelfMetricsSnapshot) => void): Promise<UnlistenFn> =>
    listen<SelfMetricsSnapshot>('self-metrics-update', (e) => cb(e.payload)),
  onMedia: (cb: (data: MediaSnapshot) => void): Promise<UnlistenFn> =>
    listen<MediaSnapshot>('media-update', (e) => cb(e.payload)),
  onLyrics: (cb: (data: LyricsSnapshot) => void): Promise<UnlistenFn> =>
    listen<LyricsSnapshot>('lyrics-update', (e) => cb(e.payload)),
  onAiMonitor: (cb: (data: AiMonitorSnapshot) => void): Promise<UnlistenFn> =>
    listen<AiMonitorSnapshot>('ai-monitor-update', (e) => cb(e.payload)),
  onAiAlert: (cb: (data: AiAlertItem) => void): Promise<UnlistenFn> =>
    listen<AiAlertItem>('ai-alert-triggered', (e) => cb(e.payload)),
  onNotes: (cb: (data: NoteEntry[]) => void): Promise<UnlistenFn> =>
    listen<NoteEntry[]>('notes-update', (e) => cb(e.payload)),
  onShelf: (cb: (data: ShelfFileItem[]) => void): Promise<UnlistenFn> =>
    listen<ShelfFileItem[]>('shelf-update', (e) => cb(e.payload)),
  onClipboard: (cb: (data: ClipboardItem[]) => void): Promise<UnlistenFn> =>
    listen<ClipboardItem[]>('clipboard-update', (e) => cb(e.payload)),
  onLife: (cb: (data: LifeDataState) => void): Promise<UnlistenFn> =>
    listen<LifeDataState>('life-update', (e) => cb(e.payload)),
  onSettings: (cb: (data: AppSettings) => void): Promise<UnlistenFn> =>
    listen<AppSettings>('settings-update', (e) => cb(e.payload)),
  onLog: (cb: (data: MonitorLogEntry) => void): Promise<UnlistenFn> =>
    listen<MonitorLogEntry>('monitor-log', (e) => cb(e.payload)),
  onIslandSetMode: (cb: (mode: 'idle' | 'compact' | 'expanded') => void): Promise<UnlistenFn> =>
    listen<'idle' | 'compact' | 'expanded'>('island-set-mode', (e) => cb(e.payload)),
  onIslandToggleExpand: (cb: () => void): Promise<UnlistenFn> =>
    listen('island-toggle-expand', () => cb()),
  onIslandOpenClipboard: (cb: () => void): Promise<UnlistenFn> =>
    listen('island-open-clipboard', () => cb()),
  onIslandCollapse: (cb: () => void): Promise<UnlistenFn> =>
    listen('island-collapse', () => cb()),
  onControlCenter: (cb: (data: ControlCenterState) => void): Promise<UnlistenFn> =>
    listen<ControlCenterState>('control-center-update', (e) => cb(e.payload)),
  onAudioSpectrum: (cb: (bands: number[]) => void): Promise<UnlistenFn> =>
    listen<number[]>('audio-spectrum', (e) => cb(e.payload)),
  onBluetoothPopup: (cb: (dev: BluetoothDeviceInfo) => void): Promise<UnlistenFn> =>
    listen<BluetoothDeviceInfo>('bluetooth-popup', (e) => cb(e.payload)),
  onOpenCommandPalette: (cb: () => void): Promise<UnlistenFn> =>
    listen('island-open-command-palette', () => cb()),
  onShelfDropped: (cb: (data: { count: number; paths: string[] }) => void): Promise<UnlistenFn> =>
    listen<{ count: number; paths: string[] }>('shelf-dropped', (e) => cb(e.payload)),
  onWeather: (cb: (data: WeatherInfo) => void): Promise<UnlistenFn> =>
    listen<WeatherInfo>('weather-update', (e) => cb(e.payload)),
  onMeetings: (cb: (data: CalendarMeeting[]) => void): Promise<UnlistenFn> =>
    listen<CalendarMeeting[]>('meetings-update', (e) => cb(e.payload)),
  onReminderDue: (cb: (meeting: CalendarMeeting) => void): Promise<UnlistenFn> =>
    listen<CalendarMeeting>('reminder-due', (e) => cb(e.payload)),
  onDisplays: (cb: (data: DisplayInfo[]) => void): Promise<UnlistenFn> =>
    listen<DisplayInfo[]>('displays-update', (e) => cb(e.payload)),
  onLanShare: (cb: (data: LanShareSession) => void): Promise<UnlistenFn> =>
    listen<LanShareSession>('lan-share-update', (e) => cb(e.payload)),
  onVoiceMemos: (cb: (data: VoiceMemoEntry[]) => void): Promise<UnlistenFn> =>
    listen<VoiceMemoEntry[]>('voice-memos-update', (e) => cb(e.payload)),
};
