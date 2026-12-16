import { Box, Network, Play, RefreshCw, RotateCw, Skull, Square } from 'lucide-react';
import { useCallback, useEffect, useState } from 'react';
import { rustBridge } from '../bridge';
import { label, tr, UI, useLang, type Label } from '../i18n';
import type { DockerContainerInfo, ListeningPortInfo } from '../types';

export function DevRadarView() {
  const lang = useLang();
  const [view, setView] = useState<'ports' | 'docker'>('ports');
  const [ports, setPorts] = useState<ListeningPortInfo[]>([]);
  const [docker, setDocker] = useState<DockerContainerInfo[]>([]);
  const [query, setQuery] = useState('');
  const [loading, setLoading] = useState(false);
  const [busyKey, setBusyKey] = useState('');
  const [msg, setMsg] = useState<Label | null>(null);

  const refresh = useCallback(async () => {
    setLoading(true);
    try {
      const [p, d] = await Promise.all([
        rustBridge.devListPorts().catch(() => [] as ListeningPortInfo[]),
        rustBridge.devListDocker().catch(() => [] as DockerContainerInfo[]),
      ]);
      setPorts(p);
      setDocker(d);
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  const killPid = async (pid: number) => {
    setBusyKey(`pid-${pid}`);
    try {
      const ok = await rustBridge.devKillPid(pid).catch(() => false);
      setMsg(ok ? label(`Đã tắt PID ${pid}`, `Stopped PID ${pid}`)
        : label(`Không thể tắt PID ${pid}`, `Could not stop PID ${pid}`));
      await refresh();
    } finally {
      setBusyKey('');
    }
  };

  const runDocker = async (id: string, action: 'start' | 'stop' | 'restart') => {
    setBusyKey(`dk-${id}`);
    try {
      const ok = await rustBridge.devDockerAction(id, action).catch(() => false);
      const verb = { start: 'Khởi động', stop: 'Dừng', restart: 'Khởi động lại' }[action];
      setMsg(ok ? label(verb + ' container thành công', 'Docker ' + action + ' succeeded')
        : label(verb + ' container thất bại', 'Docker ' + action + ' failed'));
      await refresh();
    } finally {
      setBusyKey('');
    }
  };

  const q = query.trim().toLowerCase();
  const filteredPorts = ports.filter(
    (p) =>
      !q ||
      String(p.port).includes(q) ||
      String(p.pid).includes(q) ||
      p.processName.toLowerCase().includes(q),
  );
  const filteredDocker = docker.filter(
    (c) =>
      !q ||
      c.name.toLowerCase().includes(q) ||
      c.image.toLowerCase().includes(q) ||
      c.status.toLowerCase().includes(q),
  );

  return (
    <div className="dev-radar-wrap">
      <div className="inline-form">
        <button
          className={`chip ${view === 'ports' ? 'on' : ''}`}
          onClick={() => setView('ports')}
        >
          <Network size={11} /> {tr(lang, 'Cổng', 'Ports')} ({ports.length})
        </button>
        <button
          className={`chip ${view === 'docker' ? 'on' : ''}`}
          onClick={() => setView('docker')}
        >
          <Box size={11} /> Docker ({docker.length})
        </button>
        <input
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          placeholder={view === 'ports' ? tr(lang, 'Lọc cổng / tên tiến trình…', 'Filter ports or processes…')
            : tr(lang, 'Lọc container / image…', 'Filter containers or images…')}
        />
        <button className="chip" disabled={loading} onClick={() => void refresh()}>
          <RefreshCw size={11} className={loading ? 'spin' : ''} /> {tr(lang, 'Làm mới', 'Refresh')}
        </button>
      </div>

      {msg && <span className="inline-ok">{msg[lang]}</span>}

      <div className="scroll-list">
        {view === 'ports' ? (
          filteredPorts.length === 0 ? (
            <div className="empty-hint">{UI.empty.ports[lang]}</div>
          ) : (
            filteredPorts.map((p) => (
              <div key={`${p.port}-${p.pid}-${p.address}`} className="agent-row">
                <span className="port-pill">:{p.port}</span>
                <div className="row-grow">
                  <div className="agent-name">{p.processName || tr(lang, 'Không rõ', 'Unknown')}</div>
                  <div className="row-sub">
                    PID {p.pid} • {p.address}
                  </div>
                </div>
                <button
                  className="mini-icon muted"
                  disabled={busyKey === `pid-${p.pid}`}
                  title={`${tr(lang, 'Dừng', 'Stop')} PID ${p.pid}`}
                  onClick={() => void killPid(p.pid)}
                >
                  <Skull size={12} />
                </button>
              </div>
            ))
          )
        ) : filteredDocker.length === 0 ? (
          <div className="empty-hint">
            {UI.empty.docker[lang]}
          </div>
        ) : (
          filteredDocker.map((c) => (
            <div key={c.id} className="agent-row">
              <span className={`agent-dot ${c.running ? '' : 'off'}`} />
              <div className="row-grow">
                <div className="agent-name">{c.name}</div>
                <div className="row-sub">
                  {c.image} • {c.status}
                </div>
              </div>
              {c.running ? (
                <button
                  className="mini-icon muted"
                  disabled={busyKey === `dk-${c.id}`}
                  title={tr(lang, 'Dừng container', 'Stop container')}
                  onClick={() => void runDocker(c.id, 'stop')}
                >
                  <Square size={11} />
                </button>
              ) : (
                <button
                  className="mini-icon"
                  disabled={busyKey === `dk-${c.id}`}
                  title={tr(lang, 'Khởi động container', 'Start container')}
                  onClick={() => void runDocker(c.id, 'start')}
                >
                  <Play size={11} />
                </button>
              )}
              <button
                className="mini-icon"
                disabled={busyKey === `dk-${c.id}`}
                title={tr(lang, 'Khởi động lại container', 'Restart container')}
                onClick={() => void runDocker(c.id, 'restart')}
              >
                <RotateCw size={11} />
              </button>
            </div>
          ))
        )}
      </div>
    </div>
  );
}
