import { useEffect, useRef } from 'react';
import { readSpectrum, spectrumIsLive, SPECTRUM_BARS } from '../audio/spectrumStore';

interface Props {
  width: number;
  height: number;
  /** When false the bars decay to rest and the render loop idles. */
  active: boolean;
  barCount?: number;
  className?: string;
}

function cssVar(el: HTMLElement, name: string, fallback: string): string {
  const v = getComputedStyle(el).getPropertyValue(name).trim();
  return v || fallback;
}

function roundedBar(
  ctx: CanvasRenderingContext2D,
  x: number,
  y: number,
  w: number,
  h: number,
  r: number,
): void {
  const rr = Math.min(r, w / 2, h / 2);
  ctx.beginPath();
  ctx.moveTo(x + rr, y);
  ctx.lineTo(x + w - rr, y);
  ctx.quadraticCurveTo(x + w, y, x + w, y + rr);
  ctx.lineTo(x + w, y + h - rr);
  ctx.quadraticCurveTo(x + w, y + h, x + w - rr, y + h);
  ctx.lineTo(x + rr, y + h);
  ctx.quadraticCurveTo(x, y + h, x, y + h - rr);
  ctx.lineTo(x, y + rr);
  ctx.quadraticCurveTo(x, y, x + rr, y);
  ctx.closePath();
  ctx.fill();
}

export function AudioSpectrumCanvas({ width, height, active, barCount = SPECTRUM_BARS, className }: Props) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const activeRef = useRef(active);
  activeRef.current = active;

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    const dpr = window.devicePixelRatio || 1;
    canvas.width = Math.round(width * dpr);
    canvas.height = Math.round(height * dpr);
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);

    const display = new Array<number>(barCount).fill(0);
    const peaks = new Array<number>(barCount).fill(0);
    const peakHold = new Array<number>(barCount).fill(0);
    let accent = cssVar(canvas, '--cyan', '#38bdf8');
    let accentTick = 0;
    let rafId = 0;
    let timerId = 0;
    let last = performance.now();
    let phase = 0;

    const tick = (now: number) => {
      const dt = Math.min(0.1, (now - last) / 1000);
      last = now;
      phase += dt;
      accentTick += dt;
      if (accentTick >= 0.8) {
        accentTick = 0;
        accent = cssVar(canvas, '--cyan', '#38bdf8');
      }
      const live = activeRef.current && spectrumIsLive();
      const src = readSpectrum();

      ctx.clearRect(0, 0, width, height);
      const gap = Math.max(1.5, width * 0.018);
      const barW = (width - gap * (barCount - 1)) / barCount;
      let energy = 0;

      for (let i = 0; i < barCount; i += 1) {
        let target = 0;
        if (live) {
          target = src[Math.min(SPECTRUM_BARS - 1, Math.floor((i / barCount) * SPECTRUM_BARS))] ?? 0;
        } else if (activeRef.current) {
          // Gentle idle shimmer while playing but no FFT frames arrived yet.
          target = 0.12 + 0.1 * (0.5 + 0.5 * Math.sin(phase * 3 + i * 0.7));
        }
        // Fast attack, smooth decay.
        const cur = display[i];
        display[i] = target > cur ? cur + (target - cur) * Math.min(1, dt * 30) : cur - (cur - target) * Math.min(1, dt * 7);
        energy += display[i];

        // Peak caps with gravity.
        if (display[i] >= peaks[i]) {
          peaks[i] = display[i];
          peakHold[i] = 0.18;
        } else if (peakHold[i] > 0) {
          peakHold[i] -= dt;
        } else {
          peaks[i] = Math.max(display[i], peaks[i] - dt * 0.9);
        }

        const h = Math.max(2, display[i] * (height - 3));
        const x = i * (barW + gap);
        const y = height - h;
        const grad = ctx.createLinearGradient(0, height, 0, y);
        grad.addColorStop(0, '#6366f1');
        grad.addColorStop(1, accent);
        ctx.fillStyle = grad;
        ctx.shadowColor = accent;
        ctx.shadowBlur = 5 + display[i] * 8;
        roundedBar(ctx, x, y, barW, h, barW / 2);

        if (peaks[i] > 0.06) {
          ctx.shadowBlur = 0;
          ctx.fillStyle = 'rgba(255,255,255,0.8)';
          const py = height - peaks[i] * (height - 3) - 2.5;
          roundedBar(ctx, x, Math.max(0, py), barW, 1.6, 0.8);
        }
      }
      ctx.shadowBlur = 0;

      // Stop burning frames when fully settled and inactive.
      if (!activeRef.current && energy < 0.01) {
        ctx.clearRect(0, 0, width, height);
        const flat = Math.max(1.5, barW / 2);
        ctx.fillStyle = 'rgba(148,163,184,0.25)';
        for (let i = 0; i < barCount; i += 1) {
          roundedBar(ctx, i * (barW + gap), height - flat, barW, flat, flat / 2);
        }
        timerId = window.setTimeout(() => {
          last = performance.now();
          rafId = requestAnimationFrame(tick);
        }, 250);
        return;
      }
      rafId = requestAnimationFrame(tick);
    };
    rafId = requestAnimationFrame(tick);
    return () => {
      cancelAnimationFrame(rafId);
      clearTimeout(timerId);
    };
  }, [width, height, barCount]);

  return (
    <canvas
      ref={canvasRef}
      className={className ?? 'spectrum-canvas'}
      style={{ width: `${width}px`, height: `${height}px` }}
    />
  );
}
