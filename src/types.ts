export interface TelemetrySnapshot {
  platform: string;
  arch: string;
  hostname: string;
  cpuPercent: number;
  coreLoads: number[];
  memoryUsedGb: number;
  memoryTotalGb: number;
  memoryPercent: number;
  uptimeSeconds: number;
  netRxBytesPerSec: number;
  netTxBytesPerSec: number;
  timestamp: number;
}

export interface ActiveAppInfo {
  processName: string; windowTitle: string; pid: number | null; category: string; updatedAt: number;
}
export interface ContextActionSuggestion {
  id: string; label: string; actionType: string; payload: string;
}
export interface ContextSnapshot {
  activeApp: ActiveAppInfo; suggestions: ContextActionSuggestion[];
}
export interface SmartClipboardCard {
  id: string; kind: string; title: string; subtitle: string; rawValue: string;
  formattedValue: string | null; primaryActionLabel: string; createdAt: number; expiresAt: number;
}
export interface PomodoroState {
  running: boolean; totalSec: number; remainingSec: number; label: string; updatedAt: number;
}
export type MacroStep =
  | { type: 'setCaffeine' | 'setHideFromCapture' | 'setZenMode'; value: boolean }
  | { type: 'mediaCommand' | 'openUrl' | 'switchTab'; value: string }
  | { type: 'startPomodoro' | 'delayMs'; value: number }
  | { type: 'stopPomodoro' | 'captureOcrToNote' };
export interface WorkflowMacro {
  id: string; name: string; description: string; icon: string; builtin: boolean; steps: MacroStep[];
}
export interface LiveActivityCard {
  id: string; kind: string; priority: number; title: string; subtitle: string;
  badge: string | null; actionable: boolean;
}
export interface SelfMetricsSnapshot {
  hitTestIntervalMs?: number;
  rustPid: number;
  rustCoreRamMb: number;
  webviewRamMb: number;
  totalRamMb: number;
  rustCpuPercent: number;
  electronDetected: boolean;
  electronRamMb: number;
  electronProcessCount: number;
  webhookPort: number;
  backendTickMs: number;
  uptimeSec: number;
  timestamp: number;
}

export interface MediaSnapshot {
  title: string;
  artist: string;
  album: string;
  sourceApp: string;
  artworkUrl?: string | null;
  positionSec: number;
  durationSec: number;
  state: 'playing' | 'paused' | 'stopped' | 'unavailable';
  updatedAt: number;
}

export interface LyricLine {
  timeSec: number;
  text: string;
}

export interface LyricsSnapshot {
  trackKey: string;
  status: 'idle' | 'loading' | 'found' | 'not_found';
  synced: boolean;
  source: string;
  lines: LyricLine[];
}

export interface AiAgentInfo {
  id: string;
  name: string;
  category: string;
  status: string;
  source: string;
  pid?: number | null;
  processCount: number;
  memoryMb: number;
  model?: string | null;
  message?: string | null;
  requestCount: number;
  updatedAt: number;
}

export interface AiAlertItem {
  id: string;
  agentId: string;
  agentName: string;
  title: string;
  message: string;
  status: string;
  severity: string;
  sound: boolean;
  flash: boolean;
  actionable: boolean;
  decision?: string | null;
  replyText?: string | null;
  createdAt: number;
  read: boolean;
}

export interface AiFilterSettings {
  monitoringEnabled: boolean;
  bellEnabled: boolean;
  flashEnabled: boolean;
  notifyWaiting: boolean;
  notifyDone: boolean;
  notifyError: boolean;
  mutedAgents: string[];
}

export interface AiMonitorSnapshot {
  settings: AiFilterSettings;
  agents: AiAgentInfo[];
  alerts: AiAlertItem[];
  activeAlert: AiAlertItem | null;
  queuedAlertCount: number;
  totalRequests: number;
  lastScanAt: number;
}

export interface NoteEntry {
  id: string;
  title: string;
  content: string;
  pinned: boolean;
  createdAt: number;
  updatedAt: number;
}

export interface ShelfFileItem {
  id: string;
  name: string;
  path: string;
  sizeBytes: number;
  extension: string;
  isDirectory: boolean;
  addedAt: number;
}

export interface ClipboardItem {
  kind?: 'text' | 'link' | 'image' | 'file';
  imageDataUrl?: string | null;
  imagePath?: string | null;
  filePaths?: string[];
  id: string;
  text: string;
  preview: string;
  category: string;
  pinned: boolean;
  copiedAt: number;
}

export interface ExpenseEntry {
  id: string;
  amountVnd: number;
  note: string;
  createdAt: number;
}

export interface HabitEntry {
  id: string;
  name: string;
  completedDates: string[];
}

export interface CountdownEvent {
  id: string;
  title: string;
  targetDateIso: string;
}

export interface TallyCounter {
  id: string;
  name: string;
  count: number;
}

export interface WaterGardenState {
  goalMl: number;
  cupMl: number;
  logsByDate: Record<string, number>;
}

export interface LifeDataState {
  monthlyBudgetVnd: number;
  expenses: ExpenseEntry[];
  habits: HabitEntry[];
  countdowns: CountdownEvent[];
  spinnerOptions: string[];
  tallies: TallyCounter[];
  waterGarden: WaterGardenState;
}

export interface AppSettings {
  language: 'vi' | 'en';
  theme: 'cyan' | 'emerald' | 'amber' | 'rose';
  appearanceMode: 'dark' | 'light';
  soundEffects: boolean;
  clipboardSkipSecrets: boolean;
  aiFilters: AiFilterSettings;
  displayStyle: 'pill' | 'notch';
  position: 'left' | 'center' | 'right';
  petType: 'none' | 'puff' | 'fox' | 'bear' | 'mochi' | 'axolotl';
  autoHideFullscreen: boolean;
  smartFullscreenPerMonitor?: boolean;
  enabledTabs?: string[];
  uiPreset?: 'minimal' | 'standard' | 'pro' | 'custom';
  showWeatherInIdle: boolean;
  weatherCity: string;
  calendarIcsUrl: string;
  activeMonitorIndex: number;
}

export interface MonitorLogEntry {
  id: number;
  timestamp: number;
  category: string;
  message: string;
}

export interface AudioOutputDevice {
  id: string;
  name: string;
  isDefault: boolean;
}

export interface BluetoothDeviceInfo {
  id: string;
  name: string;
  connected: boolean;
  batteryPercent: number | null;
  isAudio: boolean;
}

export interface ControlCenterState {
  volumePercent: number;
  muted: boolean;
  brightnessPercent: number | null;
  batteryPercent: number | null;
  batteryCharging: boolean;
  wifiConnected: boolean;
  wifiSsid: string;
  bluetoothEnabled: boolean;
  bluetoothDevices: BluetoothDeviceInfo[];
  audioOutputs: AudioOutputDevice[];
  caffeineActive: boolean;
  hideFromCapture: boolean;
  zenMode: boolean;
}

export interface UpdateCheckResult {
  currentVersion: string;
  latestVersion: string;
  hasUpdate: boolean;
  releaseUrl: string;
  notes: string;
}

export interface WeatherInfo {
  city: string;
  tempC: number;
  condition: string;
  code: number;
  humidity: number;
  rainAlert: boolean;
  updatedAt: number;
}

export interface CalendarMeeting {
  id: string;
  title: string;
  startAt: number;
  endAt: number;
  joinUrl?: string | null;
  source: 'ics' | 'local';
}

export interface DisplayInfo {
  index: number;
  name: string;
  width: number;
  height: number;
  x: number;
  y: number;
  isPrimary: boolean;
  isActive: boolean;
}

export interface LanShareSession {
  active: boolean;
  url: string;
  fileName: string;
  filePath: string;
  expiresAt: number;
}

export interface ListeningPortInfo {
  port: number;
  pid: number;
  processName: string;
  address: string;
}

export interface DockerContainerInfo {
  id: string;
  name: string;
  image: string;
  status: string;
  running: boolean;
}

export interface VoiceMemoEntry {
  id: string;
  title: string;
  filePath: string;
  durationSec: number;
  createdAt: number;
}

export interface CompanionExtStatus {
  hasBundledExtension: boolean;
  extensionDir: string;
  watchersActive: boolean;
  watchedSources: string[];
}

export interface ScreenshotCaptureResult {
  filePath: string;
  dataUrl: string;
  width: number;
  height: number;
}

export interface InitialSnapshot {
  context: ContextSnapshot;
  smartClipboard: SmartClipboardCard | null;
  pomodoro: PomodoroState;
  macros: WorkflowMacro[];
  liveStack: LiveActivityCard[];
  controlCenter: ControlCenterState;
  telemetry: TelemetrySnapshot;
  selfMetrics: SelfMetricsSnapshot;
  media: MediaSnapshot;
  lyrics: LyricsSnapshot;
  aiMonitor: AiMonitorSnapshot;
  notes: NoteEntry[];
  shelf: ShelfFileItem[];
  clipboard: ClipboardItem[];
  life: LifeDataState;
  settings: AppSettings;
  dataDir: string;
  logs: MonitorLogEntry[];
  weather: WeatherInfo | null;
  meetings: CalendarMeeting[];
  displays: DisplayInfo[];
  lanShare: LanShareSession;
  voiceMemos: VoiceMemoEntry[];
  companion: CompanionExtStatus;
}
