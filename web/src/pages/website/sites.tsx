import { useCallback, useEffect, useState } from 'react';
import {
  Button,
  Input,
  Modal,
  Popconfirm,
  Radio,
  Space,
  Table,
  Tag,
  Typography,
  message,
} from 'antd';
import type { TableProps } from 'antd';
import { PlusOutlined, ReloadOutlined } from '@ant-design/icons';
import dayjs from 'dayjs';
import { nginxApi } from '../../api/nginx';
import type { NginxStatus, Website } from '../../api/types';
import InstallGuide from '../../components/InstallGuide';

export default function SitesPage() {
  const [status, setStatus] = useState<NginxStatus | null>(null);
  const [items, setItems] = useState<Website[]>([]);
  const [loading, setLoading] = useState(false);
  const [createOpen, setCreateOpen] = useState(false);
  const [form, setForm] = useState({
    name: '',
    domain: '',
    kind: 'static',
    root: '',
    proxyPass: '',
  });
  const [submitting, setSubmitting] = useState(false);

  const load = useCallback(async () => {
    setLoading(true);
    try {
      setStatus(await nginxApi.status());
      if ((await nginxApi.status()).installed) {
        setItems(await nginxApi.sites());
      }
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
    setSubmitting(true);
    try {
      await nginxApi.createSite({
        name: form.name.trim(),
        domain: form.domain.trim(),
        kind: form.kind,
        root: form.kind === 'static' ? form.root.trim() || undefined : undefined,
        proxyPass: form.kind === 'proxy' ? form.proxyPass.trim() : undefined,
      });
      message.success('网站已创建');
      setCreateOpen(false);
      void load();
    } catch {
      // 已提示
    } finally {
      setSubmitting(false);
    }
  };

  const remove = async (id: number) => {
    try {
      await nginxApi.deleteSite(id);
      message.success('网站已删除');
      void load();
    } catch {
      // 已提示
    }
  };

  const columns: TableProps<Website>['columns'] = [
    { title: '名称', dataIndex: 'name', width: 150, render: (v: string) => <strong>{v}</strong> },
    { title: '域名', dataIndex: 'domain', width: 200 },
    {
      title: '类型',
      dataIndex: 'kind',
      width: 100,
      render: (v: string) => (
        <Tag color={v === 'proxy' ? 'purple' : 'blue'}>{v === 'proxy' ? '反向代理' : '静态站'}</Tag>
      ),
    },
    {
      title: '根目录 / 上游',
      key: 'target',
      ellipsis: true,
      render: (_, row) => (
        <code style={{ fontSize: 12 }}>{row.kind === 'proxy' ? row.proxyPass : row.root}</code>
      ),
    },
    {
      title: '创建时间',
      dataIndex: 'createdAt',
      width: 170,
      render: (v: string) => dayjs(v).format('YYYY-MM-DD HH:mm:ss'),
    },
    {
      title: '操作',
      key: 'actions',
      width: 90,
      render: (_, row) => (
        <Popconfirm
          title={`删除网站 ${row.name}？配置文件将一并移除（站点文件保留）。`}
          onConfirm={() => void remove(row.id)}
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

  if (status && !status.installed) {
    return (
      <div>
        <div className="page-header">
          <Typography.Title level={4} style={{ margin: 0 }}>
            网站
          </Typography.Title>
        </div>
        <InstallGuide module="nginx" onDone={() => window.location.reload()} />
      </div>
    );
  }

  return (
    <div>
      <div className="page-header">
        <Typography.Title level={4} style={{ margin: 0 }}>
          网站
        </Typography.Title>
        <Space>
          {status?.version && (
            <Typography.Text type="secondary" style={{ fontSize: 12 }}>
              {status.version}
              {status.active ? ' · 运行中' : ' · 未运行'}
            </Typography.Text>
          )}
          <Button
            type="primary"
            icon={<PlusOutlined />}
            onClick={() => setCreateOpen(true)}
            disabled={!status?.installed}
          >
            新建网站
          </Button>
          <Button icon={<ReloadOutlined />} loading={loading} onClick={() => void load()}>
            刷新
          </Button>
        </Space>
      </div>
      <Table<Website>
        rowKey="id"
        size="middle"
        loading={loading}
        columns={columns}
        dataSource={items}
        pagination={false}
      />

      <Modal
        title="新建网站"
        open={createOpen}
        onOk={() => void create()}
        onCancel={() => setCreateOpen(false)}
        okText="创建"
        cancelText="取消"
        confirmLoading={submitting}
        destroyOnHidden
      >
        <Space direction="vertical" size={10} style={{ width: '100%' }}>
          <Input
            placeholder="站点名称（小写字母、数字、-）"
            value={form.name}
            onChange={(e) => setForm({ ...form, name: e.target.value })}
          />
          <Input
            placeholder="域名，如 example.com"
            value={form.domain}
            onChange={(e) => setForm({ ...form, domain: e.target.value })}
          />
          <Radio.Group
            value={form.kind}
            onChange={(e) => setForm({ ...form, kind: e.target.value })}
          >
            <Radio value="static">静态站</Radio>
            <Radio value="proxy">反向代理</Radio>
          </Radio.Group>
          {form.kind === 'static' ? (
            <Input
              placeholder="根目录（可选，默认面板数据目录 www/<名称>）"
              value={form.root}
              onChange={(e) => setForm({ ...form, root: e.target.value })}
            />
          ) : (
            <Input
              placeholder="上游地址，如 http://127.0.0.1:8090"
              value={form.proxyPass}
              onChange={(e) => setForm({ ...form, proxyPass: e.target.value })}
            />
          )}
          <Typography.Text type="secondary" style={{ fontSize: 12 }}>
            配置写入 /etc/nginx/conf.d/openpanel-&lt;名称&gt;.conf，创建前执行 nginx -t 校验，
            失败自动回滚；成功后自动 reload。
          </Typography.Text>
        </Space>
      </Modal>
    </div>
  );
}
