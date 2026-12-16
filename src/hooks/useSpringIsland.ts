import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import { createBridgeListeners, onNativeDragState, rustBridge } from '../bridge';
import { stepSpringRk4, type SpringValue } from '../physics/spring';
import { useIslandSelector } from '../store/islandStore';

export type IslandMode = 'idle' | 'compact' | 'expanded';

const TARGETS: Record<IslandMode, { w: number; h: number; r: number }> = {
  idle: { w: 292, h: 40, r: 22 },
  compact: { w: 468, h: 48, r: 24 },
  expanded: { w: 790, h: 432, r: 28 },
};

function spring(value: number): SpringValue {
  return { value, target: value, velocity: 0 };
}

export function useSpringIsland(mode: IslandMode, idleWidth = TARGETS.idle.w) {
  const position = useIslandSelector((s) => s.settings.position);
  const isNotch = useIslandSelector((s) => s.settings.displayStyle === 'notch');
  const [dragOver, setDragOver] = useState(false);
  const shellRef = useRef<HTMLDivElement>(null);
  const springs = useRef({
    w: spring(TARGETS.idle.w), h: spring(TARGETS.idle.h), r: spring(TARGETS.idle.r),
  });
  const targetWidth = mode === 'idle' ? idleWidth : TARGETS[mode].w;

  useEffect(() => {
    const { on, dispose } = createBridgeListeners();
    on(onNativeDragState, setDragOver);
    return dispose;
  }, []);

  // Only the shell geometry changes per frame. Keep the tab subtree out of the RK4 loop.
  useLayoutEffect(() => {
    const el = shellRef.current;
    if (!el) return;
    const { w, h, r } = springs.current;
    w.target = targetWidth;
    h.target = TARGETS[mode].h;
    r.target = TARGETS[mode].r;

    const paint = () => {
      el.style.width = `${w.value}px`;
      el.style.height = `${h.value}px`;
      const radius = `${r.value}px`;
      el.style.borderRadius = isNotch ? `0 0 ${radius} ${radius}` : radius;
      const { left, top, width, height } = el.getBoundingClientRect();
      void rustBridge.reportIslandBounds(left, top, width, height, mode === 'expanded');
    };
    let lastTs = performance.now();
    let frame: number;
    const tick = (now: number) => {
      const dt = Math.max(0, now - lastTs) / 1000;
      lastTs = now;
      const movingW = stepSpringRk4(w, 320, 27, dt);
      const movingH = stepSpringRk4(h, 320, 27, dt);
      const movingR = stepSpringRk4(r, 320, 27, dt);
      paint();
      if (movingW || movingH || movingR) frame = requestAnimationFrame(tick);
    };
    paint();
    frame = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(frame);
  }, [mode, targetWidth, position, isNotch]);

  return { shellRef, dragOver, setDragOver, isNotch };
}
