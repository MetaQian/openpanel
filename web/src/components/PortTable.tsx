import { useEffect, useState } from 'react';
import { Alert, Table, Tag } from 'antd';
import type { TableProps } from 'antd';
import { processesApi } from '../api/processes';
import type { PortInfo, PortsResponse } from '../api/types';

const columns: TableProps<PortInfo>['columns'] = [
  { title: '协议', dataIndex: 'proto', width: 80, render: (v: string) => v.toUpperCase() },
  { title: '端口', dataIndex: 'port', width: 90 },
  { title: '监听地址', dataIndex: 'localAddress', width: 160 },
  { title: '状态', dataIndex: 'state', width: 90, render: (v: string) => <Tag>{v}</Tag> },
  { title: '用户', dataIndex: 'user', width: 110, render: (v: string) => v || '-' },
  { title: 'PID', dataIndex: 'pid', width: 90, render: (v: number | null) => v ?? '-' },
  { title: '进程', dataIndex: 'process', render: (v: string | null) => v ?? '-' },
];

/** 端口占用表（Linux /proc 解析；version 变化时重新拉取） */
export default function PortTable({ version = 0 }: { version?: number }) {
  const [data, setData] = useState<PortsResponse | null>(null);

  useEffect(() => {
    let alive = true;
    processesApi
      .ports()
      .then((d) => {
        if (alive) setData(d);
      })
      .catch(() => {});
    return () => {
      alive = false;
    };
  }, [version]);

  if (!data) return null;
  if (!data.supported) {
    return <Alert type="info" showIcon message="当前操作系统暂不支持端口探测（仅支持 Linux）" />;
  }
  return (
    <Table<PortInfo>
      rowKey={(row) => `${row.proto}-${row.localAddress}-${row.port}-${row.state}`}
      size="middle"
      columns={columns}
      dataSource={data.items}
      pagination={false}
      scroll={{ y: 320 }}
    />
  );
}
