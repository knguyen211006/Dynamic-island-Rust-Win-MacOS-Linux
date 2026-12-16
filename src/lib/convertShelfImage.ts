import { rustBridge } from '../bridge';

export const formats = { png: 'PNG', jpg: 'JPG', webp: 'WebP', pdf: 'PDF' } as const;
export type ImageFormat = keyof typeof formats;

async function encode(canvas: HTMLCanvasElement, mime: string) {
  const blob = await new Promise<Blob | null>(resolve => canvas.toBlob(resolve, mime, 0.92));
  // WebViews can silently fall back to PNG for unsupported encoders.
  if (!blob || blob.type !== mime) throw new Error('unsupported_encoder');
  return new Uint8Array(await blob.arrayBuffer());
}

export async function convertShelfImage(sourcePath: string, ext: ImageFormat) {
  const image = new Image();
  image.src = await rustBridge.shelfReadFileDataUrl(sourcePath);
  await image.decode();
  const canvas = document.createElement('canvas');
  const width = canvas.width = image.naturalWidth;
  const height = canvas.height = image.naturalHeight;
  const ctx = canvas.getContext('2d');
  if (!ctx || !width || !height) throw new Error('invalid_image');
  if (ext === 'jpg') {
    ctx.fillStyle = '#fff';
    ctx.fillRect(0, 0, width, height);
  }
  ctx.drawImage(image, 0, 0);
  let bytes: Uint8Array;
  if (ext === 'pdf') {
    const { PDFDocument } = await import('pdf-lib');
    const pdf = await PDFDocument.create();
    const png = await pdf.embedPng(await encode(canvas, 'image/png'));
    pdf.addPage([width, height]).drawImage(png, { x: 0, y: 0, width, height });
    bytes = await pdf.save();
  } else {
    bytes = await encode(canvas, ext === 'jpg' ? 'image/jpeg' : 'image/' + ext);
  }
  return rustBridge.shelfSaveConvertedFile(sourcePath, ext, Array.from(bytes));
}
