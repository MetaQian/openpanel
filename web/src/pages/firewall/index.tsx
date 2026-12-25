import { useCallback, useEffect, useState } from 'react';
import {
  Alert,
  Button,
  Card,
  Input,
  InputNumber,
  Popconfirm,
  Select,
  Space,
  Switch,
  Table,
  Tag,
  Typography,
  message,
} from 'antd';
import type { TableProps } from 'antd';
import { PlusOutlined, ReloadOutlined } from '@ant-design/icons';
import { firewallApi } from '../../api/firewall';
import type { FirewallRule } from '../../api/types';
import InstallGuide from '../../components/InstallGuide';

export default function FirewallPage() {
  const [manager, setManager] = useState('');
  const [active, setActive] = useState(false);
  const [rules, setRules] = useState<FirewallRule[]>([]);
  const [loading, setLoading] = useState(false);
  const [loaded, setLoaded] = useState(false);
  const [port, setPort] = useState<number | null>(null);
  const [proto, setProto] = useState('tcp');
  const [comment, setComment] = useState('');
  const [submitting, setSubmitting] = useState(false);

  const load = useCallback(async () => {
    setLoading(true);
    try {
      const res = await firewallApi.status();
      setManager(res.manager);
      setActive(res.active);
      setRules(res.rules);
      setLoaded(true);
    } catch {
      // 已提示
      setLoaded(true);
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  const handleAdd = async () => {
    if (!port) {
      message.warning('请输入端口');
      return;
    }
    setSubmitting(true);
    try {
      await firewallApi.addRule({ port, proto, comment: comment || undefined });
      message.success('规则已添加');
      setPort(null);
      setComment('');
      void load();
    } catch {
      // 已提示
    } finally {
      setSubmitting(false);
    }
  };

  const handleDelete = async (rule: FirewallRule) => {
    try {
      await firewallApi.deleteRule(
        rule.index !== null
          ? { index: rule.index }
          : { port: Number(rule.port), proto: rule.proto || 'tcp' },
      );
      message.success('规则已删除');
      void load();
    } catch {
      // 已提示
    }
  };

  const handleToggle = async (checked: boolean) => {
    try {
      await firewallApi.setActive(checked);
      message.success(checked ? '防火墙已开启' : '防火墙已关闭');
      void load();
    } catch {
      // 已提示
    }
  };

  const columns: TableProps<FirewallRule>['columns'] = [
    { title: '编号', dataIndex: 'index', width: 70, render: (v: number | null) => v ?? '-' },
    {
      title: '端口/协议',
      key: 'spec',
      width: 130,
      render: (_, row) => `${row.port}/${row.proto || '-'}`,
    },
    {
      title: '动作',
      dataIndex: 'action',
      width: 90,
      render: (v: string) => (
        <Tag color={v === 'ALLOW' ? 'green' : v === 'DENY' ? 'red' : 'default'}>{v}</Tag>
      ),
    },
    { title: '来源', dataIndex: 'source', width: 160, render: (v: string) => v || '-' },
    { title: '备注', dataIndex: 'comment', render: (v: string) => v || '-' },
    {
      title: '操作',
      key: 'actions',
      width: 90,
      render: (_, row) => (
        <Popconfirm
          title={`删除规则 ${row.port}/${row.proto}？`}
          onConfirm={() => void handleDelete(row)}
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
          防火墙
        </Typography.Title>
        <Button icon={<ReloadOutlined />} loading={loading} onClick={() => void load()}>
          刷新
        </Button>
      </div>

      <Space direction="vertical" size={16} style={{ width: '100%' }}>
        {!manager && !loaded ? (
          <Alert type="info" showIcon message="正在检测防火墙..." />
        ) : !manager ? (
          <InstallGuide module="firewall" onDone={() => void load()} />
        ) : (
          <Card size="small">
            <Space size="middle" wrap>
              <Typography.Text>
                管理器：<Tag color="blue">{manager}</Tag>
              </Typography.Text>
              <Space size={8}>
                <Typography.Text>状态</Typography.Text>
                <Popconfirm
                  title={active ? '确定关闭防火墙？' : '确定开启防火墙？'}
                  description={
                    active
                      ? '关闭后所有端口将不再受防火墙约束。'
                      : '开启前会自动放行 22/tcp（SSH），避免失联。'
                  }
                  onConfirm={() => void handleToggle(!active)}
                  okText="确定"
                  cancelText="取消"
                >
                  <Switch checked={active} loading={loading} />
                </Popconfirm>
                <Tag color={active ? 'green' : 'default'}>{active ? '已开启' : '未开启'}</Tag>
              </Space>
            </Space>
          </Card>
        )}

        <Card
          title="入站规则"
          size="small"
          extra={
            manager ? (
              <Space wrap>
                <InputNumber
                  placeholder="端口"
                  min={1}
                  max={65535}
                  style={{ width: 110 }}
                  value={port}
                  onChange={(v) => setPort(v)}
                />
                <Select
                  style={{ width: 90 }}
                  value={proto}
                  onChange={setProto}
                  options={[
                    { value: 'tcp', label: 'tcp' },
                    { value: 'udp', label: 'udp' },
                  ]}
                />
                <Input
                  placeholder="备注（可选）"
                  style={{ width: 160 }}
                  value={comment}
                  onChange={(e) => setComment(e.target.value)}
                  onPressEnter={() => void handleAdd()}
                />
                <Button
                  type="primary"
                  icon={<PlusOutlined />}
                  loading={submitting}
                  onClick={() => void handleAdd()}
                >
                  添加放行
                </Button>
              </Space>
            ) : null
          }
        >
          <Table<FirewallRule>
            rowKey={(row) => `${row.index ?? 'x'}-${row.port}-${row.proto}-${row.action}`}
            size="middle"
            loading={loading}
            columns={columns}
            dataSource={rules}
            pagination={false}
          />
        </Card>
      </Space>
    </div>
  );
}
