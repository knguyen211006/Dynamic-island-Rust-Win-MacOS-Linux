import { Headphones, X } from 'lucide-react';
import { useRef, useState } from 'react';
import { rustBridge } from '../../bridge';
import { alertStatus, tr, UI, useLang } from '../../i18n';
import { useIslandSelector } from '../../store/islandStore';
import type { BluetoothDeviceInfo, ContextActionSuggestion } from '../../types';
import { AudioSpectrumCanvas } from '../AudioSpectrumCanvas';
import { alertText, liveTitle, meetingSource, suggestionLabel } from '../../i18n/nativeLabels';
import { QuickReply, type AiReply } from './AiTab';
import { AlbumArt } from './MediaTab';

// Keep the selected card while switching between compact and expanded modes.
export function useLiveStack() {
  const stack = useIslandSelector((s) => s.liveStack);
  const [selected, select] = useState('');
  const index = Math.max(0, stack.findIndex((c) => c.id === selected));
  const cycle = (delta: number) => {
    if (stack.length > 1) select(stack[(index + delta + stack.length) % stack.length].id);
  };
  return { stack, index, card: stack[index], cycle };
}

interface Props {
  live: ReturnType<typeof useLiveStack>;
  btPopup: BluetoothDeviceInfo | null;
  reply: AiReply;
  onSuggestion: (item: ContextActionSuggestion) => void;
  fail: () => void;
}

export function CompactPillBar({ live, btPopup, reply, onSuggestion, fail }: Props) {
  const { stack, index, card, cycle } = live;
  const wheelAt = useRef(0);
  const lang = useLang();
  const cardAgent = useIslandSelector((s) => card?.kind === 'ai_alert'
    ? s.aiMonitor.alerts.find((a) => 'ai:' + a.id === card.id)?.agentName : undefined);
  const clip = useIslandSelector((s) => s.smartClipboard);
  const pomodoro = useIslandSelector((s) => s.pomodoro);
  const context = useIslandSelector((s) => s.context);
  const media = useIslandSelector((s) => s.media);
  const activeAlert = useIslandSelector((s) => s.aiMonitor.activeAlert);
  const queuedAlertCount = useIslandSelector((s) => s.aiMonitor.queuedAlertCount);
  const timerText = [Math.floor(pomodoro.remainingSec / 60), pomodoro.remainingSec % 60]
    .map(n => String(n).padStart(2, '0')).join(':');

  return (
    <div className={`pill-row compact ${btPopup ? 'bt-popup' : ''}`}
      onWheel={e => {
        if (btPopup || stack.length < 2 || !e.deltaY || Date.now() - wheelAt.current < 160) return;
        wheelAt.current = Date.now();
        cycle(Math.sign(e.deltaY));
      }}>
      {!btPopup && stack.length > 1 && <div className="stack-pager" onClick={e => e.stopPropagation()}>
        <button aria-label={UI.actions.previous[lang]} onClick={() => cycle(-1)}>‹</button>
        {index + 1}/{stack.length}
        <button aria-label={UI.actions.next[lang]} onClick={() => cycle(1)}>›</button>
      </div>}
      {btPopup ? (
        <>
          <Headphones size={15} className="accent-icon" />
          <span className="pill-alert-title">{btPopup.name}</span>
          <span className="bt-battery" title={tr(lang, 'Pin tai nghe', 'Headphone battery')}>
            <svg viewBox="0 0 24 24" width="22" height="22" aria-hidden="true">
              <circle cx="12" cy="12" r="9.5" className="ring-bg" />
              <circle
                cx="12"
                cy="12"
                r="9.5"
                className="ring-fg"
                pathLength={100}
                strokeDasharray={`${btPopup.batteryPercent ?? 100} 100`}
              />
            </svg>
            <b>{btPopup.batteryPercent !== null ? `${btPopup.batteryPercent}%` : 'OK'}</b>
          </span>
        </>
      ) : card?.kind === 'smart_clip' && clip && card.id === 'clip:' + clip.id ? (
        <div className="live-actions">
          {clip.kind === 'hex_color' && <span className="clip-swatch" style={{ backgroundColor: clip.rawValue }} />}
          <strong>{clip.kind === 'hex_color' ? clip.rawValue : clip.formattedValue || liveTitle(lang, card)}</strong>
          <button onClick={e => {
            e.stopPropagation();
            const action = clip.kind === 'url' ? 'open_url' : clip.kind === 'file_path' ? 'reveal_file' : 'copy_formatted';
            void rustBridge.smartClipExecute(clip.id, action).catch(fail);
          }}>{clip.kind === 'url' ? tr(lang, 'Mở URL', 'Open URL')
            : clip.kind === 'file_path' ? tr(lang, 'Hiện tệp', 'Show file') : UI.actions.copy[lang]}</button>
          <button aria-label={UI.actions.dismiss[lang]} onClick={e => {
            e.stopPropagation(); void rustBridge.smartClipDismiss(clip.id).catch(fail);
          }}>×</button>
        </div>
      ) : card?.kind === 'pomodoro' ? (
        <div className="live-actions"><strong>Pomodoro · {timerText}</strong>
          <button onClick={e => {
            e.stopPropagation(); void rustBridge.pomodoroControl(pomodoro.running ? 'pause' : 'start').catch(fail);
          }}>{pomodoro.running ? UI.actions.pause[lang] : tr(lang, 'Tiếp tục', 'Resume')}</button>
        </div>
      ) : card?.kind === 'context' && context.suggestions.length ? (
        <div className="live-actions"><strong>{card.title}</strong>
          <button className="context-chip" onClick={e => {
            e.stopPropagation(); onSuggestion(context.suggestions[0]);
          }}>{suggestionLabel(lang, context.suggestions[0])}</button>
        </div>
      ) : activeAlert && (!card || card.id === 'ai:' + activeAlert.id) ? (
        <>
          <span className="pill-dot alert" />
          <span className="pill-alert-title" title={alertText(lang, activeAlert.message)}>
            {activeAlert.agentName}: {alertText(lang, activeAlert.title, activeAlert.agentName)}
          </span>
          {queuedAlertCount > 0 && <span className="pill-queue">+{queuedAlertCount}</span>}
          {activeAlert.actionable && <QuickReply reply={reply} compact />}
          <button className="mini-x" aria-label={UI.actions.dismiss[lang]} onClick={(e) => {
            e.stopPropagation();
            void reply.submitReply('dismissed');
          }}><X size={12} /></button>
        </>
      ) : card && card.kind !== 'media' ? (
        <div className="live-actions">
          <strong>
            {liveTitle(lang, card, cardAgent)} · {card.kind === 'ai_alert' && card.badge
              ? alertStatus(lang, card.badge) : card.kind === 'meeting'
                ? meetingSource(lang, card.subtitle) : card.badge || card.subtitle}
          </strong>
        </div>
      ) : (
        <>
          <AlbumArt compact />
          <span className="pill-track-title">{media.title}</span>
          <span className="pill-source">{media.sourceApp || UI.tabs.media[lang]}</span>
          <AudioSpectrumCanvas
            width={38}
            height={15}
            barCount={8}
            active={media.state === 'playing'}
            className="eq-canvas"
          />
        </>
      )}
    </div>
  );
}
