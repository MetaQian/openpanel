import { useCallback, useEffect, useState } from 'react';
import {
  Button,
  Input,
  Modal,
  Popconfirm,
  Space,
  Table,
  Tag,
  Typography,
  message,
} from 'antd';
import type { TableProps } from 'antd';
import { DeleteOutlined, DownloadOutlined, PlusOutlined, UndoOutlined } from '@ant-design/icons';
import dayjs from 'dayjs';
import { snapshotApi } from '../../api/snapshot';
import { systemExtraApi } from '../../api/system';
import { useAuthStore } from '../../stores/auth';
import type { Snapshot } from '../../api/types';
import TaskModal from '../../components/TaskModal';

function fmtSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
}

export default function SnapshotPage() {
  const [items, setItems] = useState<Snapshot[]>([]);
  const [loading, setLoading] = useState(false);
  const [createOpen, setCreateOpen] = useState(false);
  const [note, setNote] = useState('');
  const [creating, setCreating] = useState(false);
  const [taskId, setTaskId] = useState<string | null>(null);
  const [restoring, setRestoring] = useState(false);

  const load = useCallback(async () => {
    setLoading(true);
    try {
      setItems(await snapshotApi.list());
    } catch {
      // 已提示
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  const create = async () => {
    setCreating(true);
    try {
      const id = await snapshotApi.create(note.trim());
      setCreateOpen(false);
      setNote('');
      setTaskId(id);
    } catch {
      // 已提示
    } finally {
      setCreating(false);
    }
  };

  const download = async (s: Snapshot) => {
    try {
      const token = useAuthStore.getState().token;
      const res = await fetch(`/api/v1/snapshots/${s.id}/download`, {
        headers: token ? { Authorization: `Bearer ${token}` } : {},
      });
      if (!res.ok) throw new Error('下载失败');
      const blob = await res.blob();
      const url = URL.createObjectURL(blob);
      const a = document.createElement('a');
      a.href = url;
      a.download = `${s.name}.tar.gz`;
      a.click();
      URL.revokeObjectURL(url);
    } catch {
      message.error('下载失败');
    }
  };

  const restore = async (s: Snapshot) => {
    setRestoring(true);
    try {
      await snapshotApi.restore(s.id);
      message.loading({ content: '快照已暂存，正在重启面板…', key: 'restore', duration: 0 });
      try {
        await systemExtraApi.restart();
      } catch {
        // 重启会断开连接，忽略错误
      }
      // 等面板回来
      for (let i = 0; i < 30; i += 1) {
        await new Promise((r) => setTimeout(r, 2000));
        try {
          const res = await fetch('/api/v1/auth/status');
          if (res.ok) break;
        } catch {
          // 继续等
        }
      }
      message.success({ content: '快照已恢复', key: 'restore' });
      window.location.href = '/';
    } catch {
      message.error({ content: '恢复失败', key: 'restore' });
      setRestoring(false);
    }
  };

  const remove = async (s: Snapshot) => {
    try {
      await snapshotApi.remove(s.id);
      message.success('快照已删除');
      void load();
    } catch {
      // 已提示
    }
  };

  const columns: TableProps<Snapshot>['columns'] = [
    { title: '名称', dataIndex: 'name', render: (v: string) => <span style={{ fontFamily: 'monospace' }}>{v}</span> },
    {
      title: '备注',
      dataIndex: 'note',
      render: (v: string) => v || <Typography.Text type="secondary">-</Typography.Text>,
    },
    { title: '大小', dataIndex: 'size', render: (v: number) => fmtSize(v) },
    {
      title: '版本',
      dataIndex: 'version',
      render: (v: string) => <Tag>{v}</Tag>,
    },
    {
      title: '创建时间',
      dataIndex: 'createdAt',
      render: (v: string) => dayjs(v).format('YYYY-MM-DD HH:mm:ss'),
    },
    {
      title: '操作',
      key: 'op',
      width: 200,
      render: (_, s) => (
        <Space size={2}>
          <Popconfirm
            title={`恢复快照 ${s.name}？`}
            description="面板将重启并回滚到该快照状态，重启后的新数据会丢失。"
            onConfirm={() => void restore(s)}
            okText="恢复"
            okButtonProps={{ danger: true }}
            cancelText="取消"
          >
            <Button type="link" size="small" icon={<UndoOutlined />} loading={restoring}>
              恢复
            </Button>
          </Popconfirm>
          <Button
            type="link"
            size="small"
            icon={<DownloadOutlined />}
            onClick={() => void download(s)}
          >
            下载
          </Button>
          <Popconfirm
            title="删除该快照？"
            onConfirm={() => void remove(s)}
            okText="删除"
            okButtonProps={{ danger: true }}
            cancelText="取消"
          >
            <Button type="link" size="small" danger icon={<DeleteOutlined />} />
          </Popconfirm>
        </Space>
      ),
    },
  ];

  return (
    <div>
      <div className="page-header">
        <Typography.Title level={4} style={{ margin: 0 }}>
          快照备份
        </Typography.Title>
      </div>
      <Typography.Paragraph type="secondary" style={{ maxWidth: 720 }}>
        快照包含面板数据库、证书、编排与网站目录等数据（不含数据库备份与下载缓存）。
        恢复时面板会暂存快照并重启，重启后自动应用。建议重大变更前手动创建快照。
      </Typography.Paragraph>
      <Space style={{ marginBottom: 16 }}>
        <Button type="primary" icon={<PlusOutlined />} onClick={() => setCreateOpen(true)}>
          创建快照
        </Button>
        <Button onClick={() => void load()}>刷新</Button>
      </Space>
      <Table<Snapshot>
        rowKey="id"
        loading={loading}
        columns={columns}
        dataSource={items}
        pagination={false}
        locale={{ emptyText: '暂无快照，点击「创建快照」开始' }}
      />

      <Modal
        title="创建快照"
        open={createOpen}
        onCancel={() => setCreateOpen(false)}
        onOk={() => void create()}
        confirmLoading={creating}
        okText="创建"
        cancelText="取消"
      >
        <Input.TextArea
          rows={3}
          value={note}
          onChange={(e) => setNote(e.target.value)}
          placeholder="备注（可选），如：升级前备份"
        />
      </Modal>

      <TaskModal
        taskId={taskId}
        title="创建快照"
        onClose={() => setTaskId(null)}
        onDone={() => void load()}
      />
    </div>
  );
}
