import { useCallback, useEffect, useState } from 'react';
import {
  Button,
  Form,
  Input,
  Modal,
  Popconfirm,
  Select,
  Space,
  Table,
  Tabs,
  Tag,
  Typography,
  message,
} from 'antd';
import type { TableProps } from 'antd';
import { PlusOutlined } from '@ant-design/icons';
import { agentApi } from '../../api/agent';
import type { Agent, ModelAccount } from '../../api/types';
import TaskModal from '../../components/TaskModal';

function StatusTag({ status }: { status: string }) {
  const map: Record<string, { color: string; text: string }> = {
    running: { color: 'green', text: '运行中' },
    stopped: { color: 'orange', text: '已停止' },
    missing: { color: 'default', text: '未创建' },
  };
  const m = map[status] ?? { color: 'default', text: status };
  return <Tag color={m.color}>{m.text}</Tag>;
}

function AgentsTab({ accounts }: { accounts: ModelAccount[] }) {
  const [items, setItems] = useState<Agent[]>([]);
  const [loading, setLoading] = useState(false);
  const [createOpen, setCreateOpen] = useState(false);
  const [taskId, setTaskId] = useState<string | null>(null);
  const [form] = Form.useForm();
  const [creating, setCreating] = useState(false);
  const selectedTemplate = Form.useWatch('template', form);
  const selectedAccount = Form.useWatch('modelAccountId', form);
  const accountModels = accounts.find((a) => a.id === selectedAccount)?.models ?? [];
  const [modelTarget, setModelTarget] = useState<Agent | null>(null);
  const [mForm] = Form.useForm();
  const [modelSaving, setModelSaving] = useState(false);
  const [actionTask, setActionTask] = useState<{ id: string; title: string } | null>(null);
  const mAccount = Form.useWatch('modelAccountId', mForm);
  const mModels = accounts.find((a) => a.id === mAccount)?.models ?? [];

  const load = useCallback(async () => {
    setLoading(true);
    try {
      setItems(await agentApi.list());
    } catch {
      // 已提示
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  const submitCreate = async () => {
    const v = await form.validateFields();
    setCreating(true);
    try {
      const id = await agentApi.create({
        name: v.name.trim(),
        template: v.template || 'openclaw',
        version: (v.version || 'latest').trim(),
        webuiPort: v.webuiPort,
        allowAddresses: String(v.allowAddresses || '')
          .split('\n')
          .map((s: string) => s.trim())
          .filter(Boolean),
        modelAccountId: v.modelAccountId,
        model: v.model,
        backupModel: v.backupModel,
      });
      setCreateOpen(false);
      form.resetFields();
      setTaskId(id);
    } catch {
      // 已提示
    } finally {
      setCreating(false);
    }
  };

  const act = async (a: Agent, action: string) => {
    if (action === 'remove') {
      try {
        await agentApi.remove(a.id);
        message.success('已删除');
        void load();
      } catch {
        // 已提示
      }
      return;
    }
    const titles: Record<string, string> = {
      start: '启动智能体',
      stop: '停止智能体',
      restart: '重启智能体',
      upgrade: '升级智能体',
    };
    try {
      const tid = await agentApi.action(a.id, action);
      setActionTask({ id: tid, title: titles[action] ?? '智能体操作' });
    } catch {
      // 已提示
    }
  };

  const openModel = (a: Agent) => {
    setModelTarget(a);
    mForm.setFieldsValue({
      modelAccountId: a.modelAccountId ?? undefined,
      model: a.model || undefined,
      backupModel: a.backupModel || undefined,
    });
  };

  const saveModel = async () => {
    if (!modelTarget) return;
    const v = await mForm.validateFields();
    setModelSaving(true);
    try {
      await agentApi.updateModel(modelTarget.id, {
        modelAccountId: v.modelAccountId,
        model: v.model || '',
        backupModel: v.backupModel || '',
      });
      message.success('模型配置已更新，容器重启中');
      setModelTarget(null);
      setTimeout(() => void load(), 2000);
    } catch {
      // 已提示
    } finally {
      setModelSaving(false);
    }
  };

  const columns: TableProps<Agent>['columns'] = [
    {
      title: '名称',
      dataIndex: 'name',
      render: (v: string) => <span style={{ fontFamily: 'monospace' }}>{v}</span>,
    },
    {
      title: '模板',
      dataIndex: 'template',
      render: (v: string) => <Tag>{v === 'hermes' ? 'Hermes Agent' : 'OpenClaw'}</Tag>,
    },
    { title: '版本', dataIndex: 'version' },
    { title: '状态', dataIndex: 'status', render: (v: string) => <StatusTag status={v} /> },
    {
      title: 'WebUI',
      dataIndex: 'webuiPort',
      render: (p: number) => (
        <Typography.Link href={`http://${window.location.hostname}:${p}`} target="_blank">
          :{p}
        </Typography.Link>
      ),
    },
    {
      title: '访问凭据',
      dataIndex: 'gatewayToken',
      render: (t: string, a) => (
        <Typography.Text copyable={{ text: t }} style={{ fontFamily: 'monospace', fontSize: 12 }}>
          {a.template === 'hermes' ? `admin / ${t.slice(0, 8)}…` : `${t.slice(0, 8)}…`}
        </Typography.Text>
      ),
    },
    {
      title: '模型',
      dataIndex: 'model',
      render: (v: string, a) => <span>{v || (a.modelAccountId ? '账号默认' : '未配置')}</span>,
    },
    {
      title: '操作',
      key: 'op',
      width: 320,
      render: (_, a) => (
        <Space size={2} wrap>
          <Button type="link" size="small" onClick={() => openModel(a)}>
            模型
          </Button>
          <Button type="link" size="small" onClick={() => void act(a, 'start')}>
            启动
          </Button>
          <Button type="link" size="small" onClick={() => void act(a, 'stop')}>
            停止
          </Button>
          <Button type="link" size="small" onClick={() => void act(a, 'restart')}>
            重启
          </Button>
          <Button type="link" size="small" onClick={() => void act(a, 'upgrade')}>
            升级
          </Button>
          <Popconfirm
            title={`删除智能体 ${a.name}？容器与目录将一并删除。`}
            onConfirm={() => void act(a, 'remove')}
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
        <Button type="primary" icon={<PlusOutlined />} onClick={() => setCreateOpen(true)}>
          创建智能体
        </Button>
        <Button onClick={() => void load()}>刷新</Button>
      </Space>
      <Table<Agent>
        rowKey="id"
        loading={loading}
        columns={columns}
        dataSource={items}
        pagination={false}
        locale={{ emptyText: '暂无智能体，点击「创建智能体」开始（模板：OpenClaw / Hermes Agent）' }}
      />
      <Modal
        title="创建智能体"
        open={createOpen}
        onCancel={() => setCreateOpen(false)}
        onOk={() => void submitCreate()}
        confirmLoading={creating}
        okText="创建"
        cancelText="取消"
        width={560}
      >
        <Form form={form} layout="vertical">
          <Form.Item name="template" label="模板" initialValue="openclaw">
            <Select
              onChange={(v: string) =>
                form.setFieldsValue({
                  version: v === 'hermes' ? '1.1.2' : 'latest',
                  webuiPort: v === 'hermes' ? 9119 : 18789,
                })
              }
              options={[
                { value: 'openclaw', label: 'OpenClaw' },
                { value: 'hermes', label: 'Hermes Agent' },
              ]}
            />
          </Form.Item>
          <Form.Item
            name="name"
            label="名称"
            rules={[{ required: true, message: '请输入名称' }]}
            extra="小写字母、数字与 -"
          >
            <Input placeholder="my-assistant" />
          </Form.Item>
          <Space.Compact block>
            <Form.Item name="version" label="镜像版本" initialValue="latest" style={{ flex: 1 }}>
              <Input placeholder="latest" />
            </Form.Item>
            <Form.Item
              name="webuiPort"
              label="WebUI 端口"
              rules={[{ required: true, message: '请输入端口' }]}
              initialValue={18789}
              style={{ flex: 1, marginLeft: 8 }}
            >
              <Input type="number" placeholder="18789" />
            </Form.Item>
          </Space.Compact>
          <Form.Item
            name="allowAddresses"
            label="允许访问地址"
            extra="每行一个 IP 或 CIDR；通过 ufw 限制 WebUI 端口来源（ufw 未激活时不生效）"
          >
            <Input.TextArea rows={2} placeholder={'192.168.1.0/24\n1.2.3.4'} />
          </Form.Item>
          <Form.Item
            name="modelAccountId"
            label="模型账号"
            rules={[
              {
                required: selectedTemplate === 'hermes',
                message: 'Hermes Agent 需要选择模型账号',
              },
            ]}
            extra={selectedTemplate === 'hermes' ? 'Hermes Agent 创建时必须关联一个模型账号' : '可选；创建后也可在列表中修改'}
          >
            <Select
              allowClear
              placeholder={selectedTemplate === 'hermes' ? '请选择模型账号' : '选择模型账号（可选）'}
              notFoundContent="暂无模型账号，请先到「模型账号」页创建"
              options={accounts.map((a) => ({ value: a.id, label: a.name }))}
            />
          </Form.Item>
          <Space.Compact block>
            <Form.Item name="model" label="主模型" style={{ flex: 1 }}>
              <Select
                allowClear
                placeholder="留空取账号首个模型"
                options={accountModels.map((m) => ({ value: m, label: m }))}
              />
            </Form.Item>
            <Form.Item name="backupModel" label="备用模型" style={{ flex: 1, marginLeft: 8 }}>
              <Select
                allowClear
                placeholder="可选"
                options={accountModels.map((m) => ({ value: m, label: m }))}
              />
            </Form.Item>
          </Space.Compact>
        </Form>
      </Modal>
      <TaskModal
        taskId={taskId}
        title="创建智能体"
        onClose={() => setTaskId(null)}
        onDone={() => void load()}
      />
      <Modal
        title={`模型设置（${modelTarget?.name ?? ''}）`}
        open={!!modelTarget}
        onCancel={() => setModelTarget(null)}
        onOk={() => void saveModel()}
        confirmLoading={modelSaving}
        okText="保存"
        cancelText="取消"
      >
        <Form form={mForm} layout="vertical">
          <Form.Item name="modelAccountId" label="模型账号">
            <Select
              allowClear
              placeholder="选择模型账号"
              options={accounts.map((a) => ({ value: a.id, label: a.name }))}
            />
          </Form.Item>
          <Form.Item name="model" label="主模型">
            <Select
              allowClear
              placeholder="留空取账号首个模型"
              options={mModels.map((m) => ({ value: m, label: m }))}
            />
          </Form.Item>
          <Form.Item name="backupModel" label="备用模型">
            <Select
              allowClear
              placeholder="可选"
              options={mModels.map((m) => ({ value: m, label: m }))}
            />
          </Form.Item>
          <Typography.Text type="secondary" style={{ fontSize: 12 }}>
            保存后写入智能体配置并重启容器；模型账号的密钥变更也会在启动/重启/升级时自动同步。
          </Typography.Text>
        </Form>
      </Modal>
      <TaskModal
        taskId={actionTask?.id ?? null}
        title={actionTask?.title ?? ''}
        onClose={() => setActionTask(null)}
        onDone={() => void load()}
      />
    </div>
  );
}

function AccountsTab({
  accounts,
  reload,
}: {
  accounts: ModelAccount[];
  reload: () => Promise<void>;
}) {
  const loading = false;
  const [modalOpen, setModalOpen] = useState(false);
  const [editTarget, setEditTarget] = useState<ModelAccount | null>(null);
  const [form] = Form.useForm();
  const [saving, setSaving] = useState(false);
  const [fetchingModels, setFetchingModels] = useState(false);

  const openEdit = (r: ModelAccount) => {
    setEditTarget(r);
    form.setFieldsValue({
      name: r.name,
      provider: r.provider,
      baseUrl: r.baseUrl,
      apiKey: '',
      models: r.models.join('\n'),
    });
    setModalOpen(true);
  };

  const save = async () => {
    const v = await form.validateFields();
    setSaving(true);
    try {
      await agentApi.modelAccountUpsert({
        name: v.name.trim(),
        provider: v.provider,
        baseUrl: v.baseUrl.trim(),
        apiKey: v.apiKey || '',
        models: String(v.models || '')
          .split('\n')
          .map((s: string) => s.trim())
          .filter(Boolean),
      });
      message.success('已保存');
      setModalOpen(false);
      void reload();
    } catch {
      // 已提示
    } finally {
      setSaving(false);
    }
  };

  const remove = async (r: ModelAccount) => {
    try {
      await agentApi.modelAccountRemove(r.id);
      message.success('已删除');
      void reload();
    } catch {
      // 已提示
    }
  };

  const doFetchModels = async () => {
    const v = form.getFieldsValue();
    if (!v.baseUrl) {
      message.warning('请先填写 Base URL');
      return;
    }
    setFetchingModels(true);
    try {
      const models = await agentApi.fetchModels({
        accountId: editTarget?.id,
        provider: v.provider || 'openai',
        baseUrl: v.baseUrl,
        apiKey: v.apiKey || '',
      });
      form.setFieldsValue({ models: models.join('\n') });
      message.success(`已获取 ${models.length} 个模型`);
    } catch {
      // 已提示
    } finally {
      setFetchingModels(false);
    }
  };

  const columns: TableProps<ModelAccount>['columns'] = [
    { title: '名称', dataIndex: 'name' },
    { title: '供应商', dataIndex: 'provider', render: (v: string) => <Tag>{v}</Tag> },
    {
      title: 'Base URL',
      dataIndex: 'baseUrl',
      render: (v: string) => <span style={{ fontFamily: 'monospace', fontSize: 12 }}>{v}</span>,
    },
    {
      title: 'API Key',
      dataIndex: 'apiKeyMasked',
      render: (v: string) => <span style={{ fontFamily: 'monospace', fontSize: 12 }}>{v}</span>,
    },
    { title: '模型数', dataIndex: 'models', render: (m: string[]) => m.length },
    {
      title: '操作',
      key: 'op',
      width: 120,
      render: (_, r) => (
        <Space size={2}>
          <Button type="link" size="small" onClick={() => openEdit(r)}>
            编辑
          </Button>
          <Popconfirm
            title="删除该模型账号？"
            onConfirm={() => void remove(r)}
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
        <Button
          type="primary"
          icon={<PlusOutlined />}
          onClick={() => {
            setEditTarget(null);
            form.resetFields();
            setModalOpen(true);
          }}
        >
          新增账号
        </Button>
        <Button onClick={() => void reload()}>刷新</Button>
      </Space>
      <Table<ModelAccount>
        rowKey="id"
        loading={loading}
        columns={columns}
        dataSource={accounts}
        pagination={false}
        locale={{ emptyText: '暂无模型账号' }}
      />
      <Modal
        title={editTarget ? '编辑模型账号' : '新增模型账号'}
        open={modalOpen}
        onCancel={() => setModalOpen(false)}
        onOk={() => void save()}
        confirmLoading={saving}
        okText="保存"
        cancelText="取消"
      >
        <Form form={form} layout="vertical">
          <Form.Item name="name" label="名称" rules={[{ required: true, message: '请输入名称' }]}>
            <Input placeholder="deepseek-main" />
          </Form.Item>
          <Form.Item name="provider" label="供应商" initialValue="openai">
            <Select
              options={[
                { value: 'openai', label: 'OpenAI 兼容' },
                { value: 'ollama', label: 'Ollama' },
              ]}
            />
          </Form.Item>
          <Form.Item
            name="baseUrl"
            label="Base URL"
            rules={[{ required: true, message: '请输入 base_url' }]}
          >
            <Input placeholder="https://api.deepseek.com/v1" />
          </Form.Item>
          <Form.Item
            name="apiKey"
            label="API Key"
            rules={editTarget ? [] : [{ required: true, message: '请输入 API key' }]}
          >
            <Input.Password
              placeholder={editTarget ? '留空表示不修改' : 'sk-...'}
              autoComplete="new-password"
            />
          </Form.Item>
          <Space style={{ marginBottom: 8 }}>
            <Button loading={fetchingModels} onClick={() => void doFetchModels()}>
              获取模型列表
            </Button>
            <Typography.Text type="secondary" style={{ fontSize: 12 }}>
              按 Base URL / API Key 从供应商拉取
            </Typography.Text>
          </Space>
          <Form.Item name="models" label="模型列表" extra="每行一个模型 ID">
            <Input.TextArea rows={4} placeholder={'deepseek-chat\ndeepseek-reasoner'} />
          </Form.Item>
        </Form>
      </Modal>
    </div>
  );
}

export default function AgentPage() {
  const [accounts, setAccounts] = useState<ModelAccount[]>([]);
  const reloadAccounts = useCallback(async () => {
    try {
      setAccounts(await agentApi.modelAccounts());
    } catch {
      // 已提示
    }
  }, []);
  useEffect(() => {
    void reloadAccounts();
  }, [reloadAccounts]);
  return (
    <div>
      <div className="page-header">
        <Typography.Title level={4} style={{ margin: 0 }}>
          智能体
        </Typography.Title>
      </div>
      <Tabs
        items={[
          { key: 'agents', label: '智能体', children: <AgentsTab accounts={accounts} /> },
          {
            key: 'accounts',
            label: '模型账号',
            children: <AccountsTab accounts={accounts} reload={reloadAccounts} />,
          },
        ]}
      />
    </div>
  );
}
