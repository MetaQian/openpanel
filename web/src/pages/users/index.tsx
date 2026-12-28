import { useCallback, useEffect, useState } from 'react';
import {
  Button,
  Card,
  Input,
  Modal,
  Popconfirm,
  Select,
  Space,
  Table,
  Tag,
  Typography,
  message,
} from 'antd';
import { PlusOutlined, ReloadOutlined } from '@ant-design/icons';
import { userApi } from '../../api/users';
import { useAuthStore } from '../../stores/auth';
import type { UserProfile } from '../../api/types';

export default function UsersPage() {
  const me = useAuthStore((s) => s.user);
  const [users, setUsers] = useState<UserProfile[]>([]);
  const [loading, setLoading] = useState(false);

  const [createOpen, setCreateOpen] = useState(false);
  const [cUser, setCUser] = useState('');
  const [cPwd, setCPwd] = useState('');
  const [cNick, setCNick] = useState('');
  const [cRole, setCRole] = useState('user');

  const [editTarget, setEditTarget] = useState<UserProfile | null>(null);
  const [eNick, setENick] = useState('');
  const [eRole, setERole] = useState('user');

  const [resetTarget, setResetTarget] = useState<UserProfile | null>(null);
  const [rPwd, setRPwd] = useState('');

  const load = useCallback(async () => {
    setLoading(true);
    try {
      setUsers(await userApi.list());
    } catch {
      // 已提示
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  const doCreate = async () => {
    try {
      await userApi.create({
        username: cUser.trim(),
        password: cPwd,
        nickname: cNick.trim(),
        role: cRole,
      });
      message.success('用户已创建');
      setCreateOpen(false);
      setCUser('');
      setCPwd('');
      setCNick('');
      setCRole('user');
      void load();
    } catch {
      // 已提示
    }
  };

  const doEdit = async () => {
    if (!editTarget) return;
    try {
      await userApi.update(editTarget.id, { nickname: eNick, role: eRole });
      message.success('已更新');
      setEditTarget(null);
      void load();
    } catch {
      // 已提示
    }
  };

  const doReset = async () => {
    if (!resetTarget) return;
    try {
      await userApi.resetPassword(resetTarget.id, rPwd);
      message.success('密码已重置');
      setResetTarget(null);
      setRPwd('');
    } catch {
      // 已提示
    }
  };

  const doDelete = async (id: number) => {
    try {
      await userApi.remove(id);
      message.success('已删除');
      void load();
    } catch {
      // 已提示
    }
  };

  return (
    <div>
      <div className="page-header">
        <Typography.Title level={4} style={{ margin: 0 }}>
          用户管理
        </Typography.Title>
        <Space>
          <Button icon={<PlusOutlined />} type="primary" onClick={() => setCreateOpen(true)}>
            新建用户
          </Button>
          <Button icon={<ReloadOutlined />} loading={loading} onClick={() => void load()}>
            刷新
          </Button>
        </Space>
      </div>

      <Card size="small">
        <Table
          rowKey="id"
          loading={loading}
          dataSource={users}
          pagination={false}
          columns={[
            { title: '用户名', dataIndex: 'username' },
            { title: '昵称', dataIndex: 'nickname', render: (v: string) => v || '-' },
            {
              title: '角色',
              dataIndex: 'role',
              width: 100,
              render: (v: string) => (
                <Tag color={v === 'admin' ? 'gold' : 'default'}>{v}</Tag>
              ),
            },
            {
              title: '状态',
              dataIndex: 'status',
              width: 90,
              render: (v: string) => (
                <Tag color={v === 'enabled' ? 'green' : 'default'}>{v}</Tag>
              ),
            },
            { title: '创建时间', dataIndex: 'createdAt', width: 180 },
            {
              title: '',
              key: 'op',
              width: 200,
              render: (_, row) => (
                <Space size={4}>
                  <Button
                    size="small"
                    onClick={() => {
                      setEditTarget(row);
                      setENick(row.nickname);
                      setERole(row.role);
                    }}
                  >
                    编辑
                  </Button>
                  <Button size="small" onClick={() => setResetTarget(row)}>
                    重置密码
                  </Button>
                  <Popconfirm
                    title={`删除用户 ${row.username}？`}
                    onConfirm={() => void doDelete(row.id)}
                    disabled={row.id === me?.id}
                  >
                    <Button danger size="small" disabled={row.id === me?.id}>
                      删除
                    </Button>
                  </Popconfirm>
                </Space>
              ),
            },
          ]}
        />
      </Card>

      <Modal
        title="新建用户"
        open={createOpen}
        onCancel={() => setCreateOpen(false)}
        onOk={() => void doCreate()}
        okText="创建"
        destroyOnHidden
      >
        <Space direction="vertical" style={{ width: '100%' }} size={10}>
          <Input placeholder="用户名" value={cUser} onChange={(e) => setCUser(e.target.value)} />
          <Input.Password placeholder="密码" value={cPwd} onChange={(e) => setCPwd(e.target.value)} />
          <Input placeholder="昵称（可选）" value={cNick} onChange={(e) => setCNick(e.target.value)} />
          <Select
            style={{ width: '100%' }}
            value={cRole}
            onChange={setCRole}
            options={[
              { value: 'user', label: '普通用户' },
              { value: 'admin', label: '管理员' },
            ]}
          />
        </Space>
      </Modal>

      <Modal
        title={`编辑用户 ${editTarget?.username ?? ''}`}
        open={!!editTarget}
        onCancel={() => setEditTarget(null)}
        onOk={() => void doEdit()}
        destroyOnHidden
      >
        <Space direction="vertical" style={{ width: '100%' }} size={10}>
          <Input placeholder="昵称" value={eNick} onChange={(e) => setENick(e.target.value)} />
          <Select
            style={{ width: '100%' }}
            value={eRole}
            onChange={setERole}
            options={[
              { value: 'user', label: '普通用户' },
              { value: 'admin', label: '管理员' },
            ]}
          />
        </Space>
      </Modal>

      <Modal
        title={`重置 ${resetTarget?.username ?? ''} 的密码`}
        open={!!resetTarget}
        onCancel={() => setResetTarget(null)}
        onOk={() => void doReset()}
        okText="重置"
        destroyOnHidden
      >
        <Input.Password
          placeholder="新密码"
          value={rPwd}
          onChange={(e) => setRPwd(e.target.value)}
        />
      </Modal>
    </div>
  );
}
