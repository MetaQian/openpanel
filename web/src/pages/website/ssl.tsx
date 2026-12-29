import { useCallback, useEffect, useState } from 'react';
import {
  Button,
  Drawer,
  Input,
  Popconfirm,
  Radio,
  Space,
  Table,
  Tag,
  Typography,
  message,
} from 'antd';
import type { TableProps } from 'antd';
import { PlusOutlined, ReloadOutlined, UploadOutlined } from '@ant-design/icons';
import dayjs from 'dayjs';
import TaskModal from '../../components/TaskModal';
import { nginxApi } from '../../api/nginx';
import type { NginxCert } from '../../api/types';

export default function SslPage() {
  const [certs, setCerts] = useState<NginxCert[]>([]);
  const [loading, setLoading] = useState(false);
  // ACME 申请抽屉
  const [applyOpen, setApplyOpen] = useState(false);
  const [domainsText, setDomainsText] = useState('');
  const [email, setEmail] = useState('');
  const [challenge, setChallenge] = useState<'http' | 'dns'>('http');
  const [certName, setCertName] = useState('');
  const [applying, setApplying] = useState(false);
  // 手动上传抽屉
  const [uploadOpen, setUploadOpen] = useState(false);
  const [certForm, setCertForm] = useState({ name: '', cert: '', key: '' });
  const [certSaving, setCertSaving] = useState(false);
  // 异步任务进度
  const [taskId, setTaskId] = useState<string | null>(null);
  const [taskTitle, setTaskTitle] = useState('');

  const load = useCallback(async () => {
    setLoading(true);
    try {
      setCerts(await nginxApi.certs());
    } catch {
      // 已提示
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  const submitApply = async () => {
    const domains = domainsText
      .split('\n')
      .map((s) => s.trim())
      .filter(Boolean);
    if (!domains.length) {
      message.warning('请至少填写一个域名');
      return;
    }
    setApplying(true);
    try {
      const id = await nginxApi.acmeApply({
        domains,
        email: email.trim() || undefined,
        challenge,
        name: certName.trim() || undefined,
      });
      setTaskTitle('证书申请');
      setTaskId(id);
      setApplyOpen(false);
    } catch {
      // 已提示
    } finally {
      setApplying(false);
    }
  };

  const renew = async (c: NginxCert) => {
    try {
      const id = await nginxApi.renewCert(c.id);
      setTaskTitle(`证书 ${c.name} 续期`);
      setTaskId(id);
    } catch {
      // 已提示
    }
  };

  const removeCert = async (id: number) => {
    try {
      await nginxApi.deleteCert(id);
      message.success('证书已删除');
      void load();
    } catch {
      // 已提示
    }
  };

  const uploadCert = async () => {
    if (!certForm.name.trim() || !certForm.cert.trim() || !certForm.key.trim()) {
      message.warning('请填写名称、证书内容与私钥');
      return;
    }
    setCertSaving(true);
    try {
      await nginxApi.createCert({
        name: certForm.name.trim(),
        cert: certForm.cert,
        key: certForm.key,
      });
      message.success('证书已上传');
      setCertForm({ name: '', cert: '', key: '' });
      setUploadOpen(false);
      void load();
    } catch {
      // 已提示
    } finally {
      setCertSaving(false);
    }
  };

  const columns: TableProps<NginxCert>['columns'] = [
    {
      title: '名称',
      dataIndex: 'name',
      render: (_, c) => (
        <Space size={6}>
          <span>{c.name}</span>
          {c.source === 'acme' ? <Tag color="blue">Let's Encrypt</Tag> : <Tag>手动上传</Tag>}
        </Space>
      ),
    },
    {
      title: '域名',
      dataIndex: 'domains',
      render: (_, c) =>
        c.domains.length ? (
          <Space size={4} wrap>
            {c.domains.map((d) => (
              <Tag key={d}>{d}</Tag>
            ))}
          </Space>
        ) : (
          <Typography.Text type="secondary">-</Typography.Text>
        ),
    },
    {
      title: '签发机构',
      dataIndex: 'issuer',
      render: (v: string) => v || <Typography.Text type="secondary">-</Typography.Text>,
    },
    {
      title: '到期时间',
      dataIndex: 'notAfter',
      render: (_, c) => {
        if (!c.notAfter) return <Typography.Text type="secondary">-</Typography.Text>;
        const days = dayjs(c.notAfter).diff(dayjs(), 'day');
        const color = days <= 7 ? 'red' : days <= 30 ? 'orange' : 'green';
        return (
          <Space size={6}>
            <Tag color={color}>{c.notAfter.slice(0, 10)}</Tag>
            <Typography.Text type="secondary" style={{ fontSize: 12 }}>
              {days} 天
            </Typography.Text>
          </Space>
        );
      },
    },
    {
      title: '验证方式',
      dataIndex: 'challenge',
      render: (v: string) =>
        v ? (
          <Tag>{v === 'http' ? 'HTTP-01' : 'DNS-01'}</Tag>
        ) : (
          <Typography.Text type="secondary">-</Typography.Text>
        ),
    },
    {
      title: '操作',
      key: 'actions',
      render: (_, c) => (
        <Space size={4}>
          {c.source === 'acme' && (
            <Button type="link" size="small" onClick={() => void renew(c)}>
              续期
            </Button>
          )}
          <Popconfirm
            title="删除该证书？绑定它的网站将失去 HTTPS 配置。"
            onConfirm={() => void removeCert(c.id)}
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
      <Space style={{ marginBottom: 16 }}>
        <Button type="primary" icon={<PlusOutlined />} onClick={() => setApplyOpen(true)}>
          申请证书
        </Button>
        <Button icon={<UploadOutlined />} onClick={() => setUploadOpen(true)}>
          上传证书
        </Button>
        <Button icon={<ReloadOutlined />} onClick={() => void load()}>
          刷新
        </Button>
      </Space>
      <Table<NginxCert>
        rowKey="id"
        loading={loading}
        columns={columns}
        dataSource={certs}
        pagination={false}
        locale={{ emptyText: "暂无证书，点击「申请证书」通过 Let's Encrypt 自动签发" }}
      />

      <Drawer
        title="申请 Let's Encrypt 证书"
        open={applyOpen}
        onClose={() => setApplyOpen(false)}
        width={520}
        extra={
          <Button type="primary" loading={applying} onClick={() => void submitApply()}>
            提交申请
          </Button>
        }
      >
        <Space direction="vertical" size={16} style={{ width: '100%' }}>
          <div>
            <Typography.Text>域名（每行一个，最多 10 个）</Typography.Text>
            <Input.TextArea
              rows={4}
              style={{ marginTop: 6 }}
              placeholder={'example.com\nwww.example.com\n*.example.com'}
              value={domainsText}
              onChange={(e) => setDomainsText(e.target.value)}
            />
          </div>
          <div>
            <Typography.Text>验证方式</Typography.Text>
            <div style={{ marginTop: 6 }}>
              <Radio.Group value={challenge} onChange={(e) => setChallenge(e.target.value)}>
                <Radio value="http">HTTP-01</Radio>
                <Radio value="dns">DNS-01</Radio>
              </Radio.Group>
            </div>
            <Typography.Paragraph
              type="secondary"
              style={{ fontSize: 12, marginTop: 6, marginBottom: 0 }}
            >
              {challenge === 'http'
                ? '需要域名已解析到本机，且 80 端口可从公网访问（面板会自动放置验证文件或使用内置应答服务）。'
                : '提交后按任务提示在域名服务商处添加 TXT 记录，面板会自动等待生效；支持泛域名（*.example.com）。'}
            </Typography.Paragraph>
          </div>
          <div>
            <Typography.Text>联系邮箱（可选，用于证书到期通知）</Typography.Text>
            <Input
              style={{ marginTop: 6 }}
              placeholder="admin@example.com"
              value={email}
              onChange={(e) => setEmail(e.target.value)}
            />
          </div>
          <div>
            <Typography.Text>证书名称（可选，默认取主域名）</Typography.Text>
            <Input
              style={{ marginTop: 6 }}
              placeholder="留空自动生成"
              value={certName}
              onChange={(e) => setCertName(e.target.value)}
            />
          </div>
        </Space>
      </Drawer>

      <Drawer
        title="上传证书"
        open={uploadOpen}
        onClose={() => setUploadOpen(false)}
        width={520}
        extra={
          <Button type="primary" loading={certSaving} onClick={() => void uploadCert()}>
            上传
          </Button>
        }
      >
        <Space direction="vertical" size={12} style={{ width: '100%' }}>
          <Input
            placeholder="证书名称"
            value={certForm.name}
            onChange={(e) => setCertForm({ ...certForm, name: e.target.value })}
          />
          <Input.TextArea
            rows={6}
            placeholder="-----BEGIN CERTIFICATE----- ..."
            value={certForm.cert}
            onChange={(e) => setCertForm({ ...certForm, cert: e.target.value })}
            style={{ fontFamily: 'monospace', fontSize: 12 }}
          />
          <Input.TextArea
            rows={6}
            placeholder="-----BEGIN PRIVATE KEY----- ..."
            value={certForm.key}
            onChange={(e) => setCertForm({ ...certForm, key: e.target.value })}
            style={{ fontFamily: 'monospace', fontSize: 12 }}
          />
        </Space>
      </Drawer>

      <TaskModal
        taskId={taskId}
        title={taskTitle}
        onClose={() => setTaskId(null)}
        onDone={() => void load()}
      />
    </div>
  );
}
