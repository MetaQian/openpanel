import { useCallback, useEffect, useState } from 'react';
import { Button, Card, Popconfirm, Space, Table, Tag, Typography, message } from 'antd';
import type { TableProps } from 'antd';
import { ReloadOutlined } from '@ant-design/icons';
import { sshApi } from '../../api/ssh';
import type { SshLogin, SshSession, SshStatus } from '../../api/types';

export default function SshPage() {
  const [status, setStatus] = useState<SshStatus | null>(null);
  const [sessions, setSessions] = useState<SshSession[]>([]);
  const [logins, setLogins] = useState<SshLogin[]>([]);
  const [loading, setLoading] = useState(false);

  const load = useCallback(async () => {
    setLoading(true);
    try {
      const [s, se, lo] = await Promise.all([
        sshApi.status(),
        sshApi.sessions(),
        sshApi.logins(),
      ]);
      setStatus(s);
      setSessions(se);
      setLogins(lo);
    } catch {
      // 已提示
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  const restart = async () => {
    try {
      await sshApi.restart();
      message.success('SSH 服务已重启（现有会话不受影响）');
      void load();
    } catch {
      // 已提示
    }
  };

  const sessionColumns: TableProps<SshSession>['columns'] = [
    { title: '用户', dataIndex: 'user', width: 120 },
    { title: '终端', dataIndex: 'tty', width: 100 },
    { title: '来源', dataIndex: 'from', width: 150 },
    { title: '登录时间', dataIndex: 'time' },
  ];

  const loginColumns: TableProps<SshLogin>['columns'] = [
    { title: '用户', dataIndex: 'user', width: 120 },
    { title: '来源', dataIndex: 'from', width: 150 },
    { title: '时间', dataIndex: 'time' },
  ];

  return (
    <div>
      <div className="page-header">
        <Typography.Title level={4} style={{ margin: 0 }}>
          SSH 管理
        </Typography.Title>
        <Button icon={<ReloadOutlined />} loading={loading} onClick={() => void load()}>
          刷新
        </Button>
      </div>
      <Space direction="vertical" size={16} style={{ width: '100%' }}>
        <Card size="small">
          <Space size="middle" wrap>
            <Typography.Text>
              服务状态：
              <Tag color={status?.active ? 'green' : 'default'}>
                {status?.active ? '运行中' : '未运行'}
              </Tag>
            </Typography.Text>
            {status?.unit && <Typography.Text>单元：{status.unit}</Typography.Text>}
            {status?.port && <Typography.Text>端口：{status.port}</Typography.Text>}
            {status?.version && (
              <Typography.Text type="secondary" style={{ fontSize: 12 }}>
                {status.version}
              </Typography.Text>
            )}
            <Popconfirm
              title="重启 SSH 服务？"
              description="重启不会断开已建立的会话，但重启期间的连接会失败。"
              onConfirm={() => void restart()}
              okText="重启"
              cancelText="取消"
            >
              <Button size="small" loading={loading}>
                重启服务
              </Button>
            </Popconfirm>
          </Space>
        </Card>
        <Card title="当前会话" size="small">
          <Table<SshSession>
            rowKey={(r) => `${r.user}-${r.tty}-${r.time}`}
            size="middle"
            columns={sessionColumns}
            dataSource={sessions}
            pagination={false}
          />
        </Card>
        <Card title="最近登录" size="small">
          <Table<SshLogin>
            rowKey={(r) => `${r.user}-${r.from}-${r.time}`}
            size="middle"
            columns={loginColumns}
            dataSource={logins}
            pagination={false}
          />
        </Card>
      </Space>
    </div>
  );
}
