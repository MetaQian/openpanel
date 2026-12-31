import { useCallback, useEffect, useState } from 'react';
import {
  Button,
  Drawer,
  Input,
  Modal,
  Popconfirm,
  Space,
  Table,
  Tabs,
  Tag,
  Typography,
  message,
} from 'antd';
import type { TableProps } from 'antd';
import { PlusOutlined, ReloadOutlined } from '@ant-design/icons';
import { composeApi } from '../../api/compose';
import type { ComposeProject } from '../../api/types';
import TaskModal from '../../components/TaskModal';

const DEFAULT_YAML = `services:
  demo:
    image: nginx:alpine
    ports:
      - "8080:80"
`;

const STATUS_COLORS: Record<string, string> = {
  running: 'green',
  paused: 'orange',
  exited: 'default',
  stopped: 'default',
};

export default function ComposePage() {
  const [items, setItems] = useState<ComposeProject[]>([]);
  const [loading, setLoading] = useState(false);
  const [createOpen, setCreateOpen] = useState(false);
  const [newName, setNewName] = useState('');
  const [newContent, setNewContent] = useState(DEFAULT_YAML);
  const [editTarget, setEditTarget] = useState<string | null>(null);
  const [editTab, setEditTab] = useState<'yaml' | 'env'>('yaml');
  const [yamlContent, setYamlContent] = useState('');
  const [envContent, setEnvContent] = useState('');
  const [validating, setValidating] = useState(false);
  const [logsTarget, setLogsTarget] = useState<string | null>(null);
  const [logsText, setLogsText] = useState('');
  const [taskId, setTaskId] = useState<string | null>(null);
  const [taskTitle, setTaskTitle] = useState('');

  const load = useCallback(async () => {
    setLoading(true);
    try {
      setItems(await composeApi.list());
    } catch {
      // 已提示
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  const runAction = async (name: string, action: string) => {
    try {
      const res = await composeApi.action(name, action);
      setTaskTitle(
        `编排 ${name} ${action === 'up' ? '启动' : action === 'down' ? '停止' : '重启'}`,
      );
      setTaskId(res.taskId);
    } catch {
      // 已提示
    }
  };

  const openEdit = async (name: string) => {
    try {
      const [yaml, env] = await Promise.all([
        composeApi.readFile(name),
        composeApi.readEnv(name),
      ]);
      setYamlContent(yaml);
      setEnvContent(env);
      setEditTab('yaml');
      setEditTarget(name);
    } catch {
      // 已提示
    }
  };

  const validateYaml = async () => {
    if (!editTarget) return;
    setValidating(true);
    try {
      await composeApi.validate(editTarget, yamlContent);
      message.success('编排校验通过');
    } catch {
      // 已提示
    } finally {
      setValidating(false);
    }
  };

  const saveEdit = async (apply = false) => {
    if (!editTarget) return;
    try {
      await composeApi.updateFile(editTarget, yamlContent);
      await composeApi.writeEnv(editTarget, envContent);
      message.success('编排已保存');
      if (apply) {
        const res = await composeApi.action(editTarget, 'up');
        setTaskTitle(`编排 ${editTarget} 应用变更`);
        setTaskId(res.taskId);
      }
      setEditTarget(null);
      void load();
    } catch {
      // 已提示
    }
  };

  const saveEnv = async () => {
    if (!editTarget) return;
    try {
      await composeApi.writeEnv(editTarget, envContent);
      message.success('环境变量已保存');
    } catch {
      // 已提示
    }
  };

  const create = async () => {
    const name = newName.trim();
    if (!name) {
      message.warning('请输入编排名称');
      return;
    }
    try {
      await composeApi.save(name, newContent);
      message.success('编排已创建');
      setCreateOpen(false);
      setNewName('');
      setNewContent(DEFAULT_YAML);
      void load();
    } catch {
      // 已提示
    }
  };

  const showLogs = async (name: string) => {
    try {
      const text = await composeApi.logs(name);
      setLogsText(text || '（无日志）');
      setLogsTarget(name);
    } catch {
      // 已提示
    }
  };

  const remove = async (name: string) => {
    try {
      await composeApi.remove(name);
      message.success('编排已删除');
      void load();
    } catch {
      // 已提示
    }
  };

  const columns: TableProps<ComposeProject>['columns'] = [
    { title: '名称', dataIndex: 'name', width: 160, render: (v: string) => <strong>{v}</strong> },
    {
      title: '来源',
      dataIndex: 'source',
      width: 120,
      render: (v: string, row) =>
        v === 'appstore' ? (
          <Tag color="blue">软件商店{row.appKey ? ` · ${row.appKey}` : ''}</Tag>
        ) : v === 'agent' ? (
          <Tag color="purple">智能体</Tag>
        ) : (
          <Tag>手动</Tag>
        ),
    },
    {
      title: '状态',
      dataIndex: 'status',
      width: 110,
      render: (v: string, row) => (
        <Tag color={STATUS_COLORS[v] ?? 'default'}>
          {v}
          {row.running > 0 ? ` (${row.running})` : ''}
        </Tag>
      ),
    },
    {
      title: '目录',
      dataIndex: 'dir',
      ellipsis: true,
      render: (v: string) => <code style={{ fontSize: 12 }}>{v}</code>,
    },
    {
      title: '操作',
      key: 'actions',
      width: 330,
      render: (_, row) => (
        <Space size={0}>
          <Button type="link" size="small" onClick={() => void runAction(row.name, 'up')}>
            启动
          </Button>
          <Button type="link" size="small" onClick={() => void runAction(row.name, 'down')}>
            停止
          </Button>
          <Button type="link" size="small" onClick={() => void runAction(row.name, 'restart')}>
            重启
          </Button>
          <Button type="link" size="small" onClick={() => void showLogs(row.name)}>
            日志
          </Button>
          <Button type="link" size="small" onClick={() => void openEdit(row.name)}>
            编排
          </Button>
          <Popconfirm
            title={`删除编排 ${row.name}？将先停止服务再移除文件。`}
            onConfirm={() => void remove(row.name)}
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
      <div className="page-header">
        <Typography.Title level={4} style={{ margin: 0 }}>
          编排
        </Typography.Title>
        <Space>
          <Button
            type="primary"
            icon={<PlusOutlined />}
            onClick={() => {
              setNewName('');
              setNewContent(DEFAULT_YAML);
              setCreateOpen(true);
            }}
          >
            新建编排
          </Button>
          <Button icon={<ReloadOutlined />} loading={loading} onClick={() => void load()}>
            刷新
          </Button>
        </Space>
      </div>
      <Table<ComposeProject>
        rowKey="name"
        size="middle"
        loading={loading}
        columns={columns}
        dataSource={items}
        pagination={false}
      />

      <Drawer
        title="新建编排"
        width={720}
        open={createOpen}
        onClose={() => setCreateOpen(false)}
        destroyOnHidden
        footer={
          <Space style={{ float: 'right' }}>
            <Button onClick={() => setCreateOpen(false)}>取消</Button>
            <Button type="primary" onClick={() => void create()}>
              创建
            </Button>
          </Space>
        }
      >
        <Space direction="vertical" size={8} style={{ width: '100%' }}>
          <Input
            placeholder="编排名称（字母、数字、-、_）"
            value={newName}
            onChange={(e) => setNewName(e.target.value)}
          />
          <Input.TextArea
            value={newContent}
            onChange={(e) => setNewContent(e.target.value)}
            autoSize={{ minRows: 14 }}
            style={{ fontFamily: 'ui-monospace, Menlo, monospace', fontSize: 13 }}
          />
          <Typography.Text type="secondary" style={{ fontSize: 12 }}>
            保存时会执行 docker compose config 校验语法；文件存放于面板数据目录 compose/ 下。
          </Typography.Text>
        </Space>
      </Drawer>

      <Drawer
        title={`编排编辑：${editTarget ?? ''}`}
        width={860}
        open={editTarget !== null}
        onClose={() => setEditTarget(null)}
        destroyOnHidden
        footer={
          <Space style={{ float: 'right' }}>
            <Button onClick={() => setEditTarget(null)}>关闭</Button>
            <Button onClick={() => void saveEdit(false)}>保存</Button>
            <Button type="primary" onClick={() => void saveEdit(true)}>
              保存并应用
            </Button>
          </Space>
        }
      >
        <Tabs
          activeKey={editTab}
          onChange={(k) => setEditTab(k as 'yaml' | 'env')}
          items={[
            {
              key: 'yaml',
              label: 'YAML',
              children: (
                <div>
                  <Space style={{ marginBottom: 8 }}>
                    <Button loading={validating} onClick={() => void validateYaml()}>
                      校验 YAML
                    </Button>
                    <Typography.Text type="secondary" style={{ fontSize: 12 }}>
                      校验通过 docker compose config 执行，不落盘
                    </Typography.Text>
                  </Space>
                  <Input.TextArea
                    value={yamlContent}
                    onChange={(e) => setYamlContent(e.target.value)}
                    autoSize={{ minRows: 18 }}
                    style={{ fontFamily: 'ui-monospace, Menlo, monospace', fontSize: 13 }}
                  />
                </div>
              ),
            },
            {
              key: 'env',
              label: '环境变量',
              children: (
                <div>
                  <Space style={{ marginBottom: 8 }}>
                    <Button onClick={() => void saveEnv()}>保存环境变量</Button>
                    <Typography.Text type="secondary" style={{ fontSize: 12 }}>
                      compose 占位符 {'${'}VAR{'}'} 由 .env 解析；修改后需重新应用生效
                    </Typography.Text>
                  </Space>
                  <Input.TextArea
                    value={envContent}
                    onChange={(e) => setEnvContent(e.target.value)}
                    autoSize={{ minRows: 18 }}
                    placeholder="KEY=value"
                    style={{ fontFamily: 'ui-monospace, Menlo, monospace', fontSize: 13 }}
                  />
                </div>
              ),
            },
          ]}
        />
      </Drawer>

      <Modal
        title={`编排日志：${logsTarget ?? ''}`}
        open={logsTarget !== null}
        footer={null}
        width={860}
        onCancel={() => setLogsTarget(null)}
      >
        <pre
          style={{
            maxHeight: 480,
            overflow: 'auto',
            background: '#fafafa',
            padding: 12,
            fontSize: 12,
            margin: 0,
          }}
        >
          {logsText}
        </pre>
      </Modal>

      <TaskModal
        taskId={taskId}
        title={taskTitle}
        onClose={() => setTaskId(null)}
        onDone={() => void load()}
      />
    </div>
  );
}
