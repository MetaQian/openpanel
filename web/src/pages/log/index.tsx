import { useCallback, useEffect, useState } from 'react';
import {
  Button,
  Input,
  Radio,
  Select,
  Space,
  Table,
  Tabs,
  Tag,
  Tooltip,
  Typography,
} from 'antd';
import type { TableProps } from 'antd';
import { ReloadOutlined } from '@ant-design/icons';
import dayjs from 'dayjs';
import { logsApi } from '../../api/logs';
import { nginxApi } from '../../api/nginx';
import type { LogEntry, Website } from '../../api/types';

const MODULE_OPTIONS = [
  { value: '', label: '全部模块' },
  { value: 'auth', label: '认证' },
  { value: 'files', label: '文件' },
  { value: 'nginx', label: '网站' },
  { value: 'cron', label: '计划任务' },
  { value: 'containers', label: '容器' },
  { value: 'compose', label: '编排' },
  { value: 'system', label: '系统' },
];

function OperationsTab() {
  const [items, setItems] = useState<LogEntry[]>([]);
  const [total, setTotal] = useState(0);
  const [loading, setLoading] = useState(false);
  const [module, setModule] = useState('');
  const [keyword, setKeyword] = useState('');
  const [page, setPage] = useState(1);
  const [pageSize, setPageSize] = useState(20);

  const load = useCallback(async () => {
    setLoading(true);
    try {
      const res = await logsApi.list({ module, keyword, page, pageSize });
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
  }, [load]);

  const columns: TableProps<LogEntry>['columns'] = [
    {
      title: '时间',
      dataIndex: 'createdAt',
      width: 170,
      render: (v: string) => dayjs(v).format('YYYY-MM-DD HH:mm:ss'),
    },
    { title: '用户', dataIndex: 'username', width: 110 },
    {
      title: '模块',
      dataIndex: 'module',
      width: 100,
      render: (v: string) => <Tag>{v}</Tag>,
    },
    { title: '动作', dataIndex: 'action', width: 90 },
    {
      title: '详情',
      dataIndex: 'detail',
      ellipsis: true,
      render: (v: string) => (
        <Tooltip title={v}>
          <code style={{ fontSize: 12 }}>{v}</code>
        </Tooltip>
      ),
    },
    {
      title: '结果',
      dataIndex: 'status',
      width: 80,
      render: (v: string) => (
        <Tag color={v === 'success' ? 'green' : 'red'}>{v === 'success' ? '成功' : '失败'}</Tag>
      ),
    },
    {
      title: '耗时',
      dataIndex: 'durationMs',
      width: 90,
      render: (v: number) => `${v} ms`,
    },
  ];

  return (
    <div>
      <Space wrap style={{ marginBottom: 12 }}>
        <Select
          style={{ width: 140 }}
          options={MODULE_OPTIONS}
          value={module}
          onChange={(v) => {
            setModule(v);
            setPage(1);
          }}
        />
        <Input.Search
          allowClear
          placeholder="按用户 / 路径过滤"
          style={{ width: 240 }}
          onSearch={(v) => {
            setKeyword(v);
            setPage(1);
          }}
        />
        <Button icon={<ReloadOutlined />} loading={loading} onClick={() => void load()}>
          刷新
        </Button>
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
          onChange: (p, ps) => {
            setPage(p);
            setPageSize(ps);
          },
        }}
      />
    </div>
  );
}

function WebsiteTab() {
  const [sites, setSites] = useState<Website[]>([]);
  const [site, setSite] = useState<string>('');
  const [kind, setKind] = useState<'access' | 'error'>('access');
  const [text, setText] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);

  useEffect(() => {
    nginxApi
      .sites()
      .then((list) => {
        setSites(list);
        if (list.length) setSite(list[0].name);
      })
      .catch(() => {});
  }, []);

  const load = async () => {
    if (!site) return;
    setLoading(true);
    try {
      setText(await logsApi.website(site, kind));
    } catch {
      setText('');
    } finally {
      setLoading(false);
    }
  };

  return (
    <div>
      <Space wrap style={{ marginBottom: 12 }}>
        <Select
          style={{ width: 200 }}
          placeholder="选择站点"
          value={site || undefined}
          onChange={setSite}
          options={sites.map((s) => ({ value: s.name, label: s.name }))}
        />
        <Radio.Group
          value={kind}
          onChange={(e) => setKind(e.target.value)}
          options={[
            { value: 'access', label: '访问日志' },
            { value: 'error', label: '错误日志' },
          ]}
        />
        <Button loading={loading} onClick={() => void load()} disabled={!site}>
          加载最近 200 行
        </Button>
      </Space>
      <pre
        style={{
          maxHeight: 480,
          overflow: 'auto',
          background: '#fafafa',
          padding: 12,
          fontSize: 12,
          margin: 0,
        }}
      >
        {text ?? '选择站点后点击加载'}
      </pre>
    </div>
  );
}

function SystemTab() {
  const [text, setText] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);

  const load = async () => {
    setLoading(true);
    try {
      setText(await logsApi.system());
    } catch {
      setText('');
    } finally {
      setLoading(false);
    }
  };

  return (
    <div>
      <Space style={{ marginBottom: 12 }}>
        <Button loading={loading} onClick={() => void load()}>
          加载最近 300 行
        </Button>
        <Typography.Text type="secondary" style={{ fontSize: 12 }}>
          来源：journald（openpanel 服务单元，仅 Linux）
        </Typography.Text>
      </Space>
      <pre
        style={{
          maxHeight: 480,
          overflow: 'auto',
          background: '#fafafa',
          padding: 12,
          fontSize: 12,
          margin: 0,
        }}
      >
        {text ?? '点击加载面板运行日志'}
      </pre>
    </div>
  );
}

export default function LogPage() {
  return (
    <div>
      <div className="page-header">
        <Typography.Title level={4} style={{ margin: 0 }}>
          日志
        </Typography.Title>
      </div>
      <Tabs
        items={[
          { key: 'operations', label: '操作日志', children: <OperationsTab /> },
          { key: 'website', label: '网站日志', children: <WebsiteTab /> },
          { key: 'system', label: '系统日志', children: <SystemTab /> },
        ]}
      />
    </div>
  );
}
