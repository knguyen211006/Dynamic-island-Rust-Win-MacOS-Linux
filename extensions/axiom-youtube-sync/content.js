(() => {
  if (window.__AXIOM_YT_CONTENT__) return;
  window.__AXIOM_YT_CONTENT__ = true;

  let currentVideoId = '';
  let cachedLines = null;
  let sentLinesForVideo = '';
  let hadDomCaptionForVideo = false;
  let lastDomCaption = '';
  let lastSendTs = 0;

  function detectBrowserName() {
    const ua = navigator.userAgent;
    if (ua.includes('Edg/')) return 'Edge';
    if (ua.includes('CocCoc')) return 'Cốc Cốc';
    if (ua.includes('OPR/') || ua.includes('Opera')) return 'Opera';
    if (ua.includes('Brave')) return 'Brave';
    if (ua.includes('Firefox')) return 'Firefox';
    return 'Chrome';
  }

  function getVideoId() {
    try {
      const u = new URL(window.location.href);
      const v = u.searchParams.get('v');
      if (v) return v;
      const m = u.pathname.match(/\/shorts\/([a-zA-Z0-9_-]{11})/);
      return m ? m[1] : '';
    } catch {
      return '';
    }
  }

  function getTrackMeta() {
    const isMusic = window.location.hostname === 'music.youtube.com';
    let title = '';
    let artist = '';

    if (isMusic) {
      title = document.querySelector('ytmusic-player-bar .title')?.textContent?.trim() || '';
      artist =
        document.querySelector('ytmusic-player-bar .byline a')?.textContent?.trim() ||
        document.querySelector('ytmusic-player-bar .byline')?.textContent?.trim() ||
        '';
    } else {
      title =
        document.querySelector('h1.ytd-watch-metadata yt-formatted-string')?.textContent?.trim() ||
        document.querySelector('h1.title yt-formatted-string')?.textContent?.trim() ||
        document.title.replace(/^\(\d+\)\s*/, '').replace(/\s*-\s*YouTube\s*$/i, '').trim();
      artist =
        document.querySelector('ytd-video-owner-renderer #channel-name a')?.textContent?.trim() ||
        document.querySelector('#owner #channel-name a')?.textContent?.trim() ||
        '';
    }
    return { title, artist };
  }

  function getVisibleDomCaption() {
    const segs = document.querySelectorAll('.ytp-caption-window-container .ytp-caption-segment');
    if (!segs || segs.length === 0) return '';
    return Array.from(segs)
      .map((el) => (el.textContent || '').trim())
      .filter(Boolean)
      .join(' ')
      .replace(/\s+/g, ' ')
      .trim();
  }

  window.addEventListener('message', (evt) => {
    if (evt.source !== window || !evt.data) return;
    if (evt.data.type === 'AXIOM_YT_CAPTIONS' && Array.isArray(evt.data.lines)) {
      const vid = evt.data.videoId || getVideoId();
      if (vid && vid === currentVideoId) {
        cachedLines = evt.data.lines;
        sentLinesForVideo = '';
        sendSync(true);
      }
    }
  });

  function sendSync(force = false) {
    const video = document.querySelector('video.html5-main-video') || document.querySelector('video');
    if (!video || !Number.isFinite(video.duration) || video.duration < 2) return;

    const videoId = getVideoId();
    if (!videoId) return;

    if (videoId !== currentVideoId) {
      currentVideoId = videoId;
      cachedLines = null;
      sentLinesForVideo = '';
      hadDomCaptionForVideo = false;
      lastDomCaption = '';
      window.postMessage({ type: 'AXIOM_YT_REQUEST_CAPTIONS', videoId }, '*');
      window.setTimeout(() => {
        if (currentVideoId === videoId && !cachedLines) {
          window.postMessage({ type: 'AXIOM_YT_REQUEST_CAPTIONS', videoId }, '*');
        }
      }, 1500);
    }

    const now = Date.now();
    if (!force && now - lastSendTs < 450) return;
    if (video.paused && !force && now - lastSendTs < 2500) return;
    lastSendTs = now;

    const { title, artist } = getTrackMeta();
    if (!title) return;

    const payload = {
      videoId,
      title,
      artist,
      sourceApp: detectBrowserName(),
      artworkUrl: `https://i.ytimg.com/vi/${videoId}/hqdefault.jpg`,
      state: video.paused || video.ended ? 'paused' : 'playing',
      positionSec: Number(video.currentTime.toFixed(2)),
      durationSec: Number(video.duration.toFixed(1)),
      playbackRate: Number((video.playbackRate || 1).toFixed(2)),
    };

    if (cachedLines && cachedLines.length >= 2) {
      if (sentLinesForVideo !== videoId) {
        payload.lines = cachedLines;
        sentLinesForVideo = videoId;
      }
    } else {
      const domCap = getVisibleDomCaption();
      if (domCap) hadDomCaptionForVideo = true;
      if (hadDomCaptionForVideo) {
        payload.liveCaption = domCap;
        lastDomCaption = domCap;
      }
    }

    try {
      chrome.runtime.sendMessage({ type: 'AXIOM_MEDIA_SYNC', payload });
    } catch {
      // Extension context reloaded
    }
  }

  let hookedVideo = null;
  function attachVideoListeners() {
    const video = document.querySelector('video.html5-main-video') || document.querySelector('video');
    if (!video || video === hookedVideo) return;
    hookedVideo = video;
    for (const ev of ['play', 'pause', 'seeked', 'ratechange', 'loadedmetadata']) {
      video.addEventListener(ev, () => sendSync(true));
    }
  }

  // Watch live subtitle DOM changes when user enables YouTube CC
  const captionObserver = new MutationObserver(() => {
    if (!cachedLines && currentVideoId) {
      const domCap = getVisibleDomCaption();
      if (domCap !== lastDomCaption) {
        sendSync(true);
      }
    }
  });
  const startObserver = () => {
    const target = document.getElementById('movie_player') || document.body;
    if (target) {
      captionObserver.observe(target, { childList: true, subtree: true, characterData: true });
    }
  };
  startObserver();

  window.addEventListener('yt-navigate-finish', () => {
    attachVideoListeners();
    sendSync(true);
  });

  window.setInterval(() => {
    attachVideoListeners();
    sendSync(false);
  }, 500);
})();
