import { useEffect } from 'react';
import { getWindowLabel } from './bridge';
import { IslandPill } from './components/IslandPill';
import { MonitorWindow } from './components/MonitorWindow';
import { PinImageView } from './components/PinImageView';
import { initIslandStore } from './store/islandStore';

export function App() {
  const windowLabel = getWindowLabel();
  const isPinWindow = windowLabel.startsWith('pin-');

  useEffect(() => {
    document.body.dataset.window = isPinWindow ? 'pin' : windowLabel;
    if (!isPinWindow) return initIslandStore();
  }, [windowLabel, isPinWindow]);

  if (isPinWindow) return <PinImageView pinId={windowLabel} />;
  return windowLabel === 'main' ? <IslandPill /> : <MonitorWindow />;
}
