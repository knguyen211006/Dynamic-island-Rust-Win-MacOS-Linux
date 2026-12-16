import { Check, Lock } from 'lucide-react';
import { label, tr, UI, useLang } from '../i18n';
import { matchingPreset, TAB_PRESETS, visibleTabs, type IslandTab } from '../tabs';
import type { AppSettings } from '../types';

const presets = [
  ['minimal', label('Tối giản', 'Minimal')],
  ['standard', label('Tiêu chuẩn', 'Standard')],
  ['pro', label('Đầy đủ', 'Pro')],
] as const;

interface Props {
  settings: AppSettings;
  onPatchSettings: (patch: Partial<AppSettings>) => void;
}

export function TabVisibility({ settings, onPatchSettings }: Props) {
  const lang = useLang();
  const enabled = visibleTabs(settings.enabledTabs);
  const preset = matchingPreset(enabled);
  const toggle = (id: IslandTab) => {
    const enabledTabs = visibleTabs(enabled.includes(id) ? enabled.filter(tab => tab !== id) : [...enabled, id]);
    onPatchSettings({ enabledTabs, uiPreset: matchingPreset(enabledTabs) });
  };
  return (
    <section className="cc-tabs">
      <div className="cc-tabs-head">
        <strong>{tr(lang, 'Hiển thị tab', 'Tab Visibility')}</strong>
        {preset === 'custom' && <small>{tr(lang, 'Tùy chỉnh', 'Custom')}</small>}
        <div className="cc-seg">
          {presets.map(([key, name]) => (
            <button key={key} className={preset === key ? 'on' : ''} aria-pressed={preset === key}
              onClick={() => onPatchSettings({ enabledTabs: [...TAB_PRESETS[key]], uiPreset: key })}>
              {name[lang]}
            </button>
          ))}
        </div>
      </div>
      <div className="cc-tab-options">
        {TAB_PRESETS.pro.map(id => (
          <button key={id} className="cc-mini-btn" aria-pressed={enabled.includes(id)} disabled={id === 'system'}
            title={id === 'system' ? tr(lang, 'Luôn hiện để mở cài đặt', 'Always visible for access to settings') : UI.tabs[id][lang]}
            onClick={() => toggle(id)}>
            {id === 'system' ? <Lock size={10} /> : enabled.includes(id) && <Check size={10} />}
            {UI.tabs[id][lang]}
          </button>
        ))}
      </div>
    </section>
  );
}
