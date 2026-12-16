import { ExternalLink, Music2, Pause, Play, SkipBack, SkipForward } from 'lucide-react';
import { useEffect, useMemo, useState } from 'react';
import { rustBridge } from '../../bridge';
import { tr, UI, useLang } from '../../i18n';
import { extractAlbumAccentRgb } from '../../lib/albumColor';
import { useIslandSelector } from '../../store/islandStore';
import { AudioSpectrumCanvas } from '../AudioSpectrumCanvas';

function fmtTime(sec: number): string {
  const s = Math.max(0, Math.floor(sec));
  const m = Math.floor(s / 60);
  const rem = s % 60;
  return `${m}:${String(rem).padStart(2, '0')}`;
}

// Ambient color belongs to the whole shell, including compact playback.
export function useAlbumGlow() {
  const artworkUrl = useIslandSelector((s) => s.media.artworkUrl);
  const playing = useIslandSelector((s) => s.media.state === 'playing');
  const [albumRgb, setAlbumRgb] = useState<string | null>(null);
  useEffect(() => {
    if (!artworkUrl) {
      setAlbumRgb(null);
      return;
    }
    const ctrl = new AbortController();
    void extractAlbumAccentRgb(artworkUrl, ctrl.signal).then((rgb) => {
      if (!ctrl.signal.aborted) setAlbumRgb(rgb);
    });
    return () => ctrl.abort();
  }, [artworkUrl]);
  return playing ? albumRgb : null;
}

export function AlbumArt({ compact = false }: { compact?: boolean }) {
  const lang = useLang();
  const src = useIslandSelector((s) => s.media.artworkUrl);
  const [failed, setFailed] = useState(false);
  useEffect(() => setFailed(false), [src]);
  if (!src || failed) {
    return compact ? <Music2 size={14} className="accent-icon" /> : <Music2 size={24} />;
  }
  return (
    <img
      src={src}
      alt={compact ? '' : tr(lang, 'Ảnh bìa album', 'Album art')}
      className={compact ? 'compact-art' : 'media-art-img'}
      onError={() => setFailed(true)}
    />
  );
}

export function MediaTab() {
  const lang = useLang();
  const media = useIslandSelector((s) => s.media);
  const lyrics = useIslandSelector((s) => s.lyrics);
  const currentLyric = useMemo(() => {
    if (!lyrics.lines.length) return null;
    let active = lyrics.lines[0];
    for (const line of lyrics.lines) {
      if (line.timeSec <= media.positionSec + 0.35) {
        active = line;
      } else {
        break;
      }
    }
    return active;
  }, [lyrics.lines, media.positionSec]);

  return (
    <div className="panel-body">
      <div className="media-hero">
        <div className="media-art">
          <AlbumArt />
        </div>
        <div className="media-meta">
          <span className="media-source-tag">
            {(media.sourceApp || tr(lang, 'Trình phát hệ thống', 'System player')).toUpperCase()}
          </span>
          <div className="media-title">{media.title || UI.empty.media[lang]}</div>
          <div className="media-artist">
            {media.artist || tr(lang, 'Mở YouTube hoặc Spotify để bắt đầu', 'Open YouTube or Spotify to get started')}
          </div>
        </div>
        <div className="media-spectrum" title={tr(lang, 'Phổ âm thanh trực tiếp', 'Live audio spectrum')}>
          <AudioSpectrumCanvas
            width={132}
            height={48}
            active={media.state === 'playing'}
            className="spectrum-hero"
          />
        </div>
        {media.sourceApp && (
          <button
            className="ghost-btn"
            onClick={() => void rustBridge.focusApp(media.sourceApp)}
          >
            <ExternalLink size={12} /> {tr(lang, 'Mở nguồn', 'Open player')}
          </button>
        )}
      </div>

      <div className="lyrics-bar">
        <span className="lyrics-tag">{tr(lang, 'LỜI NHẠC', 'LYRICS')}</span>
        <span className="lyrics-line">
          {currentLyric?.text ||
            (lyrics.status === 'loading'
              ? tr(lang, 'Đang tìm lời bài hát trên LRCLIB…', 'Searching LRCLIB for lyrics…')
              : UI.empty.lyrics[lang])}
        </span>
      </div>

      <div className="media-controls-row">
        <button className="ctrl-btn" aria-label={UI.actions.previous[lang]} onClick={() => void rustBridge.mediaCommand('previous')}>
          <SkipBack size={16} />
        </button>
        <button
          className="ctrl-btn primary"
          aria-label={media.state === 'playing' ? UI.actions.pause[lang] : tr(lang, 'Phát', 'Play')}
          onClick={() => void rustBridge.mediaCommand('toggle')}
        >
          {media.state === 'playing' ? <Pause size={18} /> : <Play size={18} />}
        </button>
        <button className="ctrl-btn" aria-label={UI.actions.next[lang]} onClick={() => void rustBridge.mediaCommand('next')}>
          <SkipForward size={16} />
        </button>
        <div className="media-progress-info">
          <span>{fmtTime(media.positionSec)}</span>
          <div className="progress-track">
            <div
              className="progress-fill"
              style={{
                width: `${media.durationSec > 0 ? Math.min(100, (media.positionSec / media.durationSec) * 100) : 0}%`,
              }}
            />
          </div>
          <span>{fmtTime(media.durationSec)}</span>
        </div>
      </div>
    </div>
  );
}
