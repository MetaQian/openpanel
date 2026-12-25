import { useCallback, useEffect, useState } from 'react';
import {
  Button,
  Input,
  Modal,
  Popconfirm,
  Space,
  Table,
  Typography,
  message,
} from 'antd';
import type { TableProps } from 'antd';
import { PlusOutlined, ReloadOutlined } from '@ant-design/icons';
import { dockerApi } from '../../api/docker';
import type { VolumeDto } from '../../api/types';
import DockerGate from '../../components/DockerGate';

function VolumesContent() {
  const [items, setItems] = useState<VolumeDto[]>([]);
  const [loading, setLoading] = useState(false);
  const [createOpen, setCreateOpen] = useState(false);
  const [name, setName] = useState('');

  const load = useCallback(async () => {
    setLoading(true);
    try {
      setItems(await dockerApi.volumes());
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
    const trimmed = name.trim();
    if (!trimmed) return;
    try {
      await dockerApi.volumeCreate(trimmed);
      message.success('存储卷已创建');
      setCreateOpen(false);
      setName('');
      void load();
    } catch {
      // 已提示
    }
  };

  const remove = async (vol: VolumeDto) => {
    try {
      await dockerApi.volumeDelete(vol.name);
      message.success('存储卷已删除');
      void load();
    } catch {
      // 已提示
    }
  };

  const columns: TableProps<VolumeDto>['columns'] = [
    { title: '名称', dataIndex: 'name', render: (v: string) => <strong>{v}</strong> },
    { title: '驱动', dataIndex: 'driver', width: 120 },
    { title: '挂载点', dataIndex: 'mountpoint', ellipsis: true },
    {
      title: '操作',
      key: 'actions',
      width: 90,
      render: (_, row) => (
        <Popconfirm
          title={`删除存储卷 ${row.name}？数据将丢失。`}
          onConfirm={() => void remove(row)}
          okText="删除"
          okButtonProps={{ danger: true }}
          cancelText="取消"
        >
          <Button type="link" size="small" danger>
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
          存储卷
        </Typography.Title>
        <Space>
          <Button icon={<PlusOutlined />} onClick={() => setCreateOpen(true)}>
            新建存储卷
          </Button>
          <Button icon={<ReloadOutlined />} loading={loading} onClick={() => void load()}>
            刷新
          </Button>
        </Space>
      </div>
      <Table<VolumeDto>
        rowKey="name"
        size="middle"
        loading={loading}
        columns={columns}
        dataSource={items}
        pagination={false}
      />
      <Modal
        title="新建存储卷"
        open={createOpen}
        onOk={() => void create()}
        onCancel={() => setCreateOpen(false)}
        okText="创建"
        cancelText="取消"
        destroyOnHidden
      >
        <Input
          placeholder="名称（字母、数字、-、_、.）"
          value={name}
          onChange={(e) => setName(e.target.value)}
          onPressEnter={() => void create()}
          autoFocus
        />
      </Modal>
    </div>
  );
}

export default function VolumesPage() {
  return (
    <DockerGate>
      {() => <VolumesContent />}
    </DockerGate>
  );
}
