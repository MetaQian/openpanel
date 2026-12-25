import { useCallback, useEffect, useState } from 'react';
import { Button, Card, Input, Select, Space, Table, Tag, Tooltip, Typography } from 'antd';
import type { TableProps } from 'antd';
import { ReloadOutlined } from '@ant-design/icons';
import dayjs from 'dayjs';
import { logsApi } from '../../api/logs';
import type { LogEntry } from '../../api/types';

const MODULE_OPTIONS = [
  { value: '', label: '全部模块' },
  { value: 'auth', label: '认证' },
  { value: 'files', label: '文件' },
  { value: 'process', label: '进程' },
  { value: 'dashboard', label: '仪表盘' },
];

const ACTION_COLORS: Record<string, string> = {
  POST: 'blue',
  DELETE: 'red',
  PUT: 'orange',
  PATCH: 'purple',
};

export default function LogPage() {
  const [items, setItems] = useState<LogEntry[]>([]);
  const [total, setTotal] = useState(0);
  const [module, setModule] = useState('');
  const [keyword, setKeyword] = useState('');
  const [page, setPage] = useState(1);
  const [pageSize, setPageSize] = useState(20);
  const [loading, setLoading] = useState(false);

  const load = useCallback(async () => {
    setLoading(true);
    try {
      const res = await logsApi.list({
        module: module || undefined,
        keyword: keyword || undefined,
        page,
        pageSize,
      });
      setItems(res.items);
      setTotal(res.total);
    } catch {
      // 已提示
    } finally {
      setLoading(false);
    }
  }, [module, keyword, page, pageSize]);

  useEffect(() => {
    void load();
    const timer = setInterval(() => void load(), 20000);
    return () => clearInterval(timer);
  }, [load]);

  const columns: TableProps<LogEntry>['columns'] = [
    {
      title: '时间',
      dataIndex: 'createdAt',
      width: 170,
      render: (v: string) => dayjs(v).format('YYYY-MM-DD HH:mm:ss'),
    },
    { title: '用户', dataIndex: 'username', width: 120 },
    { title: '模块', dataIndex: 'module', width: 100 },
    {
      title: '动作',
      dataIndex: 'action',
      width: 90,
      render: (v: string) => <Tag color={ACTION_COLORS[v] ?? 'default'}>{v}</Tag>,
    },
    {
      title: '详情',
      dataIndex: 'detail',
      ellipsis: true,
      render: (v: string) => <Tooltip title={v}>{v}</Tooltip>,
    },
    {
      title: '耗时',
      dataIndex: 'durationMs',
      width: 100,
      render: (v: number) => `${v} ms`,
    },
    {
      title: '结果',
      dataIndex: 'status',
      width: 90,
      render: (v: string) => (
        <Tag color={v === 'success' ? 'green' : 'red'}>{v === 'success' ? '成功' : '失败'}</Tag>
      ),
    },
  ];

  return (
    <div>
      <div className="page-header">
        <Typography.Title level={4} style={{ margin: 0 }}>
          操作日志
        </Typography.Title>
        <Button icon={<ReloadOutlined />} loading={loading} onClick={() => void load()}>
          刷新
        </Button>
      </div>

      <Card size="small">
        <Space wrap style={{ marginBottom: 12 }}>
          <Select
            style={{ width: 140 }}
            options={MODULE_OPTIONS}
            value={module}
            onChange={(value) => {
              setModule(value);
              setPage(1);
            }}
          />
          <Input.Search
            allowClear
            placeholder="按用户 / 路径过滤"
            style={{ width: 240 }}
            onSearch={(value) => {
              setKeyword(value);
              setPage(1);
            }}
          />
        </Space>
        <Table<LogEntry>
          rowKey="id"
          size="middle"
          loading={loading}
          columns={columns}
          dataSource={items}
          pagination={{
            current: page,
            pageSize,
            total,
            showSizeChanger: true,
            showTotal: (t) => `共 ${t} 条`,
            onChange: (nextPage, nextSize) => {
              setPage(nextPage);
              setPageSize(nextSize);
            },
          }}
        />
      </Card>
    </div>
  );
}
