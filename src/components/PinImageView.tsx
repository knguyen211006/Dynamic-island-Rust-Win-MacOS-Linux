import { Download, Pin, X } from 'lucide-react';
import { useEffect, useState } from 'react';
import { createBridgeListeners, rustBridge } from '../bridge';
import { tr, type Lang } from '../i18n';

interface Props {
  pinId: string;
}

export function PinImageView({ pinId }: Props) {
  const [lang, setLang] = useState<Lang | null>(null);
  const [dataUrl, setDataUrl] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const [saveResult, setSaveResult] = useState<{ file: string } | 'failed' | null>(null);

  useEffect(() => {
    const { on, dispose } = createBridgeListeners();
    let needsSnapshot = true;
    on(rustBridge.onSettings, (settings) => {
      needsSnapshot = false;
      setLang(settings.language);
    });
    void rustBridge.getInitialSnapshot().then((snapshot) => {
      if (needsSnapshot) setLang(snapshot.settings.language);
    }).catch(() => {
      if (needsSnapshot) setLang('vi');
    });
    return () => {
      needsSnapshot = false;
      dispose();
    };
  }, []);

  useEffect(() => {
    if (!saveResult || saveResult === 'failed') return;
    const timeout = setTimeout(() => setSaveResult(null), 2000);
    return () => clearTimeout(timeout);
  }, [saveResult]);

  useEffect(() => {
    let active = true;
    void rustBridge
      .getPinnedImage(pinId)
      .then((res) => {
        if (active) {
          setDataUrl(res);
          setLoading(false);
        }
      })
      .catch(() => {
        if (active) setLoading(false);
      });
    return () => {
      active = false;
    };
  }, [pinId]);

  const handleSave = async () => {
    if (!dataUrl) return;
    try {
      const savedPath = await rustBridge.saveAnnotatedPng(dataUrl);
      const file = savedPath.split(/[\\/]/).pop() ?? savedPath;
      setSaveResult({ file });
    } catch {
      setSaveResult('failed');
    }
  };

  if (!lang) return null;
  const title = tr(lang, 'Ảnh ghim nổi', 'Pinned image');

  return (
    <div className="pin-window-root">
      <div className="pin-topbar" data-tauri-drag-region>
        <span className="pin-badge" data-tauri-drag-region>
          <Pin size={11} /> {title}
        </span>
        {saveResult && (
          <span className="pin-status">
            {saveResult === 'failed'
              ? tr(lang, 'Lưu thất bại', 'Save failed')
              : tr(lang, `Đã lưu ${saveResult.file}`, `Saved ${saveResult.file}`)}
          </span>
        )}
        <div className="pin-actions">
          {dataUrl && (
            <button
              className="pin-btn"
              title={tr(lang, 'Lưu ảnh PNG', 'Save PNG')}
              onClick={() => void handleSave()}
            >
              <Download size={12} />
            </button>
          )}
          <button
            className="pin-btn close"
            title={tr(lang, 'Đóng cửa sổ ghim', 'Close pinned window')}
            onClick={() => void rustBridge.closeCurrentWindow()}
          >
            <X size={13} />
          </button>
        </div>
      </div>

      <div className="pin-canvas-wrap" data-tauri-drag-region>
        {loading ? (
          <div className="pin-empty">{tr(lang, 'Đang tải ảnh ghim...', 'Loading pinned image...')}</div>
        ) : dataUrl ? (
          <img
            src={dataUrl}
            alt={title}
            className="pin-image"
            draggable={false}
            data-tauri-drag-region
          />
        ) : (
          <div className="pin-empty">
            {tr(lang, `Không tìm thấy dữ liệu ảnh (${pinId})`, `Pinned image data not found (${pinId})`)}
          </div>
        )}
      </div>
    </div>
  );
}
