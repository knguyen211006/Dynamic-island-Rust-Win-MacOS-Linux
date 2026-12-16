export interface SpringValue {
  value: number;
  velocity: number;
  target: number;
}

export function stepSpringRk4(
  s: SpringValue,
  stiffness: number,
  damping: number,
  dtSec: number,
): boolean {
  const dt = Math.min(dtSec, 0.033);
  const acc = (x: number, v: number) => stiffness * (s.target - x) - damping * v;

  const k1x = s.velocity;
  const k1v = acc(s.value, s.velocity);

  const k2x = s.velocity + 0.5 * dt * k1v;
  const k2v = acc(s.value + 0.5 * dt * k1x, k2x);

  const k3x = s.velocity + 0.5 * dt * k2v;
  const k3v = acc(s.value + 0.5 * dt * k2x, k3x);

  const k4x = s.velocity + dt * k3v;
  const k4v = acc(s.value + dt * k3x, k4x);

  s.value += (dt / 6) * (k1x + 2 * k2x + 2 * k3x + k4x);
  s.velocity += (dt / 6) * (k1v + 2 * k2v + 2 * k3v + k4v);

  const settled = Math.abs(s.target - s.value) < 0.2 && Math.abs(s.velocity) < 0.2;
  if (settled) {
    s.value = s.target;
    s.velocity = 0;
  }
  return !settled;
}
