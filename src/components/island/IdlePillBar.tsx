import { Calendar, Cloud, CloudLightning, CloudRain, Layers, Sparkles, Sun } from 'lucide-react';
import { useEffect, useMemo, useState } from 'react';
import { rustBridge } from '../../bridge';
import { tr, useLang } from '../../i18n';
import { useIslandSelector } from '../../store/islandStore';
import { liveTitle, meetingTitle, weatherLabel } from '../../i18n/nativeLabels';
import { IslandPet } from '../IslandPet';

function toMs(ts: number): number {
  return ts > 0 && ts < 1e12 ? ts * 1000 : ts;
}

function IdleWeatherIcon({ code }: { code: number }) {
  if (code >= 95) return <CloudLightning size={12} />;
  if ((code >= 51 && code <= 67) || (code >= 80 && code <= 82)) return <CloudRain size={12} />;
  if (code <= 1) return <Sun size={12} style={{ color: 'var(--amber)' }} />;
  return <Cloud size={12} />;
}

// The pet stays beside the shell in every mode so it isn't clipped by its rounded edges.
export function PillPet() {
  const petType = useIslandSelector((s) => s.settings.petType);
  const displayStyle = useIslandSelector((s) => s.settings.displayStyle);
  const playing = useIslandSelector((s) => s.media.state === 'playing');
  return <IslandPet petType={petType} displayStyle={displayStyle} playing={playing} />;
}

export function useIdleInfo(idle: boolean) {
  const meetings = useIslandSelector((s) => s.meetings);
  const showIdleWeather = useIslandSelector((s) => s.settings.showWeatherInIdle && !!s.weather);
  const [nowMs, setNowMs] = useState(Date.now);
  useEffect(() => {
    if (!idle) return;
    setNowMs(Date.now());
    const timer = window.setInterval(() => setNowMs(Date.now()), 5000);
    return () => window.clearInterval(timer);
  }, [idle]);

  const upcomingMeeting = useMemo(() => {
    const candidates = meetings
      .map((m) => ({ m, startMs: toMs(m.startAt) }))
      .filter(({ startMs }) => {
        const diff = startMs - nowMs;
        return diff >= -5 * 60_000 && diff <= 15 * 60_000;
      })
      .sort((a, b) => a.startMs - b.startMs);
    return candidates[0] ?? null;
  }, [meetings, nowMs]);
  const idleWidth = upcomingMeeting ? 364 : showIdleWeather ? 328 : undefined;
  return { nowMs, upcomingMeeting, showIdleWeather, idleWidth };
}

export function IdlePillBar({ nowMs, upcomingMeeting, showIdleWeather }: ReturnType<typeof useIdleInfo>) {
  const lang = useLang();
  const weather = useIslandSelector((s) => s.weather);
  const cpu = useIslandSelector((s) => Math.round(s.telemetry.cpuPercent));
  const ram = useIslandSelector((s) => s.selfMetrics.totalRamMb.toFixed(0));
  const agents = useIslandSelector((s) => s.aiMonitor.agents.length);
  const stack = useIslandSelector((s) => s.liveStack);
  const context = useIslandSelector((s) => s.context);
  const meeting = upcomingMeeting && meetingTitle(lang, upcomingMeeting.m.title);
  const clock = new Date(nowMs).toLocaleTimeString(tr(lang, 'vi-VN', 'en-US'), { hourCycle: 'h23', hour: '2-digit', minute: '2-digit' });
  const meetMins = upcomingMeeting
    ? Math.round((upcomingMeeting.startMs - nowMs) / 60_000)
    : 0;

  return (
    <div className="pill-row">
      <span className="pill-dot rust" />
      <span className="pill-clock">{clock}</span>
      <span className="pill-sep" title={stack[0] ? liveTitle(lang, stack[0]) : context.activeApp.processName}>
        {stack.length ? <Layers size={11} /> : context.suggestions.length ? <Sparkles size={11} /> : '•'}
      </span>
      {upcomingMeeting ? (
        <span className="idle-meet-chip" title={meeting ?? undefined}>
          <Calendar size={11} />
          <span>{meetMins <= 0 ? tr(lang, 'Ngay', 'Now') : `${meetMins}${tr(lang, 'p', 'm')}`}</span>
          {upcomingMeeting.m.joinUrl && (
            <button
              className="idle-join-btn"
              title={`${tr(lang, 'Tham gia', 'Join')}: ${meeting}`}
              onClick={(e) => {
                e.stopPropagation();
                void rustBridge.openExternalUrl(upcomingMeeting.m.joinUrl!);
              }}
            >
              {tr(lang, 'Vào', 'Join')}
            </button>
          )}
        </span>
      ) : (
        <span className="pill-metric">CPU {cpu}%</span>
      )}
      {showIdleWeather && weather && (
        <span className="idle-weather-chip" title={`${weather.city}: ${weatherLabel(lang, weather.condition)}`}>
          <IdleWeatherIcon code={weather.code} />
          <span>{Math.round(weather.tempC)}°</span>
          {weather.rainAlert && <i className="weather-rain-dot" title={tr(lang, 'Cảnh báo mưa', 'Rain alert')} />}
        </span>
      )}
      {agents > 0 && <span className="pill-queue">AI {agents}</span>}
      <span className="pill-badge-rust">{ram} MB</span>
    </div>
  );
}
