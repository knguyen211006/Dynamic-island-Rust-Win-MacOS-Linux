import type { UI } from './i18n';

export type IslandTab = keyof typeof UI.tabs;
export const TAB_PRESETS = {
  minimal: ['media', 'ai', 'system'],
  standard: ['media', 'ai', 'notes', 'shelf', 'system'],
  pro: ['media', 'ai', 'notes', 'life', 'shelf', 'tools', 'system'],
} satisfies Record<string, IslandTab[]>;

export function visibleTabs(ids: string[] = TAB_PRESETS.pro): IslandTab[] {
  return TAB_PRESETS.pro.filter(id => id === 'system' || ids.includes(id));
}

export function matchingPreset(ids: IslandTab[]) {
  const presets = Object.keys(TAB_PRESETS) as (keyof typeof TAB_PRESETS)[];
  return presets.find(key => TAB_PRESETS[key].length === ids.length && TAB_PRESETS[key].every(id => ids.includes(id))) ?? 'custom';
}
