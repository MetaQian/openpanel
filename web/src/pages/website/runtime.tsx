import { useCallback, useEffect, useState } from 'react';
import {
  Button,
  Tooltip,
  Drawer,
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
import type { TableProps } from 'antd';
import {
  DeleteOutlined,
  EditOutlined,
  FolderOutlined,
  FileTextOutlined,
  PlusOutlined,
  ReloadOutlined,
} from '@ant-design/icons';
import dayjs from 'dayjs';
import { runtimeApi, type RuntimeSaveBody } from '../../api/runtime';
import DirectoryPicker from '../../components/DirectoryPicker';
import type { RuntimeEnv, RuntimeModule } from '../../api/types';

const TYPE_META: Record<string, { label: string; versions: string[]; cmd: string; port: number }> = {
  node: { label: 'Node.js', versions: ['18', '20', '22'], cmd: 'npm start', port: 3000 },
  python: { label: 'Python', versions: ['3.10', '3.11', '3.12', '3.13'], cmd: 'python main.py', port: 8000 },
  java: { label: 'Java', versions: ['8', '11', '17', '21'], cmd: 'java -jar app.jar', port: 8080 },
  go: { label: 'Go', versions: [], cmd: './app', port: 8080 },
};

function StatusTag({ status }: { status: string }) {
  const map: Record<string, { color: string; text: string }> = {
    running: { color: 'green', text: '运行中' },
    exited: { color: 'red', text: '已停止' },
    missing: { color: 'default', text: '未创建' },
    created: { color: 'orange', text: '已创建' },
    restarting: { color: 'orange', text: '重启中' },
  };
  const m = map[status] ?? { color: 'orange', text: status };
  return <Tag color={m.color}>{m.text}</Tag>;
}

const emptyForm = (): RuntimeSaveBody & { mountText: string } => ({
  name: '',
  type: 'node',
  version: '22',
  sourceDir: '',
  runCmd: TYPE_META.node.cmd,
  port: TYPE_META.node.port,
  env: [],
  mountDirs: [],
  restartPolicy: 'unless-stopped',
  mountText: '',
});

export default function RuntimePage() {
  const [items, setItems] = useState<RuntimeEnv[]>([]);
  const [loading, setLoading] = useState(false);
  const [formOpen, setFormOpen] = useState(false);
  const [editTarget, setEditTarget] = useState<RuntimeEnv | null>(null);
  const [form, setForm] = useState(emptyForm);
  const [saving, setSaving] = useState(false);
  const [logsTarget, setLogsTarget] = useState<RuntimeEnv | null>(null);
  const [logs, setLogs] = useState('');
  const [moduleTarget, setModuleTarget] = useState<RuntimeEnv | null>(null);
  const [modules, setModules] = useState<RuntimeModule[]>([]);
  const [newPkg, setNewPkg] = useState('');
  const [pkgBusy, setPkgBusy] = useState(false);
  const [pickerOpen, setPickerOpen] = useState(false);

  const load = useCallback(async () => {
    try {
      setItems(await runtimeApi.list());
    } catch {
      // 已提示
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
    const timer = setInterval(() => void load(), 10000);
    return () => clearInterval(timer);
  }, [load]);

  const openCreate = () => {
    setEditTarget(null);
    setForm(emptyForm());
    setFormOpen(true);
  };

  const openEdit = (r: RuntimeEnv) => {
    setEditTarget(r);
    setForm({
      name: r.name,
      type: r.type,
      version: r.version,
      sourceDir: r.sourceDir,
      runCmd: r.runCmd,
      port: r.port,
      env: r.env.length ? r.env : [],
      mountDirs: r.mountDirs,
      restartPolicy: r.restartPolicy,
      mountText: r.mountDirs.join('\n'),
    });
    setFormOpen(true);
  };

  const changeType = (t: string) => {
    const meta = TYPE_META[t];
    setForm((f) => ({
      ...f,
      type: t,
      version: meta.versions[0] ?? '',
      runCmd: meta.cmd,
      port: meta.port,
    }));
  };

  const submit = async () => {
    const body: RuntimeSaveBody = {
      name: form.name.trim(),
      type: form.type,
      version: form.version,
      sourceDir: form.sourceDir.trim(),
      runCmd: form.runCmd.trim(),
      port: form.port,
      env: form.env.filter((e) => e.key.trim()),
      mountDirs: form.mountText
        .split('\n')
        .map((s) => s.trim())
        .filter(Boolean),
      restartPolicy: form.restartPolicy,
    };
    if (!body.name || !body.sourceDir) {
      message.warning('请填写名称与源码目录');
      return;
    }
    setSaving(true);
    try {
      if (editTarget) {
        await runtimeApi.update(editTarget.id, body);
        message.success('已保存，容器将按新配置重建');
      } else {
        await runtimeApi.create(body);
        message.success('运行环境已创建，容器初始化中');
      }
      setFormOpen(false);
      void load();
    } catch {
      // 已提示
    } finally {
      setSaving(false);
    }
  };

  const doAction = async (r: RuntimeEnv, action: string) => {
    try {
      await runtimeApi.action(r.id, action);
      message.success('操作已下发');
      setTimeout(() => void load(), 1500);
    } catch {
      // 已提示
    }
  };

  const remove = async (r: RuntimeEnv) => {
    try {
      await runtimeApi.remove(r.id);
      message.success('已删除');
      void load();
    } catch {
      // 已提示
    }
  };

  const refreshLogs = useCallback(async (r: RuntimeEnv) => {
    try {
      setLogs(await runtimeApi.logs(r.id));
    } catch {
      // 已提示
    }
  }, []);

  useEffect(() => {
    if (!logsTarget) return;
    void refreshLogs(logsTarget);
    const timer = setInterval(() => void refreshLogs(logsTarget), 5000);
    return () => clearInterval(timer);
  }, [logsTarget, refreshLogs]);

  const refreshModules = useCallback(async (r: RuntimeEnv) => {
    try {
      setModules(await runtimeApi.modules(r.id));
    } catch {
      // 已提示
    }
  }, []);

  useEffect(() => {
    if (!moduleTarget) return;
    void refreshModules(moduleTarget);
  }, [moduleTarget, refreshModules]);

  const installPkg = async () => {
    if (!moduleTarget || !newPkg.trim()) return;
    setPkgBusy(true);
    try {
      await runtimeApi.installModule(moduleTarget.id, newPkg.trim());
      message.success(`${newPkg.trim()} 安装完成`);
      setNewPkg('');
      void refreshModules(moduleTarget);
    } catch {
      // 已提示
    } finally {
      setPkgBusy(false);
    }
  };

  const uninstallPkg = async (pkg: string) => {
    if (!moduleTarget) return;
    setPkgBusy(true);
    try {
      await runtimeApi.uninstallModule(moduleTarget.id, pkg);
      message.success(`${pkg} 已卸载`);
      void refreshModules(moduleTarget);
    } catch {
      // 已提示
    } finally {
      setPkgBusy(false);
    }
  };

  const columns: TableProps<RuntimeEnv>['columns'] = [
    {
      title: '名称',
      dataIndex: 'name',
      render: (_, r) => (
        <Space size={6}>
          <span>{r.name}</span>
          <Tag color="blue">{TYPE_META[r.type]?.label ?? r.type}</Tag>
        </Space>
      ),
    },
    { title: '版本', dataIndex: 'version', render: (v: string) => v || '-' },
    {
      title: '状态',
      dataIndex: 'status',
      render: (s: string, r) => (
        <Space size={4}>
          <StatusTag status={s} />
          {s === 'missing' && r.lastError && (
            <Tooltip title={r.lastError}>
              <Tag color="red">初始化失败</Tag>
            </Tooltip>
          )}
        </Space>
      ),
    },
    {
      title: '端口',
      dataIndex: 'port',
      render: (p: number) => <Typography.Text code>127.0.0.1:{p}</Typography.Text>,
    },
    {
      title: '进程守护',
      dataIndex: 'restartPolicy',
      render: (v: string) => <Typography.Text type="secondary">{v}</Typography.Text>,
    },
    {
      title: '创建时间',
      dataIndex: 'createdAt',
      render: (v: string) => dayjs(v).format('YYYY-MM-DD HH:mm'),
    },
    {
      title: '操作',
      key: 'actions',
      render: (_, r) => (
        <Space size={2} wrap>
          {r.status === 'running' ? (
            <Button type="link" size="small" onClick={() => void doAction(r, 'stop')}>
              停止
            </Button>
          ) : (
            <Button type="link" size="small" onClick={() => void doAction(r, 'start')}>
              启动
            </Button>
          )}
          <Button type="link" size="small" onClick={() => void doAction(r, 'restart')}>
            重启
          </Button>
          {r.type === 'node' && (
            <Button
              type="link"
              size="small"
              onClick={() => setModuleTarget(r)}
            >
              模块
            </Button>
          )}
          <Button
            type="link"
            size="small"
            icon={<FileTextOutlined />}
            onClick={() => setLogsTarget(r)}
          >
            日志
          </Button>
          <Button type="link" size="small" icon={<EditOutlined />} onClick={() => openEdit(r)}>
            编辑
          </Button>
          <Popconfirm
            title="删除运行环境？容器将一并删除。"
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

  const meta = TYPE_META[form.type] ?? TYPE_META.node;

  return (
    <div>
      <Space style={{ marginBottom: 16 }}>
        <Button type="primary" icon={<PlusOutlined />} onClick={openCreate}>
          创建运行环境
        </Button>
        <Button icon={<ReloadOutlined />} onClick={() => void load()}>
          刷新
        </Button>
      </Space>
      <Table<RuntimeEnv>
        rowKey="id"
        loading={loading}
        columns={columns}
        dataSource={items}
        pagination={false}
        locale={{ emptyText: '暂无运行环境，点击「创建运行环境」开始' }}
      />

      <Drawer
        title={editTarget ? `编辑运行环境（${editTarget.name}）` : '创建运行环境'}
        open={formOpen}
        onClose={() => setFormOpen(false)}
        width={560}
        extra={
          <Button type="primary" loading={saving} onClick={() => void submit()}>
            {editTarget ? '保存并重建' : '创建'}
          </Button>
        }
      >
        <Space direction="vertical" size={14} style={{ width: '100%' }}>
          <div>
            <Typography.Text>类型</Typography.Text>
            <div style={{ marginTop: 6 }}>
              <Select
                style={{ width: '100%' }}
                value={form.type}
                onChange={changeType}
                options={Object.entries(TYPE_META).map(([k, v]) => ({ value: k, label: v.label }))}
              />
            </div>
          </div>
          {meta.versions.length > 0 && (
            <div>
              <Typography.Text>版本</Typography.Text>
              <div style={{ marginTop: 6 }}>
                <Select
                  style={{ width: '100%' }}
                  value={form.version}
                  onChange={(v) => setForm((f) => ({ ...f, version: v }))}
                  options={meta.versions.map((v) => ({ value: v, label: v }))}
                />
              </div>
            </div>
          )}
          <div>
            <Typography.Text>名称（小写字母、数字、-）</Typography.Text>
            <Input
              style={{ marginTop: 6 }}
              value={form.name}
              onChange={(e) => setForm((f) => ({ ...f, name: e.target.value }))}
              placeholder="my-api"
            />
          </div>
          <div>
            <Typography.Text>源码目录（宿主绝对路径，容器内同路径挂载）</Typography.Text>
            <Space.Compact style={{ width: '100%', marginTop: 6 }}>
              <Input
                value={form.sourceDir}
                onChange={(e) => setForm((f) => ({ ...f, sourceDir: e.target.value }))}
                placeholder="/opt/openpanel-data/apps/my-api"
              />
              <Button
                icon={<FolderOutlined />}
                onClick={() => setPickerOpen(true)}
                title="浏览服务器目录"
              >
                浏览
              </Button>
            </Space.Compact>
          </div>
          <div>
            <Typography.Text>启动命令</Typography.Text>
            <Input
              style={{ marginTop: 6 }}
              value={form.runCmd}
              onChange={(e) => setForm((f) => ({ ...f, runCmd: e.target.value }))}
            />
          </div>
          <div>
            <Typography.Text>监听端口（仅绑定 127.0.0.1）</Typography.Text>
            <Input
              style={{ marginTop: 6 }}
              type="number"
              value={form.port}
              onChange={(e) => setForm((f) => ({ ...f, port: Number(e.target.value) || 0 }))}
            />
          </div>
          <div>
            <Typography.Text>环境变量</Typography.Text>
            {form.env.map((e, i) => (
              <Space.Compact key={i} style={{ width: '100%', marginTop: 6 }}>
                <Input
                  placeholder="KEY"
                  value={e.key}
                  onChange={(ev) => {
                    const next = [...form.env];
                    next[i] = { ...next[i], key: ev.target.value };
                    setForm((f) => ({ ...f, env: next }));
                  }}
                />
                <Input
                  placeholder="value"
                  value={e.value}
                  onChange={(ev) => {
                    const next = [...form.env];
                    next[i] = { ...next[i], value: ev.target.value };
                    setForm((f) => ({ ...f, env: next }));
                  }}
                />
                <Button
                  danger
                  onClick={() =>
                    setForm((f) => ({ ...f, env: f.env.filter((_, j) => j !== i) }))
                  }
                >
                  删除
                </Button>
              </Space.Compact>
            ))}
            <Button
              type="dashed"
              size="small"
              style={{ marginTop: 6 }}
              onClick={() =>
                setForm((f) => ({ ...f, env: [...f.env, { key: '', value: '' }] }))
              }
            >
              添加变量
            </Button>
          </div>
          <div>
            <Typography.Text>附加挂载目录（每行一个，源码目录自动挂载）</Typography.Text>
            <Input.TextArea
              rows={2}
              style={{ marginTop: 6 }}
              value={form.mountText}
              onChange={(e) => setForm((f) => ({ ...f, mountText: e.target.value }))}
              placeholder="/data/shared"
            />
          </div>
          <div>
            <Typography.Text>进程守护策略</Typography.Text>
            <div style={{ marginTop: 6 }}>
              <Select
                style={{ width: '100%' }}
                value={form.restartPolicy}
                onChange={(v) => setForm((f) => ({ ...f, restartPolicy: v }))}
                options={[
                  { value: 'unless-stopped', label: 'unless-stopped（推荐）' },
                  { value: 'always', label: 'always' },
                  { value: 'no', label: 'no（不守护）' },
                ]}
              />
            </div>
          </div>
          {editTarget && (
            <Typography.Text type="secondary" style={{ fontSize: 12 }}>
              保存后容器将按新配置重建，期间服务短暂中断。
            </Typography.Text>
          )}
        </Space>
      </Drawer>

      <Modal
        open={!!logsTarget}
        title={`日志（${logsTarget?.name ?? ''}）`}
        footer={null}
        width={820}
        onCancel={() => setLogsTarget(null)}
      >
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
          {logs || '（暂无日志）'}
        </pre>
      </Modal>

      <Drawer
        title={`模块管理（${moduleTarget?.name ?? ''}）`}
        open={!!moduleTarget}
        onClose={() => setModuleTarget(null)}
        width={560}
      >
        <Space direction="vertical" size={12} style={{ width: '100%' }}>
          <Space.Compact style={{ width: '100%' }}>
            <Input
              placeholder="模块名，如 express 或 lodash@4"
              value={newPkg}
              onChange={(e) => setNewPkg(e.target.value)}
              onPressEnter={() => void installPkg()}
            />
            <Button type="primary" loading={pkgBusy} onClick={() => void installPkg()}>
              安装
            </Button>
          </Space.Compact>
          <Table<RuntimeModule>
            rowKey="name"
            size="small"
            dataSource={modules}
            pagination={false}
            columns={[
              { title: '模块', dataIndex: 'name' },
              { title: '版本', dataIndex: 'version', width: 120 },
              {
                title: '操作',
                key: 'op',
                width: 80,
                render: (_, m) => (
                  <Popconfirm
                    title={`卸载 ${m.name}？`}
                    onConfirm={() => void uninstallPkg(m.name)}
                    okText="卸载"
                    okButtonProps={{ danger: true }}
                    cancelText="取消"
                  >
                    <Button type="link" size="small" danger disabled={pkgBusy}>
                      卸载
                    </Button>
                  </Popconfirm>
                ),
              },
            ]}
            locale={{ emptyText: '暂无已安装模块' }}
          />
        </Space>
      </Drawer>

      <DirectoryPicker
        open={pickerOpen}
        title="选择源码目录"
        initialPath={form.sourceDir || '/opt/openpanel-data/apps'}
        onCancel={() => setPickerOpen(false)}
        onSelect={(p) => {
          setForm((f) => ({ ...f, sourceDir: p }));
          setPickerOpen(false);
        }}
      />
    </div>
  );
}
