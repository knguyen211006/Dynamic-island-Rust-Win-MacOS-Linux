import { Copy, ExternalLink, FileText, Link2, Pin, ShieldCheck, Trash2 } from 'lucide-react';
import { useEffect, useState } from 'react';
import { rustBridge } from '../bridge';
import { label, tr, UI, useLang, type Label } from '../i18n';
import { categoryLabel, clipboardPreview } from '../i18n/nativeLabels';
import { useIslandSelector } from '../store/islandStore';
import type { ClipboardItem } from '../types';

const filters = {
  all: label('Tất cả', 'All'), text: label('Văn bản', 'Text'), link: label('Liên kết', 'Link'),
  image: label('Ảnh', 'Image'), file: label('Tệp', 'File'),
};
type Filter = keyof typeof filters;
const kinds = Object.keys(filters) as Filter[];

export function ClipboardHistory({ items }: { items: ClipboardItem[] }) {
  const lang = useLang();
  const skipSecrets = useIslandSelector(s => s.settings.clipboardSkipSecrets);
  const [query, setQuery] = useState('');
  const [filter, setFilter] = useState<Filter>('all');
  const [copied, setCopied] = useState('');
  const [error, setError] = useState<Label | null>(null);
  useEffect(() => {
    if (!copied) return;
    const timer = window.setTimeout(() => setCopied(''), 1400);
    return () => window.clearTimeout(timer);
  }, [copied]);

  const search = query.trim().toLowerCase();
  const matches = items.filter(item => !search || [item.preview, item.text, item.category, ...(item.filePaths ?? [])]
    .some(value => value.toLowerCase().includes(search)));
  const counts = { all: matches.length, text: 0, link: 0, image: 0, file: 0 };
  for (const item of matches) counts[item.kind ?? 'text']++;
  const filtered = filter === 'all' ? matches : matches.filter(item => (item.kind ?? 'text') === filter);

  const run = async (request: Promise<boolean | void>, copyId?: string) => {
    setError(null);
    setCopied('');
    try {
      if (await request === false) throw new Error();
      if (copyId) setCopied(copyId);
    } catch {
      setError(copyId ? UI.status.copyFailed : UI.status.failed);
    }
  };

  return (
    <>
      <div className="inline-form">
        <input type="search" value={query} onChange={e => setQuery(e.target.value)}
          placeholder={tr(lang, 'Tìm văn bản, liên kết hoặc đường dẫn…', 'Search text, links or file paths…')} />
        {skipSecrets && <span className="chip on" title={tr(lang, 'Tự bỏ qua khóa API và mật khẩu', 'Skip API keys and passwords')}>
          <ShieldCheck size={11} /> {tr(lang, 'Lọc dữ liệu nhạy cảm', 'Secret Shield')}
        </span>}
        <button className="chip" onClick={() => void run(rustBridge.clipClear())}>
          {tr(lang, 'Xóa chưa ghim', 'Clear unpinned')}
        </button>
      </div>
      <div className="ai-filter-row clip-filters">
        {kinds.map(kind => <button key={kind} className={filter === kind ? 'chip on' : 'chip'}
          aria-pressed={filter === kind} onClick={() => setFilter(kind)}>{filters[kind][lang]} ({counts[kind]})</button>)}
        {error && <span className="inline-error" role="alert">{error[lang]}</span>}
      </div>
      <div className="scroll-list clip-list">
        {!filtered.length && <div className="empty-hint">{items.length
          ? tr(lang, 'Không có mục phù hợp', 'No matching items')
          : tr(lang, 'Sao chép văn bản, liên kết, ảnh hoặc tệp để xem tại đây.', 'Copy text, links, images or files to see them here.')}</div>}
        {filtered.map(item => {
          const kind = item.kind ?? 'text';
          const paths = item.filePaths ?? [];
          const preview = clipboardPreview(lang, item);
          const copyLabel = kind === 'image' ? tr(lang, 'Chép ảnh', 'Copy image')
            : kind === 'file' ? tr(lang, 'Chép tệp', 'Copy file') : UI.actions.copy[lang];
          const open = () => void run(rustBridge.openExternalUrl(item.text.trim()));
          return (
            <div key={item.id} className="agent-row">
              {kind === 'image' && item.imageDataUrl && <img src={item.imageDataUrl} className="clip-thumb" alt={preview} />}
              {kind === 'link' && <button className="chip on" onClick={open}><Link2 size={11} />{filters.link[lang]}</button>}
              {kind === 'file' && <span className="chip"><FileText size={11} />{filters.file[lang]}</span>}
              <div className="row-grow">
                <div className="agent-name" title={paths.join('\n') || preview}>{item.pinned && '📌 '}{preview}</div>
                {kind === 'text' && <div className="row-sub">{categoryLabel(lang, item.category)}</div>}
              </div>
              {kind === 'link' && <button className="chip" onClick={open}><ExternalLink size={11} />{tr(lang, 'Mở', 'Open')}</button>}
              <button className="chip" title={copyLabel} onClick={() => void run(rustBridge.clipCopyItem(item.id), item.id)}>
                <Copy size={11} /> {copied === item.id ? tr(lang, 'Đã chép', 'Copied') : copyLabel}
              </button>
              <button className={item.pinned ? 'mini-icon active-pin' : 'mini-icon'} aria-pressed={item.pinned}
                title={item.pinned ? tr(lang, 'Bỏ ghim', 'Unpin') : tr(lang, 'Ghim', 'Pin')}
                onClick={() => void run(rustBridge.clipTogglePin(item.id))}><Pin size={11} /></button>
              <button className="mini-icon muted" title={UI.actions.delete[lang]}
                onClick={() => void run(rustBridge.clipRemove(item.id))}><Trash2 size={11} /></button>
            </div>
          );
        })}
      </div>
    </>
  );
}
