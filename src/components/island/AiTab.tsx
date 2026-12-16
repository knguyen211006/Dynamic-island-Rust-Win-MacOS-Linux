import { Bell, BellOff, Check, Copy, ExternalLink, Puzzle, Radio, Send, Sparkles, X, Zap } from 'lucide-react';
import { useState } from 'react';
import { rustBridge } from '../../bridge';
import { alertStatus, tr, UI, useLang } from '../../i18n';
import { alertText } from '../../i18n/nativeLabels';
import { useIslandSelector } from '../../store/islandStore';

// Share the draft across compact/expanded views, scoped to the active alert.
export function useAiReply(onFailure: () => void) {
  const lang = useLang();
  const alertId = useIslandSelector((s) => s.aiMonitor.activeAlert?.id);
  const [draft, setDraft] = useState({ id: alertId, text: '' });
  const replyDraft = draft.id === alertId ? draft.text : '';
  const setReplyDraft = (text: string) => setDraft({ id: alertId, text });

  const submitReply = async (decision: 'approved' | 'replied' | 'dismissed') => {
    if (!alertId) return;
    try {
      if (decision === 'dismissed') await rustBridge.aiDismissAlert();
      else await rustBridge.aiRespondAlert(
        alertId,
        decision,
        decision === 'replied' ? replyDraft.trim() || tr(lang, 'OK tiếp tục đi', 'OK, go ahead') : undefined,
      );
      setDraft((prev) => prev.id === alertId ? { id: alertId, text: '' } : prev);
      // Rust keeps waiting/error cards in Live Stack even after they are read.
      await rustBridge.liveStackDismiss('ai:' + alertId);
    } catch {
      onFailure();
    }
  };
  return { replyDraft, setReplyDraft, submitReply };
}

export type AiReply = ReturnType<typeof useAiReply>;

export function QuickReply({ reply, compact = false }: { reply: AiReply; compact?: boolean }) {
  const lang = useLang();
  const { replyDraft, setReplyDraft, submitReply } = reply;
  return (
    <form className="alert-actions" onClick={(e) => e.stopPropagation()} onSubmit={(e) => {
      e.preventDefault();
      void submitReply('replied');
    }}>
      {!compact && (
        <button type="button" className="approve-btn" onClick={() => void submitReply('approved')}>
          <Check size={12} /> {tr(lang, 'Duyệt', 'Approve')}
        </button>
      )}
      <input
        size={compact ? 10 : undefined}
        value={replyDraft}
        onChange={(e) => setReplyDraft(e.target.value)}
        placeholder={compact ? tr(lang, 'Trả lời...', 'Reply...') : tr(lang, 'Trả lời nhanh cho AI...', 'Quick reply to AI...')}
      />
      <button type="submit" className="send-btn" aria-label={tr(lang, 'Gửi', 'Send')}>
        <Send size={12} />
      </button>
    </form>
  );
}

interface Props {
  reply: AiReply;
  showToast: (message: string) => void;
}

export function AiTab({ reply, showToast }: Props) {
  const aiMonitor = useIslandSelector((s) => s.aiMonitor);
  const companion = useIslandSelector((s) => s.companion);
  const webhookPort = useIslandSelector((s) => s.selfMetrics.webhookPort);
  const lang = useLang();
  const { activeAlert, queuedAlertCount } = aiMonitor;
  const queued = aiMonitor.alerts.filter((a) => !a.read && a.id !== activeAlert?.id);
  const webhook = `http://127.0.0.1:${webhookPort}/ai`;
  const copyWebhook = async () => {
    const ok = await rustBridge.writeClipboardText(webhook).catch(() => false);
    showToast(ok ? tr(lang, 'Đã sao chép URL webhook', 'Webhook URL copied')
      : tr(lang, 'Không sao chép được URL webhook', 'Could not copy webhook URL'));
  };

  const toggleFilter = (
    key: 'notifyWaiting' | 'notifyDone' | 'notifyError' | 'bellEnabled' | 'flashEnabled',
  ) => {
    void rustBridge.aiUpdateFilters({
      ...aiMonitor.settings,
      [key]: !aiMonitor.settings[key],
    });
  };

  return (
    <div className="panel-body ai-panel">
      <div className="ai-filter-row">
        <button
          className={`chip ${aiMonitor.settings.notifyWaiting ? 'on' : ''}`}
          onClick={() => toggleFilter('notifyWaiting')}
        >
          {UI.status.waiting[lang]}
        </button>
        <button
          className={`chip ${aiMonitor.settings.notifyDone ? 'on' : ''}`}
          onClick={() => toggleFilter('notifyDone')}
        >
          {UI.status.done[lang]}
        </button>
        <button
          className={`chip ${aiMonitor.settings.notifyError ? 'on' : ''}`}
          onClick={() => toggleFilter('notifyError')}
        >
          {UI.status.error[lang]}
        </button>
        <button
          className={`chip ${aiMonitor.settings.bellEnabled ? 'on' : ''}`}
          onClick={() => toggleFilter('bellEnabled')}
        >
          {aiMonitor.settings.bellEnabled ? <Bell size={11} /> : <BellOff size={11} />} {UI.status.bell[lang]}
        </button>
        <button
          className={aiMonitor.settings.flashEnabled ? 'chip on' : 'chip'}
          onClick={() => toggleFilter('flashEnabled')}
        >
          <Zap size={11} /> {UI.status.flash[lang]}
        </button>
        <button className="chip" title={webhook} onClick={() => void copyWebhook()}>
          <Copy size={11} /> {tr(lang, 'Sao chép webhook', 'Copy webhook')}
        </button>
        <button
          className="chip accent"
          onClick={() => void rustBridge.aiTestAlert('waiting')}
        >
          <Sparkles size={11} /> {tr(lang, 'Thử Ting-Ting', 'Test Ting-Ting')}
        </button>
      </div>

      <div className="companion-bar">
        <span className={`watcher-badge ${companion.watchersActive ? 'on' : ''}`}>
          <Radio size={11} /> {tr(lang, 'Theo dõi', 'Watchers')}:{' '}
          {companion.watchedSources.length > 0
            ? companion.watchedSources.join(' • ')
            : companion.watchersActive
              ? tr(lang, 'Đang hoạt động', 'Active')
              : tr(lang, 'Sẵn sàng', 'Ready')}
        </span>
        <button
          className="chip accent"
          title={companion.extensionDir || tr(lang, 'Mở thư mục Extension Chrome/Edge', 'Open Chrome/Edge extension folder')}
          onClick={() => {
            void rustBridge
              .companionOpenExtensionDir()
              .then((ok) =>
                showToast(
                  ok
                    ? tr(lang, 'Đã mở thư mục Companion Extension!', 'Companion extension folder opened')
                    : tr(lang, 'Chưa tìm thấy thư mục Extension', 'Extension folder not found'),
                ),
              )
              .catch(() => showToast(tr(lang, 'Không mở được thư mục Extension', 'Could not open extension folder')));
          }}
        >
          <Puzzle size={11} /> {tr(lang, 'Cài Extension (YouTube + Web AI)', 'Install extension (YouTube + Web AI)')}
        </button>
      </div>

      {activeAlert && (
        <div className="active-alert-card">
          <div className="alert-head">
            <strong>{activeAlert.agentName}</strong>
            <span className={`status-pill ${activeAlert.status}`}>{alertStatus(lang, activeAlert.status)}</span>
            {queuedAlertCount > 0 && <span className="pill-queue">+{queuedAlertCount}</span>}
            <button className="mini-x" aria-label={UI.actions.dismiss[lang]} onClick={() => void reply.submitReply('dismissed')}>
              <X size={12} />
            </button>
          </div>
          <div className="alert-msg">{alertText(lang, activeAlert.message)}</div>
          {activeAlert.actionable && <QuickReply reply={reply} />}
        </div>
      )}

      <div className="scroll-list">
        {queued.map((alert) => (
          <div key={alert.id} className="agent-row" title={alertText(lang, alert.message)}>
            <span className={`status-pill ${alert.status}`}>{alertStatus(lang, alert.status)}</span>
            <span className="agent-name">{alert.agentName} · {alertText(lang, alert.title, alert.agentName)}</span>
          </div>
        ))}
        {aiMonitor.agents.length === 0 ? (
          <div className="empty-hint">
            {tr(lang, 'Rust đang quét tiến trình AI thực tế + Session Watchers + POST', 'Scanning AI processes and watching sessions • POST')} {webhook}
          </div>
        ) : (
          aiMonitor.agents.map((ag) => {
            const muted = aiMonitor.settings.mutedAgents.some(
              (m) => m.toLowerCase() === ag.name.toLowerCase(),
            );
            return (
              <div key={ag.id} className="agent-row">
                <span className="agent-dot" />
                <span className="agent-name">
                  {ag.name} {ag.model ? `• ${ag.model}` : ''}
                </span>
                <span className="agent-mem">
                  {ag.processCount} {tr(lang, 'tiến trình', ag.processCount === 1 ? 'process' : 'processes')} • {ag.memoryMb.toFixed(0)} MB
                </span>
                <button
                  className={`mini-icon ${muted ? 'muted' : ''}`}
                  title={muted ? UI.actions.unmuteAgent[lang] : UI.actions.muteAgent[lang]}
                  onClick={() => void rustBridge.aiToggleMuteAgent(ag.name)}
                >
                  {muted ? <BellOff size={12} /> : <Bell size={12} />}
                </button>
                <button
                  className="mini-icon"
                  title={UI.actions.focusApp[lang]}
                  onClick={() => void rustBridge.focusApp(ag.name, ag.pid)}
                >
                  <ExternalLink size={12} />
                </button>
              </div>
            );
          })
        )}
      </div>
    </div>
  );
}
