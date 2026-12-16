import { ChevronLeft, ChevronRight } from 'lucide-react';
import { useState } from 'react';
import { tr, useLang } from '../i18n';

// Use local calendar dates, even when a meeting falls near midnight UTC.
export function dayKey(date: Date) {
  return [date.getFullYear(), date.getMonth() + 1, date.getDate()].map(n => String(n).padStart(2, '0')).join('-');
}

interface Props {
  scheduled: Set<string>;
  today: string;
  selected: string | null;
  onSelect: (day: string | null) => void;
}

export function MiniMonth({ scheduled, today, selected, onSelect }: Props) {
  const lang = useLang();
  const [month, setMonth] = useState(() => new Date((selected ?? today) + 'T12:00:00'));
  const y = month.getFullYear();
  const m = month.getMonth();
  const offset = (new Date(y, m, 1).getDay() + 6) % 7;
  const length = new Date(y, m + 1, 0).getDate();
  const weekdays = lang === 'vi' ? ['T2', 'T3', 'T4', 'T5', 'T6', 'T7', 'CN'] : ['Mo', 'Tu', 'We', 'Th', 'Fr', 'Sa', 'Su'];
  const shift = (delta: number) => {
    setMonth(new Date(y, m + delta, 1));
    onSelect(null);
  };
  return (
    <section className="mini-month">
      <header>
        <button className="mini-icon" title={tr(lang, 'Tháng trước', 'Previous month')} onClick={() => shift(-1)}><ChevronLeft size={12} /></button>
        <strong>{month.toLocaleDateString(lang, { month: 'long', year: 'numeric' })}</strong>
        <button className="mini-icon" title={tr(lang, 'Tháng sau', 'Next month')} onClick={() => shift(1)}><ChevronRight size={12} /></button>
        <button className={selected ? 'chip' : 'chip on'} onClick={() => onSelect(null)}>{tr(lang, 'Tất cả', 'All')}</button>
      </header>
      <div className="month-days">
        {weekdays.map(day => <span key={day}>{day}</span>)}
        {Array.from({ length }, (_, i) => {
          const date = new Date(y, m, i + 1);
          const key = dayKey(date);
          return (
            <button key={key} style={i === 0 ? { gridColumnStart: offset + 1 } : undefined}
              className={scheduled.has(key) ? 'scheduled' : ''} aria-current={today === key ? 'date' : undefined}
              aria-pressed={selected === key} title={date.toLocaleDateString(lang, { dateStyle: 'full' })}
              onClick={() => onSelect(selected === key ? null : key)}>{i + 1}</button>
          );
        })}
      </div>
    </section>
  );
}
