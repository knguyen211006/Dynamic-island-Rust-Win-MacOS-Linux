import { TAB_PRESETS } from '../tabs';
import { useSyncExternalStore } from 'react';
import { pushSpectrum } from '../audio/spectrumStore';
import { createBridgeListeners, rustBridge } from '../bridge';
import type {
  AiMonitorSnapshot, AppSettings, CompanionExtStatus, ControlCenterState, InitialSnapshot,
  LanShareSession, LifeDataState, LyricsSnapshot, MediaSnapshot, SelfMetricsSnapshot, TelemetrySnapshot,
} from '../types';

export interface IslandStoreState extends InitialSnapshot {
  initial?: InitialSnapshot;
  ramHistory: number[];
}

const EMPTY_TELEMETRY: TelemetrySnapshot = {
  platform: 'windows',
  arch: 'x86_64',
  hostname: 'Desktop',
  cpuPercent: 0,
  coreLoads: [],
  memoryUsedGb: 0,
  memoryTotalGb: 0,
  memoryPercent: 0,
  uptimeSeconds: 0,
  netRxBytesPerSec: 0,
  netTxBytesPerSec: 0,
  timestamp: 0,
};

const EMPTY_SELF: SelfMetricsSnapshot = {
  rustPid: 0,
  rustCoreRamMb: 0,
  webviewRamMb: 0,
  totalRamMb: 0,
  rustCpuPercent: 0,
  electronDetected: false,
  electronRamMb: 0,
  electronProcessCount: 0,
  webhookPort: 47821,
  backendTickMs: 0,
  uptimeSec: 0,
  timestamp: 0,
};

const EMPTY_MEDIA: MediaSnapshot = {
  title: '',
  artist: '',
  album: '',
  sourceApp: '',
  artworkUrl: null,
  positionSec: 0,
  durationSec: 0,
  state: 'unavailable',
  updatedAt: 0,
};

const EMPTY_LYRICS: LyricsSnapshot = {
  trackKey: '',
  status: 'idle',
  synced: false,
  source: 'lrclib',
  lines: [],
};

const EMPTY_AI: AiMonitorSnapshot = {
  settings: {
    monitoringEnabled: true,
    bellEnabled: true,
    flashEnabled: true,
    notifyWaiting: true,
    notifyDone: true,
    notifyError: true,
    mutedAgents: [],
  },
  agents: [],
  alerts: [],
  activeAlert: null,
  queuedAlertCount: 0,
  totalRequests: 0,
  lastScanAt: 0,
};

const EMPTY_LIFE: LifeDataState = {
  monthlyBudgetVnd: 5_000_000,
  expenses: [],
  habits: [],
  countdowns: [],
  spinnerOptions: [],
  tallies: [],
  waterGarden: { goalMl: 2000, cupMl: 250, logsByDate: {} },
};

const EMPTY_CC: ControlCenterState = {
  volumePercent: 0,
  muted: false,
  brightnessPercent: null,
  batteryPercent: null,
  batteryCharging: false,
  wifiConnected: false,
  wifiSsid: '',
  bluetoothEnabled: false,
  bluetoothDevices: [],
  audioOutputs: [],
  caffeineActive: false,
  hideFromCapture: false,
  zenMode: false,
};

const EMPTY_SETTINGS: AppSettings = {
  language: 'vi',
  theme: 'cyan',
  appearanceMode: 'dark',
  soundEffects: true,
  clipboardSkipSecrets: true,
  aiFilters: EMPTY_AI.settings,
  displayStyle: 'pill',
  position: 'center',
  petType: 'puff',
  autoHideFullscreen: true,
  smartFullscreenPerMonitor: true,
  enabledTabs: [...TAB_PRESETS.pro],
  uiPreset: 'pro',
  showWeatherInIdle: true,
  weatherCity: 'Ho Chi Minh City',
  calendarIcsUrl: '',
  activeMonitorIndex: 0,
};

const EMPTY_LAN_SHARE: LanShareSession = {
  active: false,
  url: '',
  fileName: '',
  filePath: '',
  expiresAt: 0,
};

const EMPTY_COMPANION: CompanionExtStatus = {
  hasBundledExtension: false,
  extensionDir: '',
  watchersActive: false,
  watchedSources: [],
};

const defaults: IslandStoreState = {
  initial: undefined,
  telemetry: EMPTY_TELEMETRY,
  selfMetrics: EMPTY_SELF,
  ramHistory: [],
  media: EMPTY_MEDIA,
  lyrics: EMPTY_LYRICS,
  aiMonitor: EMPTY_AI,
  notes: [],
  shelf: [],
  clipboard: [],
  life: EMPTY_LIFE,
  settings: EMPTY_SETTINGS,
  controlCenter: EMPTY_CC,
  weather: null,
  meetings: [],
  displays: [],
  lanShare: EMPTY_LAN_SHARE,
  voiceMemos: [],
  companion: EMPTY_COMPANION,
  context: {
    activeApp: { processName: '', windowTitle: '', category: '', pid: null, updatedAt: 0 },
    suggestions: [],
  },
  smartClipboard: null,
  pomodoro: { running: false, totalSec: 1500, remainingSec: 1500, updatedAt: 0, label: 'Focus' },
  macros: [],
  liveStack: [],
  dataDir: '',
  logs: [],
};

let state = defaults;
const listeners = new Set<() => void>();
// Preserve updates (including explicit nulls) received while Rust builds the snapshot.
let pending: Partial<IslandStoreState> | undefined;

function update(patch: Partial<IslandStoreState>) {
  if (pending) Object.assign(pending, patch);
  state = { ...state, ...patch };
  listeners.forEach((listener) => listener());
}

function subscribe(listener: () => void) {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

/** Select a primitive or a stable reference so unrelated events skip rendering. */
export function useIslandSelector<T>(selector: (state: IslandStoreState) => T): T {
  return useSyncExternalStore(subscribe, () => selector(state));
}

export function setControlCenterState(next: ControlCenterState) {
  update({ controlCenter: next });
}

function connect() {
  const { on, dispose } = createBridgeListeners();
  const changes: Partial<IslandStoreState> = {};
  pending = changes;
  on(rustBridge.onTelemetry, (telemetry) => update({ telemetry }));
  on(rustBridge.onSelfMetrics, (selfMetrics) => update({
    selfMetrics,
    ramHistory: [...state.ramHistory.slice(-59), selfMetrics.totalRamMb],
  }));
  on(rustBridge.onMedia, (media) => update({ media }));
  on(rustBridge.onLyrics, (lyrics) => update({ lyrics }));
  on(rustBridge.onAiMonitor, (aiMonitor) => update({ aiMonitor }));
  on(rustBridge.onNotes, (notes) => update({ notes }));
  on(rustBridge.onShelf, (shelf) => update({ shelf }));
  on(rustBridge.onClipboard, (clipboard) => update({ clipboard }));
  on(rustBridge.onLife, (life) => update({ life }));
  on(rustBridge.onSettings, (settings) => update({ settings: { ...EMPTY_SETTINGS, ...settings } }));
  on(rustBridge.onControlCenter, setControlCenterState);
  on(rustBridge.onAudioSpectrum, pushSpectrum);
  on(rustBridge.onWeather, (weather) => update({ weather }));
  on(rustBridge.onMeetings, (meetings) => update({ meetings }));
  on(rustBridge.onDisplays, (displays) => update({ displays }));
  on(rustBridge.onLanShare, (lanShare) => update({ lanShare }));
  on(rustBridge.onVoiceMemos, (voiceMemos) => update({ voiceMemos }));
  on(rustBridge.onLog, (entry) => update({ logs: [entry, ...state.logs].slice(0, 80) }));
  on(rustBridge.onContextUpdate, (context) => update({ context }));
  on(rustBridge.onSmartClipboardUpdate, (smartClipboard) => update({ smartClipboard }));
  on(rustBridge.onPomodoroUpdate, (pomodoro) => update({ pomodoro }));
  on(rustBridge.onMacrosUpdate, (macros) => update({ macros }));
  on(rustBridge.onLiveStackUpdate, (liveStack) => update({ liveStack }));

  void rustBridge.getInitialSnapshot().then((initial) => {
    if (pending !== changes) return;
    pending = undefined;
    const latestLogs = changes.logs ?? [];
    const seen = new Set(latestLogs.map((entry) => entry.id));
    update({
      ...defaults,
      ...initial,
      initial,
      settings: { ...EMPTY_SETTINGS, ...initial.settings },
      ...changes,
      logs: [...latestLogs, ...initial.logs.filter((entry) => !seen.has(entry.id))].slice(0, 80),
      ramHistory: [initial.selfMetrics.totalRamMb, ...changes.ramHistory ?? []].slice(-60),
    });
  }).catch((error) => {
    if (pending !== changes) return;
    pending = undefined;
    console.warn('Initial Island snapshot unavailable', error);
  });

  return () => {
    pending = undefined;
    dispose();
  };
}

let users = 0;
let disconnect: (() => void) | undefined;

export function initIslandStore(): () => void {
  users++;
  // React StrictMode runs setup, cleanup, then setup again in the same turn.
  queueMicrotask(() => {
    if (users && !disconnect) disconnect = connect();
  });
  let released = false;
  return () => {
    if (released) return;
    released = true;
    if (--users === 0) {
      disconnect?.();
      disconnect = undefined;
    }
  };
}
