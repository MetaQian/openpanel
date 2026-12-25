import { useCallback, useEffect, useState } from 'react';
import { Button, Table, Typography } from 'antd';
import type { TableProps } from 'antd';
import { ReloadOutlined } from '@ant-design/icons';
import { dockerApi } from '../../api/docker';
import type { NetworkDto } from '../../api/types';
import DockerGate from '../../components/DockerGate';

function NetworksContent() {
  const [items, setItems] = useState<NetworkDto[]>([]);
  const [loading, setLoading] = useState(false);

  const load = useCallback(async () => {
    setLoading(true);
    try {
      setItems(await dockerApi.networks());
    } catch {
      // 已提示
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  const columns: TableProps<NetworkDto>['columns'] = [
    { title: '名称', dataIndex: 'name', render: (v: string) => <strong>{v}</strong> },
    { title: 'ID', dataIndex: 'id', width: 150, render: (v: string) => <code>{v}</code> },
    { title: '驱动', dataIndex: 'driver', width: 120 },
    { title: '范围', dataIndex: 'scope', width: 120 },
  ];

  return (
    <div>
      <div className="page-header">
        <Typography.Title level={4} style={{ margin: 0 }}>
          容器网络
        </Typography.Title>
        <Button icon={<ReloadOutlined />} loading={loading} onClick={() => void load()}>
          刷新
        </Button>
      </div>
      <Table<NetworkDto>
        rowKey="id"
        size="middle"
        loading={loading}
        columns={columns}
        dataSource={items}
        pagination={false}
      />
    </div>
  );
}

export default function NetworksPage() {
  return (
    <DockerGate>
      {() => <NetworksContent />}
    </DockerGate>
  );
}
