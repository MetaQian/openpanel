import { useCallback, useEffect, useState } from 'react';
import {
  Button,
  Collapse,
  Drawer,
  Input,
  Popconfirm,
  Radio,
  Select,
  Space,
  Switch,
  Table,
  Tabs,
  Tag,
  Tooltip,
  Typography,
  message,
} from 'antd';
import type { TableProps } from 'antd';
import { PlusOutlined, ReloadOutlined, SettingOutlined } from '@ant-design/icons';
import dayjs from 'dayjs';
import { nginxApi } from '../../api/nginx';
import type { NginxCert, NginxStatus, Website } from '../../api/types';
import InstallGuide from '../../components/InstallGuide';

const SPA_REWRITE = 'try_files $uri $uri/ /index.html;';

export default function SitesPage() {
  const [status, setStatus] = useState<NginxStatus | null>(null);
  const [items, setItems] = useState<Website[]>([]);
  const [loading, setLoading] = useState(false);

  // 创建弹窗
  const [createOpen, setCreateOpen] = useState(false);
  const [form, setForm] = useState({
    kind: 'static',
    mainDomain: '',
    otherDomains: '',
    codeName: '',
    proxyPass: '',
    listenIpv6: false,
    sslCertId: undefined as number | undefined,
    remarks: '',
  });
  const [codeTouched, setCodeTouched] = useState(false);
  const [submitting, setSubmitting] = useState(false);

  // 设置抽屉
  const [editSite, setEditSite] = useState<Website | null>(null);
  const [tab, setTab] = useState('basic');
  const [draft, setDraft] = useState({
    domain: '',
    remarks: '',
    root: '',
    proxyPass: '',
    forceHttps: false,
    sslCertId: null as number | null,
    rewrite: '',
    denyIps: '',
    listenIpv6: false,
  });
  const [saving, setSaving] = useState(false);

  // 证书
  const [certs, setCerts] = useState<NginxCert[]>([]);
  const [certForm, setCertForm] = useState({ name: '', cert: '', key: '' });
  const [certSaving, setCertSaving] = useState(false);

  // 日志 / 配置
  const [logsText, setLogsText] = useState<string | null>(null);
  const [confText, setConfText] = useState<string | null>(null);

  const load = useCallback(async () => {
    setLoading(true);
    try {
      const st = await nginxApi.status();
      setStatus(st);
      if (st.installed) {
        setItems(await nginxApi.sites());
        setCerts(await nginxApi.certs());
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

  const openEdit = (site: Website) => {
    setEditSite(site);
    setTab('basic');
    setDraft({
      domain: site.domain,
      remarks: site.remarks,
      root: site.root,
      proxyPass: site.proxyPass,
      forceHttps: site.forceHttps,
      sslCertId: site.sslCertId,
      rewrite: site.rewrite,
      denyIps: site.denyIps,
      listenIpv6: site.listenIpv6,
    });
    setLogsText(null);
    setConfText(null);
  };

  const saveDraft = async () => {
    if (!editSite) return;
    setSaving(true);
    try {
      const updated = await nginxApi.updateSite(editSite.id, {
        domain: draft.domain,
        remarks: draft.remarks,
        root: editSite.kind === 'static' ? draft.root : undefined,
        proxyPass: editSite.kind === 'proxy' ? draft.proxyPass : undefined,
        forceHttps: draft.forceHttps,
        sslCertId: draft.sslCertId,
        rewrite: draft.rewrite,
        denyIps: draft.denyIps,
        listenIpv6: draft.listenIpv6,
      });
      message.success('设置已保存');
      setEditSite(updated);
      void load();
    } catch {
      // 已提示
    } finally {
      setSaving(false);
    }
  };

  const create = async () => {
    const main = form.mainDomain.trim();
    const others = form.otherDomains.trim();
    const name = form.codeName.trim();
    if (!main || !name) {
      message.warning('请填写主域名与代号');
      return;
    }
    if (form.kind === 'proxy' && !form.proxyPass.trim()) {
      message.warning('请填写代理地址');
      return;
    }
    setSubmitting(true);
    try {
      const domain = [main, others].filter(Boolean).join(', ');
      await nginxApi.createSite({
        name,
        domain,
        kind: form.kind,
        proxyPass: form.kind === 'proxy' ? form.proxyPass.trim() : undefined,
        listenIpv6: form.listenIpv6,
        sslCertId: form.sslCertId,
        remarks: form.remarks.trim(),
      });
      message.success('网站已创建');
      setCreateOpen(false);
      setCodeTouched(false);
      setForm({
        kind: 'static',
        mainDomain: '',
        otherDomains: '',
        codeName: '',
        proxyPass: '',
        listenIpv6: false,
        sslCertId: undefined,
        remarks: '',
      });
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

  const toggleDefault = async (site: Website) => {
    try {
      await nginxApi.setDefault(site.id);
      message.success(`已将 ${site.name} 设为默认站点`);
      void load();
    } catch {
      // 已提示
    }
  };

  const uploadCert = async () => {
    setCertSaving(true);
    try {
      await nginxApi.createCert({
        name: certForm.name.trim(),
        cert: certForm.cert,
        key: certForm.key,
      });
      message.success('证书已上传');
      setCertForm({ name: '', cert: '', key: '' });
      setCerts(await nginxApi.certs());
    } catch {
      // 已提示
    } finally {
      setCertSaving(false);
    }
  };

  const removeCert = async (id: number) => {
    try {
      await nginxApi.deleteCert(id);
      message.success('证书已删除');
      setCerts(await nginxApi.certs());
      void load();
    } catch {
      // 已提示
    }
  };

  const loadLogs = async () => {
    if (!editSite) return;
    try {
      setLogsText(await nginxApi.logs(editSite.id));
    } catch {
      setLogsText('（无日志）');
    }
  };

  const loadConf = async () => {
    if (!editSite) return;
    try {
      setConfText(await nginxApi.getConf(editSite.id));
    } catch {
      setConfText('');
    }
  };

  const saveConf = async () => {
    if (!editSite || confText === null) return;
    setSaving(true);
    try {
      await nginxApi.putConf(editSite.id, confText);
      message.success('配置已保存并重载');
    } catch {
      // 已提示
    } finally {
      setSaving(false);
    }
  };

  const columns: TableProps<Website>['columns'] = [
    {
      title: '网站名称',
      dataIndex: 'name',
      width: 150,
      render: (v: string, row) => (
        <Space>
          <strong>{v}</strong>
          {row.defaultSite && <Tag color="gold">默认</Tag>}
        </Space>
      ),
    },
    { title: '主域名', dataIndex: 'domain', width: 220, ellipsis: true },
    {
      title: '类型',
      dataIndex: 'kind',
      width: 100,
      render: (v: string) => (
        <Tag color={v === 'proxy' ? 'purple' : 'blue'}>{v === 'proxy' ? '反向代理' : '静态站'}</Tag>
      ),
    },
    {
      title: 'SSL',
      dataIndex: 'sslCertName',
      width: 120,
      render: (v: string | null) => (v ? <Tag color="green">{v}</Tag> : <Typography.Text type="secondary">未启用</Typography.Text>),
    },
    { title: '备注', dataIndex: 'remarks', ellipsis: true, render: (v: string) => v || '-' },
    {
      title: '创建时间',
      dataIndex: 'createdAt',
      width: 170,
      render: (v: string) => dayjs(v).format('YYYY-MM-DD HH:mm'),
    },
    {
      title: '操作',
      key: 'actions',
      width: 150,
      render: (_, row) => (
        <Space size={0}>
          <Button
            type="link"
            size="small"
            icon={<SettingOutlined />}
            onClick={() => openEdit(row)}
          >
            设置
          </Button>
          <Popconfirm
            title={`删除网站 ${row.name}？`}
            onConfirm={() => void remove(row.id)}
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

  const tabItems = editSite
    ? [
        {
          key: 'basic',
          label: '基本',
          children: (
            <Space direction="vertical" size={12} style={{ width: '100%' }}>
              <div>
                <Typography.Text type="secondary">主域名（多个用逗号分隔）</Typography.Text>
                <Input.TextArea
                  rows={2}
                  value={draft.domain}
                  onChange={(e) => setDraft({ ...draft, domain: e.target.value })}
                  style={{ marginTop: 4 }}
                />
              </div>
              <div>
                <Typography.Text type="secondary">备注</Typography.Text>
                <Input
                  value={draft.remarks}
                  onChange={(e) => setDraft({ ...draft, remarks: e.target.value })}
                  style={{ marginTop: 4 }}
                />
              </div>
              <Space>
                <Typography.Text type="secondary">设为默认站点</Typography.Text>
                <Switch
                  checked={editSite.defaultSite}
                  onChange={() => void toggleDefault(editSite)}
                />
              </Space>
              <Space>
                <Typography.Text type="secondary">监听 IPv6</Typography.Text>
                <Switch
                  checked={draft.listenIpv6}
                  onChange={(v) => setDraft({ ...draft, listenIpv6: v })}
                />
              </Space>
            </Space>
          ),
        },
        {
          key: 'content',
          label: editSite.kind === 'proxy' ? '反向代理' : '静态目录',
          children:
            editSite.kind === 'proxy' ? (
              <div>
                <Typography.Text type="secondary">上游地址</Typography.Text>
                <Input
                  value={draft.proxyPass}
                  onChange={(e) => setDraft({ ...draft, proxyPass: e.target.value })}
                  style={{ marginTop: 4 }}
                  placeholder="http://127.0.0.1:8090"
                />
              </div>
            ) : (
              <div>
                <Typography.Text type="secondary">根目录</Typography.Text>
                <Input
                  value={draft.root}
                  onChange={(e) => setDraft({ ...draft, root: e.target.value })}
                  style={{ marginTop: 4 }}
                />
              </div>
            ),
        },
        {
          key: 'ssl',
          label: 'SSL',
          children: (
            <Space direction="vertical" size={12} style={{ width: '100%' }}>
              <Space wrap>
                <Typography.Text type="secondary">证书</Typography.Text>
                <Select
                  style={{ width: 240 }}
                  placeholder="不启用 HTTPS"
                  allowClear
                  value={draft.sslCertId ?? undefined}
                  onChange={(v) => setDraft({ ...draft, sslCertId: v ?? null })}
                  options={certs.map((c) => ({ value: c.id, label: c.name }))}
                />
                <Typography.Text type="secondary">强制 HTTPS</Typography.Text>
                <Switch
                  checked={draft.forceHttps}
                  onChange={(v) => setDraft({ ...draft, forceHttps: v })}
                />
              </Space>
              <Collapse
                size="small"
                items={[
                  {
                    key: 'upload',
                    label: '上传证书',
                    children: (
                      <Space direction="vertical" size={8} style={{ width: '100%' }}>
                        <Input
                          placeholder="证书名称"
                          value={certForm.name}
                          onChange={(e) => setCertForm({ ...certForm, name: e.target.value })}
                        />
                        <Input.TextArea
                          rows={4}
                          placeholder="-----BEGIN CERTIFICATE----- ..."
                          value={certForm.cert}
                          onChange={(e) => setCertForm({ ...certForm, cert: e.target.value })}
                          style={{ fontFamily: 'monospace', fontSize: 12 }}
                        />
                        <Input.TextArea
                          rows={4}
                          placeholder="-----BEGIN PRIVATE KEY----- ..."
                          value={certForm.key}
                          onChange={(e) => setCertForm({ ...certForm, key: e.target.value })}
                          style={{ fontFamily: 'monospace', fontSize: 12 }}
                        />
                        <Button
                          type="primary"
                          loading={certSaving}
                          onClick={() => void uploadCert()}
                        >
                          上传
                        </Button>
                      </Space>
                    ),
                  },
                  {
                    key: 'list',
                    label: `已上传证书（${certs.length}）`,
                    children: (
                      <Space direction="vertical" style={{ width: '100%' }}>
                        {certs.map((c) => (
                          <Space key={c.id} style={{ width: '100%', justifyContent: 'space-between' }}>
                            <span>
                              {c.name}
                              <Typography.Text type="secondary" style={{ marginLeft: 8, fontSize: 12 }}>
                                {dayjs(c.createdAt).format('YYYY-MM-DD')}
                              </Typography.Text>
                            </span>
                            <Popconfirm
                              title="删除该证书？"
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
                        ))}
                        {!certs.length && (
                          <Typography.Text type="secondary">暂无证书</Typography.Text>
                        )}
                      </Space>
                    ),
                  },
                ]}
              />
            </Space>
          ),
        },
        {
          key: 'rewrite',
          label: '伪静态',
          children: (
            <Space direction="vertical" size={8} style={{ width: '100%' }}>
              <Space>
                <Button size="small" onClick={() => setDraft({ ...draft, rewrite: SPA_REWRITE })}>
                  单页应用模板
                </Button>
                <Button size="small" onClick={() => setDraft({ ...draft, rewrite: '' })}>
                  清空
                </Button>
              </Space>
              <Input.TextArea
                rows={6}
                value={draft.rewrite}
                onChange={(e) => setDraft({ ...draft, rewrite: e.target.value })}
                placeholder={'location 内自定义 nginx 指令，如：\ntry_files $uri $uri/ /index.html;'}
                style={{ fontFamily: 'monospace', fontSize: 12 }}
              />
            </Space>
          ),
        },
        {
          key: 'deny',
          label: '访问限制',
          children: (
            <Space direction="vertical" size={8} style={{ width: '100%' }}>
              <Typography.Text type="secondary">IP 黑名单（每行一个，支持 # 注释）</Typography.Text>
              <Input.TextArea
                rows={6}
                value={draft.denyIps}
                onChange={(e) => setDraft({ ...draft, denyIps: e.target.value })}
                placeholder={'1.2.3.4\n# 192.168.1.0/24'}
                style={{ fontFamily: 'monospace', fontSize: 12 }}
              />
            </Space>
          ),
        },
        {
          key: 'logs',
          label: '日志',
          children: (
            <Space direction="vertical" size={8} style={{ width: '100%' }}>
              <Button onClick={() => void loadLogs()}>加载最近 200 行</Button>
              <pre
                style={{
                  maxHeight: 420,
                  overflow: 'auto',
                  background: '#fafafa',
                  padding: 12,
                  fontSize: 12,
                  margin: 0,
                }}
              >
                {logsText ?? '点击按钮加载访问日志'}
              </pre>
            </Space>
          ),
        },
        {
          key: 'conf',
          label: '配置文件',
          children: (
            <Space direction="vertical" size={8} style={{ width: '100%' }}>
              <Space>
                <Button onClick={() => void loadConf()}>读取配置</Button>
                <Button type="primary" loading={saving} onClick={() => void saveConf()}>
                  保存并重载
                </Button>
              </Space>
              <Input.TextArea
                rows={16}
                value={confText ?? ''}
                onChange={(e) => setConfText(e.target.value)}
                placeholder="点击「读取配置」加载当前 server 块"
                style={{ fontFamily: 'monospace', fontSize: 12 }}
              />
            </Space>
          ),
        },
      ]
    : [];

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

      <Drawer
        title="新建网站"
        width={720}
        open={createOpen}
        onClose={() => setCreateOpen(false)}
        destroyOnHidden
        footer={
          <Space style={{ float: 'right' }}>
            <Button onClick={() => setCreateOpen(false)}>取消</Button>
            <Button type="primary" loading={submitting} onClick={() => void create()}>
              创建
            </Button>
          </Space>
        }
      >
        <Space direction="vertical" size={16} style={{ width: '100%' }}>
          <div>
            <Typography.Text type="secondary">网站类型</Typography.Text>
            <div style={{ marginTop: 4 }}>
              <Radio.Group
                value={form.kind}
                onChange={(e) => setForm({ ...form, kind: e.target.value })}
              >
                <Radio value="static">静态站</Radio>
                <Radio value="proxy">反向代理</Radio>
                <Tooltip title="运行环境模块开发中">
                  <Radio disabled value="runtime">运行环境</Radio>
                </Tooltip>
                <Tooltip title="应用商店一键部署开发中">
                  <Radio disabled value="app">一键部署</Radio>
                </Tooltip>
                <Tooltip title="子网站开发中">
                  <Radio disabled value="sub">子网站</Radio>
                </Tooltip>
                <Tooltip title="TCP/UDP 代理开发中">
                  <Radio disabled value="tcp">TCP/UDP 代理</Radio>
                </Tooltip>
              </Radio.Group>
            </div>
          </div>
          <div>
            <Typography.Text type="secondary">主域名</Typography.Text>
            <Input
              placeholder="如 example.com"
              value={form.mainDomain}
              onChange={(e) => {
                const mainDomain = e.target.value;
                setForm({
                  ...form,
                  mainDomain,
                  // 代号默认取域名首段，用户改过则不再覆盖
                  codeName: codeTouched
                    ? form.codeName
                    : mainDomain.split(/[\s,.]+/)[0] || '',
                });
              }}
              style={{ marginTop: 4 }}
            />
          </div>
          <div>
            <Typography.Text type="secondary">其他域名（可选）</Typography.Text>
            <Input
              placeholder="多个用逗号分隔"
              value={form.otherDomains}
              onChange={(e) => setForm({ ...form, otherDomains: e.target.value })}
              style={{ marginTop: 4 }}
            />
          </div>
          <div>
            <Typography.Text type="secondary">代号（网站目录名，小写字母、数字、-）</Typography.Text>
            <Input
              value={form.codeName}
              onChange={(e) => {
                setCodeTouched(true);
                setForm({ ...form, codeName: e.target.value });
              }}
              style={{ marginTop: 4 }}
            />
          </div>
          {form.kind === 'proxy' && (
            <div>
              <Typography.Text type="secondary">代理地址</Typography.Text>
              <Input
                placeholder="http://127.0.0.1:8090"
                value={form.proxyPass}
                onChange={(e) => setForm({ ...form, proxyPass: e.target.value })}
                style={{ marginTop: 4 }}
              />
            </div>
          )}
          <Space>
            <Typography.Text type="secondary">监听 IPv6</Typography.Text>
            <Switch
              checked={form.listenIpv6}
              onChange={(v) => setForm({ ...form, listenIpv6: v })}
            />
            <Typography.Text type="secondary">启用 HTTPS</Typography.Text>
            <Select
              style={{ width: 200 }}
              placeholder="选择证书（可选）"
              allowClear
              value={form.sslCertId}
              onChange={(v) => setForm({ ...form, sslCertId: v })}
              options={certs.map((c) => ({ value: c.id, label: c.name }))}
            />
          </Space>
          <div>
            <Typography.Text type="secondary">备注（可选）</Typography.Text>
            <Input
              value={form.remarks}
              onChange={(e) => setForm({ ...form, remarks: e.target.value })}
              style={{ marginTop: 4 }}
            />
          </div>
        </Space>
      </Drawer>

      <Drawer
        title={`网站设置：${editSite?.name ?? ''}`}
        width={720}
        open={editSite !== null}
        onClose={() => setEditSite(null)}
        footer={
          <Space style={{ float: 'right' }}>
            <Button onClick={() => setEditSite(null)}>关闭</Button>
            <Button type="primary" loading={saving} onClick={() => void saveDraft()}>
              保存设置
            </Button>
          </Space>
        }
      >
        <Tabs items={tabItems} activeKey={tab} onChange={setTab} />
      </Drawer>
    </div>
  );
}
