import { useCallback, useEffect, useState, type ReactNode } from 'react';
import { Spin } from 'antd';
import { dockerApi } from '../api/docker';
import type { DockerStatus } from '../api/types';
import InstallGuide from './InstallGuide';

interface Props {
  children: (status: DockerStatus) => ReactNode;
}

/** Docker 可用性门控：不可用时渲染安装引导 */
export default function DockerGate({ children }: Props) {
  const [status, setStatus] = useState<DockerStatus | null>(null);

  const load = useCallback(async () => {
    try {
      setStatus(await dockerApi.status());
    } catch {
      setStatus(null);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  if (!status) {
    return (
      <div style={{ padding: 96, textAlign: 'center' }}>
        <Spin size="large" />
      </div>
    );
  }
  if (!status.available) {
    return <InstallGuide module="docker" onDone={() => window.location.reload()} />;
  }
  return <>{children(status)}</>;
}
