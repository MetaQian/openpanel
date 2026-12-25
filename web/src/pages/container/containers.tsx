import { useCallback, useEffect, useState } from 'react';
import { useNavigate } from 'react-router-dom';
import {
  Button,
  Input,
  Modal,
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
import dayjs from 'dayjs';
import { dockerApi } from '../../api/docker';
import type { ContainerDto } from '../../api/types';
import DockerGate from '../../components/DockerGate';

const STATE_COLORS: Record<string, string> = {
  running: 'green',
  created: 'blue',
  exited: 'default',
  paused: 'orange',
  restarting: 'gold',
};

function ContainersContent() {
  const navigate = useNavigate();
  const [items, setItems] = useState<ContainerDto[]>([]);
  const [keyword, setKeyword] = useState('');
  const [loading, setLoading] = useState(false);
  const [logs, setLogs] = useState<{ id: string; text: string } | null>(null);

  const load = useCallback(async () => {
    setLoading(true);
    try {
      setItems(await dockerApi.containers(keyword || undefined));
    } catch {
      // 已提示
    } finally {
      setLoading(false);
    }
  }, [keyword]);

  useEffect(() => {
    void load();
    const timer = setInterval(() => void load(), 5000);
    return () => clearInterval(timer);
  }, [load]);

  const act = async (id: string, action: string) => {
    try {
      await dockerApi.action(id, action);
      message.success('操作成功');
      void load();
    } catch {
      // 已提示
    }
  };

  const showLogs = async (id: string) => {
    try {
      const res = await dockerApi.logs(id);
      setLogs({ id, text: res.logs || '（无日志）' });
    } catch {
      // 已提示
    }
  };

  const columns: TableProps<ContainerDto>['columns'] = [
    {
      title: '名称',
      key: 'name',
      render: (_, row) => <strong>{row.names[0]?.replace(/^\//, '') || row.id}</strong>,
    },
    { title: '镜像', dataIndex: 'image', ellipsis: true },
    {
      title: '状态',
      dataIndex: 'state',
      width: 100,
      render: (v: string) => <Tag color={STATE_COLORS[v] ?? 'default'}>{v}</Tag>,
    },
    {
      title: '信息',
      dataIndex: 'status',
      ellipsis: true,
      render: (v: string) => (
        <Tooltip title={v}>
          <span style={{ fontSize: 12, color: 'rgba(0,0,0,0.45)' }}>{v}</span>
        </Tooltip>
      ),
    },
    {
      title: '创建时间',
      dataIndex: 'created',
      width: 170,
      render: (v: string) => (v ? dayjs(v).format('YYYY-MM-DD HH:mm:ss') : '-'),
    },
    {
      title: '操作',
      key: 'actions',
      width: 310,
      render: (_, row) => (
        <Space size={0}>
          {row.state === 'running' ? (
            <>
              <Button type="link" size="small" onClick={() => void act(row.id, 'stop')}>
                停止
              </Button>
              <Button type="link" size="small" onClick={() => void act(row.id, 'restart')}>
                重启
              </Button>
            </>
          ) : (
            <Button type="link" size="small" onClick={() => void act(row.id, 'start')}>
              启动
            </Button>
          )}
          <Button type="link" size="small" onClick={() => void showLogs(row.id)}>
            日志
          </Button>
          <Button
            type="link"
            size="small"
            onClick={() => navigate(`/container/terminal?cid=${row.id}`)}
          >
            终端
          </Button>
          <Popconfirm
            title={`删除容器 ${row.names[0] ?? row.id}？`}
            onConfirm={() => void act(row.id, 'remove')}
            okText="删除"
            okButtonProps={{ danger: true }}
            cancelText="取消"
          >
            <Button type="link" size="small" danger>
              删除
            </Button>
          </Popconfirm>
        </Space>
      ),
    },
  ];

  return (
    <div>
      <div className="page-header">
        <Typography.Title level={4} style={{ margin: 0 }}>
          容器
        </Typography.Title>
        <Space>
          <Input.Search
            allowClear
            placeholder="按名称 / 镜像过滤"
            style={{ width: 220 }}
            onSearch={(v) => setKeyword(v)}
          />
          <Button icon={<ReloadOutlined />} loading={loading} onClick={() => void load()}>
            刷新
          </Button>
        </Space>
      </div>
      <Table<ContainerDto>
        rowKey="id"
        size="middle"
        loading={loading}
        columns={columns}
        dataSource={items}
        pagination={{ showTotal: (t) => `共 ${t} 个容器` }}
      />
      <Modal
        open={!!logs}
        title={`容器日志 ${logs?.id ?? ''}`}
        footer={null}
        width={860}
        onCancel={() => setLogs(null)}
      >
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
          {logs?.text}
        </pre>
      </Modal>
    </div>
  );
}

export default function ContainersPage() {
  return (
    <DockerGate>
      {() => <ContainersContent />}
    </DockerGate>
  );
}
