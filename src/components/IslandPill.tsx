import {
  Bell, BookOpen, Bot, Camera, Check, Coffee, EyeOff, FolderUp, Heart, Monitor,
  MonitorOff, Music2, Search, Settings, Sparkles, Volume2, Wifi, Wrench, X,
} from 'lucide-react';
import { useCallback, useEffect, useEffectEvent, useRef, useState } from 'react';
import { playTingTing } from '../audio/bellSynth';
import { createBridgeListeners, rustBridge } from '../bridge';
import { useSpringIsland, type IslandMode } from '../hooks/useSpringIsland';
import { tr, UI, useLang, type Lang } from '../i18n';
import { setControlCenterState, useIslandSelector } from '../store/islandStore';
import { meetingTitle } from '../i18n/nativeLabels';
import { visibleTabs, type IslandTab } from '../tabs';
import type { AppSettings, CalendarMeeting, BluetoothDeviceInfo, ContextActionSuggestion, ControlCenterState } from '../types';
import { CommandPalette, type PaletteAction } from './CommandPalette';
import { ControlCenterPanel } from './ControlCenterPanel';
import { AiTab, useAiReply } from './island/AiTab';
import { CompactPillBar, useLiveStack } from './island/CompactPillBar';
import { IdlePillBar, PillPet, useIdleInfo } from './island/IdlePillBar';
import { MediaTab, useAlbumGlow } from './island/MediaTab';
import { LifePanel } from './LifePanel';
import { NotesPanel } from './NotesPanel';
import { ShelfPanel } from './ShelfPanel';
import { ToolsPanel, type ToolTab } from './ToolsPanel';

const TABS = [
  { id: 'media', Icon: Music2, keywords: 'media music spotify' },
  { id: 'ai', Icon: Bot, keywords: 'agent bot monitor' },
  { id: 'notes', Icon: BookOpen, keywords: 'notes' },
  { id: 'life', Icon: Heart, keywords: 'life calendar weather lich thoi tiet',
    hint: { vi: 'Lịch, thời tiết, nước, chi tiêu', en: 'Calendar, weather, water, expenses' } },
  { id: 'shelf', Icon: FolderUp, keywords: 'shelf file tep lan drop',
    hint: { vi: 'LAN Drop và ghim tệp', en: 'LAN Drop & pinned files' } },
  { id: 'tools', Icon: Wrench, keywords: 'tools clipboard timer pdf ocr dev radar',
    hint: { vi: 'Bảng nhớ tạm, chụp ảnh, Dev Radar, ghi âm', en: 'Clipboard, screenshots, Dev Radar, recording' } },
  { id: 'system', Icon: Settings, keywords: 'system he thong control center settings',
    hint: { vi: 'Hệ thống • Trung tâm điều khiển', en: 'System • Control Center' } },
] as const;

type ShowToast = (message: string) => void;
type PatchSettings = (patch: Partial<AppSettings>) => void;

// Subscribe to panel-specific data only while that panel is mounted.
function NotesTab() {
  const notes = useIslandSelector((s) => s.notes);
  return <NotesPanel notes={notes} />;
}

function ShelfTab({ showToast }: { showToast: ShowToast }) {
  const shelf = useIslandSelector((s) => s.shelf);
  const lanShare = useIslandSelector((s) => s.lanShare);
  return <ShelfPanel onToast={showToast} shelf={shelf} lanShare={lanShare} />;
}

function LifeTab({ patchSettings }: { patchSettings: PatchSettings }) {
  const life = useIslandSelector((s) => s.life);
  const weather = useIslandSelector((s) => s.weather);
  const meetings = useIslandSelector((s) => s.meetings);
  const settings = useIslandSelector((s) => s.settings);
  return <LifePanel life={life} weather={weather} meetings={meetings} settings={settings} onPatchSettings={patchSettings} />;
}

function SystemTab({ patchSettings, showToast }: { patchSettings: PatchSettings; showToast: ShowToast }) {
  const cc = useIslandSelector((s) => s.controlCenter);
  const telemetry = useIslandSelector((s) => s.telemetry);
  const selfMetrics = useIslandSelector((s) => s.selfMetrics);
  const displays = useIslandSelector((s) => s.displays);
  const settings = useIslandSelector((s) => s.settings);
  return (
    <ControlCenterPanel cc={cc} onCc={setControlCenterState} telemetry={telemetry} selfMetrics={selfMetrics}
      displays={displays} settings={settings} onPatchSettings={patchSettings} onToast={showToast} />
  );
}

interface PaletteProps {
  goTab: (tab: IslandTab) => void;
  onSuggestion: (item: ContextActionSuggestion) => void;
  patchSettings: PatchSettings;
  showToast: ShowToast;
  onClose: () => void;
}

function IslandPalette({ goTab, onSuggestion, patchSettings, showToast, onClose }: PaletteProps) {
  const enabled = visibleTabs(useIslandSelector(s => s.settings.enabledTabs));
  const notes = useIslandSelector((s) => s.notes);
  const shelf = useIslandSelector((s) => s.shelf);
  const clipboard = useIslandSelector((s) => s.clipboard);
  const macros = useIslandSelector((s) => s.macros);
  const context = useIslandSelector((s) => s.context);
  const cc = useIslandSelector((s) => s.controlCenter);
  const dark = useIslandSelector((s) => s.settings.appearanceMode === 'dark');
  const lang = useLang();
  const ccRun = (request: Promise<ControlCenterState>) => {
    void request.then(setControlCenterState).catch(() => showToast(tr(lang, 'Không thực hiện được trên máy này', 'Unavailable on this device')));
  };
  const capture = async () => {
    try {
      const path = await rustBridge.captureScreenshot();
      showToast(tr(lang, 'Đã chụp: ', 'Captured: ') + path.split(/[\\/]/).pop());
    } catch {
      showToast(tr(lang, 'Chụp màn hình thất bại', 'Screenshot failed'));
    }
  };
  const actions: PaletteAction[] = [
    ...TABS.filter(tab => enabled.includes(tab.id)).map((tab) => ({
      id: 'tab-' + tab.id, icon: <tab.Icon size={14} />, keywords: tab.keywords,
      label: tab.id === 'system' ? tr(lang, 'Mở Trung tâm điều khiển', 'Open Control Center')
        : tr(lang, 'Mở tab ', 'Open ') + UI.tabs[tab.id][lang],
      hint: 'hint' in tab ? tab.hint[lang] : UI.actions.switchTab[lang],
      run: () => goTab(tab.id),
    })),
    { id: 'cc-mute', label: cc.muted ? tr(lang, 'Bật tiếng loa', 'Unmute') : tr(lang, 'Tắt tiếng loa', 'Mute'),
      hint: tr(lang, 'Âm lượng ', 'Volume ') + cc.volumePercent + '%', keywords: 'mute volume am luong',
      icon: <Volume2 size={14} />, run: () => ccRun(rustBridge.toggleMute()) },
    { id: 'cc-caffeine', label: cc.caffeineActive ? tr(lang, 'Tắt Giữ sáng', 'Disable Caffeine') : tr(lang, 'Bật Giữ sáng (Caffeine)', 'Enable Caffeine'),
      hint: tr(lang, 'Không cho màn hình ngủ', 'Keep display awake'), keywords: 'caffeine awake keep sleep',
      icon: <Coffee size={14} />, run: () => ccRun(rustBridge.setCaffeine(!cc.caffeineActive)) },
    { id: 'cc-privacy', label: cc.hideFromCapture ? tr(lang, 'Hiện Island khi chụp màn hình', 'Show Island in captures') : tr(lang, 'Ẩn Island khi chụp hoặc chia sẻ màn hình', 'Hide Island from captures'),
      hint: tr(lang, 'Riêng tư', 'Privacy'), keywords: 'privacy capture screenshot hide',
      icon: <EyeOff size={14} />, run: () => ccRun(rustBridge.setHideFromCapture(!cc.hideFromCapture)) },
    { id: 'cc-zen', label: cc.zenMode ? tr(lang, 'Tắt chế độ Zen', 'Disable Zen Mode') : tr(lang, 'Bật chế độ Zen', 'Enable Zen Mode'),
      hint: tr(lang, 'Tập trung', 'Focus'), keywords: 'zen focus',
      icon: <Sparkles size={14} />, run: () => ccRun(rustBridge.setZenMode(!cc.zenMode)) },
    { id: 'cc-wifi', label: tr(lang, 'Cài đặt Wi-Fi', 'Wi-Fi settings'), keywords: 'wifi network mang',
      hint: tr(lang, 'Mở cài đặt hệ điều hành', 'Open system settings'),
      icon: <Wifi size={14} />, run: () => void rustBridge.openOsSettings('wifi') },
    { id: 'cc-display', label: tr(lang, 'Cài đặt hiển thị / độ sáng', 'Display / brightness settings'),
      hint: tr(lang, 'Mở cài đặt hệ điều hành', 'Open system settings'), keywords: 'display brightness do sang',
      icon: <Monitor size={14} />, run: () => void rustBridge.openOsSettings('display') },
    { id: 'shot', label: tr(lang, 'Chụp màn hình', 'Take screenshot'), hint: tr(lang, 'Lưu ảnh toàn màn hình', 'Save full screen'),
      keywords: 'capture screenshot chup', icon: <Camera size={14} />, run: capture },
    { id: 'monitor', label: UI.actions.openMonitor[lang],
      hint: tr(lang, 'Cửa sổ theo dõi', 'Monitor window'), keywords: 'monitor dashboard theo doi',
      icon: <Monitor size={14} />, run: () => void rustBridge.openMonitorWindow() },
    { id: 'ting', label: tr(lang, 'Thử AI Ting-Ting', 'Test AI Ting-Ting'), hint: tr(lang, 'Phát cảnh báo thử', 'Play a test alert'),
      keywords: 'test ai alert bell chuong', icon: <Bell size={14} />, run: () => void rustBridge.aiTestAlert('waiting') },
    { id: 'theme', label: dark ? tr(lang, 'Giao diện Sáng', 'Light mode') : tr(lang, 'Giao diện Tối', 'Dark mode'),
      hint: tr(lang, 'Đổi chế độ sáng / tối', 'Toggle light / dark mode'), keywords: 'theme dark light',
      icon: <Sparkles size={14} />, run: () => patchSettings({ appearanceMode: dark ? 'light' : 'dark' }) },
    { id: 'hide', label: tr(lang, 'Ẩn Island', 'Hide Island'), hint: tr(lang, 'Ctrl+Shift+I để hiện lại', 'Ctrl+Shift+I to show'),
      keywords: 'hide an', icon: <MonitorOff size={14} />, run: () => void rustBridge.toggleIslandVisibility() },
  ];
  return (
    <CommandPalette notes={enabled.includes('notes') ? notes : []} shelf={shelf} clipboard={clipboard} macros={macros} context={context}
      actions={actions} onSuggestion={onSuggestion} onGoNotes={() => goTab('notes')}
      onClose={onClose} onToast={showToast} />
  );
}

export function IslandPill() {
  const settings = useIslandSelector((s) => s.settings);
  const hasAlert = useIslandSelector((s) => !!s.aiMonitor.activeAlert);
  const agentCount = useIslandSelector((s) => s.aiMonitor.agents.length);
  const playing = useIslandSelector((s) => s.media.state === 'playing' && !!s.media.title);
  const lang = settings.language;
  const [mode, setMode] = useState<IslandMode>('idle');
  const [requestedTab, setTab] = useState<IslandTab>('media');
  const enabled = visibleTabs(settings.enabledTabs);
  const tab = enabled.includes(requestedTab) ? requestedTab : enabled[0];
  useEffect(() => {
    if (requestedTab !== tab) setTab(tab);
  }, [requestedTab, tab]);
  const zenMode = useIslandSelector(s => s.controlCenter.zenMode);
  const [reminders, setReminders] = useState<CalendarMeeting[]>([]);
  const dueReminder: CalendarMeeting | null = reminders[0] ?? null;
  const meetings = useIslandSelector(s => s.meetings);
  useEffect(() => {
    // A list action can snooze or delete the reminder currently shown in the banner.
    setReminders(queue => queue.length ? queue.filter(due => meetings.some(m =>
      m.id === due.id && m.startAt === due.startAt)) : queue);
  }, [meetings]);
  const [snoozing, setSnoozing] = useState(false);
  const [toolSub, setToolSub] = useState<ToolTab>('clip');
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [flashActive, setFlashActive] = useState(false);
  const [btPopup, setBtPopup] = useState<BluetoothDeviceInfo | null>(null);
  const [toast, setToast] = useState<{ msg: string; id: number; lang: Lang } | null>(null);
  const toastTimer = useRef<number>(undefined);
  const live = useLiveStack();
  const idle = useIdleInfo(mode === 'idle');
  const { shellRef, dragOver, setDragOver, isNotch } = useSpringIsland(mode, idle.idleWidth);
  const albumRgb = useAlbumGlow();
  const restMode: IslandMode = dueReminder || hasAlert || live.card || playing || btPopup ? 'compact' : 'idle';

  const showToast = useCallback((msg: string) => {
    window.clearTimeout(toastTimer.current);
    setToast({ msg, id: Date.now(), lang });
    toastTimer.current = window.setTimeout(() => setToast(null), 2800);
  }, [lang]);
  const fail = () => showToast(UI.status.failed[lang]);
  const reply = useAiReply(fail);
  const patchSettings: PatchSettings = (patch) => {
    void rustBridge.settingsUpdate({ ...settings, ...patch }).catch(fail);
  };
  const goTab = useCallback((next: IslandTab) => {
    setPaletteOpen(false);
    setTab(next);
    setMode('expanded');
  }, []);
  const openTool = useCallback((sub: ToolTab) => {
    setToolSub(sub);
    goTab('tools');
  }, [goTab]);

  const onSuggestion = (item: ContextActionSuggestion) => {
    switch (item.actionType) {
      case 'note': case 'bookmark':
        void rustBridge.notesCreate(item.payload.trim() ? item.payload : UI.notes.newTitle[lang]).then(() => goTab('notes')).catch(fail);
        break;
      case 'pomodoro': void rustBridge.pomodoroControl('start', Number(item.payload) || 25).catch(fail); break;
      case 'terminal': openTool('dev'); break;
      case 'clipboard': openTool('clip'); break;
      case 'media': case 'notes': case 'shelf': goTab(item.actionType); break;
    }
  };
  const expandCard = () => {
    if (mode === 'expanded') return;
    switch (live.card?.kind) {
      case 'media': return goTab('media');
      case 'meeting': return goTab('life');
      case 'lan_drop': return goTab('shelf');
      case 'ai_alert': return goTab('ai');
      case 'context': return openTool('macros');
      case 'pomodoro': return openTool('timer');
      case undefined: return goTab(hasAlert ? 'ai' : tab);
      default: return openTool('clip');
    }
  };

  useEffect(() => {
    setMode((cur) => cur === 'expanded' ? cur : restMode);
  }, [restMode]);
  useEffect(() => {
    if (mode !== 'expanded') setPaletteOpen(false);
  }, [mode]);

  // Read current activity and preferences without re-registering native listeners.
  const current = useEffectEvent(() => ({ restMode, lang, showToast, sound: settings.soundEffects, zenMode }));
  useEffect(() => {
    const { on, dispose } = createBridgeListeners();
    let flashTimer: number | undefined;
    let btTimer: number | undefined;
    const collapse = () => {
      const rest = current().restMode;
      setMode((cur) => cur === 'expanded' ? rest : cur);
    };
    // Rust emits compact immediately after reminder-due. Keep any open editor mounted.
    on(rustBridge.onIslandSetMode, next => setMode(cur =>
      cur === 'expanded' && next === 'compact' ? cur : next));
    on(rustBridge.onIslandToggleExpand, () => {
      const rest = current().restMode;
      setMode((cur) => cur === 'expanded' ? rest : 'expanded');
    });
    on(rustBridge.onIslandCollapse, collapse);
    on(rustBridge.onIslandOpenClipboard, () => openTool('clip'));
    on(rustBridge.onOpenCommandPalette, () => {
      setMode('expanded');
      setPaletteOpen(true);
    });
    on(rustBridge.onSwitchTab, (next) => {
      const match = TABS.find((item) => item.id === next);
      if (match) goTab(match.id);
    });
    on(rustBridge.onShelfDropped, ({ count }) => {
      setDragOver(false);
      goTab('shelf');
      current().showToast(tr(current().lang, `Đã thả ${count} tệp vào Kệ tệp!`, `Added ${count} ${count === 1 ? 'file' : 'files'} to Shelf`));
    });
    on(rustBridge.onReminderDue, (meeting) => {
      setReminders(queue => [...queue.filter(m => m.id !== meeting.id || m.startAt !== meeting.startAt), meeting]);
      if (current().sound && !current().zenMode) playTingTing();
    });
    on(rustBridge.onAiAlert, ({ sound, status, flash }) => {
      if (sound && current().sound) playTingTing(status === 'error' || status === 'done' ? status : 'waiting');
      if (flash) {
        window.clearTimeout(flashTimer);
        setFlashActive(true);
        flashTimer = window.setTimeout(() => setFlashActive(false), 3200);
      }
      setMode((cur) => cur === 'idle' ? 'compact' : cur);
    });
    on(rustBridge.onBluetoothPopup, (device) => {
      window.clearTimeout(btTimer);
      setBtPopup(device);
      if (device.batteryPercent !== null) current().showToast(`🎧 ${device.name} • ${device.batteryPercent}%`);
      btTimer = window.setTimeout(() => setBtPopup(null), 5500);
    });
    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
        e.preventDefault();
        setMode('expanded');
        setPaletteOpen((open) => !open);
      } else if (e.key === 'Escape') setPaletteOpen(false);
    };
    window.addEventListener('keydown', onKey);
    window.addEventListener('blur', collapse);
    return () => {
      dispose();
      window.removeEventListener('keydown', onKey);
      window.removeEventListener('blur', collapse);
      window.clearTimeout(flashTimer);
      window.clearTimeout(btTimer);
      window.clearTimeout(toastTimer.current);
    };
  }, [goTab, openTool, setDragOver]);

  const dismiss = () => setReminders(queue => queue.filter(m => m !== dueReminder));
  const snooze = async () => {
    if (!dueReminder || snoozing) return;
    setSnoozing(true);
    try {
      await rustBridge.calendarSnoozeMeeting(dueReminder.id, 10);
      dismiss();
    } catch {
      showToast(tr(lang, 'Không hoãn được lời nhắc', 'Could not snooze reminder'));
    } finally {
      setSnoozing(false);
    }
  };
  const banner = dueReminder && (
    <div className="reminder-banner" role="alert" onClick={e => e.stopPropagation()}>
      <Bell size={15} aria-label={tr(lang, 'Đến giờ', 'Reminder due')} />
      <button className="reminder-title" title={meetingTitle(lang, dueReminder.title)}
        onClick={() => goTab(enabled.includes('life') ? 'life' : tab)}>
        <strong>{meetingTitle(lang, dueReminder.title)}</strong>
      </button>
      {reminders.length > 1 && <span>+{reminders.length - 1}</span>}
      {dueReminder.source === 'local' && <button className="chip accent" disabled={snoozing} onClick={() => void snooze()}>
        {tr(lang, 'Hoãn +10 phút', 'Snooze +10m')}
      </button>}
      <button className="chip" disabled={snoozing} onClick={dismiss}>{UI.actions.dismiss[lang]}</button>
    </div>
  );

  return (
    <div
      lang={lang}
      className={`island-stage theme-${settings.theme} appearance-${settings.appearanceMode} pos-${settings.position} ${isNotch ? 'style-notch' : 'style-pill'}`}
      onClick={(e) => { if (e.target === e.currentTarget && mode === 'expanded') setMode(restMode); }}
    >
      <div className="island-shell-wrap">
        <PillPet />
        <div
          ref={shellRef}
          className={`island-shell mode-${mode} ${isNotch ? 'is-notch' : ''} ${flashActive ? 'is-flashing' : ''} ${dragOver ? 'is-drag-over' : ''} ${albumRgb ? 'has-album-glow' : ''}`}
          style={albumRgb ? { ['--album-glow' as string]: `rgba(${albumRgb}, 0.55)` } : undefined}
          onMouseEnter={() => void rustBridge.setPointerPassthrough(false)}
          onDragOver={(e) => { e.preventDefault(); setDragOver(true); }}
          onDragLeave={() => setDragOver(false)}
          onDrop={(e) => { e.preventDefault(); setDragOver(false); }}
          onClick={expandCard}
        >
          {dragOver && mode !== 'expanded' && (
            <div className="drop-overlay-pill">
              <FolderUp size={14} /> {tr(lang, 'Thả tệp để ghim vào Kệ', 'Drop files to pin to Shelf')}
            </div>
          )}
          {mode === 'idle' && <IdlePillBar {...idle} />}
          {mode === 'compact' && (banner ??
            <CompactPillBar live={live} btPopup={btPopup} reply={reply} onSuggestion={onSuggestion} fail={fail} />
          )}
          {mode === 'expanded' && (
            <div className="expanded-wrap" onClick={(e) => e.stopPropagation()}>
              <div className="expanded-topbar">
                <div className="tab-pills">
                  {TABS.filter(item => enabled.includes(item.id)).map(({ id, Icon }) => (
                    <button key={id} className={tab === id ? 'active' : ''} onClick={() => setTab(id)}>
                      <Icon size={12} /> {UI.tabs[id][lang]}
                      {id === 'ai' && ` (${agentCount})`}
                      {id === 'ai' && hasAlert && <span className="tab-dot" />}
                    </button>
                  ))}
                </div>
                <div className="topbar-actions">
                  <button className="icon-chip kbd-chip" title={tr(lang, 'Bảng lệnh nhanh (Ctrl+K)', 'Command palette (Ctrl+K)')}
                    onClick={() => setPaletteOpen((open) => !open)}>
                    <Search size={12} /> <span>Ctrl K</span>
                  </button>
                  <button className="icon-chip" title={UI.actions.openMonitor[lang]}
                    onClick={() => void rustBridge.openMonitorWindow()}>
                    <Monitor size={12} />
                  </button>
                  <button className="icon-btn" title={tr(lang, 'Thu gọn', 'Collapse')} onClick={() => setMode(restMode)}>
                    <X size={13} />
                  </button>
                </div>
              </div>

              {banner}
              {tab === 'media' && <MediaTab />}
              {tab === 'ai' && <AiTab reply={reply} showToast={showToast} />}
              {tab === 'notes' && <NotesTab />}
              {tab === 'life' && <LifeTab patchSettings={patchSettings} />}
              {tab === 'shelf' && <ShelfTab showToast={showToast} />}
              {tab === 'tools' && <ToolsPanel sub={toolSub} setSub={setToolSub} onSuggestion={onSuggestion} />}
              {tab === 'system' && <SystemTab patchSettings={patchSettings} showToast={showToast} />}
              {paletteOpen && (
                <IslandPalette goTab={goTab} onSuggestion={onSuggestion} patchSettings={patchSettings}
                  showToast={showToast} onClose={() => setPaletteOpen(false)} />
              )}
            </div>
          )}
          {toast?.lang === lang && (
            <div key={toast.id} className="island-toast">
              <Check size={13} /> {toast.msg}
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
