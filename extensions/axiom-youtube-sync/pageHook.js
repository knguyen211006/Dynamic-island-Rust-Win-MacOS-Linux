(() => {
  if (window.__AXIOM_YT_HOOK__) return;
  window.__AXIOM_YT_HOOK__ = true;

  const captionCache = new Map(); // videoId -> { lines: Array<{timeSec, text}> }

  function parseJson3Captions(json) {
    if (!json || !Array.isArray(json.events)) return [];
    const cues = [];
    for (const ev of json.events) {
      if (typeof ev.tStartMs !== 'number' || !Array.isArray(ev.segs)) continue;
      const text = ev.segs
        .map((s) => (s && typeof s.utf8 === 'string' ? s.utf8 : ''))
        .join('')
        .replace(/\r?\n/g, ' ')
        .replace(/\s+/g, ' ')
        .trim();
      if (!text) continue;
      const startSec = Number((ev.tStartMs / 1000).toFixed(2));
      const endSec =
        typeof ev.dDurationMs === 'number' && ev.dDurationMs > 0
          ? Number(((ev.tStartMs + ev.dDurationMs) / 1000).toFixed(2))
          : startSec + 4;
      cues.push({ startSec, endSec, text });
    }
    return buildTimedLinesWithGaps(cues);
  }

  function parseXmlCaptions(xmlText) {
    try {
      const parser = new DOMParser();
      const doc = parser.parseFromString(xmlText, 'text/xml');
      const nodes = Array.from(doc.querySelectorAll('text, p'));
      const cues = [];
      for (const node of nodes) {
        const startAttr = node.getAttribute('start') ?? node.getAttribute('t');
        const durAttr = node.getAttribute('dur') ?? node.getAttribute('d');
        if (!startAttr) continue;
        const isMs = node.tagName.toLowerCase() === 'p';
        const startSec = Number.parseFloat(startAttr) / (isMs ? 1000 : 1);
        const durSec = durAttr ? Number.parseFloat(durAttr) / (isMs ? 1000 : 1) : 4;
        const text = (node.textContent || '')
          .replace(/\r?\n/g, ' ')
          .replace(/\s+/g, ' ')
          .trim();
        if (!Number.isFinite(startSec) || !text) continue;
        cues.push({
          startSec: Number(startSec.toFixed(2)),
          endSec: Number((startSec + (Number.isFinite(durSec) && durSec > 0 ? durSec : 4)).toFixed(2)),
          text,
        });
      }
      return buildTimedLinesWithGaps(cues);
    } catch {
      return [];
    }
  }

  function buildTimedLinesWithGaps(cues) {
    if (cues.length === 0) return [];
    cues.sort((a, b) => a.startSec - b.startSec);
    const out = [];
    for (let i = 0; i < cues.length; i++) {
      const cur = cues[i];
      out.push({ timeSec: cur.startSec, text: cur.text });
      const next = cues[i + 1];
      // Insert instrumental break marker when there is >2.8s silence after this caption cue
      if (next && next.startSec - cur.endSec >= 2.8) {
        out.push({ timeSec: Number((cur.endSec + 0.3).toFixed(2)), text: '' });
      }
    }
    return out;
  }

  function emitCaptions(videoId, lines) {
    if (!videoId || !Array.isArray(lines) || lines.length < 2) return;
    captionCache.set(videoId, lines);
    window.postMessage({ type: 'AXIOM_YT_CAPTIONS', videoId, lines }, '*');
  }

  function parseTimedTextPayload(url, text) {
    if (!text) return;
    let videoId = '';
    try {
      const u = new URL(url, window.location.origin);
      videoId = u.searchParams.get('v') || '';
    } catch {}
    if (!videoId) {
      try {
        videoId = new URLSearchParams(window.location.search).get('v') || '';
      } catch {}
    }
    if (!videoId) return;

    const trimmed = text.trim();
    let lines = [];
    if (trimmed.startsWith('{')) {
      try {
        lines = parseJson3Captions(JSON.parse(trimmed));
      } catch {}
    } else if (trimmed.startsWith('<')) {
      lines = parseXmlCaptions(trimmed);
    }
    if (lines.length >= 2) {
      emitCaptions(videoId, lines);
    }
  }

  // Passively capture YouTube's own authenticated timedtext caption fetches
  const origFetch = window.fetch;
  if (typeof origFetch === 'function') {
    window.fetch = function (...args) {
      const url = typeof args[0] === 'string' ? args[0] : args[0]?.url || '';
      const p = origFetch.apply(this, args);
      if (typeof url === 'string' && url.includes('/api/timedtext')) {
        p.then((res) => res.clone().text())
          .then((txt) => parseTimedTextPayload(url, txt))
          .catch(() => {});
      }
      return p;
    };
  }

  const origOpen = XMLHttpRequest.prototype.open;
  const origSend = XMLHttpRequest.prototype.send;
  XMLHttpRequest.prototype.open = function (method, url, ...rest) {
    this.__axiomUrl = typeof url === 'string' ? url : '';
    return origOpen.call(this, method, url, ...rest);
  };
  XMLHttpRequest.prototype.send = function (...args) {
    if (this.__axiomUrl && this.__axiomUrl.includes('/api/timedtext')) {
      this.addEventListener('load', () => {
        try {
          if (typeof this.responseText === 'string') {
            parseTimedTextPayload(this.__axiomUrl, this.responseText);
          }
        } catch {}
      });
    }
    return origSend.apply(this, args);
  };

  // Actively request captionTracks from movie_player (works even when CC button is toggled OFF)
  async function tryFetchFromPlayer(videoId) {
    if (!videoId) return;
    if (captionCache.has(videoId)) {
      emitCaptions(videoId, captionCache.get(videoId));
      return;
    }
    try {
      const player = document.getElementById('movie_player');
      const resp =
        (player && typeof player.getPlayerResponse === 'function' ? player.getPlayerResponse() : null) ||
        window.ytInitialPlayerResponse;
      const tracks = resp?.captions?.playerCaptionsTracklistRenderer?.captionTracks;
      if (!Array.isArray(tracks) || tracks.length === 0) return;

      const manual = tracks.filter((t) => t && t.kind !== 'asr');
      const chosen =
        manual.find((t) => /^vi\b/i.test(t.languageCode || '')) ||
        manual[0] ||
        tracks.find((t) => /^vi\b/i.test(t.languageCode || '')) ||
        tracks[0];
      if (!chosen?.baseUrl) return;

      const url = chosen.baseUrl.includes('fmt=') ? chosen.baseUrl : `${chosen.baseUrl}&fmt=json3`;
      const r = await origFetch.call(window, url, { credentials: 'include' });
      const txt = await r.text();
      parseTimedTextPayload(url, txt);
    } catch {}
  }

  window.addEventListener('message', (evt) => {
    if (evt.source !== window || !evt.data) return;
    if (evt.data.type === 'AXIOM_YT_REQUEST_CAPTIONS' && evt.data.videoId) {
      void tryFetchFromPlayer(evt.data.videoId);
    }
  });
})();
