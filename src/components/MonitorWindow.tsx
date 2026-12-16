import {
  Activity,
  AudioLines,
  Bell,
  BellOff,
  Bluetooth,
  BookOpen,
  Bot,
  ClipboardList,
  Coffee,
  Cpu,
  Droplets,
  EyeOff,
  ExternalLink,
  FolderOpen,
  FolderUp,
  Gauge,
  Maximize2,
  MoonStar,
  Music2,
  Power,
  Radio,
  ShieldCheck,
  Sparkles,
  Terminal,
  Volume2,
  VolumeX,
  Wifi,
  Zap,
} from 'lucide-react';
import { useEffect, useMemo } from 'react';
import { rustBridge } from '../bridge';
import { tr, UI, useLang, type Lang } from '../i18n';
import { logMessage } from '../i18n/logMessage';
import { useIslandSelector } from '../store/islandStore';
import { AudioSpectrumCanvas } from './AudioSpectrumCanvas';

const FILTERS = [
  ['notifyWaiting', UI.status.waiting], ['notifyDone', UI.status.done], ['notifyError', UI.status.error],
  ['bellEnabled', UI.status.bell], ['flashEnabled', UI.status.flash],
] as const;

function fmtClock(ts: number, lang: Lang): string {
  return new Date(ts).toLocaleTimeString(tr(lang, 'vi-VN', 'en-US'), {
    hourCycle: 'h23',
    hour: '2-digit',
    minute: '2-digit',
    second: '2-digit',
  });
}

function fmtBytes(bps: number): string {
  if (bps < 1024) return `${bps} B/s`;
  if (bps < 1024 * 1024) return `${(bps / 1024).toFixed(1)} KB/s`;
  return `${(bps / (1024 * 1024)).toFixed(2)} MB/s`;
}

function todayIso(): string {
  const d = new Date();
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
}

export function MonitorWindow() {
  const telemetry = useIslandSelector((s) => s.telemetry);
  const selfMetrics = useIslandSelector((s) => s.selfMetrics);
  const ramHistory = useIslandSelector((s) => s.ramHistory);
  const media = useIslandSelector((s) => s.media);
  const aiMonitor = useIslandSelector((s) => s.aiMonitor);
  const noteCount = useIslandSelector((s) => s.notes.length);
  const shelfCount = useIslandSelector((s) => s.shelf.length);
  const clipboardCount = useIslandSelector((s) => s.clipboard.length);
  const life = useIslandSelector((s) => s.life);
  const controlCenter = useIslandSelector((s) => s.controlCenter);
  const dataDir = useIslandSelector((s) => s.dataDir);
  const logs = useIslandSelector((s) => s.logs);
  const settings = useIslandSelector((s) => s.settings);
  const active = useIslandSelector((s) => s.context.activeApp.processName);
  const depth = useIslandSelector((s) => s.liveStack.length);
  const lang = useLang();

  useEffect(() => {
    document.documentElement.dataset.appearance = settings.appearanceMode;
    document.documentElement.dataset.theme = settings.theme;
    document.body.dataset.appearance = settings.appearanceMode;
    document.body.dataset.theme = settings.theme;
  }, [settings.appearanceMode, settings.theme]);

  const logRows = useMemo(() => logs.map((entry) => ({
    ...entry,
    time: fmtClock(entry.timestamp, lang),
    message: logMessage(lang, entry.message),
  })), [logs, lang]);
  const electronBaselineMb = selfMetrics.electronDetected ? selfMetrics.electronRamMb : 195.0;
  const ramDeltaPct =
    electronBaselineMb > 0
      ? Math.round(((electronBaselineMb - selfMetrics.totalRamMb) / electronBaselineMb) * 100)
      : 0;
  const ramDeltaLabel =
    ramDeltaPct > 0
      ? `-${ramDeltaPct}% RAM`
      : ramDeltaPct < 0
        ? `+${Math.abs(ramDeltaPct)}% RAM`
        : '0% RAM';
  const ramDeltaClass =
    ramDeltaPct > 0 ? 'kpi-value green' : ramDeltaPct < 0 ? 'kpi-value amber' : 'kpi-value';

  const todayWater = life.waterGarden.logsByDate[todayIso()] ?? 0;

  const maxHist = Math.max(100, ...ramHistory, selfMetrics.totalRamMb + 15);
  const sparkPoints = ramHistory
    .map((val, idx) => {
      const x = ramHistory.length <= 1 ? 0 : (idx / (ramHistory.length - 1)) * 280;
      const y = 52 - (val / maxHist) * 46;
      return `${x.toFixed(1)},${y.toFixed(1)}`;
    })
    .join(' ');

  const toggleFilter = (
    key: typeof FILTERS[number][0],
  ) => {
    void rustBridge.aiUpdateFilters({
      ...aiMonitor.settings,
      [key]: !aiMonitor.settings[key],
    });
  };

  return (
    <div
      className={`monitor-root theme-${settings.theme} appearance-${settings.appearanceMode}`}
      data-appearance={settings.appearanceMode}
      data-theme={settings.theme}
      lang={lang}
    >
      <header className="mon-header">
        <div>
          <div className="mon-badge-row">
            <span className="rust-pill">TAURI v2 + RUST CORE</span>
            <span className="phase-pill">v3.1.0</span>
            <span className="pid-pill">PID #{selfMetrics.rustPid}</span>
          </div>
          <h1>Axiom Island Rust — {tr(lang, 'Màn hình theo dõi trực tiếp', 'Live Monitor')}</h1>
          <p className="mon-sub">
            Webhook <code>http://127.0.0.1:{selfMetrics.webhookPort}/ai</code> • {tr(lang, 'Lưu đĩa tại', 'Data folder')}{' '}
            <code>{dataDir || 'app_data_dir'}</code>
          </p>
        </div>

        <div className="mon-quick-actions">
          <button className="mon-btn" onClick={() => void rustBridge.toggleIslandVisibility()}>
            <EyeOff size={14} /> {tr(lang, 'Ẩn / Hiện Island', 'Show / hide Island')}
          </button>
          <button className="mon-btn" onClick={() => void rustBridge.openDataDir()}>
            <FolderOpen size={14} /> {tr(lang, 'Kho JSON', 'JSON folder')}
          </button>
          <button
            className="mon-btn primary"
            onClick={() => void rustBridge.triggerIslandMode('expanded')}
          >
            <Maximize2 size={14} /> {tr(lang, 'Mở rộng Island', 'Expand Island')}
          </button>
          <button
            className="mon-btn danger"
            onClick={() => void rustBridge.quitApp()}
          >
            <Power size={14} /> {tr(lang, 'Tắt hẳn App', 'Quit app')}
          </button>
        </div>
      </header>

      <section className="kpi-grid">
        <div className="kpi-card accent">
          <div className="kpi-label">
            <Zap size={14} /> {tr(lang, 'RAM gốc của Rust Core', 'Rust Core RAM (native)')}
          </div>
          <div className="kpi-value">{selfMetrics.rustCoreRamMb.toFixed(1)} MB</div>
          <div className="kpi-sub">
            {tr(lang, 'Giao diện WebView2', 'WebView2 UI')}: {selfMetrics.webviewRamMb.toFixed(1)} MB • {tr(lang, 'Tổng', 'Total')}:{' '}
            <strong>{selfMetrics.totalRamMb.toFixed(1)} MB</strong>
          </div>
        </div>

        <div className="kpi-card">
          <div className="kpi-label">
            <Gauge size={14} /> {tr(lang, 'So sánh với Electron v1.3.0', 'Compared with Electron v1.3.0')}
          </div>
          <div className={ramDeltaClass}>{ramDeltaLabel}</div>
          <div className="kpi-sub">
            {selfMetrics.electronDetected
              ? `${tr(lang, 'Electron đang chạy', 'Live Electron')}: ${selfMetrics.electronRamMb.toFixed(1)} MB (${selfMetrics.electronProcessCount} ${tr(lang, 'tiến trình', selfMetrics.electronProcessCount === 1 ? 'process' : 'processes')})`
              : `${tr(lang, 'Mốc chuẩn Electron v1.3.0', 'Electron v1.3.0 baseline')}: ~${electronBaselineMb.toFixed(0)} MB`}
          </div>
        </div>

        <div className="kpi-card">
          <div className="kpi-label">
            <Cpu size={14} /> {tr(lang, 'Hiệu năng tiến trình Rust', 'Rust process performance')}
          </div>
          <div className="kpi-value">{selfMetrics.rustCpuPercent.toFixed(1)}% CPU</div>
          <div className="kpi-sub">
            {tr(lang, 'Chu kỳ xử lý', 'Backend tick')}: {selfMetrics.backendTickMs.toFixed(1)} ms • {tr(lang, 'Đã chạy', 'Uptime')}: {selfMetrics.uptimeSec}s
            <br />{tr(lang, 'Dò con trỏ', 'Adaptive hit test')} {selfMetrics.hitTestIntervalMs ?? '—'} ms · Live Stack {depth}
            <br />{tr(lang, 'Ứng dụng', 'Foreground')} · {active || '—'}
          </div>
        </div>

        <div className="kpi-card">
          <div className="kpi-label">
            <Activity size={14} /> {tr(lang, 'Toàn hệ thống', 'System overview')} ({telemetry.platform}/{telemetry.arch})
          </div>
          <div className="kpi-value">{telemetry.cpuPercent.toFixed(1)}%</div>
          <div className="kpi-sub">
            RAM {telemetry.memoryUsedGb.toFixed(1)}/{telemetry.memoryTotalGb.toFixed(1)} GB • ↓
            {fmtBytes(telemetry.netRxBytesPerSec)}
          </div>
        </div>
      </section>

      <section className="phase2-strip">
        <div className="p2-pill">
          <BookOpen size={13} /> {tr(lang, 'Ghi chú lưu đĩa', 'Saved notes')}: <strong>{noteCount}</strong>
        </div>
        <div className="p2-pill">
          <FolderUp size={13} /> {tr(lang, 'Tệp trên kệ', 'Files on Shelf')}: <strong>{shelfCount}</strong>
        </div>
        <div className="p2-pill">
          <ClipboardList size={13} /> {tr(lang, 'Bảng nhớ tạm (arboard)', 'Clipboard (arboard)')}: <strong>{clipboardCount}</strong>
        </div>
        <div className="p2-pill">
          <Droplets size={13} /> {tr(lang, 'Vườn nước hôm nay', 'Water today')}: <strong>{todayWater} / {life.waterGarden.goalMl} ml</strong>
        </div>
      </section>

      <section className="phase2-strip">
        <div className="p2-pill">
          <Wifi size={13} /> Wi-Fi:{' '}
          <strong>{controlCenter.wifiConnected ? controlCenter.wifiSsid || tr(lang, 'Đã kết nối', 'Connected') : tr(lang, 'Ngoại tuyến', 'Offline')}</strong>
        </div>
        <div className="p2-pill">
          <Bluetooth size={13} /> Bluetooth:{' '}
          <strong>
            {controlCenter.bluetoothEnabled
              ? `${controlCenter.bluetoothDevices.filter((d) => d.connected).length} ${tr(lang, 'kết nối', 'connected')}`
              : tr(lang, 'Tắt', 'Off')}
          </strong>
        </div>
        <div className="p2-pill">
          {controlCenter.muted ? <VolumeX size={13} /> : <Volume2 size={13} />} {tr(lang, 'Âm lượng / Sáng', 'Volume / brightness')}:{' '}
          <strong>
            {controlCenter.muted ? tr(lang, 'Tắt tiếng', 'Muted') : `${controlCenter.volumePercent}%`} •{' '}
            {controlCenter.brightnessPercent !== null ? `${controlCenter.brightnessPercent}%` : tr(lang, 'Không có', 'N/A')}
          </strong>
        </div>
        <div className="p2-pill">
          <Coffee size={13} /> {tr(lang, 'Trạng thái', 'Status')}:{' '}
          <strong className="mon-flags">
            {controlCenter.caffeineActive && <span title={tr(lang, 'Caffeine đang bật', 'Caffeine is on')}>☕</span>}
            {controlCenter.hideFromCapture && <ShieldCheck size={12} />}
            {controlCenter.zenMode && <MoonStar size={12} />}
            {!controlCenter.caffeineActive &&
              !controlCenter.hideFromCapture &&
              !controlCenter.zenMode &&
              tr(lang, 'Bình thường', 'Normal')}
          </strong>
        </div>
      </section>

      <section className="mon-main-grid">
        <div className="mon-card">
          <div className="card-head">
            <h2>
              <Activity size={15} /> {tr(lang, 'Biểu đồ RAM thực tế (60 giây gần nhất)', 'RAM usage (last 60 seconds)')}
            </h2>
            <span className="muted-tag">{tr(lang, 'Tổng Rust + WebView2', 'Rust + WebView2 total')}</span>
          </div>
          <div className="spark-box">
            <svg viewBox="0 0 280 56" preserveAspectRatio="none">
              <polyline fill="none" stroke="#38bdf8" strokeWidth="2.2" points={sparkPoints} />
            </svg>
          </div>
          <div className="compare-bars">
            <div className="bar-row">
              <span>Rust Core + WebView2</span>
              <div className="bar-track">
                <div
                  className="bar-fill cyan"
                  style={{ width: `${Math.min(100, (selfMetrics.totalRamMb / 260) * 100)}%` }}
                />
              </div>
              <strong>{selfMetrics.totalRamMb.toFixed(1)} MB</strong>
            </div>
            <div className="bar-row">
              <span>Electron v1.3.0 {selfMetrics.electronDetected ? tr(lang, '(Thực tế)', '(Live)') : tr(lang, '(Mốc)', '(Baseline)')}</span>
              <div className="bar-track">
                <div
                  className="bar-fill rose"
                  style={{ width: `${Math.min(100, (electronBaselineMb / 260) * 100)}%` }}
                />
              </div>
              <strong>{electronBaselineMb.toFixed(1)} MB</strong>
            </div>
          </div>

          <div className="media-live-strip">
            <Music2 size={15} className="accent-icon" />
            <div className="media-live-text">
              <strong>{media.title || UI.empty.media[lang]}</strong>
              <span>
                {media.artist || tr(lang, 'Trình phát hệ thống sẵn sàng', 'System player ready')} • {UI.playback[media.state][lang]}
              </span>
            </div>
            <div className="mon-fft-box" title={tr(lang, 'Phổ âm thanh trực tiếp', 'Live audio spectrum')}>
              <AudioLines size={12} className="accent-icon" />
              <AudioSpectrumCanvas
                width={92}
                height={26}
                barCount={12}
                active={media.state === 'playing'}
              />
            </div>
          </div>
        </div>

        <div className="mon-card">
          <div className="card-head">
            <h2>
              <Bot size={15} /> {tr(lang, 'Bộ lọc thông báo AI & Kiểm thử Ting-Ting', 'AI notification filters & Ting-Ting tests')}
            </h2>
            <span className="muted-tag">{aiMonitor.agents.length} {tr(lang, 'AI đang chạy', aiMonitor.agents.length === 1 ? 'active agent' : 'active agents')}</span>
          </div>

          <div className="filter-chips-grid">
            {FILTERS.map(([key, title]) => (
              <button key={key} className={aiMonitor.settings[key] ? 'chip on' : 'chip'} onClick={() => toggleFilter(key)}>
                {title[lang]}: {aiMonitor.settings[key] ? UI.status.on[lang] : UI.status.off[lang]}
              </button>
            ))}
          </div>

          <div className="test-buttons-row">
            <button className="mon-btn accent" onClick={() => void rustBridge.aiTestAlert('waiting')}>
              <Sparkles size={13} /> {tr(lang, 'Thử: AI hỏi lại', 'Test waiting')}
            </button>
            <button className="mon-btn" onClick={() => void rustBridge.aiTestAlert('done')}>
              <Radio size={13} /> {tr(lang, 'Thử: Hoàn thành', 'Test done')}
            </button>
            <button className="mon-btn" onClick={() => void rustBridge.aiTestAlert('error')}>
              {tr(lang, 'Thử: Lỗi', 'Test error')}
            </button>
          </div>

          <div className="agents-scroll">
            {aiMonitor.agents.map((ag) => {
              const muted = aiMonitor.settings.mutedAgents.some(
                (m) => m.toLowerCase() === ag.name.toLowerCase(),
              );
              return (
                <div key={ag.id} className="agent-row">
                  <span className="agent-dot" />
                  <span className="agent-name">
                    {ag.name} {ag.model ? `(${ag.model})` : ''}
                  </span>
                  <span className="agent-mem">
                    {ag.processCount} {tr(lang, 'tiến trình', ag.processCount === 1 ? 'process' : 'processes')} • {ag.memoryMb.toFixed(0)} MB
                  </span>
                  <button
                    className={`mini-icon ${muted ? 'muted' : ''}`}
                    title={muted ? UI.actions.unmuteAgent[lang] : UI.actions.muteAgent[lang]}
                    onClick={() => void rustBridge.aiToggleMuteAgent(ag.name)}
                  >
                    {muted ? <BellOff size={13} /> : <Bell size={13} />}
                  </button>
                  <button
                    className="mini-icon"
                    title={UI.actions.focusApp[lang]}
                    onClick={() => void rustBridge.focusApp(ag.name, ag.pid)}
                  >
                    <ExternalLink size={13} />
                  </button>
                </div>
              );
            })}
          </div>
        </div>
      </section>

      <section className="mon-card log-card">
        <div className="card-head">
          <h2>
            <Terminal size={15} /> {tr(lang, 'Luồng sự kiện Rust Core theo thời gian thực', 'Live Rust Core events')}
          </h2>
          <span className="muted-tag">{logs.length} {tr(lang, 'sự kiện', logs.length === 1 ? 'event' : 'events')}</span>
        </div>
        <div className="log-list">
          {logRows.map((entry) => (
            <div key={entry.id} className="log-row">
              <span className="log-time">{entry.time}</span>
              <span className={`log-cat cat-${entry.category}`}>{entry.category.toUpperCase()}</span>
              <span className="log-msg">{entry.message}</span>
            </div>
          ))}
        </div>
      </section>
    </div>
  );
}
