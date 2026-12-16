import {
  Camera,
  ClipboardList,
  FilePlus2,
  FolderOpen,
  Mic,
  Play,
  Radar,
  RotateCcw,
  Square,
  Timer,
  Trash2,
  Video,
  VideoOff,
} from 'lucide-react';
import { useCallback, useEffect, useRef, useState } from 'react';
import { MacrosPanel, type MacroProps } from './MacrosPanel';
import { ClipboardHistory } from './ClipboardHistory';
import { label, tr, useLang, type Label } from '../i18n';
import { rustBridge } from '../bridge';
import { useIslandSelector } from '../store/islandStore';
import { DevRadarView } from './DevRadarView';
import { ScreenStudioView } from './ScreenStudioView';

interface Props {
  sub: ToolTab;
  setSub: (sub: ToolTab) => void;
  onSuggestion: MacroProps['onSuggestion'];
}

export type ToolTab = 'clip' | 'timer' | 'pdf' | 'capture' | 'dev' | 'av' | 'macros';

function fmtDuration(sec: number): string {
  const s = Math.max(0, Math.round(sec));
  const m = Math.floor(s / 60);
  const r = s % 60;
  return `${m}:${String(r).padStart(2, '0')}`;
}

export function ToolsPanel({ sub, setSub, onSuggestion }: Props) {
  const clipboard = useIslandSelector((s) => s.clipboard);
  const voiceMemos = useIslandSelector((s) => s.voiceMemos);
  const pomodoro = useIslandSelector((s) => s.pomodoro);
  const macros = useIslandSelector((s) => s.macros);
  const context = useIslandSelector((s) => s.context);
  const lang = useLang();

  // Pomodoro Focus Timer
  const { running, remainingSec: secondsLeft } = pomodoro;

  // Offline PDF Merge
  const [pdfStatus, setPdfStatus] = useState<Label | null>(null);

  // Quick Mirror Webcam + Voice Memo
  const [mirrorOn, setMirrorOn] = useState(false);
  const [mirrorErr, setMirrorErr] = useState<Label | null>(null);
  const videoRef = useRef<HTMLVideoElement | null>(null);
  const mirrorStreamRef = useRef<MediaStream | null>(null);

  const [memoTitle, setMemoTitle] = useState('');
  const [recActive, setRecActive] = useState(false);
  const [recSecs, setRecSecs] = useState(0);
  const [memoStatus, setMemoStatus] = useState<Label | null>(null);
  const recRef = useRef<MediaRecorder | null>(null);
  const recStreamRef = useRef<MediaStream | null>(null);
  const recStartRef = useRef<number>(0);

  const stopMirror = useCallback(() => {
    if (mirrorStreamRef.current) {
      mirrorStreamRef.current.getTracks().forEach((t) => t.stop());
      mirrorStreamRef.current = null;
    }
    if (videoRef.current) {
      videoRef.current.srcObject = null;
    }
    setMirrorOn(false);
  }, []);

  const stopRecorderTracks = useCallback(() => {
    if (recStreamRef.current) {
      recStreamRef.current.getTracks().forEach((t) => t.stop());
      recStreamRef.current = null;
    }
  }, []);

  useEffect(() => {
    if (sub !== 'av' && mirrorOn) {
      stopMirror();
    }
  }, [sub, mirrorOn, stopMirror]);

  useEffect(() => {
    return () => {
      stopMirror();
      if (recRef.current && recRef.current.state !== 'inactive') {
        try {
          recRef.current.stop();
        } catch {
          // Ignore
        }
      }
      stopRecorderTracks();
    };
  }, [stopMirror, stopRecorderTracks]);

  useEffect(() => {
    if (!recActive) return;
    const id = window.setInterval(() => {
      setRecSecs(Math.max(1, Math.round((Date.now() - recStartRef.current) / 1000)));
    }, 500);
    return () => window.clearInterval(id);
  }, [recActive]);


  const toggleMirror = async () => {
    if (mirrorOn) {
      stopMirror();
      return;
    }
    setMirrorErr(null);
    try {
      const stream = await navigator.mediaDevices.getUserMedia({ video: true, audio: false });
      mirrorStreamRef.current = stream;
      setMirrorOn(true);
      requestAnimationFrame(() => {
        if (videoRef.current) {
          videoRef.current.srcObject = stream;
        }
      });
    } catch {
      setMirrorErr(label('Không mở được camera', 'Could not access the camera'));
      stopMirror();
    }
  };

  const toggleVoiceMemo = async () => {
    if (recActive && recRef.current) {
      recRef.current.stop();
      setRecActive(false);
      return;
    }
    setMemoStatus(null);
    try {
      const stream = await navigator.mediaDevices.getUserMedia({ audio: true });
      recStreamRef.current = stream;
      const chunks: BlobPart[] = [];
      const recorder = new MediaRecorder(stream);
      recRef.current = recorder;
      recStartRef.current = Date.now();
      setRecSecs(0);

      recorder.ondataavailable = (ev) => {
        if (ev.data.size > 0) chunks.push(ev.data);
      };

      recorder.onstop = () => {
        const dur = Math.max(1, Math.round((Date.now() - recStartRef.current) / 1000));
        stopRecorderTracks();
        const blob = new Blob(chunks, { type: recorder.mimeType || 'audio/webm' });
        const title =
          memoTitle.trim() ||
          `${tr(lang, 'Ghi âm', 'Recording')} ${new Date().toLocaleTimeString(lang, { hour: '2-digit', minute: '2-digit' })}`;
        void blob
          .arrayBuffer()
          .then((buf) => rustBridge.voiceMemoSave(title, Array.from(new Uint8Array(buf)), dur))
          .then(() => {
            setMemoTitle('');
            setMemoStatus(label('Đã lưu ' + title + ' (' + fmtDuration(dur) + ')', 'Saved ' + title + ' (' + fmtDuration(dur) + ')'));
          })
          .catch(() => setMemoStatus(label('Không lưu được bản ghi', 'Could not save the recording')));
      };

      recorder.start();
      setRecActive(true);
    } catch {
      setMemoStatus(label('Không mở được micro', 'Could not access the microphone'));
      stopRecorderTracks();
    }
  };

  const handlePdfUpload = async (files: File[]) => {
    if (!files.length) return;
    setPdfStatus(label('Đang xử lý PDF ngoại tuyến…', 'Processing PDF offline…'));
    try {
      const { PDFDocument } = await import('pdf-lib');
      const merged = await PDFDocument.create();
      let count = 0;
      for (const file of files) {
        const buf = await file.arrayBuffer();
        const lower = file.name.toLowerCase();
        if (lower.endsWith('.pdf')) {
          const src = await PDFDocument.load(buf);
          const pages = await merged.copyPages(src, src.getPageIndices());
          pages.forEach((p) => merged.addPage(p));
          count++;
        } else if (lower.endsWith('.png') || lower.endsWith('.jpg') || lower.endsWith('.jpeg')) {
          const img = lower.endsWith('.png')
            ? await merged.embedPng(buf)
            : await merged.embedJpg(buf);
          const page = merged.addPage([img.width, img.height]);
          page.drawImage(img, { x: 0, y: 0, width: img.width, height: img.height });
          count++;
        }
      }
      if (count === 0) {
        setPdfStatus(label('Chỉ hỗ trợ PDF, PNG và JPG', 'Only PDF, PNG and JPG are supported'));
        return;
      }
      const outBytes = await merged.save();
      const outName = `axiom_merged_${Date.now()}.pdf`;
      await rustBridge.saveBinaryExport(outName, Array.from(outBytes));
      setPdfStatus(label(`Đã gộp ${count} tệp → ${outName}`, `Merged ${count} ${count === 1 ? 'file' : 'files'} → ${outName}`));
    } catch {
      setPdfStatus(label('Không gộp được PDF. Kiểm tra định dạng và bảo vệ tệp.', 'Could not merge PDF. Check file format and encryption.'));
    }
  };

  const mm = String(Math.floor(secondsLeft / 60)).padStart(2, '0');
  const ss = String(secondsLeft % 60).padStart(2, '0');

  return (
    <div className="panel-body tools-panel">
      <div className="ai-filter-row">
        <button className={`chip ${sub === 'clip' ? 'on' : ''}`} onClick={() => setSub('clip')}>
          <ClipboardList size={11} /> {tr(lang, 'Bảng nhớ tạm', 'Clipboard')} ({clipboard.length})
        </button>
        <button className={`chip ${sub === 'capture' ? 'on' : ''}`} onClick={() => setSub('capture')}>
          <Camera size={11} /> {tr(lang, 'Chụp màn hình', 'Capture')}
        </button>
        <button className={`chip ${sub === 'dev' ? 'on' : ''}`} onClick={() => setSub('dev')}>
          <Radar size={11} /> Dev Radar
        </button>
        <button className={`chip ${sub === 'av' ? 'on' : ''}`} onClick={() => setSub('av')}>
          <Video size={11} /> {tr(lang, 'Gương & Ghi âm', 'Mirror & voice')}
        </button>
        <button className={sub === 'macros' ? 'chip on' : 'chip'} onClick={() => setSub('macros')}>{tr(lang, 'Macro', 'Macros')}</button>
        <button className={`chip ${sub === 'timer' ? 'on' : ''}`} onClick={() => setSub('timer')}>
          <Timer size={11} /> {tr(lang, 'Tập trung', 'Focus')} {mm}:{ss}
        </button>
        <button className={`chip ${sub === 'pdf' ? 'on' : ''}`} onClick={() => setSub('pdf')}>
          <FilePlus2 size={11} /> {tr(lang, 'PDF ngoại tuyến', 'Offline PDF')}
        </button>
      </div>

      {sub === 'macros' && <MacrosPanel macros={macros} context={context} onSuggestion={onSuggestion} />}
      {sub === 'clip' && <ClipboardHistory items={clipboard} />}

      {sub === 'capture' && <ScreenStudioView />}

      {sub === 'dev' && <DevRadarView />}

      {sub === 'av' && (
        <div className="av-grid">
          <div className="av-card">
            <div className="av-head">
              <strong>{tr(lang, 'Gương soi nhanh (Webcam)', 'Quick mirror (webcam)')}</strong>
              <button
                className={`chip ${mirrorOn ? 'accent' : 'on'}`}
                onClick={() => void toggleMirror()}
              >
                {mirrorOn ? <VideoOff size={11} /> : <Video size={11} />}{' '}
                {mirrorOn ? tr(lang, 'Tắt camera', 'Stop camera') : tr(lang, 'Bật gương', 'Start mirror')}
              </button>
            </div>
            <div className="mirror-box">
              {mirrorOn ? (
                <video ref={videoRef} autoPlay playsInline muted className="mirror-video" />
              ) : (
                <div className="empty-hint">
                  {mirrorErr?.[lang] || tr(lang, 'Bật nhanh camera trước cuộc họp (tự tắt khi đóng tab)', 'Check your camera before a meeting. It stops when you leave this tab.')}
                </div>
              )}
            </div>
          </div>

          <div className="av-card">
            <div className="av-head">
              <strong>{tr(lang, 'Ghi âm nhanh', 'Voice memo')}</strong>
              <span className="agent-mem">{voiceMemos.length} {tr(lang, 'bản ghi', voiceMemos.length === 1 ? 'recording' : 'recordings')}</span>
            </div>
            <div className="inline-form">
              <input
                value={memoTitle}
                onChange={(e) => setMemoTitle(e.target.value)}
                placeholder={tr(lang, 'Tiêu đề ghi âm...', 'Recording title…')}
                disabled={recActive}
              />
              <button
                className={`chip ${recActive ? 'accent' : 'on'}`}
                onClick={() => void toggleVoiceMemo()}
              >
                {recActive ? <Square size={11} /> : <Mic size={11} />}{' '}
                {recActive ? `${tr(lang, 'Dừng', 'Stop')} (${fmtDuration(recSecs)})` : tr(lang, 'Ghi âm', 'Record')}
              </button>
            </div>
            {memoStatus && <span className="inline-ok">{memoStatus[lang]}</span>}
            <div className="scroll-list">
              {voiceMemos.length === 0 ? (
                <div className="empty-hint">{tr(lang, 'Chưa có bản ghi âm nào', 'No recordings yet')}</div>
              ) : (
                voiceMemos.map((m) => (
                  <div key={m.id} className="agent-row">
                    <Mic size={12} className="accent-icon" />
                    <div className="row-grow">
                      <div className="agent-name">{m.title}</div>
                      <div className="row-sub">{fmtDuration(m.durationSec)}</div>
                    </div>
                    <button
                      className="mini-icon"
                      title={tr(lang, 'Mở thư mục chứa tệp', 'Open containing folder')}
                      onClick={() => void rustBridge.voiceMemoReveal(m.id)}
                    >
                      <FolderOpen size={11} />
                    </button>
                    <button
                      className="mini-icon muted"
                      title={tr(lang, 'Xóa bản ghi', 'Delete recording')}
                      onClick={() => void rustBridge.voiceMemoDelete(m.id)}
                    >
                      <Trash2 size={11} />
                    </button>
                  </div>
                ))
              )}
            </div>
          </div>
        </div>
      )}

      {sub === 'timer' && (
        <div className="timer-card">
          <div className="timer-digits">
            {mm}:{ss}
          </div>
          <div className="timer-actions">
            <button className="chip accent" onClick={() => void rustBridge.pomodoroControl(running ? 'pause' : 'start')}>
              {running ? <Square size={12} /> : <Play size={12} />}{' '}
              {running ? tr(lang, 'Tạm dừng', 'Pause') : tr(lang, 'Bắt đầu', 'Start')}
            </button>
            <button
              className="chip"
              onClick={() => void rustBridge.pomodoroControl('reset', 25)}
            >
              <RotateCcw size={12} /> {tr(lang, '25 phút', '25 min')}
            </button>
            <button
              className="chip"
              onClick={() => void rustBridge.pomodoroControl('reset', 5)}
            >
              {tr(lang, 'Nghỉ 5 phút', '5 min break')}
            </button>
          </div>
        </div>
      )}

      {sub === 'pdf' && (
        <div className="pdf-card">
          <div className="pdf-title">{tr(lang, 'Gộp PDF hoặc chuyển ảnh PNG và JPG sang PDF ngoại tuyến', 'Merge PDFs or convert PNG and JPG images to PDF offline')}</div>
          <label className="pdf-drop-btn">
            <FilePlus2 size={15} /> {tr(lang, 'Chọn tệp PDF hoặc ảnh để gộp', 'Select PDFs or images to merge')}
            <input
              type="file"
              multiple
              accept=".pdf,.png,.jpg,.jpeg"
              style={{ display: 'none' }}
              onChange={e => {
                void handlePdfUpload(Array.from(e.target.files ?? []));
                e.target.value = '';
              }}
            />
          </label>
          {pdfStatus && <div className="inline-ok">{pdfStatus[lang]}</div>}
        </div>
      )}
    </div>
  );
}
