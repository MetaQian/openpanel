import { useCallback, useEffect, useState } from 'react';
import { Button, Card, Table, Tag, Typography } from 'antd';
import type { TableProps } from 'antd';
import { ReloadOutlined } from '@ant-design/icons';
import { systemApi } from '../../api/system';
import type { DiskEntry } from '../../api/types';
import { formatBytes } from '../../utils/format';

export default function DiskPage() {
  const [items, setItems] = useState<DiskEntry[]>([]);
  const [loading, setLoading] = useState(false);

  const load = useCallback(async () => {
    setLoading(true);
    try {
      setItems(await systemApi.disks());
    } catch {
      // 已提示
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  const columns: TableProps<DiskEntry>['columns'] = [
    { title: '设备', dataIndex: 'name', width: 120, render: (v: string) => <strong>{v}</strong> },
    { title: '类型', dataIndex: 'kind', width: 90, render: (v: string) => <Tag>{v}</Tag> },
    {
      title: '容量',
      dataIndex: 'size',
      width: 110,
      render: (v: number) => (v > 0 ? formatBytes(v) : '-'),
    },
    { title: '文件系统', dataIndex: 'fstype', width: 110, render: (v: string) => v || '-' },
    { title: '挂载点', dataIndex: 'mountpoint', render: (v: string) => v || '-' },
  ];

  return (
    <div>
      <div className="page-header">
        <Typography.Title level={4} style={{ margin: 0 }}>
          磁盘管理
        </Typography.Title>
        <Button icon={<ReloadOutlined />} loading={loading} onClick={() => void load()}>
          刷新
        </Button>
      </div>
      <Card size="small">
        <Table<DiskEntry>
          rowKey="name"
          size="middle"
          loading={loading}
          columns={columns}
          dataSource={items}
          pagination={false}
        />
      </Card>
    </div>
  );
}
