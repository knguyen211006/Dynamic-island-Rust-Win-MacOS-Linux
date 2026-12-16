import {
  Calculator,
  ClipboardList,
  Copy,
  CornerDownLeft,
  FileText,
  Folder,
  NotebookPen,
  Repeat,
  Search,
  Zap,
} from 'lucide-react';
import { useEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import {
  convertUnits,
  evaluateMath,
  foldText,
  formatConverted,
  formatNumber,
  fuzzyScore,
  plainNumber,
} from '../lib/calc';
import { rustBridge } from '../bridge';
import { label, tr, UI, useLang, type Label } from '../i18n';
import { categoryLabel, clipboardPreview, macroName, noteForDisplay, suggestionLabel } from '../i18n/nativeLabels';
import type { ClipboardItem, NoteEntry, ShelfFileItem } from '../types';
import type { MacroProps } from './MacrosPanel';

export interface PaletteAction {
  id: string;
  label: string;
  hint: string;
  keywords?: string;
  icon: ReactNode;
  run: () => void | Promise<void>;
}

interface Props extends MacroProps {
  notes: NoteEntry[];
  shelf: ShelfFileItem[];
  clipboard: ClipboardItem[];
  actions: PaletteAction[];
  onGoNotes: () => void;
  onClose: () => void;
  onToast: (msg: string) => void;
}

interface Row {
  key: string;
  kind: 'calc' | 'convert' | 'action' | 'note' | 'shelf' | 'clip';
  icon: ReactNode;
  title: string;
  sub: string;
  tag: string;
  run: () => void | Promise<void>;
  score: number;
}

const KIND_TAG: Record<Row['kind'], Label> = {
  calc: label('Tính', 'Math'),
  convert: label('Đổi', 'Convert'),
  action: label('Lệnh', 'Action'),
  note: UI.tabs.notes,
  shelf: UI.tabs.shelf,
  clip: label('Bảng nhớ tạm', 'Clipboard'),
};

export function CommandPalette({
  notes,
  shelf,
  clipboard,
  actions, macros, context, onSuggestion,
  onGoNotes,
  onClose,
  onToast,
}: Props) {
  const lang = useLang();
  const [query, setQuery] = useState('');
  const [cursor, setCursor] = useState(0);
  const inputRef = useRef<HTMLInputElement | null>(null);
  const listRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    inputRef.current?.focus();
  }, []);

  const copyAndClose = (request: Promise<boolean>, message: string) => {
    void request.catch(() => false).then((ok) => onToast(ok ? message : UI.status.copyFailed[lang]));
    onClose();
  };

  const rows = useMemo<Row[]>(() => {
    const copyHint = tr(lang, 'Enter để sao chép kết quả', 'Press Enter to copy the result');
    const copied = tr(lang, 'Đã chép', 'Copied');
    const q = query.trim();
    const out: Row[] = [];

    if (q) {
      const math = evaluateMath(q);
      if (math !== null) {
        out.push({
          key: 'calc',
          kind: 'calc',
          icon: <Calculator size={14} />,
          title: `= ${formatNumber(math)}`,
          sub: `${q} • ${copyHint}`,
          tag: KIND_TAG.calc[lang],
          run: () => copyAndClose(rustBridge.writeClipboardText(plainNumber(math)), `${copied} ${formatNumber(math)}`),
          score: 10_000,
        });
      }
      const conv = convertUnits(q);
      if (conv) {
        const text = `${formatConverted(conv.value)} ${conv.toLabel}`;
        out.push({
          key: 'convert',
          kind: 'convert',
          icon: <Repeat size={14} />,
          title: `${conv.amount} ${conv.fromLabel} = ${text}`,
          sub: conv.approx ? tr(lang, 'Tỷ giá ngoại tuyến ước tính • Enter để chép', 'Estimated offline rate • Enter to copy') : copyHint,
          tag: KIND_TAG.convert[lang],
          run: () => copyAndClose(rustBridge.writeClipboardText(text), `${copied} ${text}`),
          score: 9_999,
        });
      }
    }

    const needle = foldText(q);
    const consider = (row: Omit<Row, 'score'>, haystack: string) => {
      if (!needle) {
        if (row.kind === 'action') out.push({ ...row, score: 0 });
        return;
      }
      const s = fuzzyScore(foldText(haystack), needle);
      if (s >= 0) out.push({ ...row, score: s });
    };

    const dynamic: PaletteAction[] = macros.map(m => ({
      id: 'macro-' + m.id, label: tr(lang, 'Chạy Macro: ', 'Run Macro: ') + macroName(lang, m), keywords: m.name,
      hint: m.description, icon: <Zap size={14} />,
      run: async () => {
        try { await rustBridge.macroRun(m.id); } catch { onToast(tr(lang, 'Không chạy được macro', 'Macro failed')); }
      },
    }));
    for (const item of context.suggestions) dynamic.push({
      id: item.id, label: tr(lang, 'Ngữ cảnh: ', 'Context: ') + suggestionLabel(lang, item),
      hint: context.activeApp.processName, keywords: item.label, icon: <Zap size={14} />,
      run: () => onSuggestion(item),
    });
    for (const a of [...dynamic, ...actions]) {
      consider(
        {
          key: `a:${a.id}`,
          kind: 'action',
          icon: a.icon,
          title: a.label,
          sub: a.hint,
          tag: KIND_TAG.action[lang],
          run: async () => {
            onClose();
            await a.run();
          },
        },
        `${a.label} ${a.keywords ?? ''}`,
      );
    }
    for (const n of notes) {
      const { title, content } = noteForDisplay(lang, n);
      consider(
        {
          key: `n:${n.id}`,
          kind: 'note',
          icon: <NotebookPen size={14} />,
          title: title || UI.empty.untitled[lang],
          sub: content.replace(/\s+/g, ' ').slice(0, 80),
          tag: KIND_TAG.note[lang],
          run: () => {
            onClose();
            onGoNotes();
          },
        },
        `${title} ${content.slice(0, 400)}`,
      );
    }
    for (const f of shelf) {
      consider(
        {
          key: `s:${f.id}`,
          kind: 'shelf',
          icon: f.isDirectory ? <Folder size={14} /> : <FileText size={14} />,
          title: f.name,
          sub: f.path,
          tag: KIND_TAG.shelf[lang],
          run: () => {
            void rustBridge.shelfOpen(f.path);
            onClose();
          },
        },
        `${f.name} ${f.path}`,
      );
    }
    for (const c of clipboard) {
      consider(
        {
          key: `c:${c.id}`,
          kind: 'clip',
          icon: <ClipboardList size={14} />,
          title: clipboardPreview(lang, c),
          sub: `${categoryLabel(lang, c.category)} • ${tr(lang, 'Enter để chép lại', 'Press Enter to copy again')}`,
          tag: KIND_TAG.clip[lang],
          run: () => copyAndClose(rustBridge.clipCopyItem(c.id), tr(lang, 'Đã chép lại từ lịch sử', 'Copied from history')),
        },
        c.text.slice(0, 400),
      );
    }

    out.sort((a, b) => b.score - a.score);
    return out.slice(0, 9);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [query, notes, shelf, clipboard, actions, macros, context, onSuggestion, lang, onToast]);

  useEffect(() => {
    setCursor(0);
  }, [query, lang]);

  useEffect(() => {
    const el = listRef.current?.children[cursor] as HTMLElement | undefined;
    el?.scrollIntoView({ block: 'nearest' });
  }, [cursor]);

  const onKeyDown = (e: React.KeyboardEvent<HTMLInputElement>) => {
    if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      onClose();
    } else if (e.key === 'ArrowDown') {
      e.preventDefault();
      setCursor((c) => (rows.length ? (c + 1) % rows.length : 0));
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      setCursor((c) => (rows.length ? (c - 1 + rows.length) % rows.length : 0));
    } else if (e.key === 'Enter') {
      e.preventDefault();
      void rows[cursor]?.run();
    }
  };

  return (
    <div className="palette-backdrop" onClick={onClose}>
      <div className="palette-card" onClick={(e) => e.stopPropagation()}>
        <div className="palette-input-row">
          <Search size={15} className="accent-icon" />
          <input
            ref={inputRef}
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            onKeyDown={onKeyDown}
            placeholder={tr(lang, 'Gõ lệnh, tính (150000*12%), đổi đơn vị (100 usd to vnd), tìm ghi chú hoặc tệp…',
              'Run a command, calculate (150000*12%), convert (100 usd to vnd), find notes or files…')}
            spellCheck={false}
          />
          <kbd>Esc</kbd>
        </div>

        <div className="palette-list" ref={listRef}>
          {rows.length === 0 ? (
            <div className="empty-hint">{tr(lang, 'Không có kết quả cho', 'No results for')} “{query}”</div>
          ) : (
            rows.map((r, i) => (
              <button
                key={r.key}
                className={`palette-row kind-${r.kind} ${i === cursor ? 'active' : ''}`}
                onMouseEnter={() => setCursor(i)}
                onClick={() => void r.run()}
              >
                <span className="palette-icon">{r.icon}</span>
                <span className="palette-text">
                  <strong>{r.title}</strong>
                  <small>{r.sub}</small>
                </span>
                <span className="palette-tag">{r.tag}</span>
                {(r.kind === 'calc' || r.kind === 'convert') && (
                  <span className="palette-copy">
                    <Copy size={11} /> {UI.actions.copy[lang]}
                  </span>
                )}
              </button>
            ))
          )}
        </div>

        <div className="palette-foot">
          <span>
            <Zap size={10} /> {tr(lang, '↑↓ chọn', '↑↓ select')}
          </span>
          <span>
            <CornerDownLeft size={10} /> {tr(lang, 'chạy / chép', 'run / copy')}
          </span>
          <span>{tr(lang, 'Ctrl+K đóng/mở', 'Ctrl+K toggle')}</span>
        </div>
      </div>
    </div>
  );
}
