import {
  ArrowUpRight,
  Camera,
  Check,
  Copy,
  Crop,
  Download,
  EyeOff,
  FileText,
  Pin,
  Square,
  Undo2,
} from 'lucide-react';
import { useCallback, useEffect, useRef, useState } from 'react';
import { rustBridge } from '../bridge';
import { label, tr, UI, useLang, type Label } from '../i18n';
import { studioError } from '../i18n/nativeLabels';

type ToolKind = 'crop' | 'arrow' | 'rect' | 'blur';

interface Point {
  x: number;
  y: number;
}

interface Rect {
  x: number;
  y: number;
  w: number;
  h: number;
}

function normalizeRect(a: Point, b: Point): Rect {
  return {
    x: Math.min(a.x, b.x),
    y: Math.min(a.y, b.y),
    w: Math.abs(b.x - a.x),
    h: Math.abs(b.y - a.y),
  };
}

function drawArrow(
  ctx: CanvasRenderingContext2D,
  from: Point,
  to: Point,
  scaleBase: number,
) {
  const lw = Math.max(3, scaleBase * 0.004);
  const headLen = Math.max(14, lw * 4.2);
  const angle = Math.atan2(to.y - from.y, to.x - from.x);

  ctx.save();
  ctx.strokeStyle = '#ef4444';
  ctx.fillStyle = '#ef4444';
  ctx.lineWidth = lw;
  ctx.lineCap = 'round';
  ctx.lineJoin = 'round';

  ctx.beginPath();
  ctx.moveTo(from.x, from.y);
  ctx.lineTo(to.x, to.y);
  ctx.stroke();

  ctx.beginPath();
  ctx.moveTo(to.x, to.y);
  ctx.lineTo(
    to.x - headLen * Math.cos(angle - Math.PI / 6),
    to.y - headLen * Math.sin(angle - Math.PI / 6),
  );
  ctx.lineTo(
    to.x - headLen * Math.cos(angle + Math.PI / 6),
    to.y - headLen * Math.sin(angle + Math.PI / 6),
  );
  ctx.closePath();
  ctx.fill();
  ctx.restore();
}

function applyPixelateBlur(
  ctx: CanvasRenderingContext2D,
  r: Rect,
  canvasWidth: number,
  canvasHeight: number,
) {
  const x = Math.max(0, Math.floor(r.x));
  const y = Math.max(0, Math.floor(r.y));
  const w = Math.min(canvasWidth - x, Math.ceil(r.w));
  const h = Math.min(canvasHeight - y, Math.ceil(r.h));
  if (w < 4 || h < 4) return;

  const block = Math.max(10, Math.round(Math.min(w, h) / 8));
  const smallW = Math.max(1, Math.floor(w / block));
  const smallH = Math.max(1, Math.floor(h / block));

  const tmp = document.createElement('canvas');
  tmp.width = smallW;
  tmp.height = smallH;
  const tctx = tmp.getContext('2d');
  if (!tctx) return;

  tctx.imageSmoothingEnabled = true;
  tctx.drawImage(ctx.canvas, x, y, w, h, 0, 0, smallW, smallH);

  ctx.save();
  ctx.imageSmoothingEnabled = false;
  ctx.drawImage(tmp, 0, 0, smallW, smallH, x, y, w, h);
  ctx.strokeStyle = 'rgba(255,255,255,0.35)';
  ctx.lineWidth = 1.5;
  ctx.strokeRect(x, y, w, h);
  ctx.restore();
}

export function ScreenStudioView() {
  const lang = useLang();
  const [tool, setTool] = useState<ToolKind>('crop');
  const [history, setHistory] = useState<string[]>([]);
  const [currentUrl, setCurrentUrl] = useState<string>('');
  const [imgSize, setImgSize] = useState<{ w: number; h: number }>({ w: 0, h: 0 });
  const [cropRect, setCropRect] = useState<Rect | null>(null);
  const [busy, setBusy] = useState(false);
  const [status, setStatus] = useState<Label | null>(null);
  const [ocrText, setOcrText] = useState('');
  const [copiedOcr, setCopiedOcr] = useState(false);

  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const imgRef = useRef<HTMLImageElement | null>(null);
  const dragStart = useRef<Point | null>(null);
  const dragNow = useRef<Point | null>(null);

  const redraw = useCallback(
    (previewCrop?: Rect | null, previewDrag?: { from: Point; to: Point } | null) => {
      const canvas = canvasRef.current;
      const img = imgRef.current;
      if (!canvas || !img) return;
      const ctx = canvas.getContext('2d');
      if (!ctx) return;

      ctx.clearRect(0, 0, canvas.width, canvas.height);
      ctx.drawImage(img, 0, 0, canvas.width, canvas.height);

      const activeCrop = previewCrop ?? cropRect;
      if (activeCrop && activeCrop.w > 4 && activeCrop.h > 4) {
        ctx.save();
        ctx.fillStyle = 'rgba(2, 6, 23, 0.52)';
        ctx.fillRect(0, 0, canvas.width, canvas.height);
        ctx.drawImage(
          img,
          activeCrop.x,
          activeCrop.y,
          activeCrop.w,
          activeCrop.h,
          activeCrop.x,
          activeCrop.y,
          activeCrop.w,
          activeCrop.h,
        );
        ctx.strokeStyle = '#38bdf8';
        ctx.lineWidth = Math.max(2, canvas.width * 0.0025);
        ctx.setLineDash([8, 5]);
        ctx.strokeRect(activeCrop.x, activeCrop.y, activeCrop.w, activeCrop.h);
        ctx.restore();
      }

      if (previewDrag) {
        if (tool === 'arrow') {
          drawArrow(ctx, previewDrag.from, previewDrag.to, canvas.width);
        } else if (tool === 'rect') {
          const r = normalizeRect(previewDrag.from, previewDrag.to);
          ctx.save();
          ctx.strokeStyle = '#ef4444';
          ctx.lineWidth = Math.max(3, canvas.width * 0.004);
          ctx.strokeRect(r.x, r.y, r.w, r.h);
          ctx.restore();
        } else if (tool === 'blur') {
          const r = normalizeRect(previewDrag.from, previewDrag.to);
          ctx.save();
          ctx.fillStyle = 'rgba(148, 163, 184, 0.45)';
          ctx.fillRect(r.x, r.y, r.w, r.h);
          ctx.strokeStyle = '#e2e8f0';
          ctx.lineWidth = 2;
          ctx.strokeRect(r.x, r.y, r.w, r.h);
          ctx.restore();
        }
      }
    },
    [cropRect, tool],
  );

  useEffect(() => {
    if (!currentUrl) return;
    const img = new Image();
    img.onload = () => {
      imgRef.current = img;
      setImgSize({ w: img.naturalWidth, h: img.naturalHeight });
      const canvas = canvasRef.current;
      if (canvas) {
        canvas.width = img.naturalWidth;
        canvas.height = img.naturalHeight;
        redraw(null, null);
      }
    };
    img.src = currentUrl;
  }, [currentUrl, redraw]);

  useEffect(() => {
    redraw(cropRect, null);
  }, [cropRect, redraw]);

  const toCanvasPoint = (e: React.PointerEvent<HTMLCanvasElement>): Point => {
    const canvas = canvasRef.current;
    if (!canvas) return { x: 0, y: 0 };
    const rect = canvas.getBoundingClientRect();
    const x = ((e.clientX - rect.left) / Math.max(1, rect.width)) * canvas.width;
    const y = ((e.clientY - rect.top) / Math.max(1, rect.height)) * canvas.height;
    return {
      x: Math.max(0, Math.min(canvas.width, x)),
      y: Math.max(0, Math.min(canvas.height, y)),
    };
  };

  const commitCanvasSnapshot = () => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const nextUrl = canvas.toDataURL('image/png');
    setHistory((prev) => [...prev, currentUrl]);
    setCurrentUrl(nextUrl);
  };

  const handlePointerDown = (e: React.PointerEvent<HTMLCanvasElement>) => {
    if (!currentUrl) return;
    e.currentTarget.setPointerCapture(e.pointerId);
    const pt = toCanvasPoint(e);
    dragStart.current = pt;
    dragNow.current = pt;
    if (tool === 'crop') {
      setCropRect(null);
    }
  };

  const handlePointerMove = (e: React.PointerEvent<HTMLCanvasElement>) => {
    if (!dragStart.current) return;
    const pt = toCanvasPoint(e);
    dragNow.current = pt;
    if (tool === 'crop') {
      redraw(normalizeRect(dragStart.current, pt), null);
    } else {
      redraw(cropRect, { from: dragStart.current, to: pt });
    }
  };

  const handlePointerUp = () => {
    if (!dragStart.current || !dragNow.current) return;
    const from = dragStart.current;
    const to = dragNow.current;
    dragStart.current = null;
    dragNow.current = null;

    const canvas = canvasRef.current;
    const img = imgRef.current;
    if (!canvas || !img) return;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    if (tool === 'crop') {
      const r = normalizeRect(from, to);
      if (r.w > 12 && r.h > 12) {
        setCropRect(r);
      } else {
        setCropRect(null);
      }
      return;
    }

    const dist = Math.hypot(to.x - from.x, to.y - from.y);
    if (dist < 6) {
      redraw(cropRect, null);
      return;
    }

    ctx.clearRect(0, 0, canvas.width, canvas.height);
    ctx.drawImage(img, 0, 0, canvas.width, canvas.height);
    if (tool === 'arrow') {
      drawArrow(ctx, from, to, canvas.width);
    } else if (tool === 'rect') {
      const r = normalizeRect(from, to);
      ctx.save();
      ctx.strokeStyle = '#ef4444';
      ctx.lineWidth = Math.max(3, canvas.width * 0.004);
      ctx.strokeRect(r.x, r.y, r.w, r.h);
      ctx.restore();
    } else if (tool === 'blur') {
      const r = normalizeRect(from, to);
      applyPixelateBlur(ctx, r, canvas.width, canvas.height);
    }
    commitCanvasSnapshot();
  };

  const applyCrop = () => {
    if (!cropRect || !imgRef.current) return;
    const r = cropRect;
    const x = Math.max(0, Math.round(r.x));
    const y = Math.max(0, Math.round(r.y));
    const w = Math.max(8, Math.round(r.w));
    const h = Math.max(8, Math.round(r.h));

    const off = document.createElement('canvas');
    off.width = w;
    off.height = h;
    const octx = off.getContext('2d');
    if (!octx) return;
    octx.drawImage(imgRef.current, x, y, w, h, 0, 0, w, h);

    setHistory((prev) => [...prev, currentUrl]);
    setCropRect(null);
    setCurrentUrl(off.toDataURL('image/png'));
    setStatus(label(`Đã cắt ${w}×${h}px`, `Cropped to ${w}×${h}px`));
  };

  const getCleanDataUrl = (): { dataUrl: string; w: number; h: number } | null => {
    const img = imgRef.current;
    if (!img) return null;
    if (cropRect && cropRect.w > 12 && cropRect.h > 12) {
      const x = Math.max(0, Math.round(cropRect.x));
      const y = Math.max(0, Math.round(cropRect.y));
      const w = Math.max(8, Math.round(cropRect.w));
      const h = Math.max(8, Math.round(cropRect.h));
      const off = document.createElement('canvas');
      off.width = w;
      off.height = h;
      const octx = off.getContext('2d');
      if (octx) {
        octx.drawImage(img, x, y, w, h, 0, 0, w, h);
        return { dataUrl: off.toDataURL('image/png'), w, h };
      }
    }
    return { dataUrl: currentUrl, w: img.naturalWidth, h: img.naturalHeight };
  };

  const startCapture = async () => {
    if (busy) return;
    setBusy(true);
    setStatus(label('Đang chụp màn hình...', 'Capturing screen…'));
    setOcrText('');
    setCropRect(null);
    try {
      const res = await rustBridge.captureScreenForEditor();
      setHistory([]);
      setCurrentUrl(res.dataUrl);
      const size = `${res.width}×${res.height}px`;
      setStatus(label(`Đã chụp ${size} — Kéo để cắt hoặc vẽ`, `Captured ${size} — Drag to crop or draw`));
    } catch (err) {
      setStatus(label(`Lỗi chụp: ${String(err)}`, 'Capture failed: ' + studioError(err)));
    } finally {
      setBusy(false);
    }
  };

  const handleSave = async () => {
    const out = getCleanDataUrl();
    if (!out || busy) return;
    setBusy(true);
    try {
      const path = await rustBridge.saveAnnotatedPng(out.dataUrl);
      const file = path.split(/[\\/]/).pop() ?? path;
      setStatus(label('Đã lưu: ' + file, 'Saved: ' + file));
    } catch (err) {
      setStatus(label(`Lưu lỗi: ${String(err)}`, 'Save failed: ' + studioError(err)));
    } finally {
      setBusy(false);
    }
  };

  const handlePin = async () => {
    const out = getCleanDataUrl();
    if (!out || busy) return;
    setBusy(true);
    try {
      const scale = Math.min(1, 540 / Math.max(1, out.w), 400 / Math.max(1, out.h));
      const pinW = Math.max(220, Math.round(out.w * scale));
      const pinH = Math.max(160, Math.round(out.h * scale) + 34);
      await rustBridge.pinImageWindow(out.dataUrl, pinW, pinH);
      setStatus(label('Đã ghim ảnh nổi lên màn hình!', 'Image pinned to the screen'));
    } catch (err) {
      setStatus(label(`Ghim lỗi: ${String(err)}`, 'Pin failed: ' + studioError(err)));
    } finally {
      setBusy(false);
    }
  };

  const handleOcr = async () => {
    const out = getCleanDataUrl();
    if (!out || busy) return;
    setBusy(true);
    setStatus(label('Đang chạy OCR ngoại tuyến...', 'Running offline OCR…'));
    try {
      const text = await rustBridge.runOcrDataUrl(out.dataUrl);
      setOcrText(text.trim());
      setStatus(text.trim() ? label('OCR hoàn tất', 'OCR complete')
        : label('Không phát hiện văn bản trong vùng ảnh', 'No text detected in the selected area'));
    } catch (err) {
      setStatus(label(`OCR lỗi: ${String(err)}`, 'OCR failed: ' + studioError(err)));
    } finally {
      setBusy(false);
    }
  };

  const handleUndo = () => {
    if (cropRect) {
      setCropRect(null);
      return;
    }
    if (history.length === 0) return;
    const prev = history[history.length - 1];
    setHistory((h) => h.slice(0, -1));
    setCurrentUrl(prev);
  };

  const copyOcr = async () => {
    if (!ocrText) return;
    if (!await rustBridge.writeClipboardText(ocrText).catch(() => false)) {
      setStatus(UI.status.copyFailed);
      return;
    }
    setCopiedOcr(true);
    setTimeout(() => setCopiedOcr(false), 1600);
  };

  return (
    <div className="studio-wrap">
      <div className="studio-toolbar">
        <button className="chip accent" disabled={busy} onClick={() => void startCapture()}>
          <Camera size={12} /> {tr(lang, 'Chụp & Chỉnh sửa', 'Capture & edit')}
        </button>

        {currentUrl && (
          <>
            <button
              className={`chip ${tool === 'crop' ? 'on' : ''}`}
              title={tr(lang, 'Kéo chọn vùng cắt', 'Drag to select a crop area')}
              onClick={() => setTool('crop')}
            >
              <Crop size={11} /> {tr(lang, 'Chọn vùng', 'Select area')}
            </button>
            <button
              className={`chip ${tool === 'arrow' ? 'on' : ''}`}
              title={tr(lang, 'Vẽ mũi tên đỏ', 'Draw a red arrow')}
              onClick={() => setTool('arrow')}
            >
              <ArrowUpRight size={11} /> {tr(lang, 'Mũi tên', 'Arrow')}
            </button>
            <button
              className={`chip ${tool === 'rect' ? 'on' : ''}`}
              title={tr(lang, 'Khoanh đỏ', 'Draw a red rectangle')}
              onClick={() => setTool('rect')}
            >
              <Square size={11} /> {tr(lang, 'Khoanh đỏ', 'Rectangle')}
            </button>
            <button
              className={`chip ${tool === 'blur' ? 'on' : ''}`}
              title={tr(lang, 'Che mờ vùng nhạy cảm', 'Pixelate sensitive areas')}
              onClick={() => setTool('blur')}
            >
              <EyeOff size={11} /> {tr(lang, 'Che mờ', 'Pixelate')}
            </button>
            {cropRect && (
              <button className="chip accent" onClick={applyCrop}>
                <Check size={11} /> {tr(lang, 'Cắt vùng', 'Crop')}
              </button>
            )}
            <button
              className="chip"
              disabled={history.length === 0 && !cropRect}
              onClick={handleUndo}
              title={tr(lang, 'Hoàn tác', 'Undo')}
            >
              <Undo2 size={11} />
            </button>
          </>
        )}
      </div>

      {!currentUrl ? (
        <div className="pdf-card">
          <div className="pdf-title">
            {tr(lang, 'Chụp màn hình để cắt, chú thích, che mờ, ghim ảnh hoặc trích chữ ngoại tuyến.',
              'Capture the screen to crop, annotate, pixelate, pin an image or extract text offline.')}
          </div>
          {status && <div className="inline-ok">{status[lang]}</div>}
        </div>
      ) : (
        <div className="studio-stage">
          <div className="studio-canvas-box">
            <canvas
              ref={canvasRef}
              className="studio-canvas"
              onPointerDown={handlePointerDown}
              onPointerMove={handlePointerMove}
              onPointerUp={handlePointerUp}
            />
            {imgSize.w > 0 && (
              <span className="studio-dim-badge">
                {imgSize.w}×{imgSize.h}
              </span>
            )}
          </div>

          <div className="studio-actions-col">
            <button className="chip on" disabled={busy} onClick={() => void handleSave()}>
              <Download size={12} /> {tr(lang, 'Lưu ảnh', 'Save image')}
            </button>
            <button className="chip accent" disabled={busy} onClick={() => void handlePin()}>
              <Pin size={12} /> {tr(lang, 'Ghim ảnh nổi', 'Pin image')}
            </button>
            <button className="chip" disabled={busy} onClick={() => void handleOcr()}>
              <FileText size={12} /> {tr(lang, 'OCR trích chữ', 'Extract text')}
            </button>
            {status && <div className="studio-status">{status[lang]}</div>}
            {ocrText && (
              <div className="studio-ocr-box">
                <div className="studio-ocr-head">
                  <span>{tr(lang, 'Kết quả OCR', 'OCR result')}</span>
                  <button className="mini-icon" onClick={() => void copyOcr()} title={tr(lang, 'Chép văn bản', 'Copy text')}>
                    {copiedOcr ? <Check size={11} /> : <Copy size={11} />}
                  </button>
                </div>
                <textarea readOnly value={ocrText} />
              </div>
            )}
          </div>
        </div>
      )}
    </div>
  );
}
