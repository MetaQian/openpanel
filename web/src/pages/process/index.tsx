import { useCallback, useEffect, useState } from 'react';
import {
  Alert,
  Button,
  Card,
  Input,
  Popconfirm,
  Space,
  Table,
  Tag,
  Tooltip,
  Typography,
  message,
} from 'antd';
import type { TableProps } from 'antd';
import { ReloadOutlined } from '@ant-design/icons';
import { processesApi } from '../../api/processes';
import type { PortInfo, ProcessInfo } from '../../api/types';
import { formatBytes, formatDuration } from '../../utils/format';

const STATUS_COLORS: Record<string, string> = {
  运行中: 'green',
  睡眠: 'default',
  僵尸: 'red',
  空闲: 'blue',
};

export default function ProcessPage() {
  const [items, setItems] = useState<ProcessInfo[]>([]);
  const [total, setTotal] = useState(0);
  const [ports, setPorts] = useState<PortInfo[]>([]);
  const [portsSupported, setPortsSupported] = useState(true);
  const [keyword, setKeyword] = useState('');
  const [page, setPage] = useState(1);
  const [pageSize, setPageSize] = useState(50);
  const [sortBy, setSortBy] = useState('cpu');
  const [order, setOrder] = useState('desc');
  const [loading, setLoading] = useState(false);

  const load = useCallback(async () => {
    setLoading(true);
    try {
      const [listRes, portsRes] = await Promise.all([
        processesApi.list({ keyword: keyword || undefined, sortBy, order, page, pageSize }),
        processesApi.ports(),
      ]);
      setItems(listRes.items);
      setTotal(listRes.total);
      setPorts(portsRes.items);
      setPortsSupported(portsRes.supported);
    } catch {
      // 已提示
    } finally {
      setLoading(false);
    }
  }, [keyword, sortBy, order, page, pageSize]);

  useEffect(() => {
    void load();
    const timer = setInterval(() => void load(), 10000);
    return () => clearInterval(timer);
  }, [load]);

  const handleKill = async (pid: number, force: boolean) => {
    try {
      await processesApi.kill(pid, force);
      message.success(force ? '已发送 SIGKILL' : '已发送 SIGTERM');
      void load();
    } catch {
      // 已提示
    }
  };

  const columns: TableProps<ProcessInfo>['columns'] = [
    {
      title: 'PID',
      dataIndex: 'pid',
      width: 90,
      sorter: true,
      sortOrder: sortBy === 'pid' ? (order === 'asc' ? 'ascend' : 'descend') : null,
    },
    {
      title: '名称',
      dataIndex: 'name',
      render: (_, row) => (
        <Tooltip title={row.cmd}>
          <span>{row.name}</span>
        </Tooltip>
      ),
    },
    { title: '用户', dataIndex: 'user', width: 110, render: (v: string) => v || '-' },
    {
      title: 'CPU %',
      dataIndex: 'cpuPercent',
      width: 100,
      sorter: true,
      sortOrder: sortBy === 'cpu' ? (order === 'asc' ? 'ascend' : 'descend') : null,
      render: (v: number) => v.toFixed(1),
    },
    {
      title: '内存',
      dataIndex: 'memBytes',
      width: 110,
      sorter: true,
      sortOrder: sortBy === 'mem' ? (order === 'asc' ? 'ascend' : 'descend') : null,
      render: (v: number) => formatBytes(v),
    },
    {
      title: '运行时长',
      dataIndex: 'runSeconds',
      width: 120,
      render: (v: number) => formatDuration(v),
    },
    {
      title: '状态',
      dataIndex: 'status',
      width: 90,
      render: (v: string) => <Tag color={STATUS_COLORS[v] ?? 'default'}>{v}</Tag>,
    },
    {
      title: '操作',
      key: 'actions',
      width: 170,
      render: (_, row) => (
        <Space size={0}>
          <Popconfirm
            title={`结束进程 ${row.name}（${row.pid}）？`}
            description="将发送 SIGTERM，进程可自行清理后退出。"
            onConfirm={() => void handleKill(row.pid, false)}
            okText="结束"
            cancelText="取消"
          >
            <Button type="link" size="small">
              结束
            </Button>
          </Popconfirm>
          <Popconfirm
            title={`强制结束 ${row.name}（${row.pid}）？`}
            description="将发送 SIGKILL，进程无法清理资源，请谨慎。"
            onConfirm={() => void handleKill(row.pid, true)}
            okText="强制结束"
            okButtonProps={{ danger: true }}
            cancelText="取消"
          >
            <Button type="link" size="small" danger>
              强制结束
            </Button>
          </Popconfirm>
        </Space>
      ),
    },
  ];

  const portColumns: TableProps<PortInfo>['columns'] = [
    { title: '协议', dataIndex: 'proto', width: 80, render: (v: string) => v.toUpperCase() },
    { title: '端口', dataIndex: 'port', width: 90 },
    { title: '监听地址', dataIndex: 'localAddress', width: 160 },
    { title: '状态', dataIndex: 'state', width: 90, render: (v: string) => <Tag>{v}</Tag> },
    { title: '用户', dataIndex: 'user', width: 110, render: (v: string) => v || '-' },
    { title: 'PID', dataIndex: 'pid', width: 90, render: (v: number | null) => v ?? '-' },
    { title: '进程', dataIndex: 'process', render: (v: string | null) => v ?? '-' },
  ];

  const handleTableChange: TableProps<ProcessInfo>['onChange'] = (_pag, _filters, sorter) => {
    const single = Array.isArray(sorter) ? sorter[0] : sorter;
    if (single?.order && single.columnKey) {
      const field = String(single.columnKey);
      setSortBy(field === 'pid' ? 'pid' : field === 'memBytes' ? 'mem' : 'cpu');
      setOrder(single.order === 'ascend' ? 'asc' : 'desc');
      setPage(1);
    }
  };

  return (
    <div>
      <div className="page-header">
        <Typography.Title level={4} style={{ margin: 0 }}>
          进程管理
        </Typography.Title>
        <Space>
          <Typography.Text type="secondary" style={{ fontSize: 12 }}>
            每 10 秒自动刷新
          </Typography.Text>
          <Button icon={<ReloadOutlined />} loading={loading} onClick={() => void load()}>
            刷新
          </Button>
        </Space>
      </div>

      <Space direction="vertical" size={16} style={{ width: '100%' }}>
        <Card
          title="进程列表"
          size="small"
          extra={
            <Input.Search
              allowClear
              placeholder="按名称 / 命令过滤"
              style={{ width: 240 }}
              onSearch={(value) => {
                setKeyword(value);
                setPage(1);
              }}
            />
          }
        >
          <Table<ProcessInfo>
            rowKey="pid"
            size="middle"
            loading={loading}
            columns={columns}
            dataSource={items}
            onChange={handleTableChange}
            pagination={{
              current: page,
              pageSize,
              total,
              showSizeChanger: true,
              showTotal: (t) => `共 ${t} 个进程`,
              onChange: (nextPage, nextSize) => {
                setPage(nextPage);
                setPageSize(nextSize);
              },
            }}
          />
        </Card>

        <Card title="监听端口" size="small">
          {!portsSupported ? (
            <Alert type="info" showIcon message="当前操作系统暂不支持端口探测（仅支持 Linux）" />
          ) : (
            <Table<PortInfo>
              rowKey={(row) => `${row.proto}-${row.localAddress}-${row.port}`}
              size="middle"
              columns={portColumns}
              dataSource={ports}
              pagination={false}
              scroll={{ y: 320 }}
            />
          )}
        </Card>
      </Space>
    </div>
  );
}
