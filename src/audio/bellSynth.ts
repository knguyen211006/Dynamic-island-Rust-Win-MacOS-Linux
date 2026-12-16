let audioCtx: AudioContext | null = null;

function ctx(): AudioContext | null {
  try {
    if (!audioCtx) {
      audioCtx = new AudioContext();
    }
    if (audioCtx.state === 'suspended') {
      void audioCtx.resume();
    }
    return audioCtx;
  } catch {
    return null;
  }
}

export function playTingTing(variant: 'waiting' | 'done' | 'error' = 'waiting'): void {
  const c = ctx();
  if (!c) return;
  const now = c.currentTime;
  const notes =
    variant === 'error'
      ? [520, 392]
      : variant === 'done'
        ? [880, 1174.66]
        : [1046.5, 1318.5, 1567.98];

  notes.forEach((freq, idx) => {
    const osc = c.createOscillator();
    const gain = c.createGain();
    osc.type = 'sine';
    osc.frequency.setValueAtTime(freq, now + idx * 0.11);
    gain.gain.setValueAtTime(0.0001, now + idx * 0.11);
    gain.gain.exponentialRampToValueAtTime(0.11, now + idx * 0.11 + 0.015);
    gain.gain.exponentialRampToValueAtTime(0.0001, now + idx * 0.11 + 0.28);
    osc.connect(gain);
    gain.connect(c.destination);
    osc.start(now + idx * 0.11);
    osc.stop(now + idx * 0.11 + 0.3);
  });
}
