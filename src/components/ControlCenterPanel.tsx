import {
  Activity,
  BatteryCharging,
  BatteryFull,
  BatteryLow,
  BatteryMedium,
  Bluetooth,
  BluetoothConnected,
  Camera,
  ChevronRight,
  Coffee,
  Cpu,
  Download,
  EyeOff,
  FolderOpen,
  HardDrive,
  Monitor,
  MonitorOff,
  Moon,
  MoonStar,
  Plug,
  Power,
  RefreshCw,
  Rocket,
  ShieldCheck,
  Sun,
  SunMedium,
  Volume1,
  Volume2,
  VolumeX,
  Wifi,
  WifiOff,
  type LucideIcon,
} from 'lucide-react';
import { useEffect, useRef, useState, type ReactNode } from 'react';
import { tr, UI, useLang } from '../i18n';
import { TabVisibility } from './TabVisibility';
import { rustBridge } from '../bridge';
import type {
  AppSettings,
  ControlCenterState,
  DisplayInfo,
  SelfMetricsSnapshot,
  TelemetrySnapshot,
  UpdateCheckResult,
} from '../types';

interface Props {
  cc: ControlCenterState;
  onCc: (next: ControlCenterState) => void;
  telemetry: TelemetrySnapshot;
  selfMetrics: SelfMetricsSnapshot;
  settings: AppSettings;
  displays: DisplayInfo[];
  onPatchSettings: (patch: Partial<AppSettings>) => void;
  onToast: (msg: string) => void;
}

// ------------------------------------------------------------------ tile

interface TileProps {
  icon: ReactNode;
  label: string;
  sub: string;
  on: boolean;
  chevron?: boolean;
  disabled?: boolean;
  title?: string;
  onClick: () => void;
}

function Tile({ icon, label, sub, on, chevron, disabled, title, onClick }: TileProps) {
  return (
    <button
      className={`cc-tile ${on ? 'on' : ''}`}
      disabled={disabled}
      title={title ?? label}
      onClick={onClick}
    >
      <span className="cc-tile-icon">{icon}</span>
      <span className="cc-tile-text">
        <strong>{label}</strong>
        <small>{sub}</small>
      </span>
      {chevron && <ChevronRight size={14} className="cc-tile-chev" />}
    </button>
  );
}

// ---------------------------------------------------------------- slider

interface SliderProps {
  icon: ReactNode;
  iconTitle: string;
  rangeLabel: string;
  onIconClick: () => void;
  value: number;
  disabled?: boolean;
  hint?: string;
  accentClass?: string;
  onCommit: (percent: number) => void;
  extra?: ReactNode;
}

function CcSlider({
  icon,
  iconTitle,
  rangeLabel,
  onIconClick,
  value,
  disabled,
  hint,
  accentClass,
  onCommit,
  extra,
}: SliderProps) {
  const [local, setLocal] = useState(value);
  const editing = useRef(false);
  const latest = useRef(value);
  const sendTimer = useRef<number | undefined>(undefined);
  const releaseTimer = useRef<number | undefined>(undefined);

  useEffect(
    () => () => {
      window.clearTimeout(sendTimer.current);
      window.clearTimeout(releaseTimer.current);
    },
    [],
  );

  const flush = () => {
    window.clearTimeout(sendTimer.current);
    sendTimer.current = undefined;
    onCommit(latest.current);
  };

  const onChange = (e: React.ChangeEvent<HTMLInputElement>) => {
    const v = Number(e.target.value);
    latest.current = v;
    editing.current = true;
    setLocal(v);
    if (sendTimer.current === undefined) {
      sendTimer.current = window.setTimeout(flush, 80);
    }
    window.clearTimeout(releaseTimer.current);
    releaseTimer.current = window.setTimeout(() => {
      editing.current = false;
      setLocal(latest.current);
    }, 700);
  };

  const shown = disabled ? 0 : editing.current ? local : value;

  return (
    <div className={`cc-slider-row ${disabled ? 'disabled' : ''} ${accentClass ?? ''}`}>
      <button className="cc-slider-icon" title={iconTitle} onClick={onIconClick}>
        {icon}
      </button>
      <input
        type="range"
        aria-label={rangeLabel}
        title={hint ?? rangeLabel}
        min={0}
        max={100}
        step={1}
        value={shown}
        disabled={disabled}
        onChange={onChange}
        onPointerUp={() => {
          if (sendTimer.current !== undefined) flush();
        }}
        style={{ ['--pct' as string]: `${shown}%` }}
      />
      {extra}
      <span className="cc-slider-val">{disabled ? '—' : `${Math.round(shown)}%`}</span>
    </div>
  );
}

// ----------------------------------------------------------------- panel

function batteryIcon(pct: number, charging: boolean): LucideIcon {
  if (charging) return BatteryCharging;
  if (pct >= 70) return BatteryFull;
  if (pct >= 35) return BatteryMedium;
  return BatteryLow;
}

type UpdateUi =
  | { kind: 'idle' }
  | { kind: 'checking' }
  | { kind: 'done'; res: UpdateCheckResult }
  | { kind: 'downloading' }
  | { kind: 'error' };

export function ControlCenterPanel({
  cc,
  onCc,
  telemetry,
  selfMetrics,
  settings,
  displays,
  onPatchSettings,
  onToast,
}: Props) {
  const lang = useLang();
  const status = (value: boolean) => value ? UI.status.on[lang] : UI.status.off[lang];
  const sameMonitor = settings.smartFullscreenPerMonitor ?? true;
  const [autoLaunch, setAutoLaunch] = useState(false);
  const [update, setUpdate] = useState<UpdateUi>({ kind: 'idle' });
  const [shotBusy, setShotBusy] = useState(false);

  useEffect(() => {
    void rustBridge
      .getAutoLaunch()
      .then(setAutoLaunch)
      .catch(() => {});
  }, []);

  const run = (p: Promise<ControlCenterState>) => {
    p.then(onCc).catch(() => onToast(tr(lang, 'Không thực hiện được trên máy này', 'Unavailable on this device')));
  };

  const connectedBt =
    cc.bluetoothDevices.find((d) => d.connected && d.isAudio) ??
    cc.bluetoothDevices.find((d) => d.connected);
  const btSub = !cc.bluetoothEnabled
    ? tr(lang, 'Đã tắt', 'Off')
    : connectedBt
      ? `${connectedBt.name}${connectedBt.batteryPercent !== null ? ` • ${connectedBt.batteryPercent}%` : ''}`
      : tr(lang, 'Chưa kết nối', 'Disconnected');

  const capture = async () => {
    if (shotBusy) return;
    setShotBusy(true);
    try {
      const path = await rustBridge.captureScreenshot();
      onToast(`${tr(lang, 'Đã chụp', 'Captured')} ${path.split(/[\\/]/).pop() ?? path}`);
    } catch {
      onToast(tr(lang, 'Chụp màn hình thất bại', 'Screenshot failed'));
    } finally {
      setShotBusy(false);
    }
  };

  const checkUpdate = async () => {
    if (update.kind === 'checking' || update.kind === 'downloading') return;
    setUpdate({ kind: 'checking' });
    try {
      setUpdate({ kind: 'done', res: await rustBridge.checkForUpdates() });
    } catch {
      setUpdate({ kind: 'error' });
    }
  };

  const downloadUpdate = async (releaseUrl: string) => {
    setUpdate({ kind: 'downloading' });
    try {
      const out = await rustBridge.downloadAndLaunchUpdate(releaseUrl);
      onToast(`${tr(lang, 'Đã tải bộ cài', 'Downloaded installer')} ${out.split(/[\\/]/).pop() ?? out}`);
      setUpdate({ kind: 'idle' });
    } catch {
      onToast(tr(lang, 'Đang mở trang tải bản mới...', 'Opening the download page…'));
      void rustBridge.openExternalUrl(releaseUrl);
      setUpdate({ kind: 'idle' });
    }
  };

  const VolIcon = cc.muted || cc.volumePercent === 0 ? VolumeX : cc.volumePercent < 45 ? Volume1 : Volume2;
  const BatIcon = batteryIcon(cc.batteryPercent ?? 100, cc.batteryCharging);
  const hasBattery = cc.batteryPercent !== null;
  const cpu = Math.round(telemetry.cpuPercent);
  const ramPct = Math.round(telemetry.memoryPercent);

  const activeDispIdx =
    displays.find((d) => d.isActive)?.index ?? settings.activeMonitorIndex ?? 0;

  return (
    <div className="panel-body cc-layout">
      <section className="cc-card">
        <div className="cc-grid">
          <Tile
            icon={cc.wifiConnected ? <Wifi size={16} /> : <WifiOff size={16} />}
            label="Wi-Fi"
            sub={cc.wifiConnected ? cc.wifiSsid || tr(lang, 'Đã kết nối', 'Connected') : tr(lang, 'Chưa kết nối', 'Disconnected')}
            on={cc.wifiConnected}
            chevron
            title={tr(lang, 'Mở cài đặt Wi-Fi của hệ điều hành', 'Open system Wi-Fi settings')}
            onClick={() => void rustBridge.openOsSettings('wifi')}
          />
          <Tile
            icon={connectedBt ? <BluetoothConnected size={16} /> : <Bluetooth size={16} />}
            label="Bluetooth"
            sub={btSub}
            on={cc.bluetoothEnabled}
            chevron
            title={tr(lang, 'Mở cài đặt Bluetooth của hệ điều hành', 'Open system Bluetooth settings')}
            onClick={() => void rustBridge.openOsSettings('bluetooth')}
          />
          <Tile
            icon={<MoonStar size={16} />}
            label={tr(lang, 'Chế độ Zen', 'Zen Mode')}
            sub={cc.zenMode ? tr(lang, 'Đang bật', 'On') : tr(lang, 'Ẩn thông báo', 'Quiet')}
            on={cc.zenMode}
            title={tr(lang, 'Ẩn thông báo và giữ nguyên hẹn giờ, âm lượng', 'Silence alerts while leaving the timer and speakers unchanged')}
            onClick={() => run(rustBridge.setZenMode(!cc.zenMode))}
          />
          <Tile
            icon={<Coffee size={16} />}
            label={tr(lang, 'Giữ sáng', 'Stay awake')}
            sub={cc.caffeineActive ? tr(lang, 'Không ngủ màn hình', 'Display stays on') : tr(lang, 'Chống ngủ', 'Caffeine')}
            on={cc.caffeineActive}
            title={tr(lang, 'Ngăn màn hình / máy tự ngủ', 'Keep the display and computer awake')}
            onClick={() => run(rustBridge.setCaffeine(!cc.caffeineActive))}
          />
          <Tile
            icon={cc.hideFromCapture ? <ShieldCheck size={16} /> : <EyeOff size={16} />}
            label={tr(lang, 'Riêng tư', 'Privacy')}
            sub={cc.hideFromCapture ? tr(lang, 'Ẩn khi chia sẻ', 'Hidden in captures') : tr(lang, 'Ẩn khi chụp', 'Hide from captures')}
            on={cc.hideFromCapture}
            title={tr(lang, 'Ẩn Island khỏi ảnh chụp và chia sẻ màn hình', 'Hide Island from screenshots and screen sharing')}
            onClick={() => run(rustBridge.setHideFromCapture(!cc.hideFromCapture))}
          />
          <Tile
            icon={<Camera size={16} />}
            label={tr(lang, 'Chụp nhanh', 'Screenshot')}
            sub={shotBusy ? tr(lang, 'Đang chụp...', 'Capturing…') : tr(lang, '1 chạm', 'One click')}
            on={false}
            disabled={shotBusy}
            title={tr(lang, 'Chụp toàn màn hình', 'Capture the entire screen')}
            onClick={() => void capture()}
          />
        </div>

        <div className={cc.audioOutputs.length > 1 ? 'cc-sliders has-outputs' : 'cc-sliders'}>
          <CcSlider
            icon={<SunMedium size={15} />}
            rangeLabel={tr(lang, 'Độ sáng', 'Brightness')}
            iconTitle={tr(lang, 'Mở cài đặt hiển thị', 'Open display settings')}
            onIconClick={() => void rustBridge.openOsSettings('display')}
            value={cc.brightnessPercent ?? 0}
            disabled={cc.brightnessPercent === null}
            hint={cc.brightnessPercent === null ? tr(lang, 'Màn hình ngoài', 'External / unavailable') : undefined}
            accentClass="bright"
            onCommit={(p) => run(rustBridge.setBrightness(p))}
          />
          <CcSlider
            icon={<VolIcon size={15} />}
            rangeLabel={tr(lang, 'Âm lượng', 'Volume')}
            iconTitle={cc.muted ? tr(lang, 'Bật tiếng', 'Unmute') : tr(lang, 'Tắt tiếng', 'Mute')}
            onIconClick={() => run(rustBridge.toggleMute())}
            value={cc.muted ? 0 : cc.volumePercent}
            accentClass={cc.muted ? 'muted' : ''}
            onCommit={(p) => run(rustBridge.setVolume(p))}
            extra={
              cc.audioOutputs.length > 1 ? (
                <select
                  className="cc-select"
                  title={tr(lang, 'Thiết bị phát âm thanh', 'Audio output device')}
                  value={cc.audioOutputs.find((d) => d.isDefault)?.id ?? ''}
                  onChange={(e) => run(rustBridge.setAudioOutput(e.target.value))}
                >
                  {cc.audioOutputs.map((d) => (
                    <option key={d.id} value={d.id}>
                      {d.name}
                    </option>
                  ))}
                </select>
              ) : undefined
            }
          />
        </div>

        {/* v2.2 Display, Position, Style, Pet & Fullscreen */}
        <div className="cc-island-prefs">
          <div className="cc-pref-group">
            <Monitor size={12} className="accent-icon" />
            <span>{tr(lang, 'Màn hình', 'Display')}</span>
            <select
              className="cc-select cc-select-display"
              value={activeDispIdx}
              onChange={(e) => {
                const idx = Number(e.target.value);
                onPatchSettings({ activeMonitorIndex: idx });
                void rustBridge.selectDisplay(idx);
              }}
            >
              {displays.length === 0 ? (
                <option value={0}>{tr(lang, 'Màn hình chính', 'Primary display')}</option>
              ) : (
                displays.map((d) => (
                  <option key={d.index} value={d.index}>
                    {d.name && d.name !== `Display ${d.index + 1}` ? d.name : `${tr(lang, 'Màn hình', 'Display')} ${d.index + 1}`} · {d.width}×{d.height}
                  </option>
                ))
              )}
            </select>
          </div>

          <div className="cc-pref-group">
            <span>{tr(lang, 'Vị trí', 'Position')}</span>
            <div className="cc-seg">
              {(['left', 'center', 'right'] as const).map((pos) => (
                <button
                  key={pos}
                  className={settings.position === pos ? 'on' : ''}
                  onClick={() => onPatchSettings({ position: pos })}
                >
                  {pos === 'left' ? tr(lang, 'Trái', 'Left') : pos === 'center' ? tr(lang, 'Giữa', 'Center') : tr(lang, 'Phải', 'Right')}
                </button>
              ))}
            </div>
          </div>

          <div className="cc-pref-group">
            <span>{tr(lang, 'Kiểu dáng', 'Style')}</span>
            <div className="cc-seg">
              <button
                className={settings.displayStyle === 'pill' ? 'on' : ''}
                onClick={() => onPatchSettings({ displayStyle: 'pill' })}
              >
                {tr(lang, 'Viên thuốc', 'Pill')}
              </button>
              <button
                className={settings.displayStyle === 'notch' ? 'on' : ''}
                onClick={() => onPatchSettings({ displayStyle: 'notch' })}
              >
                {tr(lang, 'Tai thỏ', 'Notch')}
              </button>
            </div>
          </div>

          <div className="cc-pref-group">
            <span>{tr(lang, 'Thú cưng', 'Pet')}</span>
            <select
              className="cc-select"
              value={settings.petType}
              onChange={(e) =>
                onPatchSettings({ petType: e.target.value as AppSettings['petType'] })
              }
            >
              <option value="none">{tr(lang, 'Không', 'None')}</option>
              <option value="puff">{tr(lang, 'Puff tròn', 'Round Puff')}</option>
              <option value="fox">{tr(lang, 'Cáo cam', 'Orange fox')}</option>
              <option value="bear">{tr(lang, 'Gấu nâu', 'Brown bear')}</option>
              <option value="mochi">Mochi</option>
              <option value="axolotl">Axolotl</option>
            </select>
          </div>

          <button
            className={`cc-mini-btn ${settings.autoHideFullscreen ? 'accent' : ''}`}
            title={tr(lang, 'Tự ẩn Island khi xem video / game toàn màn hình', 'Hide Island during fullscreen video or games')}
            aria-pressed={settings.autoHideFullscreen}
            onClick={() => onPatchSettings({ autoHideFullscreen: !settings.autoHideFullscreen })}
          >
            {tr(lang, 'Tự ẩn toàn màn', 'Auto-hide fullscreen')} · {status(settings.autoHideFullscreen)}
          </button>
          <button className={sameMonitor ? 'cc-mini-btn accent' : 'cc-mini-btn'}
            aria-pressed={sameMonitor}
            title={tr(lang, 'Chỉ ẩn khi toàn màn hình trên cùng màn hình', 'Only auto-hide if fullscreen is on the same monitor')}
            onClick={() => onPatchSettings({ smartFullscreenPerMonitor: !sameMonitor })}>
            {tr(lang, 'Cùng màn hình', 'Same monitor')} · {status(sameMonitor)}
          </button>
        </div>

        <TabVisibility settings={settings} onPatchSettings={onPatchSettings} />
        <div className="cc-footer">
          <div className="cc-foot-row">
            <span className={`cc-battery ${cc.batteryCharging ? 'charging' : ''}`}>
              {hasBattery ? <BatIcon size={14} /> : <Plug size={13} />}
              {hasBattery ? `${Math.round(cc.batteryPercent ?? 0)}%` : tr(lang, 'Máy bàn • Nguồn AC', 'Desktop • AC')}
              {hasBattery && cc.batteryCharging && <small>{tr(lang, 'đang sạc', 'charging')}</small>}
            </span>

            <span className="cc-update">
              <button
                className="cc-mini-btn"
                title={tr(lang, 'Kiểm tra phiên bản mới', 'Check for updates')}
                onClick={() => void checkUpdate()}
              >
                <RefreshCw size={11} className={update.kind === 'checking' ? 'spin' : ''} /> {tr(lang, 'Cập nhật', 'Updates')}
              </button>
              {update.kind === 'checking' && <small>{tr(lang, 'Đang kiểm tra...', 'Checking…')}</small>}
              {update.kind === 'downloading' && <small className="ok">{tr(lang, 'Đang tải bộ cài...', 'Downloading installer…')}</small>}
              {update.kind === 'error' && <small className="warn">{tr(lang, 'Không kiểm tra được cập nhật', 'Update check failed')}</small>}
              {update.kind === 'done' && !update.res.hasUpdate && (
                <small className="ok">{tr(lang, 'Đã mới nhất', 'Up to date')} v{update.res.currentVersion}</small>
              )}
              {update.kind === 'done' && update.res.hasUpdate && (
                <>
                  <small className="ok">v{update.res.latestVersion} {tr(lang, 'có sẵn', 'available')}</small>
                  <button
                    className="cc-mini-btn accent"
                    onClick={() => void downloadUpdate(update.res.releaseUrl)}
                  >
                    <Download size={11} /> {tr(lang, 'Tải và cài ngay', 'Download and install')}
                  </button>
                </>
              )}
            </span>
          </div>

          <div className="cc-foot-row">
            <span className="cc-dots" title={tr(lang, 'Màu chủ đạo', 'Accent color')}>
              {(['cyan', 'emerald', 'amber', 'rose'] as const).map((t) => (
                <button
                  key={t}
                  className={`cc-dot dot-${t} ${settings.theme === t ? 'on' : ''}`}
                  title={lang === 'vi' ? { cyan: 'Xanh lam', emerald: 'Xanh lục', amber: 'Hổ phách', rose: 'Hồng' }[t] : t}
                  onClick={() => onPatchSettings({ theme: t })}
                />
              ))}
            </span>
            <span className="cc-foot-actions">
              <button
                className="cc-icon-btn"
                title={settings.appearanceMode === 'dark' ? tr(lang, 'Chuyển sang giao diện Sáng', 'Switch to light mode') : tr(lang, 'Chuyển sang giao diện Tối', 'Switch to dark mode')}
                onClick={() =>
                  onPatchSettings({ appearanceMode: settings.appearanceMode === 'dark' ? 'light' : 'dark' })
                }
              >
                {settings.appearanceMode === 'dark' ? <Moon size={13} /> : <Sun size={13} />}
              </button>
              <button
                className={`cc-icon-btn ${autoLaunch ? 'on' : ''}`}
                title={tr(lang, 'Khởi động cùng máy', 'Launch at startup') + ' · ' + status(autoLaunch)}
                onClick={() => void rustBridge.setAutoLaunch(!autoLaunch).then(setAutoLaunch).catch(() => onToast(UI.status.failed[lang]))}
              >
                <Rocket size={13} />
              </button>
              <button
                className="cc-icon-btn"
                title={tr(lang, 'Mở thư mục dữ liệu', 'Open data folder')}
                onClick={() => void rustBridge.openDataDir()}
              >
                <FolderOpen size={13} />
              </button>
              <button
                className="cc-icon-btn"
                title={tr(lang, 'Ẩn Island (Ctrl+Shift+I hoặc Ctrl+Alt+I để hiện lại)', 'Hide Island (Ctrl+Shift+I or Ctrl+Alt+I to show)')}
                onClick={() => void rustBridge.toggleIslandVisibility()}
              >
                <MonitorOff size={13} />
              </button>
              <button
                className="cc-icon-btn danger"
                title={tr(lang, 'Thoát Axiom Island', 'Quit Axiom Island')}
                onClick={() => void rustBridge.quitApp()}
              >
                <Power size={13} />
              </button>
            </span>
          </div>
        </div>
      </section>

      <aside className="cc-telemetry">
        <div className="cc-tel-head">
          <Activity size={12} /> {tr(lang, 'Hiệu năng', 'Telemetry')}
        </div>
        <div className="cc-tel-item">
          <span>
            <Cpu size={12} /> CPU
          </span>
          <strong>{cpu}%</strong>
          <div className="cc-bar">
            <i style={{ width: `${Math.min(100, cpu)}%` }} />
          </div>
        </div>
        <div className="cc-tel-item">
          <span>
            <HardDrive size={12} /> RAM
          </span>
          <strong>{ramPct}%</strong>
          <div className="cc-bar">
            <i style={{ width: `${Math.min(100, ramPct)}%` }} />
          </div>
          <small>
            {telemetry.memoryUsedGb.toFixed(1)} / {telemetry.memoryTotalGb.toFixed(1)} GB
          </small>
        </div>
        <div className="cc-tel-item rust">
          <span>{tr(lang, 'Lõi Rust', 'Rust Core')}</span>
          <strong>{selfMetrics.rustCoreRamMb.toFixed(1)} MB</strong>
          <small>
            {tr(lang, 'Tổng WebView2', 'WebView2 total')} {selfMetrics.totalRamMb.toFixed(0)} MB • {tr(lang, 'chu kỳ', 'tick')}{' '}
            {selfMetrics.backendTickMs.toFixed(1)} ms
          </small>
        </div>
        <button
          className="cc-mini-btn wide"
          title={tr(lang, 'Bỏ qua mật khẩu và khóa API trong lịch sử sao chép', 'Skip passwords and API keys in clipboard history')}
          onClick={() =>
            onPatchSettings({ clipboardSkipSecrets: !settings.clipboardSkipSecrets })
          }
        >
          {tr(lang, 'Lọc dữ liệu nhạy cảm', 'Secret Shield')} · {status(settings.clipboardSkipSecrets)}
        </button>
      </aside>
    </div>
  );
}
