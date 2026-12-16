import {
  Calendar,
  Check,
  Cloud,
  CloudLightning,
  CloudRain,
  Dices,
  Droplets,
  ExternalLink,
  Plus,
  QrCode,
  RefreshCw,
  Sun,
  Trash2,
  Wallet,
} from 'lucide-react';
import QRCode from 'qrcode';
import { useEffect, useState } from 'react';
import { label, tr, UI, useLang, type Label } from '../i18n';
import { lifeLabel, meetingSource, meetingTitle, weatherLabel } from '../i18n/nativeLabels';
import { dayKey, MiniMonth } from './MiniMonth';
import { rustBridge } from '../bridge';
import type { AppSettings, CalendarMeeting, LifeDataState, WeatherInfo } from '../types';

interface Props {
  life: LifeDataState;
  weather: WeatherInfo | null;
  meetings: CalendarMeeting[];
  settings: AppSettings;
  onPatchSettings: (patch: Partial<AppSettings>) => void;
}

type SubTab = 'calendar' | 'water' | 'finance' | 'daily' | 'quick';

function toMs(ts: number): number {
  return ts > 0 && ts < 1e12 ? ts * 1000 : ts;
}

function WeatherGlyph({ code, size = 18 }: { code: number; size?: number }) {
  if (code >= 95) return <CloudLightning size={size} className="accent-icon" />;
  if ((code >= 51 && code <= 67) || (code >= 80 && code <= 82)) {
    return <CloudRain size={size} className="accent-icon" />;
  }
  if (code <= 1) return <Sun size={size} style={{ color: 'var(--amber)' }} />;
  return <Cloud size={size} className="accent-icon" />;
}

export function LifePanel({ life, weather, meetings, settings, onPatchSettings }: Props) {
  const lang = useLang();
  const [sub, setSub] = useState<SubTab>('calendar');
  const [amount, setAmount] = useState('');
  const [note, setNote] = useState('');
  const [habitName, setHabitName] = useState('');
  const [spinResult, setSpinResult] = useState('');
  const [qrInput, setQrInput] = useState('https://github.com/knguyen211006/Dynamic-island-for-Win-MacOS-Linux');
  const [qrDataUrl, setQrDataUrl] = useState('');

  // Weather & Calendar state
  const [cityInput, setCityInput] = useState(settings.weatherCity || weather?.city || 'Ho Chi Minh City');
  const [icsInput, setIcsInput] = useState(settings.calendarIcsUrl || '');
  const [meetTitle, setMeetTitle] = useState('');
  const [meetMins, setMeetMins] = useState('10');
  const [meetUrl, setMeetUrl] = useState('');
  const [calBusy, setCalBusy] = useState(false);

  const [now, setNow] = useState(Date.now);
  useEffect(() => {
    const id = window.setInterval(() => setNow(Date.now()), 30_000);
    return () => window.clearInterval(id);
  }, []);
  const [selectedDay, setSelectedDay] = useState<string | null>(null);
  const [quick, setQuick] = useState('');
  const [feedback, setFeedback] = useState<Label | null>(null);
  const [calendarError, setCalendarError] = useState('');
  useEffect(() => setCalendarError(''), [lang]);
  const today = dayKey(new Date(now));
  const todayWater = life.waterGarden.logsByDate[today] ?? 0;
  const waterPct = Math.min(100, Math.round((todayWater / Math.max(250, life.waterGarden.goalMl)) * 100));
  const plantStage = waterPct >= 100 ? tr(lang, '🌸 Nở hoa rực rỡ', '🌸 In full bloom') : waterPct >= 50 ? tr(lang, '🌿 Đang lên lá', '🌿 Growing leaves') : tr(lang, '🌱 Hạt mầm', '🌱 Seedling');

  const totalSpent = life.expenses.reduce((acc, e) => acc + e.amountVnd, 0);

  const saveLife = (next: LifeDataState) => {
    void rustBridge.lifeUpdate(next);
  };

  const addWater = (delta: number) => {
    const nextVal = Math.max(0, todayWater + delta);
    saveLife({
      ...life,
      waterGarden: {
        ...life.waterGarden,
        logsByDate: { ...life.waterGarden.logsByDate, [today]: nextVal },
      },
    });
  };

  const addExpense = () => {
    const val = parseInt(amount.replace(/[^\d]/g, ''), 10);
    if (!val || val <= 0) return;
    saveLife({
      ...life,
      expenses: [
        { id: `exp-${Date.now()}`, amountVnd: val, note: note.trim(), createdAt: Date.now() },
        ...life.expenses,
      ].slice(0, 60),
    });
    setAmount('');
    setNote('');
  };

  const toggleHabit = (id: string) => {
    saveLife({
      ...life,
      habits: life.habits.map((h) => {
        if (h.id !== id) return h;
        const done = h.completedDates.includes(today);
        return {
          ...h,
          completedDates: done
            ? h.completedDates.filter((d) => d !== today)
            : [...h.completedDates, today],
        };
      }),
    });
  };

  const addHabit = () => {
    if (!habitName.trim()) return;
    saveLife({
      ...life,
      habits: [...life.habits, { id: `hab-${Date.now()}`, name: habitName.trim(), completedDates: [] }],
    });
    setHabitName('');
  };

  const spinFood = () => {
    if (!life.spinnerOptions.length) return;
    const pick = life.spinnerOptions[Math.floor(Math.random() * life.spinnerOptions.length)];
    setSpinResult(pick);
  };

  const genQr = async () => {
    if (!qrInput.trim()) return;
    try {
      const url = await QRCode.toDataURL(qrInput.trim(), { width: 120, margin: 1 });
      setQrDataUrl(url);
    } catch {
      setQrDataUrl('');
    }
  };

  const refreshWeather = async () => {
    if (calBusy) return;
    const city = cityInput.trim() || 'Ho Chi Minh City';
    setCalBusy(true);
    setFeedback(null);
    setCalendarError('');
    try {
      onPatchSettings({ weatherCity: city });
      await rustBridge.weatherRefresh(city);
    } catch {
      setCalendarError(UI.status.failed[lang]);
    } finally {
      setCalBusy(false);
    }
  };

  const refreshIcs = async () => {
    if (calBusy) return;
    const url = icsInput.trim();
    setCalBusy(true);
    setFeedback(null);
    setCalendarError('');
    try {
      onPatchSettings({ calendarIcsUrl: url });
      await rustBridge.calendarRefresh(url || undefined);
    } catch {
      setCalendarError(UI.status.failed[lang]);
    } finally {
      setCalBusy(false);
    }
  };

  const changeCalendar = async (action: () => Promise<unknown>, message: Label) => {
    if (calBusy) return;
    setCalBusy(true);
    setCalendarError('');
    setFeedback(null);
    try {
      await action();
      setNow(Date.now());
      setFeedback(message);
    } catch (error) {
      // Calendar commands return localized validation errors from Rust.
      setCalendarError(typeof error === 'string' ? error : UI.status.failed[lang]);
    } finally {
      setCalBusy(false);
    }
  };

  const addQuick = () => {
    const text = quick.trim();
    if (!text) return;
    void changeCalendar(async () => {
      await rustBridge.calendarAddNaturalReminder(text);
      setQuick('');
      setSelectedDay(null);
    }, label('Đã thêm lời nhắc', 'Reminder added'));
  };

  const createMeeting = async () => {
    const title = meetTitle.trim();
    if (!title) return;
    const mins = Math.max(0, parseInt(meetMins, 10) || 0);
    const startAt = Date.now() + mins * 60_000;
    const endAt = startAt + 30 * 60_000;
    await changeCalendar(async () => {
      await rustBridge.calendarAddMeeting(title, startAt, endAt, meetUrl.trim() || undefined);
      setMeetTitle('');
      setMeetUrl('');
      setSelectedDay(null);
    }, label('Đã thêm cuộc họp', 'Meeting added'));
  };

  const meetingDay = (meeting: CalendarMeeting) => dayKey(new Date(toMs(meeting.startAt)));
  const scheduled = new Set(meetings.map(meetingDay));
  const sortedMeetings = meetings
    .filter(m => !selectedDay || selectedDay === meetingDay(m))
    .sort((a, b) => toMs(a.startAt) - toMs(b.startAt));

  return (
    <div className="panel-body">
      <div className="ai-filter-row">
        <button className={`chip ${sub === 'calendar' ? 'on' : ''}`} onClick={() => setSub('calendar')}>
          <Calendar size={11} /> {tr(lang, 'Lịch & Thời tiết', 'Calendar & weather')}
        </button>
        <button className={`chip ${sub === 'water' ? 'on' : ''}`} onClick={() => setSub('water')}>
          <Droplets size={11} /> {tr(lang, 'Vườn nước', 'Water garden')}
        </button>
        <button className={`chip ${sub === 'finance' ? 'on' : ''}`} onClick={() => setSub('finance')}>
          <Wallet size={11} /> {tr(lang, 'Chi tiêu', 'Expenses')}
        </button>
        <button className={`chip ${sub === 'daily' ? 'on' : ''}`} onClick={() => setSub('daily')}>
          <Check size={11} /> {tr(lang, 'Thói quen & Đếm ngược', 'Habits & countdowns')}
        </button>
        <button className={`chip ${sub === 'quick' ? 'on' : ''}`} onClick={() => setSub('quick')}>
          <QrCode size={11} /> {tr(lang, 'QR & Vòng quay', 'QR & spinner')}
        </button>
      </div>

      {sub === 'calendar' && (
        <div className="cal-weather-layout">
          <form className="inline-form quick-reminder" onSubmit={e => { e.preventDefault(); addQuick(); }}>
            <input value={quick} disabled={calBusy} onChange={e => { setQuick(e.target.value); setCalendarError(''); setFeedback(null); }}
              placeholder={tr(lang, 'Gõ nhanh: 18h gọi mẹ, 15p nữa họp, mai 9h nộp báo cáo...', 'Quick remind: 6pm Call mum, in 15m standup, tomorrow 9am...')} />
            <button className="chip on" disabled={calBusy || !quick.trim()}><Plus size={12} /> {tr(lang, 'Nhắc tôi', 'Remind me')}</button>
          </form>
          {(calendarError || feedback) && <div role="status" className={calendarError ? 'inline-error' : 'inline-ok'}>
            {calendarError || feedback?.[lang]}
          </div>}
          <div className="weather-card">
            <div className="weather-top">
              <div className="weather-main">
                <WeatherGlyph code={weather?.code ?? 0} size={22} />
                <div>
                  <div className="weather-temp">
                    {weather ? `${Math.round(weather.tempC)}°C` : '--°C'}{' '}
                    <small>{weather?.city || cityInput}</small>
                  </div>
                  <div className="weather-sub">
                    {weather
                      ? `${weatherLabel(lang, weather.condition)} • ${tr(lang, 'Độ ẩm', 'Humidity')} ${weather.humidity}%`
                      : tr(lang, 'Nhấn làm mới để tải thời tiết', 'Refresh to load the weather')}
                    {weather?.rainAlert && <span className="rain-pill">{tr(lang, '☔ Sắp mưa', '☔ Rain expected')}</span>}
                  </div>
                </div>
              </div>
              <div className="inline-form" style={{ maxWidth: 260 }}>
                <input
                  value={cityInput}
                  onChange={(e) => setCityInput(e.target.value)}
                  placeholder={tr(lang, 'Thành phố...', 'City…')}
                  onKeyDown={(e) => {
                    if (e.key === 'Enter') void refreshWeather();
                  }}
                />
                <button className="chip accent" disabled={calBusy} onClick={() => void refreshWeather()}>
                  <RefreshCw size={11} className={calBusy ? 'spin' : ''} /> {tr(lang, 'Làm mới', 'Refresh')}
                </button>
              </div>
            </div>

            <div className="inline-form">
              <input
                value={icsInput}
                onChange={(e) => setIcsInput(e.target.value)}
                placeholder={tr(lang, 'Dán link lịch .ics (Google Calendar / Outlook)...', 'Paste an .ics calendar link (Google Calendar / Outlook)…')}
              />
              <button className="chip" disabled={calBusy} onClick={() => void refreshIcs()}>
                {tr(lang, 'Đồng bộ ICS', 'Sync ICS')}
              </button>
            </div>
          </div>

          <div className="inline-form">
            <input
              value={meetTitle}
              onChange={(e) => setMeetTitle(e.target.value)}
              placeholder={tr(lang, 'Tên cuộc họp nhanh...', 'Meeting title…')}
            />
            <input
              style={{ maxWidth: 74 }}
              type="number"
              min={0}
              value={meetMins}
              onChange={(e) => setMeetMins(e.target.value)}
              title={tr(lang, 'Số phút nữa bắt đầu', 'Minutes until start')}
              placeholder={tr(lang, 'Phút', 'Minutes')}
            />
            <input
              value={meetUrl}
              onChange={(e) => setMeetUrl(e.target.value)}
              placeholder={tr(lang, 'Link Meet / Zoom (tuỳ chọn)...', 'Meet / Zoom link (optional)…')}
              onKeyDown={(e) => {
                if (e.key === 'Enter') void createMeeting();
              }}
            />
            <button className="chip accent" disabled={calBusy || !meetTitle.trim()} onClick={() => void createMeeting()}>
              <Plus size={12} /> {tr(lang, 'Tạo lịch', 'Schedule')}
            </button>
          </div>

          <div className="month-agenda">
            <MiniMonth scheduled={scheduled} today={today} selected={selectedDay} onSelect={setSelectedDay} />
            <div className="scroll-list">
              {sortedMeetings.length === 0 ? (
                <div className="empty-hint">
                  {selectedDay ? tr(lang, 'Ngày này chưa có lịch', 'No events on this date')
                    : tr(lang, 'Chưa có lịch. Thêm lời nhắc hoặc đồng bộ ICS.', 'No events yet. Add a reminder or sync an ICS calendar.')}
                </div>
              ) : (
                sortedMeetings.map((m) => {
                  const startMs = toMs(m.startAt);
                  const minsLeft = Math.ceil((startMs - now) / 60_000);
                  const hoursLeft = Math.round(minsLeft / 60);
                  const timeStr = new Date(startMs).toLocaleTimeString(lang, {
                    hour: '2-digit',
                    minute: '2-digit',
                  });
                  const soon = minsLeft >= -5 && minsLeft <= 15;
                  return (
                    <div key={m.id + startMs} className="agent-row">
                      <span className={`meet-time-pill ${soon ? 'soon' : ''}`}>{timeStr}</span>
                      <div className="row-grow">
                        <div className="agent-name">{meetingTitle(lang, m.title)}</div>
                        <div className="row-sub">
                          {new Date(startMs).toLocaleDateString(lang, { month: 'short', day: 'numeric' })} · {' '}
                          {minsLeft <= 0 ? (toMs(m.endAt) < now ? tr(lang, 'Đã kết thúc', 'Ended') : tr(lang, 'Đang diễn ra', 'In progress'))
                            : minsLeft >= 120 ? tr(lang, 'Còn ' + hoursLeft + ' giờ', 'In ' + hoursLeft + ' hr')
                              : tr(lang, 'Còn ' + minsLeft + ' phút', 'In ' + minsLeft + ' min')} · {meetingSource(lang, m.source)}
                        </div>
                      </div>
                      {m.source === 'local' && (
                        <button className="chip" disabled={calBusy} title={tr(lang, 'Hoãn 10 phút', 'Snooze 10 minutes')}
                          onClick={() => void changeCalendar(() => rustBridge.calendarSnoozeMeeting(m.id, 10),
                            label('Đã hoãn 10 phút', 'Snoozed for 10 minutes'))}>{tr(lang, '+10p', '+10m')}</button>
                      )}
                      {m.joinUrl && (
                        <button
                          className="chip on"
                          onClick={() => void rustBridge.openExternalUrl(m.joinUrl!)}
                        >
                          <ExternalLink size={11} /> {tr(lang, 'Tham gia', 'Join')}
                        </button>
                      )}
                      <button
                        className="mini-icon muted"
                        title={tr(lang, 'Xóa lịch', 'Delete event')}
                        disabled={calBusy}
                        onClick={() => void changeCalendar(() => rustBridge.calendarRemoveMeeting(m.id), label('Đã xóa lịch', 'Event deleted'))}
                      >
                        <Trash2 size={11} />
                      </button>
                    </div>
                  );
                })
              )}
            </div>
          </div>
        </div>
      )}

      {sub === 'water' && (
        <div className="water-card">
          <div className="water-top">
            <div>
              <div className="water-stage">{plantStage}</div>
              <div className="water-sub">
                {tr(lang, 'Hôm nay', 'Today')} <strong>{todayWater} ml</strong> / {life.waterGarden.goalMl} ml ({waterPct}%)
              </div>
            </div>
            <div className="water-btns">
              <button className="chip accent" onClick={() => addWater(life.waterGarden.cupMl)}>
                +{life.waterGarden.cupMl} ml
              </button>
              <button className="chip" onClick={() => addWater(500)}>
                +500 ml
              </button>
              <button className="chip" onClick={() => addWater(-life.waterGarden.cupMl)}>
                {tr(lang, '-1 cốc', '−1 cup')}
              </button>
            </div>
          </div>
          <div className="progress-track tall">
            <div className="progress-fill" style={{ width: `${waterPct}%` }} />
          </div>
        </div>
      )}

      {sub === 'finance' && (
        <>
          <div className="inline-form">
            <input
              style={{ maxWidth: 130 }}
              value={amount}
              onChange={(e) => setAmount(e.target.value)}
              placeholder={tr(lang, 'Số tiền (VNĐ)', 'Amount (VND)')}
            />
            <input
              value={note}
              onChange={(e) => setNote(e.target.value)}
              placeholder={tr(lang, 'Nội dung (cà phê, ăn trưa…)', 'Description (coffee, lunch…)')}
              onKeyDown={(e) => {
                if (e.key === 'Enter') addExpense();
              }}
            />
            <button className="chip accent" onClick={addExpense}>
              <Plus size={12} /> {tr(lang, 'Ghi', 'Log')}
            </button>
          </div>
          <div className="budget-summary">
            {tr(lang, 'Đã chi', 'Spent')} <strong>{totalSpent.toLocaleString(lang)} ₫</strong> / {tr(lang, 'Ngân sách', 'Budget')}{' '}
            {life.monthlyBudgetVnd.toLocaleString(lang)} ₫
          </div>
          <div className="scroll-list">
            {life.expenses.map((e) => (
              <div key={e.id} className="agent-row">
                <span className="agent-name">{e.note || tr(lang, 'Khoản chi', 'Expense')}</span>
                <strong className="money-tag">{e.amountVnd.toLocaleString(lang)} ₫</strong>
                <button
                  className="mini-icon muted" title={UI.actions.delete[lang]}
                  onClick={() =>
                    saveLife({ ...life, expenses: life.expenses.filter((x) => x.id !== e.id) })
                  }
                >
                  <Trash2 size={11} />
                </button>
              </div>
            ))}
          </div>
        </>
      )}

      {sub === 'daily' && (
        <>
          <div className="inline-form">
            <input
              value={habitName}
              onChange={(e) => setHabitName(e.target.value)}
              placeholder={tr(lang, 'Thêm thói quen hàng ngày...', 'Add a daily habit…')}
              onKeyDown={(e) => {
                if (e.key === 'Enter') addHabit();
              }}
            />
            <button className="chip accent" onClick={addHabit}>
              <Plus size={12} /> {tr(lang, 'Thêm', 'Add')}
            </button>
          </div>
          <div className="scroll-list">
            {life.habits.map((h) => {
              const done = h.completedDates.includes(today);
              return (
                <div key={h.id} className="agent-row">
                  <button
                    className={`chip ${done ? 'on' : ''}`}
                    onClick={() => toggleHabit(h.id)}
                  >
                    <Check size={11} /> {done ? tr(lang, 'Xong', 'Done') : tr(lang, 'Chưa', 'Pending')}
                  </button>
                  <span className="agent-name">{lifeLabel(lang, h.name, h.id)}</span>
                  <span className="agent-mem">{h.completedDates.length} {tr(lang, 'ngày', h.completedDates.length === 1 ? 'day' : 'days')}</span>
                </div>
              );
            })}
            {life.countdowns.map((cd) => {
              const diffDays = Math.ceil(
                (new Date(cd.targetDateIso).getTime() - Date.now()) / (1000 * 60 * 60 * 24),
              );
              return (
                <div key={cd.id} className="agent-row">
                  <span className="agent-name">⏳ {lifeLabel(lang, cd.title, cd.id)}</span>
                  <strong className="accent-icon">{tr(lang, `Còn ${Math.max(0, diffDays)} ngày`, `${Math.max(0, diffDays)} ${diffDays === 1 ? 'day' : 'days'} left`)}</strong>
                </div>
              );
            })}
          </div>
        </>
      )}

      {sub === 'quick' && (
        <div className="quick-life-grid">
          <div className="stat-box">
            <span>
              <Dices size={12} /> {tr(lang, 'Hôm nay ăn gì?', 'What to eat today?')}
            </span>
            <button className="chip accent" onClick={spinFood}>
              {tr(lang, 'Quay ngẫu nhiên', 'Spin')}
            </button>
            <small>{spinResult ? lifeLabel(lang, spinResult) : life.spinnerOptions.map(food => lifeLabel(lang, food)).join(' • ')}</small>
          </div>
          <div className="stat-box">
            <span>
              <QrCode size={12} /> {tr(lang, 'Tạo mã QR nhanh', 'Quick QR code')}
            </span>
            <div className="inline-form">
              <input
                value={qrInput}
                onChange={(e) => setQrInput(e.target.value)}
                placeholder={tr(lang, 'URL / văn bản…', 'URL / text…')}
              />
              <button className="chip accent" onClick={() => void genQr()}>
                {tr(lang, 'Tạo', 'Generate')}
              </button>
            </div>
            {qrDataUrl && <img src={qrDataUrl} alt={tr(lang, 'Mã QR', 'QR code')} className="qr-preview" />}
          </div>
        </div>
      )}
    </div>
  );
}
