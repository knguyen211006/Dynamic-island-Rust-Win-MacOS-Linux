import { Download, Pin, Plus, Trash2 } from 'lucide-react';
import { useEffect, useState } from 'react';
import { rustBridge } from '../bridge';
import { tr, UI, useLang } from '../i18n';
import { noteForDisplay } from '../i18n/nativeLabels';
import type { NoteEntry } from '../types';

interface Props {
  notes: NoteEntry[];
}

export function NotesPanel({ notes }: Props) {
  const lang = useLang();
  const [selectedId, setSelectedId] = useState<string>(notes[0]?.id ?? '');
  const selected = notes.find((n) => n.id === selectedId) ?? notes[0] ?? null;

  const [title, setTitle] = useState(selected?.title ?? '');
  const [content, setContent] = useState(selected?.content ?? '');
  const display = noteForDisplay(lang, { id: selectedId, title, content });
  const [status, setStatus] = useState<'exported' | 'exportFailed' | null>(null);

  useEffect(() => {
    if (selected) {
      setSelectedId(selected.id);
      setTitle(selected.title);
      setContent(selected.content);
    } else {
      setSelectedId('');
      setTitle('');
      setContent('');
    }
  }, [selected?.id, notes.length]);

  const handleSave = (nextTitle: string, nextContent: string) => {
    setTitle(nextTitle);
    setContent(nextContent);
    if (selected) {
      void rustBridge.notesUpdate(selected.id, nextTitle, nextContent);
    }
  };

  const handleCreate = async () => {
    const id = await rustBridge.notesCreate(UI.notes.newTitle[lang], '');
    setSelectedId(id);
    setTitle(UI.notes.newTitle[lang]);
    setContent('');
  };

  const handleExport = async () => {
    if (!selected) return;
    try {
      await rustBridge.notesExportMd(selected.id);
      setStatus('exported');
      setTimeout(() => setStatus(null), 2000);
    } catch {
      setStatus('exportFailed');
    }
  };

  return (
    <div className="panel-body split-notes">
      <div className="notes-sidebar">
        <button className="chip accent full-w" onClick={() => void handleCreate()}>
          <Plus size={12} /> {tr(lang, 'Tạo ghi chú', 'New note')}
        </button>
        <div className="notes-list">
          {notes.map((n) => (
            <button
              key={n.id}
              className={`note-item ${selected?.id === n.id ? 'active' : ''}`}
              onClick={() => setSelectedId(n.id)}
            >
              <span className="note-item-title">
                {n.pinned ? '📌 ' : ''}
                {noteForDisplay(lang, n).title || UI.empty.untitled[lang]}
              </span>
            </button>
          ))}
        </div>
      </div>

      <div className="notes-editor">
        {selected ? (
          <>
            <div className="editor-bar">
              <input
                className="note-title-input"
                value={display.title}
                onChange={(e) => handleSave(e.target.value, content)}
                placeholder={tr(lang, 'Tiêu đề ghi chú...', 'Note title...')}
              />
              <button
                className={`mini-icon ${selected.pinned ? 'active-pin' : ''}`}
                title={selected.pinned ? tr(lang, 'Bỏ ghim', 'Unpin') : tr(lang, 'Ghim', 'Pin')}
                onClick={() => void rustBridge.notesTogglePin(selected.id)}
              >
                <Pin size={12} />
              </button>
              <button className="mini-icon" title={tr(lang, 'Xuất Markdown', 'Export Markdown')} onClick={() => void handleExport()}>
                <Download size={12} />
              </button>
              <button
                className="mini-icon muted"
                title={UI.actions.delete[lang]}
                onClick={() => void rustBridge.notesDelete(selected.id)}
              >
                <Trash2 size={12} />
              </button>
            </div>
            <textarea
              className="note-body-input"
              value={display.content}
              onChange={(e) => handleSave(title, e.target.value)}
              placeholder={tr(lang, 'Ghi nhanh ý tưởng, công việc... tự động lưu bằng Rust Core', 'Jot down ideas or tasks... changes are saved automatically.')}
            />
            {status && <span className="inline-ok">{UI.notes[status][lang]}</span>}
          </>
        ) : (
          <div className="empty-hint">{UI.empty.notes[lang]}</div>
        )}
      </div>
    </div>
  );
}
