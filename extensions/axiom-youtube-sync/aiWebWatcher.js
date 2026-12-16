(() => {
  if (window.__AXIOM_WEB_AI_WATCHER__) return;
  window.__AXIOM_WEB_AI_WATCHER__ = true;

  function detectProvider() {
    const host = window.location.hostname.toLowerCase();
    const path = window.location.pathname.toLowerCase();
    if (host.includes('chatgpt.com') || host.includes('chat.openai.com')) {
      return { id: 'web-chatgpt', name: 'ChatGPT' };
    }
    if (host.includes('claude.ai')) {
      return { id: 'web-claude', name: 'Claude Web' };
    }
    if (host.includes('gemini.google.com')) {
      return { id: 'web-gemini', name: 'Gemini Web' };
    }
    if (host.includes('perplexity.ai')) {
      return { id: 'web-perplexity', name: 'Perplexity' };
    }
    if (host.includes('deepseek.com')) {
      return { id: 'web-deepseek', name: 'DeepSeek' };
    }
    if (host.includes('grok.com') || (host.includes('x.com') && path.includes('/i/grok'))) {
      return { id: 'web-grok', name: 'Grok' };
    }
    if (host.includes('copilot.microsoft.com')) {
      return { id: 'web-copilot', name: 'Copilot Web' };
    }
    return null;
  }

  function detectBrowserName() {
    const ua = navigator.userAgent;
    if (ua.includes('Edg/')) return 'Edge';
    if (ua.includes('CocCoc')) return 'Cốc Cốc';
    if (ua.includes('OPR/') || ua.includes('Opera')) return 'Opera';
    if (ua.includes('Brave')) return 'Brave';
    if (ua.includes('Firefox')) return 'Firefox';
    return 'Chrome';
  }

  const provider = detectProvider();
  if (!provider) return;

  const browserName = detectBrowserName();
  const QUESTION_RE =
    /(bạn muốn|có muốn|chọn cách|bạn chọn|xác nhận|tiếp tục không|đồng ý không|ý bạn|lựa chọn nào|should i\b|would you like\b|do you want\b|please confirm|which option|let me know|want me to\b|shall i\b)/i;

  function isVisible(el) {
    if (!el) return false;
    const rect = el.getBoundingClientRect();
    return rect.width > 0 && rect.height > 0;
  }

  function isGeneratingNow() {
    const stopSelectors = [
      'button[data-testid="stop-button"]',
      'button[data-testid="composer-stop-button"]',
      'button[aria-label*="Stop streaming" i]',
      'button[aria-label*="Stop generating" i]',
      'button[aria-label*="Stop response" i]',
      'button[aria-label*="Stop" i]',
      'button[aria-label*="Dừng" i]',
      '.result-streaming',
      '[data-is-streaming="true"]',
      'mat-icon[fonticon="stop"]',
    ];
    for (const sel of stopSelectors) {
      const nodes = document.querySelectorAll(sel);
      for (const n of nodes) {
        if (!isVisible(n)) continue;
        const label = (n.getAttribute('aria-label') || n.textContent || '').toLowerCase();
        if (sel.includes('aria-label*="Stop"') && /video|audio|voice|record|dictat/i.test(label)) {
          continue;
        }
        return true;
      }
    }
    return false;
  }

  function getAssistantMessages() {
    const selectorMap = {
      'web-chatgpt': [
        '[data-message-author-role="assistant"] .markdown',
        '[data-message-author-role="assistant"]',
        'article[data-testid^="conversation-turn-"] .markdown',
      ],
      'web-claude': [
        '[data-is-streaming] .font-claude-message',
        '.font-claude-response',
        '.font-claude-message',
        '[data-testid="chat-message-content"]',
      ],
      'web-gemini': [
        'model-response message-content',
        'message-content .markdown',
        '.response-content',
      ],
      'web-perplexity': ['.prose', '[dir="auto"] .markdown'],
      'web-deepseek': ['.ds-markdown', '[class*="markdown"]'],
      'web-grok': ['.response-content-markdown', '.message-bubble', '.prose'],
      'web-copilot': ['[data-content="ai-message"]', '.ac-textBlock', '.markdown'],
    };

    const list = selectorMap[provider.id] || ['.markdown', '.prose'];
    for (const sel of list) {
      const els = document.querySelectorAll(sel);
      if (els && els.length > 0) return Array.from(els);
    }
    return [];
  }

  function extractLatestReply() {
    const els = getAssistantMessages();
    if (els.length === 0) return { count: 0, text: '' };
    const last = els[els.length - 1];
    const raw = (last.innerText || last.textContent || '').replace(/\s+/g, ' ').trim();
    return { count: els.length, text: raw };
  }

  function looksLikeQuestion(text) {
    const tail = text.slice(-220).trim();
    if (!tail) return false;
    if (/\?["'”’)\]]*\s*$/.test(tail)) return true;
    if (tail.includes('?') && tail.length - tail.lastIndexOf('?') <= 90) return true;
    return QUESTION_RE.test(tail);
  }

  function sendAiEvent(payload) {
    try {
      chrome.runtime.sendMessage({ type: 'AXIOM_AI_EVENT', payload });
    } catch {
      // Extension reloaded
    }
  }

  // --- Two-Way Live Reply Injection (Axiom Island -> ChatGPT / Claude / Gemini / DeepSeek / etc.) ---
  function findComposerInput() {
    const selectors = [
      '#prompt-textarea',
      'div.ProseMirror[contenteditable="true"]',
      'rich-textarea [contenteditable="true"]',
      'textarea[data-testid*="prompt"]',
      'textarea[placeholder]',
      'div[contenteditable="true"][role="textbox"]',
      'textarea',
      'div[contenteditable="true"]',
    ];
    for (const sel of selectors) {
      const nodes = document.querySelectorAll(sel);
      for (const n of nodes) {
        if (isVisible(n)) return n;
      }
    }
    return null;
  }

  function findSendButton() {
    const selectors = [
      'button[data-testid="send-button"]',
      'button[data-testid="composer-submit-button"]',
      'button[aria-label*="Send" i]',
      'button[aria-label*="Gửi" i]',
      'button[aria-label*="Submit" i]',
      'button.send-button',
      'button[type="submit"]',
    ];
    for (const sel of selectors) {
      const nodes = document.querySelectorAll(sel);
      for (const n of nodes) {
        if (isVisible(n) && !n.disabled && n.getAttribute('aria-disabled') !== 'true') {
          return n;
        }
      }
    }
    return null;
  }

  function injectAndSendReply(text) {
    const input = findComposerInput();
    if (!input) return false;

    userJustSentAt = Date.now();
    input.focus();

    if (input.tagName === 'TEXTAREA' || input.tagName === 'INPUT') {
      const proto = Object.getOwnPropertyDescriptor(
        input.tagName === 'TEXTAREA' ? HTMLTextAreaElement.prototype : HTMLInputElement.prototype,
        'value',
      );
      if (proto && proto.set) {
        proto.set.call(input, text);
      } else {
        input.value = text;
      }
      input.dispatchEvent(new Event('input', { bubbles: true }));
      input.dispatchEvent(new Event('change', { bubbles: true }));
    } else {
      // ProseMirror / Quill / contenteditable composer (ChatGPT, Claude, Gemini)
      const sel = window.getSelection();
      const range = document.createRange();
      range.selectNodeContents(input);
      sel?.removeAllRanges();
      sel?.addRange(range);
      let inserted = false;
      try {
        inserted = document.execCommand('insertText', false, text);
      } catch {
        inserted = false;
      }
      if (!inserted || !(input.textContent || '').includes(text.slice(0, 8))) {
        input.innerHTML = '';
        const p = document.createElement('p');
        p.textContent = text;
        input.appendChild(p);
      }
      input.dispatchEvent(new InputEvent('input', { bubbles: true, inputType: 'insertText', data: text }));
    }

    // Wait 140ms for React/ProseMirror state to enable the Send button, then submit!
    window.setTimeout(() => {
      userJustSentAt = Date.now();
      const btn = findSendButton();
      if (btn) {
        btn.click();
      } else {
        input.dispatchEvent(
          new KeyboardEvent('keydown', {
            key: 'Enter',
            code: 'Enter',
            keyCode: 13,
            which: 13,
            bubbles: true,
            cancelable: true,
          }),
        );
      }
    }, 140);
    return true;
  }

  // --- Fast First-Question & Streaming State Machine ---
  let initialized = false;
  let wasGenerating = false;
  let baselineCount = 0;
  let lastNotifiedSignature = '';
  let settleTimer = null;
  let lastUrl = window.location.href;
  let genStartedAt = 0;
  let userJustSentAt = 0;
  let lastActivityAt = Date.now();
  let lastThinkingSentAt = 0;
  let lastDomText = '';
  let lastDomChangeAt = 0;

  function anchorBaseline() {
    const snap = extractLatestReply();
    baselineCount = snap.count;
    lastNotifiedSignature = `${snap.count}:${snap.text.slice(-120)}`;
    lastDomText = snap.text;
    wasGenerating = isGeneratingNow();
    if (settleTimer) {
      window.clearTimeout(settleTimer);
      settleTimer = null;
    }
    initialized = true;
  }

  // Fast boot (250ms instead of 1500ms so sending Question #1 immediately is NEVER missed!)
  window.setTimeout(anchorBaseline, 250);

  // Detect instant user submission (Enter in composer or Send click) so SPA redirect / -> /c/<id> never resets the active turn!
  document.addEventListener(
    'keydown',
    (e) => {
      if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) {
        const t = e.target;
        if (t && (t.tagName === 'TEXTAREA' || t.isContentEditable || t.id === 'prompt-textarea')) {
          userJustSentAt = Date.now();
          if (!initialized) anchorBaseline();
        }
      }
    },
    true,
  );

  document.addEventListener(
    'click',
    (e) => {
      const btn = e.target && e.target.closest ? e.target.closest('button') : null;
      if (!btn) return;
      const tid = (btn.getAttribute('data-testid') || '').toLowerCase();
      const aria = (btn.getAttribute('aria-label') || '').toLowerCase();
      if (tid.includes('send') || tid.includes('submit') || aria.includes('send') || aria.includes('gửi')) {
        userJustSentAt = Date.now();
        if (!initialized) anchorBaseline();
      }
    },
    true,
  );

  function notifyCompletedReply() {
    const snap = extractLatestReply();
    if (!snap.text || snap.text.length < 2) return;
    const sig = `${snap.count}:${snap.text.slice(-120)}`;
    if (sig === lastNotifiedSignature) return;
    lastNotifiedSignature = sig;
    baselineCount = snap.count;

    const asksUser = looksLikeQuestion(snap.text);
    const preview = snap.text.length > 155 ? `${snap.text.slice(0, 154)}…` : snap.text;
    const durSec = genStartedAt > 0 ? Math.round((Date.now() - genStartedAt) / 1000) : 0;
    const durTag = durSec >= 2 ? ` (${durSec}s)` : '';

    sendAiEvent({
      id: provider.id,
      agent: provider.name,
      category: 'web-ai',
      status: asksUser ? 'waiting' : 'done',
      title: asksUser
        ? `${provider.name} đang hỏi lại bạn!${durTag}`
        : `${provider.name} đã trả lời xong!${durTag}`,
      message: preview,
      appTarget: browserName,
      tabUrl: window.location.href,
      sound: true,
      flash: true,
      actionable: asksUser,
    });
    lastActivityAt = Date.now();
    genStartedAt = 0;
  }

  function tick() {
    const now = Date.now();

    if (window.location.href !== lastUrl) {
      const prevUrl = lastUrl;
      lastUrl = window.location.href;
      // CRITICAL FIX: When sending Question #1 on ChatGPT/Claude/Gemini, the SPA immediately
      // transitions from `/` or `/new` -> `/c/<uuid>` WHILE streaming! NEVER reset baseline during an active send!
      const isNewChatTransition =
        wasGenerating ||
        now - userJustSentAt < 14_000 ||
        /\/(new|app)?\/?(\?.*)?$/i.test(prevUrl);
      if (!isNewChatTransition) {
        initialized = false;
        window.setTimeout(anchorBaseline, 450);
        return;
      }
    }

    if (!initialized) return;

    const generating = isGeneratingNow();
    const snap = extractLatestReply();
    if (snap.text !== lastDomText) {
      lastDomText = snap.text;
      lastDomChangeAt = now;
    }

    if (generating && !wasGenerating) {
      wasGenerating = true;
      genStartedAt = now;
      if (settleTimer) {
        window.clearTimeout(settleTimer);
        settleTimer = null;
      }
      if (now - lastThinkingSentAt > 1200) {
        lastThinkingSentAt = now;
        sendAiEvent({
          id: provider.id,
          agent: provider.name,
          category: 'web-ai',
          status: 'thinking',
          title: `${provider.name} đang trả lời...`,
          message: `Đang tạo câu trả lời trên ${browserName}`,
          appTarget: browserName,
          tabUrl: window.location.href,
          silent: true,
        });
      }
      return;
    }

    if (!generating && wasGenerating) {
      wasGenerating = false;
      if (settleTimer) window.clearTimeout(settleTimer);
      settleTimer = window.setTimeout(() => {
        settleTimer = null;
        if (!isGeneratingNow()) {
          notifyCompletedReply();
        }
      }, 280);
      return;
    }

    // Fast-reply / SPA-first-question catch: new assistant message appeared after baseline and stabilized
    if (!generating && snap.count > baselineCount && snap.text.length >= 2) {
      if (now - lastDomChangeAt >= 320 && !settleTimer) {
        settleTimer = window.setTimeout(() => {
          settleTimer = null;
          if (!isGeneratingNow()) {
            notifyCompletedReply();
          }
        }, 180);
      }
    }
  }

  // Reactive DOM observer (throttled at 140ms) for instant zero-lag detection
  let obsTimer = null;
  const observer = new MutationObserver(() => {
    if (obsTimer) return;
    obsTimer = window.setTimeout(() => {
      obsTimer = null;
      tick();
    }, 140);
  });
  if (document.body) {
    observer.observe(document.body, { childList: true, subtree: true, characterData: true });
  }

  window.setInterval(tick, 320);

  // Adaptive outbound reply poller: fast 700ms when recently active, lightweight 2600ms when idle > 5 min
  function scheduleOutboundPoll() {
    const isRecentlyActive =
      wasGenerating ||
      Date.now() - Math.max(lastActivityAt, userJustSentAt) < 5 * 60 * 1000;
    const delay = isRecentlyActive ? 700 : 2600;
    window.setTimeout(() => {
      try {
        chrome.runtime.sendMessage(
          { type: 'AXIOM_POLL_OUTBOUND', agentId: provider.id, tabUrl: window.location.href },
          (res) => {
            if (!chrome.runtime.lastError && res && res.reply && typeof res.reply.text === 'string' && res.reply.text.trim()) {
              lastActivityAt = Date.now();
              injectAndSendReply(res.reply.text.trim());
            }
            scheduleOutboundPoll();
          },
        );
      } catch {
        // Extension reloaded
      }
    }, delay);
  }
  scheduleOutboundPoll();
})();
