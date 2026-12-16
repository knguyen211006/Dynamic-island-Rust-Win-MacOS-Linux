import { useState } from 'react';
import { rustBridge } from '../bridge';
import { tr, UI, useLang } from '../i18n';
import { categoryLabel, macroName, suggestionLabel } from '../i18n/nativeLabels';
import type { ContextActionSuggestion, ContextSnapshot, MacroStep, WorkflowMacro } from '../types';

export interface MacroProps {
  macros: WorkflowMacro[];
  context: ContextSnapshot;
  onSuggestion: (item: ContextActionSuggestion) => void;
}

export function MacrosPanel({ macros, context, onSuggestion }: MacroProps) {
  const lang = useLang();
  const [open, setOpen] = useState(false);
  const [name, setName] = useState('');
  const [description, setDescription] = useState('');
  const [target, setTarget] = useState('notes');
  const [selected, setSelected] = useState<string[]>([]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState(false);
  const choices: [string, MacroStep][] = [
    [tr(lang, 'Giữ màn hình sáng', 'Keep display awake'), { type: 'setCaffeine', value: true }],
    [tr(lang, 'Ẩn khi chụp', 'Hide from capture'), { type: 'setHideFromCapture', value: true }],
    [tr(lang, 'Chế độ Zen', 'Zen Mode'), { type: 'setZenMode', value: true }],
    [tr(lang, 'Tạm dừng nhạc', 'Pause media'), { type: 'mediaCommand', value: 'pause' }],
    [tr(lang, 'Pomodoro 25 phút', 'Pomodoro 25 min'), { type: 'startPomodoro', value: 25 }],
    [UI.actions.switchTab[lang], { type: 'switchTab', value: target }],
    [tr(lang, 'Chụp → OCR → Ghi chú', 'Capture → OCR → Note'), { type: 'captureOcrToNote' }],
  ];
  async function perform(action: () => Promise<unknown>) {
    setBusy(true);
    setError(false);
    try { await action(); } catch { setError(true); } finally { setBusy(false); }
  }
  async function save() {
    const steps = choices.map(([, step]) => step).filter(step => selected.includes(step.type));
    await rustBridge.macroSave({ id: crypto.randomUUID(), name: name.trim(), description: description.trim(),
      icon: 'zap', builtin: false, steps });
    setOpen(false);
    setName('');
    setDescription('');
    setSelected([]);
  }
  const { activeApp, suggestions } = context;
  return <div className="macro-panel">
    <div className="macro-bar">
      <strong>{activeApp.processName || '—'} · {categoryLabel(lang, activeApp.category)}</strong>
      {suggestions.map(item => <button className="chip context-chip" key={item.id}
        onClick={() => onSuggestion(item)}>{suggestionLabel(lang, item)}</button>)}
      <button className="chip accent" onClick={() => setOpen(!open)}>
        {open ? UI.actions.close[lang] : tr(lang, '+ Tạo macro mới', '+ New macro')}
      </button>
    </div>
    {error && <span role="alert">{UI.status.failed[lang]}</span>}
    {open && <form className="macro-grid" onSubmit={e => { e.preventDefault(); void perform(save); }}>
      <input required placeholder={tr(lang, 'Tên macro', 'Macro name')} value={name} onChange={e => setName(e.target.value)} />
      <input placeholder={tr(lang, 'Mô tả', 'Description')} value={description} onChange={e => setDescription(e.target.value)} />
      {choices.map(([label, step]) => <div key={step.type}>
        <label><input type="checkbox" checked={selected.includes(step.type)} onChange={e =>
          setSelected(e.target.checked ? [...selected, step.type] : selected.filter(t => t !== step.type))} /> {label}</label>
        {step.type === 'switchTab' && <select aria-label={label} value={target} onChange={e => setTarget(e.target.value)}>
          {Object.entries(UI.tabs).map(([tab, title]) =>
            <option key={tab} value={tab}>{title[lang]}</option>)}
        </select>}
      </div>)}
      <button className="chip accent" disabled={busy || !name.trim() || !selected.length}>{UI.actions.save[lang]}</button>
    </form>}
    <div className="macro-grid">{macros.map(m => <article key={m.id}>
      <div><strong>{macroName(lang, m)}</strong><small>{m.description}</small></div>
      <button className="chip" disabled={busy} onClick={() => perform(() => rustBridge.macroRun(m.id))}>{tr(lang, 'Chạy', 'Run')}</button>
      {!m.builtin && <button className="chip" disabled={busy} onClick={() => perform(() => rustBridge.macroDelete(m.id))}>{UI.actions.delete[lang]}</button>}
    </article>)}</div>
  </div>;
}
