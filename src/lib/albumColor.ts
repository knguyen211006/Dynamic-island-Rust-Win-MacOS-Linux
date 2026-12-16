/**
 * Extract a vibrant dominant RGB accent color from an image data URL / URL
 * using a tiny offscreen 16x16 canvas.
 */
export function extractAlbumAccentRgb(
  src: string,
  signal?: AbortSignal,
): Promise<string | null> {
  return new Promise((resolve) => {
    if (!src || signal?.aborted) {
      resolve(null);
      return;
    }

    const img = new Image();
    img.crossOrigin = 'anonymous';

    const cleanup = () => {
      img.onload = null;
      img.onerror = null;
    };

    img.onload = () => {
      if (signal?.aborted) {
        cleanup();
        resolve(null);
        return;
      }
      try {
        const size = 16;
        const canvas = document.createElement('canvas');
        canvas.width = size;
        canvas.height = size;
        const ctx = canvas.getContext('2d');
        if (!ctx) {
          cleanup();
          resolve(null);
          return;
        }
        ctx.drawImage(img, 0, 0, size, size);
        const { data } = ctx.getImageData(0, 0, size, size);

        let rSum = 0;
        let gSum = 0;
        let bSum = 0;
        let wSum = 0;

        for (let i = 0; i < data.length; i += 4) {
          const a = data[i + 3];
          if (a < 64) continue;
          const r = data[i];
          const g = data[i + 1];
          const b = data[i + 2];
          const max = Math.max(r, g, b);
          const min = Math.min(r, g, b);
          const lum = (max + min) / 2;
          // Prefer colorful, mid-brightness pixels over flat black/white background.
          const sat = max === min ? 0 : (max - min) / 255;
          const lumFactor = lum < 24 || lum > 235 ? 0.15 : 1;
          const weight = (0.25 + sat * 2.5) * lumFactor;
          rSum += r * weight;
          gSum += g * weight;
          bSum += b * weight;
          wSum += weight;
        }

        cleanup();
        if (wSum <= 0) {
          resolve(null);
          return;
        }
        const r = Math.min(255, Math.max(40, Math.round(rSum / wSum)));
        const g = Math.min(255, Math.max(40, Math.round(gSum / wSum)));
        const b = Math.min(255, Math.max(40, Math.round(bSum / wSum)));
        resolve(`${r}, ${g}, ${b}`);
      } catch {
        cleanup();
        resolve(null);
      }
    };

    img.onerror = () => {
      cleanup();
      resolve(null);
    };

    img.src = src;
  });
}
