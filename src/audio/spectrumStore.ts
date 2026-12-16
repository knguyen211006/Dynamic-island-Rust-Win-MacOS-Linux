// Lightweight mutable store for live WASAPI FFT bands (16 bars, 0..1).
// Kept outside React state so ~30-60 Hz updates never trigger re-renders.

export const SPECTRUM_BARS = 16;

const latest: number[] = new Array<number>(SPECTRUM_BARS).fill(0);
let lastAt = 0;

export function pushSpectrum(bands: number[]): void {
  const n = bands.length;
  if (n === 0) return;
  for (let i = 0; i < SPECTRUM_BARS; i += 1) {
    // Resample if Rust sends a different band count.
    const src = n === SPECTRUM_BARS ? i : Math.min(n - 1, Math.floor((i / SPECTRUM_BARS) * n));
    const v = bands[src];
    latest[i] = Number.isFinite(v) ? Math.max(0, Math.min(1, v)) : 0;
  }
  lastAt = performance.now();
}

export function readSpectrum(): readonly number[] {
  return latest;
}

/** True when Rust pushed a spectrum frame within the last `withinMs`. */
export function spectrumIsLive(withinMs = 1500): boolean {
  return lastAt > 0 && performance.now() - lastAt < withinMs;
}
