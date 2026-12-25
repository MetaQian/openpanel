import { useEffect, useRef } from 'react';
import { useSearchParams } from 'react-router-dom';
import { Terminal } from '@xterm/xterm';
import { FitAddon } from '@xterm/addon-fit';
import '@xterm/xterm/css/xterm.css';
import { useAuthStore } from '../../stores/auth';

export default function TerminalPage() {
  const [params] = useSearchParams();
  const cid = params.get('cid') ?? '';
  const containerRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!containerRef.current || !cid) return;
    const term = new Terminal({
      fontSize: 13,
      cursorBlink: true,
      theme: { background: '#1e1e1e', foreground: '#d4d4d4' },
    });
    const fit = new FitAddon();
    term.loadAddon(fit);
    term.open(containerRef.current);
    fit.fit();
    // 供端到端测试断言缓冲区内容
    (window as unknown as { __term?: Terminal }).__term = term;

    const token = useAuthStore.getState().token;
    const proto = window.location.protocol === 'https:' ? 'wss' : 'ws';
    const ws = new WebSocket(
      `${proto}://${window.location.host}/api/v1/docker/containers/${encodeURIComponent(cid)}/ws?token=${encodeURIComponent(token ?? '')}`,
    );
    ws.onopen = () => {
      term.writeln('已连接容器终端，输入命令后回车执行。');
      term.focus();
    };
    ws.onmessage = (ev) => term.write(typeof ev.data === 'string' ? ev.data : '');
    ws.onclose = () => term.writeln('\r\n[连接已断开]');
    ws.onerror = () => term.writeln('\r\n[连接出错]');
    term.onData((data) => {
      if (ws.readyState === WebSocket.OPEN) ws.send(data);
    });

    return () => {
      ws.close();
      term.dispose();
      delete (window as unknown as { __term?: Terminal }).__term;
    };
  }, [cid]);

  if (!cid) {
    return <div style={{ padding: 48, textAlign: 'center' }}>缺少容器参数（cid）</div>;
  }
  return (
    <div
      style={{
        background: '#1e1e1e',
        height: 'calc(100vh - 140px)',
        padding: 8,
        borderRadius: 6,
      }}
    >
      <div ref={containerRef} style={{ height: '100%' }} />
    </div>
  );
}
