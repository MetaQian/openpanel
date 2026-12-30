import { useCallback, useEffect, useState } from 'react';
import {
  Button,
  Form,
  Input,
  Modal,
  Popconfirm,
  Space,
  Table,
  Typography,
  message,
} from 'antd';
import type { TableProps } from 'antd';
import { DeleteOutlined, EditOutlined, PlusOutlined } from '@ant-design/icons';
import dayjs from 'dayjs';
import { registryApi } from '../../api/registry';
import type { RegistryCredential } from '../../api/types';

export default function RegistriesPage() {
  const [items, setItems] = useState<RegistryCredential[]>([]);
  const [loading, setLoading] = useState(false);
  const [modalOpen, setModalOpen] = useState(false);
  const [editTarget, setEditTarget] = useState<RegistryCredential | null>(null);
  const [form] = Form.useForm();
  const [saving, setSaving] = useState(false);

  const load = useCallback(async () => {
    setLoading(true);
    try {
      setItems(await registryApi.list());
    } catch {
      // 已提示
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  const openCreate = () => {
    setEditTarget(null);
    form.resetFields();
    setModalOpen(true);
  };

  const openEdit = (r: RegistryCredential) => {
    setEditTarget(r);
    form.setFieldsValue({ registry: r.registry, username: r.username, password: r.password });
    setModalOpen(true);
  };

  const save = async () => {
    const v = await form.validateFields();
    setSaving(true);
    try {
      await registryApi.upsert(v);
      message.success(editTarget ? '凭证已更新' : '凭证已保存');
      setModalOpen(false);
      void load();
    } catch {
      // 已提示
    } finally {
      setSaving(false);
    }
  };

  const remove = async (r: RegistryCredential) => {
    try {
      await registryApi.remove(r.id);
      message.success('凭证已删除');
      void load();
    } catch {
      // 已提示
    }
  };

  const columns: TableProps<RegistryCredential>['columns'] = [
    { title: '仓库地址', dataIndex: 'registry', render: (v: string) => <span style={{ fontFamily: 'monospace' }}>{v}</span> },
    { title: '用户名', dataIndex: 'username' },
    {
      title: '创建时间',
      dataIndex: 'createdAt',
      render: (v: string) => dayjs(v).format('YYYY-MM-DD HH:mm'),
    },
    {
      title: '操作',
      key: 'op',
      width: 140,
      render: (_, r) => (
        <Space size={2}>
          <Button type="link" size="small" icon={<EditOutlined />} onClick={() => openEdit(r)}>
            编辑
          </Button>
          <Popconfirm
            title="删除该凭证？docker 中对应登录信息将一并移除。"
            onConfirm={() => void remove(r)}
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
      <Typography.Paragraph type="secondary" style={{ maxWidth: 720 }}>
        保存后凭证写入 docker 配置（~/.docker/config.json），镜像拉取、编排与应用商店安装
        私有镜像时自动使用；无需手动 docker login。
      </Typography.Paragraph>
      <Space style={{ marginBottom: 16 }}>
        <Button type="primary" icon={<PlusOutlined />} onClick={openCreate}>
          新增凭证
        </Button>
        <Button onClick={() => void load()}>刷新</Button>
      </Space>
      <Table<RegistryCredential>
        rowKey="id"
        loading={loading}
        columns={columns}
        dataSource={items}
        pagination={false}
        locale={{ emptyText: '暂无凭证，私有仓库镜像需要先添加凭证' }}
      />
      <Modal
        title={editTarget ? '编辑仓库凭证' : '新增仓库凭证'}
        open={modalOpen}
        onCancel={() => setModalOpen(false)}
        onOk={() => void save()}
        confirmLoading={saving}
        okText="保存"
        cancelText="取消"
      >
        <Form form={form} layout="vertical">
          <Form.Item
            name="registry"
            label="仓库地址"
            rules={[{ required: true, message: '请输入仓库地址' }]}
            extra="主机名或 主机:端口，如 registry.example.com，不含协议与路径"
          >
            <Input placeholder="registry.example.com" />
          </Form.Item>
          <Form.Item
            name="username"
            label="用户名"
            rules={[{ required: true, message: '请输入用户名' }]}
          >
            <Input autoComplete="off" />
          </Form.Item>
          <Form.Item
            name="password"
            label="密码"
            rules={[{ required: true, message: '请输入密码' }]}
          >
            <Input.Password autoComplete="new-password" />
          </Form.Item>
        </Form>
      </Modal>
    </div>
  );
}
