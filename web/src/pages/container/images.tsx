import { useCallback, useEffect, useState } from 'react';
import { Button, Input, Popconfirm, Space, Table, Tag, Typography, message } from 'antd';
import type { TableProps } from 'antd';
import { DeleteOutlined, ReloadOutlined } from '@ant-design/icons';
import dayjs from 'dayjs';
import { dockerApi } from '../../api/docker';
import type { ImageDto } from '../../api/types';
import DockerGate from '../../components/DockerGate';
import TaskModal from '../../components/TaskModal';
import { formatBytes } from '../../utils/format';

function ImagesContent() {
  const [items, setItems] = useState<ImageDto[]>([]);
  const [loading, setLoading] = useState(false);
  const [reference, setReference] = useState('');
  const [taskId, setTaskId] = useState<string | null>(null);

  const load = useCallback(async () => {
    setLoading(true);
    try {
      setItems(await dockerApi.images());
    } catch {
      // 已提示
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  const pull = async () => {
    const ref = reference.trim();
    if (!ref) {
      message.warning('请输入镜像引用，如 nginx:latest');
      return;
    }
    try {
      const res = await dockerApi.pull(ref);
      setTaskId(res.taskId);
    } catch {
      // 已提示
    }
  };

  const remove = async (id: string) => {
    try {
      await dockerApi.imageDelete(id);
      message.success('镜像已删除');
      void load();
    } catch {
      // 已提示
    }
  };

  const columns: TableProps<ImageDto>['columns'] = [
    {
      title: '标签',
      key: 'tags',
      render: (_, row) => (
        <Space size={4} wrap>
          {row.repoTags.length ? (
            row.repoTags.map((tag) => <Tag key={tag}>{tag}</Tag>)
          ) : (
            <Typography.Text type="secondary">&lt;none&gt;</Typography.Text>
          )}
        </Space>
      ),
    },
    {
      title: 'ID',
      dataIndex: 'id',
      width: 150,
      render: (v: string) => <code>{v}</code>,
    },
    {
      title: '大小',
      dataIndex: 'size',
      width: 110,
      render: (v: number) => formatBytes(v),
    },
    {
      title: '创建时间',
      dataIndex: 'created',
      width: 170,
      render: (v: string) => (v ? dayjs(v).format('YYYY-MM-DD HH:mm') : '-'),
    },
    {
      title: '操作',
      key: 'actions',
      width: 90,
      render: (_, row) => (
        <Popconfirm
          title="删除该镜像？"
          onConfirm={() => void remove(row.id)}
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
      <div className="page-header">
        <Typography.Title level={4} style={{ margin: 0 }}>
          镜像
        </Typography.Title>
        <Space>
          <Input
            placeholder="镜像引用，如 alpine:latest"
            style={{ width: 240 }}
            value={reference}
            onChange={(e) => setReference(e.target.value)}
            onPressEnter={() => void pull()}
          />
          <Button type="primary" onClick={() => void pull()}>
            拉取镜像
          </Button>
          <Button icon={<ReloadOutlined />} loading={loading} onClick={() => void load()}>
            刷新
          </Button>
        </Space>
      </div>
      <Table<ImageDto>
        rowKey="id"
        size="middle"
        loading={loading}
        columns={columns}
        dataSource={items}
        pagination={{ showTotal: (t) => `共 ${t} 个镜像` }}
      />
      <TaskModal
        taskId={taskId}
        title="镜像拉取"
        onClose={() => setTaskId(null)}
        onDone={() => void load()}
      />
    </div>
  );
}

export default function ImagesPage() {
  return (
    <DockerGate>
      {() => <ImagesContent />}
    </DockerGate>
  );
}
