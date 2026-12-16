const MEDIA_ENDPOINT = 'http://127.0.0.1:47821/media-sync';
const AI_ENDPOINT = 'http://127.0.0.1:47821/ai';
const AI_OUTBOUND_ENDPOINT = 'http://127.0.0.1:47821/ai/outbound';

chrome.runtime.onMessage.addListener((msg, _sender, sendResponse) => {
  if (!msg) return;

  if (msg.type === 'AXIOM_MEDIA_SYNC' && msg.payload) {
    fetch(MEDIA_ENDPOINT, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(msg.payload),
    }).catch(() => undefined);
    return;
  }

  if (msg.type === 'AXIOM_AI_EVENT' && msg.payload) {
    fetch(AI_ENDPOINT, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ ...msg.payload, source: 'browser-extension' }),
    }).catch(() => undefined);
    return;
  }

  if (msg.type === 'AXIOM_POLL_OUTBOUND') {
    const params = new URLSearchParams();
    if (msg.agentId) params.set('agentId', msg.agentId);
    if (msg.tabUrl) params.set('tabUrl', msg.tabUrl);
    fetch(`${AI_OUTBOUND_ENDPOINT}?${params.toString()}`)
      .then((res) => (res.ok ? res.json() : null))
      .then((data) => sendResponse({ reply: data?.reply ?? null }))
      .catch(() => sendResponse({ reply: null }));
    return true; // keep async message channel open
  }
});
