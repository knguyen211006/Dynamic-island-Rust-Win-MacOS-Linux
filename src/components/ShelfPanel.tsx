import {
  Copy,
  ExternalLink,
  FileText,
  Folder,
  FolderOpen,
  FolderUp,
  GripVertical,
  Plus,
  Radio,
  Trash2,
  X,
} from 'lucide-react';
import QRCode from 'qrcode';
import { useEffect, useRef, useState } from 'react';
import { label, tr, UI, useLang, type Label, type Lang } from '../i18n';
import { convertShelfImage, formats, type ImageFormat } from '../lib/convertShelfImage';
import { rustBridge } from '../bridge';
import type { LanShareSession, ShelfFileItem } from '../types';

interface Props {
  shelf: ShelfFileItem[];
  onToast: (message: string) => void;
  lanShare: LanShareSession;
}

function fmtSize(bytes: number, isDir: boolean, lang: Lang): string {
  if (isDir) return tr(lang, 'Thư mục', 'Folder');
  const unit = bytes < 1024 ? 0 : bytes < 1024 ** 2 ? 1 : 2;
  const amount = (bytes / 1024 ** unit).toLocaleString(lang, { maximumFractionDigits: unit });
  return amount + ' ' + ['B', 'KB', 'MB'][unit];
}

export function ShelfPanel({ shelf, lanShare, onToast }: Props) {
  const lang = useLang();
  const [pathInput, setPathInput] = useState('');
  const [hint, setHint] = useState<Label | null>(null);
  const [convertId, setConvertId] = useState('');
  const [converting, setConverting] = useState(false);
  const dragOrigin = useRef<{ x: number; y: number } | null>(null);
  const [qrUrl, setQrUrl] = useState('');
  const [lanBusy, setLanBusy] = useState(false);

  useEffect(() => {
    let active = true;
    if (!lanShare.active || !lanShare.url) {
      setQrUrl('');
      return () => {
        active = false;
      };
    }
    void QRCode.toDataURL(lanShare.url, { width: 108, margin: 1 })
      .then((url) => {
        if (active) setQrUrl(url);
      })
      .catch(() => {
        if (active) setQrUrl('');
      });
    return () => {
      active = false;
    };
  }, [lanShare.active, lanShare.url]);

  useEffect(() => {
    if (!hint || converting) return;
    const timeout = window.setTimeout(() => setHint(null), 4200);
    return () => window.clearTimeout(timeout);
  }, [hint, converting]);

  const run = async (request: Promise<unknown>, success?: Label) => {
    try {
      if (await request === false) throw new Error();
      if (success) setHint(success);
    } catch {
      setHint(UI.status.failed);
    }
  };

  const addPath = async () => {
    const clean = pathInput.trim();
    if (!clean) return;
    try {
      if (await rustBridge.shelfAddPaths([clean])) {
        setPathInput('');
        setHint(label('Đã ghim lên kệ', 'Pinned to Shelf'));
      } else {
        setHint(label('Đường dẫn không tồn tại hoặc đã ghim', 'Path not found or already pinned'));
      }
    } catch {
      setHint(UI.status.failed);
    }
  };

  const startLanDrop = async (filePath: string) => {
    if (lanBusy) return;
    setLanBusy(true);
    await run(rustBridge.lanShareStart(filePath), label('Đang chia sẻ qua LAN Drop', 'Sharing via LAN Drop'));
    setLanBusy(false);
  };

  const drag = async (path: string) => {
    try {
      const outcome = await rustBridge.shelfStartDrag(path);
      onToast(outcome === 'dragged' ? tr(lang, 'Đã thả tệp', 'File dropped')
        : tr(lang, 'Đã chép tệp. Dán vào ứng dụng đích.', 'File copied. Paste into the target app.'));
    } catch {
      onToast(tr(lang, 'Không kéo hoặc chép được tệp', 'Could not drag or copy the file'));
    }
  };

  const convert = async (item: ShelfFileItem, ext: ImageFormat) => {
    if (converting) return;
    setConverting(true);
    setHint(label('Đang chuyển đổi…', 'Converting…'));
    try {
      const path = await convertShelfImage(item.path, ext);
      setHint(label('Đã lưu ' + path, 'Saved ' + path));
      setConvertId('');
    } catch (error) {
      setHint(error === 'image_too_large' ? label('Ảnh vượt quá 25 MB', 'Image exceeds 25 MB')
        : error instanceof Error && error.message === 'unsupported_encoder'
          ? label('Thiết bị không hỗ trợ xuất định dạng này', 'This device cannot encode this format')
          : label('Không đọc hoặc lưu được ảnh', 'Could not read or save the image'));
    } finally {
      setConverting(false);
    }
  };

  return (
    <div className="panel-body shelf-panel">
      <div className="inline-form">
        <input
          value={pathInput}
          onChange={(e) => setPathInput(e.target.value)}
          placeholder={tr(lang, 'Dán đường dẫn tệp hoặc thư mục rồi nhấn Enter', 'Paste a file or folder path and press Enter')}
          onKeyDown={(e) => {
            if (e.key === 'Enter') void addPath();
          }}
        />
        <button className="chip accent" onClick={() => void addPath()}>
          <Plus size={12} /> {tr(lang, 'Ghim tệp', 'Pin file')}
        </button>
        {shelf.length > 0 && (
          <button className="chip" onClick={() => void run(rustBridge.shelfClear())}>
            {tr(lang, 'Dọn kệ', 'Clear Shelf')}
          </button>
        )}
      </div>
      {hint && <span role="status" className="inline-ok" title={hint[lang]}>{hint[lang]}</span>}

      {lanShare.active && (
        <div className="lan-drop-card">
          {qrUrl && <img src={qrUrl} alt={tr(lang, 'Mã QR LAN Drop', 'LAN Drop QR code')} className="lan-qr-img" />}
          <div className="lan-drop-meta">
            <div className="lan-drop-title">
              <Radio size={13} className="accent-icon" /> {tr(lang, 'Đang chia sẻ qua LAN Drop', 'Sharing via LAN Drop')} <strong>{lanShare.fileName}</strong>
            </div>
            <div className="lan-drop-url">
              <code>{lanShare.url}</code>
              <button
                className="mini-icon"
                title={tr(lang, 'Chép URL LAN', 'Copy LAN URL')}
                onClick={() => void run(rustBridge.writeClipboardText(lanShare.url), label('Đã chép URL LAN Drop', 'LAN Drop URL copied'))}
              >
                <Copy size={11} />
              </button>
            </div>
            <div className="lan-drop-sub">{tr(lang, 'Quét mã QR bằng điện thoại dùng chung Wi-Fi để tải tệp.', 'Scan the QR code on a phone connected to the same Wi-Fi network.')}</div>
          </div>
          <button
            className="chip"
            style={{ color: 'var(--rose)', borderColor: 'rgba(251,113,133,0.45)' }}
            onClick={() => void run(rustBridge.lanShareStop(), label('Đã dừng chia sẻ', 'Sharing stopped'))}
          >
            <X size={12} /> {tr(lang, 'Dừng chia sẻ', 'Stop sharing')}
          </button>
        </div>
      )}

      {!lanShare.active && (
        <div className="shelf-drop-hint">
          <FolderUp size={13} className="accent-icon" />
          <span>
            {tr(lang, 'Thả tệp lên Island để ghim. Kéo tay nắm để gửi tệp hoặc chọn LAN Drop để chia sẻ qua QR.',
              'Drop files on Island to pin them. Drag the handle to send a file or share via LAN Drop QR.')}
          </span>
        </div>
      )}

      <div className="scroll-list">
        {shelf.length === 0 ? (
          <div className="empty-hint">
            {tr(lang, 'Kệ tệp trống. Thả tệp hoặc dán đường dẫn ở trên.', 'Shelf is empty. Drop a file or paste a path above.')}
          </div>
        ) : (
          shelf.map((item) => (
            <div key={item.id} className="shelf-item">
              <div className="agent-row">
                {!item.isDirectory && <button className="mini-icon shelf-drag" title={tr(lang, 'Kéo tệp ra ứng dụng khác', 'Drag file to another app')}
                  onPointerDown={e => {
                    if (e.button !== 0) return;
                    e.currentTarget.setPointerCapture(e.pointerId);
                    dragOrigin.current = { x: e.clientX, y: e.clientY };
                  }}
                  onLostPointerCapture={() => { dragOrigin.current = null; }}
                  onPointerMove={e => {
                    const start = dragOrigin.current;
                    if (!start || !(e.buttons & 1) || Math.hypot(e.clientX - start.x, e.clientY - start.y) < 5) return;
                    dragOrigin.current = null;
                    e.currentTarget.releasePointerCapture(e.pointerId);
                    void drag(item.path);
                  }}>
                  <GripVertical size={13} />
                </button>}
                {item.isDirectory ? (
                  <Folder size={14} className="accent-icon" />
                ) : (
                  <FileText size={14} className="accent-icon" />
                )}
                <div className="row-grow">
                  <div className="agent-name">{item.name}</div>
                  <div className="row-sub">
                    {fmtSize(item.sizeBytes, item.isDirectory, lang)} • {item.path}
                  </div>
                </div>
                {!item.isDirectory && <button className="chip"
                  onClick={() => void run(rustBridge.shelfCopyFile(item.path), label('Đã chép tệp', 'File copied'))}>
                  <Copy size={11} /> {tr(lang, 'Chép tệp', 'Copy file')}
                </button>}
                {!item.isDirectory && /^(png|jpe?g|webp|bmp|gif)$/i.test(item.extension) && (
                  <button className="chip" aria-expanded={convertId === item.id} disabled={converting}
                    onClick={() => setConvertId(convertId === item.id ? '' : item.id)}>{tr(lang, 'Đổi đuôi', 'Convert')}</button>
                )}
                {!item.isDirectory && (
                  <button
                    className="chip accent"
                    disabled={lanBusy}
                    title={tr(lang, 'Chia sẻ nhanh qua Wi-Fi LAN bằng mã QR', 'Share on the local network using a QR code')}
                    onClick={() => void startLanDrop(item.path)}
                  >
                    📡 LAN Drop
                  </button>
                )}
                <button
                  className="mini-icon"
                  title={item.isDirectory ? tr(lang, 'Mở thư mục', 'Open folder') : tr(lang, 'Mở tệp', 'Open file')}
                  onClick={() => void run(rustBridge.shelfOpen(item.path))}
                >
                  <ExternalLink size={12} />
                </button>
                <button
                  className="mini-icon"
                  title={tr(lang, 'Mở thư mục chứa', 'Show in folder')}
                  onClick={() => void run(rustBridge.shelfReveal(item.path))}
                >
                  <FolderOpen size={12} />
                </button>
                <button
                  className="mini-icon muted"
                  title={tr(lang, 'Bỏ khỏi kệ', 'Remove from Shelf')}
                  onClick={() => void run(rustBridge.shelfRemove(item.id))}
                >
                  <Trash2 size={12} />
                </button>
              </div>
              {convertId === item.id && <div className="shelf-formats">
                {(Object.keys(formats) as ImageFormat[]).map(ext => (
                  <button key={ext} className="chip on" disabled={converting} onClick={() => void convert(item, ext)}>{formats[ext]}</button>
                ))}
              </div>}
            </div>
          ))
        )}
      </div>
    </div>
  );
}
