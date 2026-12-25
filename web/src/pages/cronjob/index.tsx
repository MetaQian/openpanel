import { useCallback, useEffect, useState } from 'react';
import {
  Button,
  Drawer,
  Input,
  Popconfirm,
  Space,
  Switch,
  Table,
  Tag,
  Tooltip,
  Typography,
  message,
} from 'antd';
import type { TableProps } from 'antd';
import { PlusOutlined, ReloadOutlined } from '@ant-design/icons';
import dayjs from 'dayjs';
import { cronApi } from '../../api/cron';
import type { CronExecution, CronJob } from '../../api/types';

const PRESETS: { label: string; value: string }[] = [
  { label: '每分钟', value: '* * * * *' },
  { label: '每小时', value: '0 * * * *' },
  { label: '每天零点', value: '0 0 * * *' },
  { label: '每 5 分钟', value: '*/5 * * * *' },
];

export default function CronJobPage() {
  const [items, setItems] = useState<CronJob[]>([]);
  const [loading, setLoading] = useState(false);
  const [formOpen, setFormOpen] = useState(false);
  const [editTarget, setEditTarget] = useState<CronJob | null>(null);
  const [form, setForm] = useState({ name: '', command: '', schedule: '* * * * *' });
  const [submitting, setSubmitting] = useState(false);
  const [execJob, setExecJob] = useState<CronJob | null>(null);
  const [execs, setExecs] = useState<CronExecution[]>([]);
  const [execOutput, setExecOutput] = useState<{ exec: CronExecution; text: string } | null>(null);

  const load = useCallback(async () => {
    setLoading(true);
    try {
      setItems(await cronApi.list());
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
    setForm({ name: '', command: '', schedule: '* * * * *' });
    setFormOpen(true);
  };

  const openEdit = (job: CronJob) => {
    setEditTarget(job);
    setForm({ name: job.name, command: job.command, schedule: job.schedule });
    setFormOpen(true);
  };

  const submit = async () => {
    setSubmitting(true);
    try {
      if (editTarget) {
        await cronApi.update(editTarget.id, {
          command: form.command,
          schedule: form.schedule,
        });
        message.success('任务已更新');
      } else {
        await cronApi.create({
          name: form.name.trim(),
          command: form.command,
          schedule: form.schedule,
        });
        message.success('任务已创建');
      }
      setFormOpen(false);
      void load();
    } catch {
      // 已提示
    } finally {
      setSubmitting(false);
    }
  };

  const toggle = async (job: CronJob, enabled: boolean) => {
    try {
      await cronApi.toggle(job.id, enabled);
      void load();
    } catch {
      // 已提示
    }
  };

  const runNow = async (job: CronJob) => {
    try {
      await cronApi.run(job.id);
      message.success('已触发执行');
      void load();
    } catch {
      // 已提示
    }
  };

  const remove = async (job: CronJob) => {
    try {
      await cronApi.remove(job.id);
      message.success('任务已删除');
      void load();
    } catch {
      // 已提示
    }
  };

  const openExecs = async (job: CronJob) => {
    setExecJob(job);
    setExecOutput(null);
    try {
      setExecs(await cronApi.executions(job.id));
    } catch {
      setExecs([]);
    }
  };

  const showOutput = async (exec: CronExecution) => {
    try {
      const full = await cronApi.execution(exec.id);
      setExecOutput({ exec: full, text: full.outputHead ?? '' });
    } catch {
      // 已提示
    }
  };

  const columns: TableProps<CronJob>['columns'] = [
    { title: '名称', dataIndex: 'name', width: 160, render: (v: string) => <strong>{v}</strong> },
    {
      title: '命令',
      dataIndex: 'command',
      ellipsis: true,
      render: (v: string) => (
        <Tooltip title={v}>
          <code style={{ fontSize: 12 }}>{v}</code>
        </Tooltip>
      ),
    },
    {
      title: '调度',
      dataIndex: 'schedule',
      width: 150,
      render: (v: string) => <code style={{ fontSize: 12 }}>{v}</code>,
    },
    {
      title: '启用',
      dataIndex: 'enabled',
      width: 80,
      render: (v: boolean, row) => (
        <Switch size="small" checked={v} onChange={(checked) => void toggle(row, checked)} />
      ),
    },
    {
      title: '最近执行',
      key: 'last',
      width: 210,
      render: (_, row) =>
        row.lastRunAt ? (
          <Space size={4}>
            <Tag
              color={
                row.lastStatus === 'success'
                  ? 'green'
                  : row.lastStatus === 'failed'
                    ? 'red'
                    : 'default'
              }
            >
              {row.lastStatus === 'success'
                ? '成功'
                : row.lastStatus === 'failed'
                  ? '失败'
                  : '执行中'}
            </Tag>
            <Typography.Text type="secondary" style={{ fontSize: 12 }}>
              {dayjs(row.lastRunAt).format('MM-DD HH:mm:ss')}
            </Typography.Text>
          </Space>
        ) : (
          <Typography.Text type="secondary">未执行</Typography.Text>
        ),
    },
    {
      title: '操作',
      key: 'actions',
      width: 250,
      render: (_, row) => (
        <Space size={0}>
          <Button type="link" size="small" onClick={() => void runNow(row)}>
            执行一次
          </Button>
          <Button type="link" size="small" onClick={() => void openExecs(row)}>
            记录
          </Button>
          <Button type="link" size="small" onClick={() => openEdit(row)}>
            编辑
          </Button>
          <Popconfirm
            title={`删除任务 ${row.name}？执行记录一并删除。`}
            onConfirm={() => void remove(row)}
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

  const execColumns: TableProps<CronExecution>['columns'] = [
    {
      title: '开始时间',
      dataIndex: 'startedAt',
      width: 170,
      render: (v: string) => dayjs(v).format('YYYY-MM-DD HH:mm:ss'),
    },
    {
      title: '结束时间',
      dataIndex: 'finishedAt',
      width: 100,
      render: (v: string | null) => (v ? dayjs(v).format('HH:mm:ss') : '-'),
    },
    {
      title: '状态',
      dataIndex: 'status',
      width: 90,
      render: (v: string) => (
        <Tag color={v === 'success' ? 'green' : v === 'failed' ? 'red' : 'processing'}>
          {v === 'success' ? '成功' : v === 'failed' ? '失败' : '执行中'}
        </Tag>
      ),
    },
    {
      title: '退出码',
      dataIndex: 'exitCode',
      width: 80,
      render: (v: number | null) => (v === null ? '-' : v),
    },
    {
      title: '操作',
      key: 'actions',
      width: 90,
      render: (_, row) => (
        <Button type="link" size="small" onClick={() => void showOutput(row)}>
          输出
        </Button>
      ),
    },
  ];

  return (
    <div>
      <div className="page-header">
        <Typography.Title level={4} style={{ margin: 0 }}>
          计划任务
        </Typography.Title>
        <Space>
          <Button type="primary" icon={<PlusOutlined />} onClick={openCreate}>
            新建任务
          </Button>
          <Button icon={<ReloadOutlined />} loading={loading} onClick={() => void load()}>
            刷新
          </Button>
        </Space>
      </div>
      <Table<CronJob>
        rowKey="id"
        size="middle"
        loading={loading}
        columns={columns}
        dataSource={items}
        pagination={false}
      />

      <Drawer
        title={editTarget ? `编辑任务：${editTarget.name}` : '新建任务'}
        width={640}
        open={formOpen}
        onClose={() => setFormOpen(false)}
        destroyOnHidden
        footer={
          <Space style={{ float: 'right' }}>
            <Button onClick={() => setFormOpen(false)}>取消</Button>
            <Button type="primary" loading={submitting} onClick={() => void submit()}>
              {editTarget ? '保存' : '创建'}
            </Button>
          </Space>
        }
      >
        <Space direction="vertical" size={14} style={{ width: '100%' }}>
          {!editTarget && (
            <div>
              <Typography.Text type="secondary">任务名称</Typography.Text>
              <Input
                value={form.name}
                onChange={(e) => setForm({ ...form, name: e.target.value })}
                style={{ marginTop: 4 }}
                placeholder="如：每日备份"
              />
            </div>
          )}
          <div>
            <Typography.Text type="secondary">命令（sh -c 执行）</Typography.Text>
            <Input.TextArea
              rows={4}
              value={form.command}
              onChange={(e) => setForm({ ...form, command: e.target.value })}
              style={{ marginTop: 4, fontFamily: 'monospace', fontSize: 13 }}
              placeholder="tar czf /backup/www.tar.gz /opt/openpanel/data/www"
            />
          </div>
          <div>
            <Typography.Text type="secondary">
              调度（cron 表达式或 interval:&lt;秒&gt;）
            </Typography.Text>
            <div style={{ margin: '4px 0' }}>
              <Space wrap size={4}>
                {PRESETS.map((p) => (
                  <Button
                    key={p.value}
                    size="small"
                    type={form.schedule === p.value ? 'primary' : 'default'}
                    onClick={() => setForm({ ...form, schedule: p.value })}
                  >
                    {p.label}
                  </Button>
                ))}
              </Space>
            </div>
            <Input
              value={form.schedule}
              onChange={(e) => setForm({ ...form, schedule: e.target.value })}
              style={{ fontFamily: 'monospace', fontSize: 13 }}
            />
          </div>
        </Space>
      </Drawer>

      <Drawer
        title={`执行记录：${execJob?.name ?? ''}`}
        width={720}
        open={execJob !== null}
        onClose={() => setExecJob(null)}
      >
        <Table<CronExecution>
          rowKey="id"
          size="small"
          columns={execColumns}
          dataSource={execs}
          pagination={false}
        />
        {execOutput && (
          <div style={{ marginTop: 12 }}>
            <Typography.Text type="secondary">
              输出（{dayjs(execOutput.exec.startedAt).format('HH:mm:ss')}，退出码{' '}
              {execOutput.exec.exitCode ?? '-'}）
            </Typography.Text>
            <pre
              style={{
                maxHeight: 320,
                overflow: 'auto',
                background: '#fafafa',
                padding: 12,
                fontSize: 12,
                margin: '4px 0 0',
              }}
            >
              {execOutput.text || '（无输出）'}
            </pre>
          </div>
        )}
      </Drawer>
    </div>
  );
}
