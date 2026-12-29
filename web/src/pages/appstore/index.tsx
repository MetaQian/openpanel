import { useCallback, useEffect, useMemo, useState } from 'react';
import {
  Button,
  Card,
  Checkbox,
  Col,
  Drawer,
  Empty,
  Input,
  InputNumber,
  Popover,
  Popconfirm,
  Row,
  Select,
  Space,
  Switch,
  Tabs,
  Tag,
  Typography,
  message,
} from 'antd';
import { LinkOutlined, ReloadOutlined, SearchOutlined } from '@ant-design/icons';
import dayjs from 'dayjs';
import { appstoreApi } from '../../api/appstore';
import { dashboardApi } from '../../api/dashboard';
import type { AppInstall, AppMeta } from '../../api/types';

function CatalogTab({ onInstalled }: { onInstalled: () => void }) {
  const [apps, setApps] = useState<AppMeta[]>([]);
  const [loading, setLoading] = useState(false);
  const [installTarget, setInstallTarget] = useState<AppMeta | null>(null);
  const [instanceName, setInstanceName] = useState('');
  const [params, setParams] = useState<Record<string, string>>({});
  const [externalAccess, setExternalAccess] = useState(false);
  const [submitting, setSubmitting] = useState(false);
  const [editCompose, setEditCompose] = useState(false);
  const [composeText, setComposeText] = useState('');
  const [hostPortWarn, setHostPortWarn] = useState<string | null>(null);
  const [cpuLimit, setCpuLimit] = useState(0);
  const [memLimitMb, setMemLimitMb] = useState(0);
  const [pullImage, setPullImage] = useState(true);
  const [hostCores, setHostCores] = useState(0);
  const [hostMemMb, setHostMemMb] = useState(0);
  const [category, setCategory] = useState('全部');
  const [keyword, setKeyword] = useState('');
  // 与线上仓库同步后持久化的分类列表（服务端已含默认兜底）
  const [remoteCategories, setRemoteCategories] = useState<string[]>([]);

  const categories = useMemo(() => {
    const list = [...remoteCategories];
    // 应用引用了列表之外的分类时补到末尾，保证不丢应用
    for (const a of apps) {
      const c = a.category || '其他';
      if (c && !list.includes(c)) list.push(c);
    }
    return list;
  }, [apps, remoteCategories]);
  const tabItems = useMemo(
    () => [
      { key: '全部', label: `全部 (${apps.length})` },
      ...categories.map((c) => ({
        key: c,
        label: `${c} (${apps.filter((a) => (a.category || '其他') === c).length})`,
      })),
    ],
    [apps, categories],
  );
  const shown = useMemo(
    () =>
      apps.filter((a) => {
        if (category !== '全部' && (a.category || '其他') !== category) return false;
        const kw = keyword.trim().toLowerCase();
        if (kw && !`${a.name} ${a.description ?? ''}`.toLowerCase().includes(kw)) {
          return false;
        }
        return true;
      }),
    [apps, category, keyword],
  );
  useEffect(() => {
    dashboardApi
      .overview()
      .then((o) => {
        setHostCores(o.cpu.cores);
        setHostMemMb(Math.floor(o.memory.total / 1024 / 1024));
      })
      .catch(() => undefined);
  }, []);

  const load = useCallback(async () => {
    setLoading(true);
    try {
      // 每次打开商店先与线上仓库同步一次（失败不阻塞，读本地缓存）
      await appstoreApi.sync().catch(() => undefined);
      const [nextApps, nextCategories] = await Promise.all([
        appstoreApi.catalog(),
        appstoreApi.categories().catch(() => [] as string[]),
      ]);
      setApps(nextApps);
      setRemoteCategories(nextCategories);
    } catch {
      // 已提示
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  const openInstall = (app: AppMeta) => {
    setInstallTarget(app);
    setInstanceName(app.key);
    setExternalAccess(false);
    setEditCompose(false);
    setComposeText('');
    setHostPortWarn(null);
    setCpuLimit(0);
    setMemLimitMb(0);
    setPullImage(true);
    const initial: Record<string, string> = {};
    app.params.forEach((p) => {
      initial[p.key] = p.default ?? '';
    });
    setParams(initial);
  };

  // HOST_PORT 防抖预检：提前提示端口占用，避免安装时才报错
  useEffect(() => {
    const raw = (params['HOST_PORT'] ?? '').trim();
    const port = Number(raw);
    if (!raw || !Number.isInteger(port) || port <= 0 || port > 65535) {
      setHostPortWarn(null);
      return;
    }
    const t = setTimeout(() => {
      appstoreApi
        .portCheck(port, externalAccess)
        .then((r) => {
          setHostPortWarn(
            r.free
              ? null
              : `端口 ${port} 已被占用${r.process ? `（${r.process}）` : ''}，请更换`,
          );
        })
        .catch(() => setHostPortWarn(null));
    }, 400);
    return () => clearTimeout(t);
  }, [params, externalAccess]);

  const toggleEditCompose = async (v: boolean) => {
    setEditCompose(v);
    if (v && !composeText && installTarget) {
      try {
        setComposeText(await appstoreApi.template(installTarget.key));
      } catch {
        // 已提示
      }
    }
  };

  const submit = async () => {
    if (!installTarget) return;
    setSubmitting(true);
    try {
      await appstoreApi.install({
        key: installTarget.key,
        name: instanceName.trim(),
        params,
        externalAccess,
        composeOverride: editCompose ? composeText : undefined,
        cpuLimit,
        memLimitMb,
        pullImage,
      });
      message.success('安装任务已提交，可在「容器 → 编排」查看进度');
      setInstallTarget(null);
      onInstalled();
    } catch {
      // 已提示
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <div>
      <Tabs
        activeKey={category}
        onChange={setCategory}
        tabBarExtraContent={
          <Space>
            <Input
              allowClear
              prefix={<SearchOutlined />}
              placeholder="搜索名称或描述"
              style={{ width: 220 }}
              value={keyword}
              onChange={(e) => setKeyword(e.target.value)}
            />
            <Button icon={<ReloadOutlined />} loading={loading} onClick={() => void load()}>
              刷新
            </Button>
          </Space>
        }
        items={tabItems}
      />
      <Row gutter={[16, 16]}>
        {shown.map((app) => (
          <Col xs={24} sm={12} xl={8} key={app.key}>
            <Card
              size="small"
              style={{ height: '100%' }}
              title={app.name}
              extra={
                <Button type="primary" size="small" onClick={() => openInstall(app)}>
                  安装
                </Button>
              }
            >
              <Typography.Text type="secondary">{app.description}</Typography.Text>
            </Card>
          </Col>
        ))}
      </Row>
      {!shown.length && !loading && (
        <Empty
          description={
            keyword.trim() || category !== '全部' ? '未找到匹配的应用' : '暂无应用'
          }
        />
      )}

      <Drawer
        title={`安装 ${installTarget?.name ?? ''}`}
        width={640}
        open={installTarget !== null}
        onClose={() => setInstallTarget(null)}
        destroyOnHidden
        footer={
          <Space style={{ float: 'right' }}>
            <Button onClick={() => setInstallTarget(null)}>取消</Button>
            <Button type="primary" loading={submitting} onClick={() => void submit()}>
              安装
            </Button>
          </Space>
        }
      >
        <Space direction="vertical" size={12} style={{ width: '100%' }}>
          <div>
            <Typography.Text type="secondary">实例名称</Typography.Text>
            <Input
              value={instanceName}
              onChange={(e) => setInstanceName(e.target.value)}
              style={{ marginTop: 4 }}
              placeholder="小写字母、数字、-"
            />
          </div>
          {installTarget?.params.map((p) => (
            <div key={p.key}>
              <Typography.Text type="secondary">
                {p.label}
                {p.required ? ' *' : ''}
              </Typography.Text>
              {p.readonly ? (
                <Input value={params[p.key] ?? p.default ?? ''} disabled style={{ marginTop: 4 }} />
              ) : p.kind === 'select' ? (
                <Select
                  style={{ width: '100%', marginTop: 4 }}
                  value={params[p.key] || undefined}
                  options={(p.options ?? []).map((o) => ({ value: o, label: o }))}
                  onChange={(v) => setParams({ ...params, [p.key]: v })}
                />
              ) : p.kind === 'password' ? (
                <Input.Password
                  value={params[p.key] ?? ''}
                  onChange={(e) => setParams({ ...params, [p.key]: e.target.value })}
                  placeholder={p.default ?? ''}
                  style={{ marginTop: 4 }}
                />
              ) : (
                <Input
                  value={params[p.key] ?? ''}
                  onChange={(e) => setParams({ ...params, [p.key]: e.target.value })}
                  placeholder={p.default ?? ''}
                  style={{ marginTop: 4 }}
                />
              )}
              {p.hint && (
                <Typography.Text
                  type="secondary"
                  style={{ fontSize: 12, display: 'block', marginTop: 2 }}
                >
                  {p.hint}
                </Typography.Text>
              )}
              {p.key === 'HOST_PORT' && hostPortWarn && (
                <Typography.Text
                  type="warning"
                  style={{ fontSize: 12, display: 'block', marginTop: 2 }}
                >
                  {hostPortWarn}
                </Typography.Text>
              )}
            </div>
          ))}
          <div>
            <Space>
              <Switch checked={externalAccess} onChange={setExternalAccess} />
              <Typography.Text>端口外部访问</Typography.Text>
            </Space>
            <Typography.Text
              type="secondary"
              style={{ fontSize: 12, display: 'block', marginTop: 2 }}
            >
              允许外部访问将绑定 0.0.0.0 并放行防火墙端口；关闭时仅绑定 127.0.0.1。
            </Typography.Text>
          </div>
          <div>
            <Typography.Text type="secondary">CPU 限制（核心数）</Typography.Text>
            <InputNumber
              min={0}
              max={hostCores || undefined}
              value={cpuLimit}
              onChange={(v) => setCpuLimit(v ?? 0)}
              style={{ width: 160, marginTop: 4 }}
            />
            <Typography.Text
              type="secondary"
              style={{ fontSize: 12, display: 'block', marginTop: 2 }}
            >
              限制为 0 则关闭限制，最大可用 {hostCores} 核
            </Typography.Text>
          </div>
          <div>
            <Typography.Text type="secondary">内存限制（MB）</Typography.Text>
            <InputNumber
              min={0}
              max={hostMemMb || undefined}
              value={memLimitMb}
              onChange={(v) => setMemLimitMb(v ?? 0)}
              style={{ width: 160, marginTop: 4 }}
            />
            <Typography.Text
              type="secondary"
              style={{ fontSize: 12, display: 'block', marginTop: 2 }}
            >
              限制为 0 则关闭限制，最大可用 {hostMemMb} MB
            </Typography.Text>
          </div>
          <div>
            <Space>
              <Checkbox
                checked={pullImage}
                onChange={(e) => setPullImage(e.target.checked)}
              />
              <Typography.Text>拉取镜像</Typography.Text>
            </Space>
            <Typography.Text
              type="secondary"
              style={{ fontSize: 12, display: 'block', marginTop: 2 }}
            >
              在应用启动之前执行 docker pull 来拉取镜像
            </Typography.Text>
          </div>
          <div>
            <Space>
              <Switch checked={editCompose} onChange={(v) => void toggleEditCompose(v)} />
              <Typography.Text>编辑 compose</Typography.Text>
            </Space>
            <Typography.Text
              type="secondary"
              style={{ fontSize: 12, display: 'block', marginTop: 2 }}
            >
              默认使用应用模板；打开后可针对本实例调整编排，占位符仍须与上方参数对应。
            </Typography.Text>
            {editCompose && (
              <Input.TextArea
                value={composeText}
                onChange={(e) => setComposeText(e.target.value)}
                autoSize={{ minRows: 10, maxRows: 18 }}
                spellCheck={false}
                style={{
                  marginTop: 8,
                  fontFamily: 'ui-monospace, SFMono-Regular, Menlo, monospace',
                  fontSize: 12,
                }}
              />
            )}
          </div>
        </Space>
      </Drawer>
    </div>
  );
}

function InstalledTab() {
  const [items, setItems] = useState<AppInstall[]>([]);
  const [loading, setLoading] = useState(false);

  const load = useCallback(async () => {
    setLoading(true);
    try {
      setItems(await appstoreApi.installed());
    } catch {
      // 已提示
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  const uninstall = async (id: number) => {
    try {
      await appstoreApi.uninstall(id);
      message.success('已卸载');
      void load();
    } catch {
      // 已提示
    }
  };

  return (
    <div>
      <Space style={{ marginBottom: 12 }}>
        <Button icon={<ReloadOutlined />} loading={loading} onClick={() => void load()}>
          刷新
        </Button>
      </Space>
      <Row gutter={[16, 16]}>
        {items.map((row) => (
          <Col xs={24} sm={12} xl={8} key={row.id}>
            <Card
              size="small"
              style={{ height: '100%', display: 'flex', flexDirection: 'column' }}
              styles={{ body: { flex: 1, display: 'flex', flexDirection: 'column' } }}
              title={
                <Space>
                  <span>{row.name}</span>
                  <Tag color="blue">{row.appKey}</Tag>
                </Space>
              }
              extra={
                <Space size={4}>
                  {row.hostPort && row.externalAccess ? (
                    <Popover
                      trigger="hover"
                      placement="bottomRight"
                      content={
                        <Space direction="vertical" size={4}>
                          <Typography.Link
                            href={`http://${window.location.hostname}:${row.hostPort}`}
                            target="_blank"
                          >
                            http://{window.location.hostname}:{row.hostPort} ↗
                          </Typography.Link>
                        </Space>
                      }
                    >
                      <Button size="small" icon={<LinkOutlined />}>
                        访问
                      </Button>
                    </Popover>
                  ) : null}
                  <Popconfirm
                    title={`卸载 ${row.name}？将停止并删除其编排与容器。`}
                    onConfirm={() => void uninstall(row.id)}
                    okText="卸载"
                    okButtonProps={{ danger: true }}
                    cancelText="取消"
                  >
                    <Button danger size="small">
                      卸载
                    </Button>
                  </Popconfirm>
                </Space>
              }
            >
              <div style={{ flex: 1, display: 'flex', flexDirection: 'column' }}>
                <div
                  style={{
                    display: 'flex',
                    gap: 6,
                    flexWrap: 'wrap',
                    marginBottom: 6,
                    minHeight: 24,
                  }}
                >
                  {row.version && (
                    <Tag style={{ marginInlineEnd: 0 }}>版本 {row.version}</Tag>
                  )}
                  {row.hostPort ? (
                    <Tag
                      color={row.externalAccess ? 'green' : 'default'}
                      style={{ marginInlineEnd: 0 }}
                    >
                      端口 {row.hostPort}
                      {row.externalAccess ? '' : '（仅本机）'}
                    </Tag>
                  ) : null}
                </div>
                <div style={{ marginTop: 'auto' }}>
                  <Typography.Text type="secondary" style={{ fontSize: 12 }}>
                    安装于 {dayjs(row.createdAt).format('YYYY-MM-DD HH:mm:ss')}
                  </Typography.Text>
                </div>
              </div>
            </Card>
          </Col>
        ))}
        {!items.length && !loading && <Empty description="暂无已安装应用" />}
      </Row>
    </div>
  );
}

export default function AppStorePage() {
  const [tab, setTab] = useState('catalog');
  return (
    <div>
      <div className="page-header">
        <Typography.Title level={4} style={{ margin: 0 }}>
          应用商店
        </Typography.Title>
      </div>
      <Tabs
        activeKey={tab}
        onChange={setTab}
        items={[
          {
            key: 'catalog',
            label: '应用目录',
            children: <CatalogTab onInstalled={() => setTab('installed')} />,
          },
          { key: 'installed', label: '已安装', children: <InstalledTab /> },
        ]}
      />
    </div>
  );
}
