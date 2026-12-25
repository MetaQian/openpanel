import { useCallback, useEffect, useState } from 'react';
import {
  Button,
  Input,
  Popconfirm,
  Space,
  Table,
  Tabs,
  Tag,
  Typography,
  message,
} from 'antd';
import type { TableProps } from 'antd';
import { DeleteOutlined, PlusOutlined, ReloadOutlined } from '@ant-design/icons';
import { toolboxApi } from '../../api/toolbox';
import type { CacheTarget, HostEntry } from '../../api/types';
import { formatBytes } from '../../utils/format';

function CacheTab() {
  const [items, setItems] = useState<CacheTarget[]>([]);
  const [loading, setLoading] = useState(false);
  const [cleaning, setCleaning] = useState(false);

  const load = useCallback(async () => {
    setLoading(true);
    try {
      const res = await toolboxApi.cachePreview();
      setItems(res.items);
    } catch {
      // 已提示
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  const clean = async (targets: string[]) => {
    setCleaning(true);
    try {
      const res = await toolboxApi.cacheClean(targets);
      if (res.cleaned.length) {
        message.success(
          `已清理 ${res.cleaned.length} 项，释放 ${formatBytes(res.freedBytes)}`,
        );
      } else {
        message.info('没有可清理的内容');
      }
      void load();
    } catch {
      // 已提示
    } finally {
      setCleaning(false);
    }
  };

  const columns: TableProps<CacheTarget>['columns'] = [
    { title: '清理项', dataIndex: 'label' },
    {
      title: '数量',
      dataIndex: 'count',
      width: 100,
      render: (v: number) => (v > 0 ? <Tag>{v}</Tag> : '0'),
    },
    {
      title: '占用',
      dataIndex: 'sizeBytes',
      width: 120,
      render: (v: number) => (v > 0 ? formatBytes(v) : '-'),
    },
    {
      title: '操作',
      key: 'actions',
      width: 100,
      render: (_, row) => (
        <Popconfirm
          title={`清理「${row.label}」？`}
          onConfirm={() => void clean([row.key])}
          okText="清理"
          cancelText="取消"
          disabled={row.count === 0}
        >
          <Button type="link" size="small" disabled={row.count === 0}>
            清理
          </Button>
        </Popconfirm>
      ),
    },
  ];

  return (
    <div>
      <Space style={{ marginBottom: 12 }}>
        <Button
          type="primary"
          loading={cleaning}
          disabled={!items.some((i) => i.count > 0)}
          onClick={() => void clean(items.filter((i) => i.count > 0).map((i) => i.key))}
        >
          一键清理
        </Button>
        <Button icon={<ReloadOutlined />} loading={loading} onClick={() => void load()}>
          刷新
        </Button>
      </Space>
      <Table<CacheTarget>
        rowKey="key"
        size="middle"
        loading={loading}
        columns={columns}
        dataSource={items}
        pagination={false}
      />
    </div>
  );
}

function HostsTab() {
  const [items, setItems] = useState<HostEntry[]>([]);
  const [loading, setLoading] = useState(false);
  const [ip, setIp] = useState('');
  const [hostnames, setHostnames] = useState('');
  const [submitting, setSubmitting] = useState(false);

  const load = useCallback(async () => {
    setLoading(true);
    try {
      setItems(await toolboxApi.hostsList());
    } catch {
      // 已提示
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  const add = async () => {
    setSubmitting(true);
    try {
      await toolboxApi.hostsAdd(ip.trim(), hostnames.trim());
      message.success('已添加');
      setIp('');
      setHostnames('');
      void load();
    } catch {
      // 已提示
    } finally {
      setSubmitting(false);
    }
  };

  const remove = async (index: number) => {
    try {
      await toolboxApi.hostsDelete(index);
      message.success('已删除');
      void load();
    } catch {
      // 已提示
    }
  };

  const columns: TableProps<HostEntry>['columns'] = [
    { title: 'IP', dataIndex: 'ip', width: 160 },
    {
      title: '主机名',
      dataIndex: 'hostnames',
      render: (v: string) => <code style={{ fontSize: 12 }}>{v}</code>,
    },
    {
      title: '操作',
      key: 'actions',
      width: 90,
      render: (_, row) => (
        <Popconfirm
          title={`删除 ${row.ip} ${row.hostnames}？`}
          onConfirm={() => void remove(row.index)}
          okText="删除"
          okButtonProps={{ danger: true }}
          cancelText="取消"
        >
          <Button type="link" size="small" danger icon={<DeleteOutlined />}>
            删除
          </Button>
        </Popconfirm>
      ),
    },
  ];

  return (
    <div>
      <Space wrap style={{ marginBottom: 12 }}>
        <Input
          placeholder="IP，如 192.168.1.10"
          style={{ width: 200 }}
          value={ip}
          onChange={(e) => setIp(e.target.value)}
        />
        <Input
          placeholder="主机名，空格分隔多个"
          style={{ width: 260 }}
          value={hostnames}
          onChange={(e) => setHostnames(e.target.value)}
          onPressEnter={() => void add()}
        />
        <Button
          type="primary"
          icon={<PlusOutlined />}
          loading={submitting}
          onClick={() => void add()}
        >
          添加
        </Button>
        <Button icon={<ReloadOutlined />} loading={loading} onClick={() => void load()}>
          刷新
        </Button>
      </Space>
      <Table<HostEntry>
        rowKey="index"
        size="middle"
        loading={loading}
        columns={columns}
        dataSource={items}
        pagination={false}
      />
    </div>
  );
}

export default function ToolboxPage() {
  return (
    <div>
      <div className="page-header">
        <Typography.Title level={4} style={{ margin: 0 }}>
          工具箱
        </Typography.Title>
      </div>
      <Tabs
        items={[
          { key: 'cache', label: '缓存清理', children: <CacheTab /> },
          { key: 'hosts', label: 'Hosts', children: <HostsTab /> },
        ]}
      />
    </div>
  );
}
